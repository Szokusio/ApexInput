use crate::{i18n::tr, profile::Bank};
use eframe::egui::Ui;
use ksni::{Tray, blocking::TrayMethods, menu::StandardItem};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
};
#[derive(Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub automatic: bool,
    pub auto_exclusive: std::collections::BTreeSet<String>,
    pub hidden: bool,
    pub wheel: Option<String>,
}
impl Options {
    pub fn mode(&self, id: &str) -> crate::exclusive::Mode {
        if self.auto_exclusive.contains(id) {
            crate::exclusive::Mode::Auto
        } else {
            crate::exclusive::Mode::Shared
        }
    }
}
#[derive(Clone)]
pub enum Action {
    Open,
    Enable,
    Stop,
    Emergency,
    Quit,
    Profile(String, String),
    Online(bool),
}
#[derive(Default, PartialEq, Clone)]
struct Menu {
    english: bool,
    id: String,
    names: Vec<String>,
    can_enable: bool,
    active: bool,
}
struct Icon {
    stop: Box<dyn Fn() + Send + Sync>,
    tx: mpsc::Sender<Action>,
    menu: Menu,
}
impl Tray for Icon {
    fn id(&self) -> String {
        "swcc".into()
    }
    fn title(&self) -> String {
        crate::TITLE.into()
    }
    fn icon_name(&self) -> String {
        "input-gaming".into()
    }
    fn activate(&mut self, _: i32, _: i32) {
        let _ = self.tx.send(Action::Open);
    }
    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        let _ = self.tx.send(Action::Online(false));
        true
    }
    fn watcher_online(&self) {
        let _ = self.tx.send(Action::Online(true));
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let label = |pl: &str, en: &str| {
            if self.menu.english {
                en.to_string()
            } else {
                pl.to_string()
            }
        };
        let item = |label: String, a: Action| {
            StandardItem {
                label,
                activate: Box::new(move |icon: &mut Self| {
                    if matches!(a, Action::Emergency | Action::Quit) {
                        (icon.stop)();
                    }
                    let _ = icon.tx.send(a.clone());
                }),
                ..Default::default()
            }
            .into()
        };
        let mut items = vec![
            item(label("Otwórz", "Open"), Action::Open),
            item("Emergency Stop".into(), Action::Emergency),
        ];
        if self.menu.active {
            items.push(item(
                label("Wyłącz Virtual Wheel", "Disable Virtual Wheel"),
                Action::Stop,
            ))
        } else if self.menu.can_enable {
            items.push(item(
                label("Włącz Virtual Wheel", "Enable Virtual Wheel"),
                Action::Enable,
            ))
        }
        for name in &self.menu.names {
            items.push(item(
                format!("{} · {name}", label("Profil", "Profile")),
                Action::Profile(self.menu.id.clone(), name.clone()),
            ))
        }
        items.push(item(label("Zakończ", "Quit"), Action::Quit));
        items
    }
}
pub struct Desktop {
    pub rx: mpsc::Receiver<Action>,
    handle: Option<ksni::blocking::Handle<Icon>>,
    menu: Menu,
    pub online: bool,
    pub hidden: bool,
    pub focus: bool,
    pub quit: bool,
    pub options: Options,
    pub startup: Option<String>,
    autostart: Option<PathBuf>,
    error: Option<String>,
}
impl Desktop {
    #[cfg(test)]
    pub(crate) fn isolated() -> Self {
        Self {
            rx: mpsc::channel().1,
            handle: None,
            menu: Menu::default(),
            online: false,
            hidden: false,
            focus: false,
            quit: false,
            options: Options::default(),
            startup: None,
            autostart: None,
            error: None,
        }
    }

    pub fn new(options: Options, path: Option<&Path>, stop: Box<dyn Fn() + Send + Sync>) -> Self {
        let (tx, rx) = mpsc::channel();
        let handle = Icon {
            stop,
            tx,
            menu: Menu::default(),
        }
        .spawn()
        .map_err(|e| eprintln!("StatusNotifierItem — {e}"))
        .ok();
        let online = handle.is_some();
        Self {
            rx,
            handle,
            online,
            hidden: online && options.hidden,
            quit: false,
            focus: false,
            menu: Menu::default(),
            startup: options.wheel.clone(),
            options,
            autostart: path
                .and_then(|p| p.parent()?.parent())
                .map(|p| p.join("autostart/swcc.desktop")),
            error: None,
        }
    }
    pub fn sync(&mut self, id: &str, bank: Option<&Bank>, can_enable: bool, active: bool) {
        let Some(handle) = &self.handle else { return };
        if handle.is_closed() {
            self.online = false;
            self.hidden = false;
            return;
        }
        let menu = Menu {
            english: crate::i18n::english(),
            id: id.into(),
            active,
            can_enable,
            names: bank
                .map(|b| b.entries().iter().map(|p| p.name.clone()).collect())
                .unwrap_or_default(),
        };
        if self.menu != menu {
            handle.update(|icon| icon.menu = menu.clone());
            self.menu = menu;
        }
    }
    pub fn settings(&mut self, ui: &mut Ui, id: &str) {
        ui.separator();
        ui.checkbox(
            &mut self.options.automatic,
            tr(
                "Automatycznie przełączaj profile gier",
                "Switch game profiles automatically",
            ),
        );
        ui.checkbox(
            &mut self.options.hidden,
            tr("Uruchom w zasobniku", "Start in tray"),
        );
        let mut enabled = self.options.wheel.as_deref() == Some(id);
        if !id.is_empty()
            && ui
                .checkbox(
                    &mut enabled,
                    tr(
                        "Uruchom Virtual Wheel dla tego urządzenia przy starcie",
                        "Start Virtual Wheel for this device at launch",
                    ),
                )
                .changed()
        {
            self.options.wheel = enabled.then(|| id.into());
            self.startup = None;
        }
        if let Some(source) = &self.options.wheel {
            ui.label(format!("Virtual Wheel · {source}"));
            if ui
                .button(tr(
                    "Usuń automatyczny start wyjścia",
                    "Clear output startup",
                ))
                .clicked()
            {
                self.options.wheel = None;
                self.startup = None;
            }
        }
        if let Some(path) = &self.autostart {
            let mut enabled = path.exists();
            if ui
                .checkbox(
                    &mut enabled,
                    tr("Autostart XDG po zalogowaniu", "XDG login autostart"),
                )
                .changed()
            {
                self.error = autostart(path, enabled).err().map(|e| e.to_string());
            }
        }
        if let Some(e) = &self.error {
            ui.colored_label(crate::warning(), e);
        }
    }
}
fn autostart(path: &Path, enabled: bool) -> io::Result<()> {
    if !enabled {
        if !fs::read_to_string(path)?.contains("\nX-SWCC=true\n") {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        return fs::remove_file(path);
    }
    let exe = std::env::var_os("APPIMAGE")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
        .unwrap_or(std::env::current_exe()?);
    let exe = exe
        .to_str()
        .filter(|s| !s.contains(['\n', '\r']))
        .ok_or(io::ErrorKind::InvalidInput)?;
    let mut escaped = String::new();
    for c in exe.chars() {
        if matches!(c, '"' | '$' | '`') {
            escaped.push_str(r"\\");
        }
        match c {
            '\\' => escaped.push_str(r"\\\\"),
            '%' => escaped.push_str("%%"),
            _ => escaped.push(c),
        }
    }
    fs::create_dir_all(path.parent().unwrap())?;
    use io::Write;
    writeln!(
        fs::File::create_new(path)?,
        "[Desktop Entry]\nType=Application\nName={}\nX-SWCC=true\nExec=\"{escaped}\"",
        crate::TITLE
    )
}

#[test]
fn xdg_entry_round_trip_and_foreign_file_protection() {
    let root = std::env::temp_dir().join(format!("swcc-xdg-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let path = root.join("swcc.desktop");
    autostart(&path, true).unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("Exec=\""));
    autostart(&path, false).unwrap();
    fs::write(&path, "Other").unwrap();
    assert!(autostart(&path, true).is_err());
    assert!(autostart(&path, false).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "Other");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn automatic_capture_is_opt_in_for_each_source() {
    use crate::exclusive::Mode;
    let mut options: Options =
        serde_json::from_str(r#"{"automatic":true,"wheel":"wheel"}"#).unwrap();
    assert_eq!(options.mode("wheel"), Mode::Shared);
    options.auto_exclusive.insert("wheel".into());
    assert_eq!(options.mode("wheel"), Mode::Auto);
    assert_eq!(options.mode("other"), Mode::Shared);
}
