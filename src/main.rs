#[macro_use]
mod i18n;
use crate::i18n::tr;
mod activity;
mod adaptive;
mod anti_jitter;
mod calibration;
mod dashboard;
mod desktop;
mod diagnostics;
mod exclusive;
mod games;
mod input;
mod mapping;
mod output;
mod output_ui;
mod profile;
mod profile_ui;
mod profiles;
mod settings;
mod stabilization;
mod theme;
mod tuning;
#[cfg(test)]
mod ui_tests;

use calibration::Wizard;
use eframe::egui::{self, RichText, Ui};
use input::{Controller, Monitor, State};
use mapping::Role;
use profile::Bank;
use std::collections::{HashMap, HashSet};
use theme::{accent, muted, panel, warning};
mod customize;
mod devices;
mod idle;
mod instance;
mod pad;
mod pad_layout;
mod pad_photo;
mod smoothing;

const TITLE: &str = "ApexInput";

#[derive(Debug, Clone, Copy, PartialEq, Hash)]
enum Page {
    Customize,
    Details,
    Gamepad,
    Dashboard,
    Diagnostics,
    Stabilization,
    Calibration,
    Tuning,
    Output,
    Profiles,
    Preferences,
    About,
}

struct App {
    listener: Option<instance::Listener>,
    prefs: customize::Preferences,
    editor: customize::Editor,
    browser: devices::Browser,
    labs: HashMap<String, pad::Lab>,
    monitor: Monitor,
    desktop: desktop::Desktop,
    scanner: games::Scanner,
    switches: HashMap<String, games::Switch>,
    diagnostics: diagnostics::Panel,
    selected: String,
    exclusive: bool,
    sessions: HashMap<String, Bank>,
    dirty: HashSet<String>,
    panel: profile_ui::Panel,
    profiles: profiles::Profiles,
    page: Page,
    role: Role,
    wizard: Wizard,
}

impl App {
    fn action(&mut self, action: desktop::Action) {
        use desktop::Action::*;
        match action {
            Online(online) => {
                self.desktop.online = online;
                if !online {
                    self.desktop.hidden = false;
                }
            }
            Open => {
                self.desktop.focus = true;
                self.desktop.hidden = false;
            }
            Quit => self.desktop.quit = true,
            Stop | Emergency => {
                self.desktop.startup = None;
                self.monitor.disable();
                self.exclusive = false;
            }
            Enable => {
                if let Some(b) = self.sessions.get(&self.selected) {
                    self.monitor.enable(
                        &self.selected,
                        &b.current().settings,
                        self.desktop.options.mode(&self.selected),
                    )
                }
            }
            Profile(id, name) => {
                if let Some(b) = self.sessions.get(&id)
                    && let Some(i) = b.entries().iter().position(|p| p.name == name)
                {
                    self.switches.entry(id).or_default().manual = Some(i);
                }
            }
        }
    }
    fn tick(&mut self) {
        if self
            .listener
            .as_ref()
            .is_some_and(instance::Listener::requested)
        {
            self.action(desktop::Action::Open);
        }
        while let Ok(a) = self.desktop.rx.try_recv() {
            self.action(a)
        }
        let state = self.monitor.state.lock().unwrap().clone();
        self.register_devices(&state);
        self.browser.notify(&state);
        if self.selected.is_empty() && state.devices.iter().any(|d| d.identity == self.prefs.last) {
            self.selected.clone_from(&self.prefs.last);
        }
        if self.selected.is_empty()
            && let Some(d) = state.devices.first()
        {
            self.selected = d.identity.clone();
        }
        let enabled = self.desktop.options.automatic;
        self.scanner.tick(
            enabled,
            state
                .devices
                .iter()
                .filter_map(|d| self.sessions.get(&d.identity)),
        );
        for (id, switch) in &mut self.switches {
            if !state.devices.iter().any(|d| d.identity == *id) {
                switch.interrupt();
            }
        }
        for d in &state.devices {
            let id = &d.identity;
            let bank = self.sessions.get_mut(id).unwrap();
            let switch = self.switches.entry(id.clone()).or_default();
            if d.info.kind.pad() {
                self.labs
                    .entry(id.clone())
                    .or_default()
                    .observe(d.pad, bank.current().settings.pad);
            }
            if state.group_moving(id, &bank.current().settings) {
                switch.interrupt();
                continue;
            }
            if (!enabled || self.scanner.list.is_some() || switch.manual.is_some())
                && switch.tick(bank, d, self.scanner.list.as_deref().unwrap_or_default())
            {
                self.monitor.configure(id, &bank.current().settings);
                if id == &self.selected {
                    self.panel = Default::default();
                    self.wizard = Wizard::Choose;
                }
                if switch.base.is_none() {
                    self.dirty.insert(id.clone());
                }
            }
            if !d.info.kind.pad()
                && self.desktop.startup.as_ref() == Some(id)
                && self.profiles.error(id).is_none()
                && games::neutral(d, &bank.current().settings)
            {
                self.desktop.startup = None;
                self.monitor
                    .enable(id, &bank.current().settings, self.desktop.options.mode(id));
            }
        }
        self.desktop.sync(
            &self.selected,
            self.sessions.get(&self.selected),
            state
                .devices
                .iter()
                .any(|d| d.identity == self.selected && !d.info.kind.pad()),
            matches!(state.output, output::Status::Active { .. }),
        );
        if self.desktop.hidden {
            self.flush()
        }
    }
    fn register_devices(&mut self, state: &State) {
        for d in &state.devices {
            self.sessions.entry(d.identity.clone()).or_insert_with(|| {
                let bank = self.profiles.restore(&d.identity, &d.axes);
                self.monitor
                    .configure(&d.identity, &bank.current().settings);
                bank
            });
        }
    }

    fn flush(&mut self) {
        if !self.selected.is_empty() {
            self.prefs.last.clone_from(&self.selected);
        }
        if self.prefs != self.profiles.preferences() {
            self.profiles.save_preferences(&self.prefs);
        }
        for id in self.dirty.drain() {
            let mut bank = self.sessions[&id].clone();
            if let Some(i) = self
                .switches
                .get(&id)
                .and_then(|s| s.base)
                .filter(|&i| i < bank.entries().len())
            {
                bank.activate(i)
            }
            self.profiles.save(&id, &bank);
        }
    }

    fn navigate(&mut self, page: Page, role: Role) {
        if self.page != page || self.role != role {
            self.wizard = Wizard::Choose;
            if self.page == Page::Profiles {
                self.panel = Default::default();
            }
            self.page = page;
            self.role = role;
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, state: &State) {
        ui.add_space(6.);
        ui.label(
            RichText::new("ApexInput")
                .strong()
                .size(22.)
                .color(accent()),
        );
        ui.label("by Szokusio1337");
        ui.colored_label(
            muted(),
            localized!("Wersja {}", "Version {}", env!("CARGO_PKG_VERSION")),
        );
        ui.add_space(8.);
        if ui
            .add(egui::Button::new(
                RichText::new(tr("STOP awaryjny", "Emergency Stop"))
                    .strong()
                    .color(warning()),
            ))
            .clicked()
        {
            self.action(desktop::Action::Emergency);
        }
        output_ui::status(ui, &state.output, &self.monitor);
        ui.add_space(8.);
        for (page, label) in [
            (Page::Details, tr("Szczegóły urządzenia", "Device details")),
            (Page::Gamepad, tr("Test pada", "Gamepad lab")),
            (Page::Customize, tr("Personalizacja", "Customization")),
            (Page::Dashboard, tr("Pulpit", "Dashboard")),
            (Page::Calibration, tr("Kalibracja", "Calibration")),
            (Page::Tuning, tr("Reakcja osi", "Axis settings")),
            (Page::Output, tr("Wirtualna kierownica", "Virtual wheel")),
            (
                Page::Stabilization,
                tr("Stabilizacja wejścia", "Input Stabilization"),
            ),
            (Page::Diagnostics, tr("Diagnostyka", "Diagnostics")),
            (Page::Profiles, tr("Profile", "Profiles")),
            (Page::Preferences, tr("Ustawienia", "Settings")),
            (Page::About, tr("O programie", "About")),
        ] {
            let is_pad = state
                .devices
                .iter()
                .any(|d| d.identity == self.selected && d.info.kind.pad());
            if (page == Page::Gamepad && !is_pad)
                || (is_pad
                    && matches!(
                        page,
                        Page::Output | Page::Tuning | Page::Stabilization | Page::Calibration
                    ))
            {
                continue;
            }
            let item = egui::Button::new(RichText::new(label).strong())
                .selected(self.page == page)
                .corner_radius(8);
            if ui.add_sized([ui.available_width(), 35.], item).clicked() {
                self.navigate(page, self.role);
            }
        }
        if self.desktop.online {
            if ui.button(tr("Ukryj w zasobniku", "Hide in tray")).clicked() {
                self.desktop.hidden = true;
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        } else {
            ui.colored_label(muted(), tr("Zasobnik niedostępny", "Tray unavailable"));
        }
        ui.add_space(16.);
        ui.horizontal(|ui| {
            ui.strong(tr("Urządzenia", "Devices"));
            if ui.small_button(tr("Odśwież", "Refresh")).clicked() {
                self.monitor.refresh();
            }
        });
        ui.separator();
        self.browser.messages(ui);
        if let Some(id) = self
            .browser
            .show(ui, state, &self.sessions, &self.prefs, &self.selected)
            && id != self.selected
        {
            self.selected = id;
            self.exclusive = false;
            self.panel = Default::default();
            self.wizard = Wizard::Choose;
            self.page = Page::Dashboard;
        }
        if !state.errors.is_empty() {
            ui.collapsing(tr("Diagnostyka dostępu", "Access diagnostics"), |ui| {
                for error in &state.errors {
                    ui.colored_label(warning(), error.to_string());
                }
            });
        }
    }

    fn content(&mut self, ui: &mut Ui, d: &Controller, state: &State) {
        let status = &state.output;
        let linked = output_ui::preview(d, state, &self.sessions);
        ui.heading(devices::title(d, &self.prefs));
        let current = self.sessions[&d.identity].current();
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                accent(),
                localized!("Profil   {}", "Profile   {}", current.name),
            );
            if !current.game.is_empty() {
                ui.colored_label(muted(), &current.game);
            }
        });
        ui.colored_label(muted(), format!("VID:PID  {}     /     {}", d.ids, d.path));
        ui.add_space(8.);
        if matches!(self.page, Page::Tuning | Page::Calibration) {
            ui.horizontal_wrapped(|ui| {
                for role in Role::ALL {
                    if ui
                        .selectable_label(role == self.role, role.label())
                        .clicked()
                    {
                        self.navigate(self.page, role);
                    }
                }
            });
            ui.add_space(6.);
        }
        let bank = self
            .sessions
            .get_mut(&d.identity)
            .expect("registered device");

        let mut calibration = None;
        let before = (bank.index(), bank.entries().len());
        let changed = match self.page {
            Page::Customize => return,
            Page::Details => {
                devices::details(ui, d, &mut self.prefs);
                false
            }
            Page::Gamepad if d.info.kind.pad() => self
                .labs
                .entry(d.identity.clone())
                .or_default()
                .show(ui, d, &mut bank.settings_mut().pad, &self.prefs.appearance),
            Page::Gamepad => false,
            Page::Stabilization => stabilization::show(ui, d, bank.settings_mut()),
            Page::Diagnostics => {
                self.diagnostics
                    .show(ui, d, bank.settings_mut(), status, &self.monitor)
            }
            Page::Output if d.info.kind.pad() => {
                pad::notice(ui);
                false
            }
            Page::Output => {
                let mut automatic = self.desktop.options.auto_exclusive.contains(&d.identity);
                if ui
                    .add_enabled(
                        d.can_grab || automatic,
                        egui::Checkbox::new(
                            &mut automatic,
                            tr("Automatyczny tryb wyłączny", "Auto Exclusive Mode"),
                        ),
                    )
                    .changed()
                {
                    if automatic {
                        self.desktop
                            .options
                            .auto_exclusive
                            .insert(d.identity.clone());
                    } else {
                        self.desktop.options.auto_exclusive.remove(&d.identity);
                    }
                    self.exclusive = false;
                    self.profiles.save_options(self.desktop.options.clone());
                }
                ui.label(tr("Dla tego źródła od następnego startu wyjścia, również z zasobnika i po zalogowaniu. EVIOCGRAB ogranicza tylko zdarzenia wejściowe. Steam Input, SDL i Proton mogą korzystać z innych ścieżek, w tym hidraw.","Applies to this source at the next output start, including tray and login. EVIOCGRAB only restricts input events. Steam Input, SDL and Proton may use other paths including hidraw."));
                if automatic {
                    ui.colored_label(warning(),tr("Przechwycenie obejmuje także rozpoznane interfejsy kierownicy USB. Wyjście przekazuje tylko wybrane źródło.","Capture also covers recognized USB wheel interfaces. Only the selected source is forwarded."));
                }
                let changed = output_ui::links(ui, d, bank.settings_mut(), state);
                output_ui::show(
                    ui,
                    d,
                    bank.settings_mut(),
                    status,
                    &self.monitor,
                    (&mut self.exclusive, automatic),
                    linked,
                ) || changed
            }
            Page::Profiles => {
                let previous = bank.clone();
                let changed = self.panel.show(ui, bank, &d.axes);
                let blocked = matches!(status, output::Status::Active { .. })
                    || state.group_moving(&d.identity, &bank.current().settings)
                    || !games::neutral(d, &bank.current().settings);
                let changed = profile_ui::reset_axes(ui, bank, &d.axes, blocked) || changed;
                if changed
                    && before != (bank.index(), bank.entries().len())
                    && (!games::neutral(d, &previous.current().settings)
                        || state.group_moving(&d.identity, &previous.current().settings)
                        || !games::target_neutral(d, &bank.current().settings))
                {
                    *bank = previous;
                    self.panel.blocked();
                    false
                } else {
                    changed
                }
            }
            Page::Dashboard => {
                calibration = dashboard::show(
                    ui,
                    d,
                    &bank.current().settings,
                    &self.prefs.appearance,
                    self.editor.texture.as_ref(),
                );
                false
            }
            Page::Tuning | Page::Calibration => {
                let settings = bank.settings_mut();
                let previous = settings.clone();
                if self.page == Page::Calibration {
                    self.wizard.show(ui, &d.axes, self.role, settings);
                } else if tuning::show(ui, &d.axes, self.role, settings) {
                    calibration = Some(self.role);
                }
                previous != *settings
            }
            Page::Preferences | Page::About => return,
        };
        if changed {
            if before != (bank.index(), bank.entries().len()) {
                self.switches
                    .entry(d.identity.clone())
                    .or_default()
                    .manual_choice(bank, self.scanner.list.as_deref().unwrap_or_default());
                self.wizard = Wizard::Choose;
            }
            self.dirty.insert(d.identity.clone());
            self.monitor
                .configure(&d.identity, &bank.current().settings);
        }
        if let Some(role) = calibration {
            self.navigate(Page::Calibration, role);
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.monitor.disable();
        self.flush();
    }
}

impl App {
    fn render(&mut self, ui: &mut Ui) {
        let state = self.monitor.state.lock().unwrap().clone();
        self.register_devices(&state);
        self.browser.notify(&state);
        if self.selected.is_empty() && state.devices.iter().any(|d| d.identity == self.prefs.last) {
            self.selected.clone_from(&self.prefs.last);
        }
        if self.selected.is_empty()
            && let Some(d) = state.devices.first()
        {
            self.selected.clone_from(&d.identity);
        }
        egui::Panel::left("sidebar")
            .exact_size(232.)
            .frame(egui::Frame::new().fill(panel()).inner_margin(16))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.sidebar(ui, &state));
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(20),
            )
            .show(ui, |ui| {
                let id = (
                    &self.selected,
                    self.page,
                    self.role,
                    std::mem::discriminant(&self.wizard),
                );
                egui::ScrollArea::vertical().id_salt(id).show(ui, |ui| {
                    if let Some(error) = self.profiles.error(&self.selected) {
                        ui.colored_label(
                            warning(),
                            localized!(
                                "Problem z profilem. Zmiany mogą nie zostać zapisane. {error}",
                                "Profile error. Changes may not be saved. {error}"
                            ),
                        );
                    }
                    let selected = state.devices.iter().find(|d| d.identity == self.selected);
                    if self.page == Page::Customize {
                        let angle = selected.and_then(|d| {
                            let s = &self.sessions[&d.identity].current().settings;
                            s.reading(Role::Steering, &d.axes)
                                .map(|r| r.input * f32::from(s.rotation.physical) * 0.5)
                        });
                        self.editor
                            .show(ui, &mut self.prefs.appearance, selected, angle);
                        theme::apply(ui.ctx(), &self.prefs.appearance);
                    } else if self.page == Page::Preferences {
                        profile_ui::preferences(ui, &mut self.profiles);
                        let old = self.desktop.options.clone();
                        self.desktop.settings(
                            ui,
                            if selected.is_some_and(|d| !d.info.kind.pad()) {
                                &self.selected
                            } else {
                                ""
                            },
                        );
                        if old != self.desktop.options {
                            self.profiles.save_options(self.desktop.options.clone());
                        }
                        if let Some(e) = &self.scanner.error {
                            ui.colored_label(warning(), e);
                        }
                    } else if self.page == Page::About {
                        profile_ui::about(ui);
                    } else if let Some(d) =
                        state.devices.iter().find(|d| d.identity == self.selected)
                    {
                        self.content(ui, d, &state);
                    } else {
                        self.wizard = Wizard::Choose;
                        if self.page == Page::Diagnostics && !self.selected.is_empty() {
                            ui.colored_label(
                                egui::Color32::LIGHT_RED,
                                tr(
                                    "● Błąd wejścia · odłączono kontroler",
                                    "● Input Error · controller disconnected",
                                ),
                            );
                        }
                        ui.heading(tr("Oczekiwanie na kontroler", "Waiting for controller"));
                        ui.label(tr(
                            "Podłącz kontroler lub wybierz go z listy.",
                            "Connect a controller or select one from the list.",
                        ));
                        for error in &state.errors {
                            ui.colored_label(warning(), error.to_string());
                        }
                    }
                });
            });
        // Commit a slider drag once on release instead of writing every frame.
        if !ui.input(|i| i.pointer.primary_down()) {
            self.flush();
        }
    }
}

fn main() -> eframe::Result {
    let arg = std::env::args_os().nth(1);
    if arg.as_ref().is_some_and(|s| s == "--version" || s == "-V") {
        println!("{TITLE} {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let mut profiles = profiles::Profiles::load();
    let command = arg.as_deref().and_then(|a| a.to_str()).unwrap_or("");
    let show = command == "--show";
    let transfer = matches!(command, "--import-config" | "--export-config");
    if command == "--check-idle" {
        if let Err(e) = idle::compare(&std::env::args().nth(2).unwrap_or_default(), &mut profiles) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    i18n::set(profiles.language());
    if command == "--list" {
        if let Err(error) = input::list()
            && error.kind() != std::io::ErrorKind::BrokenPipe
        {
            eprintln!(
                "{} — {error}",
                tr("Nie udało się wypisać urządzeń", "Could not list devices")
            );
            std::process::exit(1);
        }
        return Ok(());
    }
    let lock_path = std::env::var_os("XDG_RUNTIME_DIR")
        .map(|p| std::path::PathBuf::from(p).join("swcc.lock"))
        .or_else(|| {
            profiles
                .path()
                .and_then(|p| p.parent())
                .map(|p| p.join("swcc.lock"))
        });
    let Some(path) = lock_path else {
        eprintln!("{}", tr("Brak katalogu blokady", "No lock directory"));
        std::process::exit(1)
    };
    let _lock = match std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| {
        std::fs::File::options()
            .create(true)
            .append(true)
            .open(&path)
    }) {
        Ok(file) => match file.try_lock() {
            Ok(()) => file,
            Err(std::fs::TryLockError::WouldBlock) => {
                if transfer {
                    eprintln!("Close ApexInput first");
                    std::process::exit(1);
                }
                if show && let Err(e) = instance::show(&path) {
                    eprintln!("{e}");
                }
                eprintln!("{}", tr("Program już działa", "Already running"));
                return Ok(());
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        },
        Err(e) => {
            eprintln!("{} — {e}", path.display());
            std::process::exit(1)
        }
    };
    if transfer {
        let Some(file) = std::env::args_os().nth(2) else {
            eprintln!("Missing file");
            std::process::exit(2)
        };
        if let Err(e) = profiles.transfer(std::path::Path::new(&file), command == "--import-config")
        {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let listener = instance::Listener::start(&path)
        .map_err(|e| eprintln!("{e}"))
        .ok();
    let monitor = Monitor::start();
    let mut desktop = desktop::Desktop::new(
        profiles.options(),
        profiles.path(),
        monitor.emergency_stop(),
    );
    if show || listener.is_none() {
        desktop.hidden = false;
    }
    let app = std::rc::Rc::new(std::cell::RefCell::new(App {
        listener,
        prefs: profiles.preferences(),
        editor: Default::default(),
        labs: Default::default(),
        browser: Default::default(),
        desktop,
        scanner: games::Scanner::new(),
        switches: Default::default(),
        diagnostics: Default::default(),
        monitor,
        selected: String::new(),
        exclusive: false,
        sessions: HashMap::new(),
        profiles,
        dirty: HashSet::new(),
        panel: Default::default(),
        page: Page::Dashboard,
        role: Role::Steering,
        wizard: Wizard::Choose,
    }));
    loop {
        {
            let mut app = app.borrow_mut();
            while app.desktop.hidden && !app.desktop.quit {
                match app
                    .desktop
                    .rx
                    .recv_timeout(std::time::Duration::from_millis(200))
                {
                    Ok(a) => app.action(a),
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                        app.action(desktop::Action::Online(false))
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                }
                app.tick();
            }
            if app.desktop.quit {
                return Ok(());
            }
        }
        // Recreate the native window on demand. Wayland has no portable set_visible(false).
        let window = Window(app.clone());
        eframe::run_native(
            TITLE,
            eframe::NativeOptions {
                run_and_return: true,
                viewport: egui::ViewportBuilder::default()
                    .with_icon(
                        eframe::icon_data::from_png_bytes(include_bytes!("../packaging/swcc.png"))
                            .expect("app icon"),
                    )
                    .with_inner_size([1060., 760.])
                    .with_min_inner_size([720., 510.]),
                ..Default::default()
            },
            Box::new(move |cc| {
                let appearance = window.0.borrow().prefs.appearance.clone();
                theme::apply(&cc.egui_ctx, &appearance);
                let mut app = window.0.borrow_mut();
                app.editor = Default::default();
                app.editor.load(&cc.egui_ctx, &appearance);
                drop(app);
                Ok(Box::new(window))
            }),
        )?;
        if !app.borrow().desktop.hidden {
            return Ok(());
        }
    }
}
struct Window(std::rc::Rc<std::cell::RefCell<App>>);
impl eframe::App for Window {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let mut app = self.0.borrow_mut();
        app.tick();
        if std::mem::take(&mut app.desktop.focus) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if app.desktop.quit || app.desktop.hidden {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let minimized = ctx.input(|i| i.viewport().minimized == Some(true));
        ctx.request_repaint_after(std::time::Duration::from_millis(
            if minimized
                || matches!(app.page, Page::About | Page::Preferences | Page::Profiles)
                || app.selected.is_empty()
            {
                200
            } else {
                32
            },
        ));
    }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.0.borrow_mut().render(ui)
    }
}
