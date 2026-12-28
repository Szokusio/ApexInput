use crate::{i18n::tr, input::Controller};
use evdev::{AbsoluteAxisCode as A, BusType, Device, KeyCode, PropType};
use std::{fs, path::Path};

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Kind {
    PlayStation,
    Xbox,
    Pad,
    Wheel,
    Pedals,
    Shifter,
    Brake,
    Stick,
    #[default]
    Unknown,
}
impl Kind {
    pub fn pad(self) -> bool {
        matches!(self, Self::PlayStation | Self::Xbox | Self::Pad)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::PlayStation => "PlayStation",
            Self::Xbox => "Xbox",
            Self::Pad => "Gamepad",
            Self::Wheel => tr("Kierownica", "Wheel"),
            Self::Pedals => tr("Pedały", "Pedals"),
            Self::Shifter => tr("Skrzynia biegów", "Shifter"),
            Self::Brake => tr("Hamulec ręczny", "Handbrake"),
            Self::Stick => "Joystick",
            Self::Unknown => tr("Inny kontroler", "Other controller"),
        }
    }
}
#[derive(Default, Clone, PartialEq)]
pub struct Info {
    pub kind: Kind,
    pub model: String,
    pub vendor: String,
    pub bus: String,
    pub parent: String,
    pub rotation_range: Option<u16>,
    pub battery: Option<u8>,
    pub charging: Option<bool>,
    pub touch: bool,
    pub touch_path: Option<std::path::PathBuf>,
    pub contact: Option<Contact>,
    pub unique: String,
}
fn classify(
    ids: &str,
    name: &str,
    game: bool,
    wheel: bool,
    pedals: bool,
    stick: bool,
) -> (Kind, &'static str) {
    use Kind::*;
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    if has(&["handbrake", "hand brake"]) {
        return (Brake, "");
    }
    if has(&["shifter", "gearbox", "gear shift"]) {
        return (Shifter, "");
    }
    if has(&["pedal"]) && !wheel && !n.contains("wheel") {
        return (Pedals, "");
    }
    if wheel || has(&["wheel", "steering", "gt900", "v900"]) || (!game && n.contains("racing")) {
        return (
            Wheel,
            match ids {
                "11ff:0511" if has(&["pxn", "v900"]) => "PXN V900",
                "0079:1864" if has(&["cobra", "gt900"]) => "Cobra Rally GT900",
                "0079:1864" if n.contains("wired wheel") => "DragonRise Wired Wheel",
                _ => "",
            },
        );
    }
    if pedals && !game {
        return (Pedals, "");
    }
    if has(&["flight", "hotas"]) || (!game && n.contains("joystick")) {
        return (Stick, "");
    }
    if game || has(&["gamepad", "dualshock", "dualsense", "xbox", "playstation"]) {
        if ids.starts_with("054c:") || has(&["dualshock", "dualsense", "playstation"]) {
            return (
                PlayStation,
                match ids {
                    "054c:0268" => "DualShock 3",
                    "054c:05c4" | "054c:09cc" => "DualShock 4",
                    "054c:0ce6" => "DualSense PS5",
                    "054c:0df2" => "DualSense Edge",
                    _ => "",
                },
            );
        }
        if ids.starts_with("045e:") || n.contains("xbox") {
            return (
                Xbox,
                match ids {
                    "045e:028e" | "045e:02a1" => "Xbox 360 Controller",
                    "045e:02d1" | "045e:02dd" | "045e:02ea" | "045e:02fd" => "Xbox One Controller",
                    "045e:0b12" | "045e:0b13" => "Xbox Series X/S Controller",
                    "045e:02e3" | "045e:0b00" | "045e:0b05" => "Xbox Elite Controller",
                    _ if n.contains("elite") => "Xbox Elite Controller",
                    _ => "",
                },
            );
        }
        return (Pad, "");
    }
    if stick { (Stick, "") } else { (Unknown, "") }
}
fn read(p: impl AsRef<Path>) -> String {
    fs::read_to_string(p).unwrap_or_default().trim().to_owned()
}
// Only the wheel's own HID driver can supply its current lock-to-lock
// range in degrees. Axis counts and the product name are not angles.
fn wheel_range(kind: Kind, root: &Path) -> Option<u16> {
    if kind != Kind::Wheel || !root.join("report_descriptor").exists() {
        return None;
    }
    read(root.join("range"))
        .parse::<u16>()
        .ok()
        .filter(|v| (1..=crate::settings::Rotation::MAX).contains(v))
}

pub fn auxiliary(name: &str) -> bool {
    let n = name.to_lowercase();
    [
        "touchpad",
        "touch pad",
        "motion sensor",
        "accelerometer",
        "headset",
        "audio jack",
        "keyboard",
        "mouse",
        "consumer control",
    ]
    .iter()
    .any(|w| n.contains(w))
}
pub fn inspect(d: &Device, path: &Path, ids: &str, name: &str) -> Option<Info> {
    let props = d.properties();
    if auxiliary(name)
        || [PropType::POINTER, PropType::DIRECT, PropType::ACCELEROMETER]
            .iter()
            .any(|p| props.contains(*p))
        || d.supported_keys().is_some_and(|k| {
            k.contains(KeyCode::KEY_A)
                || k.contains(KeyCode::BTN_LEFT)
                || k.contains(KeyCode::BTN_TOUCH)
        })
    {
        return None;
    }
    let sys = Path::new("/sys/class/input").join(path.file_name()?);
    let udev = read(format!("/run/udev/data/c{}", read(sys.join("dev"))));
    let prop = |key: &str| udev.lines().find_map(|s| s.strip_prefix(key)).unwrap_or("");
    if [
        "E:ID_INPUT_MOUSE=",
        "E:ID_INPUT_KEYBOARD=",
        "E:ID_INPUT_TOUCHPAD=",
        "E:ID_INPUT_ACCELEROMETER=",
    ]
    .iter()
    .any(|p| prop(p) == "1")
    {
        return None;
    }
    let abs = |a| d.supported_absolute_axes().is_some_and(|v| v.contains(a));
    let keys = |lo, hi| {
        d.supported_keys()
            .is_some_and(|k| k.iter().any(|v| (lo..=hi).contains(&v.0)))
    };
    let game = keys(0x130, 0x13e)
        || (keys(0x220, 0x223) && abs(A::ABS_X) && abs(A::ABS_Y))
        || (abs(A::ABS_RX)
            && abs(A::ABS_RY)
            && abs(A::ABS_X)
            && abs(A::ABS_Y)
            && !keys(0x120, 0x12f));
    let (kind, model) = classify(
        ids,
        name,
        game,
        abs(A::ABS_WHEEL),
        abs(A::ABS_GAS) || abs(A::ABS_BRAKE),
        keys(0x120, 0x12f),
    );
    let bus = match d.input_id().bus_type() {
        BusType::BUS_USB => "USB".into(),
        BusType::BUS_BLUETOOTH => "Bluetooth".into(),
        v => format!("{v:?}"),
    };
    let vendor = match d.input_id().vendor() {
        0x054c => "Sony",
        0x045e => "Microsoft",
        0x0079 => "DragonRise",
        0x11ff if name.to_lowercase().contains("pxn") => "PXN",
        _ => prop("E:ID_VENDOR="),
    }
    .replace('_', " ");
    let mut info = Info {
        kind,
        model: if model.is_empty()
            && kind == Kind::Pad
            && matches!(
                name.to_lowercase().as_str(),
                "controller"
                    | "gamepad"
                    | "usb gamepad"
                    | "wireless controller"
                    | "generic gamepad"
            ) {
            format!("Generic {bus} Gamepad")
        } else if model.is_empty() {
            name.into()
        } else {
            model.into()
        },
        vendor,
        unique: d
            .unique_name()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| prop("E:ID_SERIAL_SHORT="))
            .to_owned(),
        bus,
        ..Default::default()
    };
    if let Ok(node) = fs::canonicalize(sys)
        && let Some(root) = node
            .ancestors()
            .find(|p| p.join("report_descriptor").exists() || p.join("idVendor").exists())
    {
        info.parent = root.display().to_string();
        info.rotation_range = wheel_range(kind, root);
        if let Ok(entries) = fs::read_dir(root.join("power_supply")) {
            for entry in entries.flatten() {
                let p = entry.path();
                info.battery = read(p.join("capacity")).parse().ok().filter(|v| *v <= 100);
                info.charging = match read(p.join("status")).as_str() {
                    "Charging" => Some(true),
                    "Full" | "Discharging" | "Not charging" => Some(false),
                    _ => None,
                };
                if info.battery.is_some() {
                    break;
                }
            }
        }
        if kind == Kind::PlayStation
            && let Ok(inputs) = fs::read_dir(root.join("input"))
        {
            for node in inputs.flatten() {
                if read(node.path().join("name"))
                    .to_lowercase()
                    .contains("touchpad")
                {
                    info.touch = true;
                    info.touch_path = fs::read_dir(node.path())
                        .ok()
                        .and_then(|nodes| {
                            nodes
                                .flatten()
                                .find(|e| e.file_name().as_encoded_bytes().starts_with(b"event"))
                        })
                        .map(|e| Path::new("/dev/input").join(e.file_name()));
                    break;
                }
            }
        }
    }
    Some(info)
}
pub fn group(d: &Controller) -> String {
    if d.info.parent.is_empty() {
        d.identity.clone()
    } else {
        format!(
            "{}:{}:{}:{}",
            d.info.parent, d.ids, d.info.bus, d.info.unique
        )
    }
}
use crate::{
    customize::Preferences,
    input::State,
    profile::Bank,
    theme::{self, accent, muted},
};
use eframe::egui::{self, Ui, vec2};
use std::collections::{BTreeMap, HashMap};

#[derive(Default)]
pub struct Browser {
    search: String,
    kind: Option<Kind>,
    seen: Option<BTreeMap<String, String>>,
    messages: Vec<String>,
    since: Option<std::time::Instant>,
}
fn icon(ui: &mut Ui, kind: Kind) {
    let (r, _) = ui.allocate_exact_size(vec2(44., 42.), egui::Sense::hover());
    let p = ui.painter();
    let mid = r.center();
    let c = accent();
    let at = |x, y| mid + vec2(x, y);
    match kind {
        Kind::PlayStation | Kind::Xbox | Kind::Pad => {
            p.line_segment([at(-10., -3.), at(10., -3.)], (14., c));
            for x in [-1., 1.] {
                p.line_segment([at(x * 11., -4.), at(x * 16., 9.)], (10., c));
            }
            for v in [vec2(3., 0.), vec2(0., 3.)] {
                p.line_segment(
                    [at(-10., -3.) - v, at(-10., -3.) + v],
                    (1.7, theme::panel()),
                );
            }
            for i in 0..4 {
                p.circle_filled(
                    at(10., -3.) + egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_2) * 3.,
                    1.2,
                    theme::panel(),
                );
            }
        }
        Kind::Wheel => {
            p.circle_stroke(mid, 16., (3., c));
            for v in [at(0., 16.), at(-15., -4.), at(15., -4.)] {
                p.line_segment([mid, v], (3., c));
            }
            p.circle_filled(mid, 5., c);
        }
        Kind::Pedals => {
            for x in [-11., 0., 11.] {
                p.line_segment([at(x, 12.), at(x, -7.)], (3., c));
                p.line_segment([at(x, -10.), at(x, -1.)], (8., c));
            }
        }
        _ => {
            p.line_segment([at(-13., 12.), at(13., 12.)], (4., c));
            p.line_segment([at(0., 12.), at(6., -9.)], (4., c));
            p.circle_filled(at(6., -9.), 7., c);
        }
    }
}
pub fn title<'a>(d: &'a Controller, p: &'a Preferences) -> &'a str {
    p.names
        .get(&d.identity)
        .map(String::as_str)
        .filter(|v| !v.trim().is_empty())
        .unwrap_or(&d.info.model)
}
impl Browser {
    pub fn notify(&mut self, state: &State) {
        let current: BTreeMap<_, _> = state
            .devices
            .iter()
            .map(|d| (group(d), d.info.model.clone()))
            .collect();
        if self.seen.as_ref() == Some(&current) {
            return;
        }
        if let Some(old) = self.seen.take() {
            self.messages.clear();
            for (id, name) in &old {
                if !current.contains_key(id) {
                    self.messages
                        .push(localized!("Odłączono · {name}", "Disconnected · {name}"))
                }
            }
            for (id, name) in &current {
                if !old.contains_key(id) {
                    self.messages
                        .push(localized!("Podłączono · {name}", "Connected · {name}"))
                }
            }
            self.since = Some(std::time::Instant::now());
        }
        self.seen = Some(current);
    }
    pub fn messages(&self, ui: &mut Ui) {
        if self.since.is_some_and(|t| t.elapsed().as_secs() < 5) {
            for m in &self.messages {
                ui.colored_label(theme::color(6), m);
            }
        }
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        state: &State,
        banks: &HashMap<String, Bank>,
        prefs: &Preferences,
        selected: &str,
    ) -> Option<String> {
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text(tr("Szukaj urządzenia", "Search devices"))
                    .desired_width((ui.available_width() - 180.).clamp(140., 440.)),
            );
            egui::ComboBox::from_id_salt("kind")
                .selected_text(
                    self.kind
                        .map(Kind::label)
                        .unwrap_or(tr("Wszystkie", "All types")),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.kind, None, tr("Wszystkie", "All types"));
                    for k in [
                        Kind::Wheel,
                        Kind::PlayStation,
                        Kind::Xbox,
                        Kind::Pad,
                        Kind::Pedals,
                        Kind::Shifter,
                        Kind::Brake,
                        Kind::Stick,
                        Kind::Unknown,
                    ] {
                        ui.selectable_value(&mut self.kind, Some(k), k.label());
                    }
                });
        });
        let query = self.search.to_lowercase();
        let mut groups: BTreeMap<String, Vec<&Controller>> = BTreeMap::new();
        for d in &state.devices {
            let haystack = format!(
                "{} {} {} {} {} {}",
                title(d, prefs),
                d.info.model,
                d.info.vendor,
                d.ids,
                d.info.bus,
                d.name
            );
            if self.kind.is_none_or(|k| k == d.info.kind)
                && haystack.to_lowercase().contains(&query)
            {
                groups.entry(group(d)).or_default().push(d);
            }
        }
        if groups.is_empty() && !state.devices.is_empty() {
            ui.weak(tr("Brak pasujących urządzeń.", "No matching devices."));
        }
        for (id, mut devices) in groups {
            devices.sort_by_key(|d| {
                (
                    d.identity != selected,
                    !d.info.kind.pad() && d.info.kind != Kind::Wheel,
                    d.axes.is_empty(),
                )
            });
            let d = devices[0];
            let info = &d.info;
            let active = d.identity == selected;
            let border = if active { accent() } else { theme::track() };
            ui.push_id(id, |ui| {
                egui::Frame::new()
                    .fill(theme::color(20))
                    .inner_margin(9)
                    .stroke((if active { 2. } else { 1. }, border))
                    .corner_radius(prefs.appearance.corners)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            icon(ui, info.kind);
                            ui.vertical(|ui| {
                                ui.strong(title(d, prefs));
                                ui.colored_label(
                                    border_active(active),
                                    tr("Połączono", "Connected"),
                                );
                            });
                        });
                        if title(d, prefs) != info.model {
                            ui.label(&info.model);
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.small(format!(
                                "{} · {}",
                                if info.vendor.is_empty() {
                                    "—"
                                } else {
                                    &info.vendor
                                },
                                info.bus
                            ));
                            ui.label(info.kind.label());
                            if let Some(n) = info.battery {
                                ui.label(localized!("Bateria {n}%", "Battery {n}%"));
                            }
                            if let Some(b) = info.charging {
                                ui.label(if b {
                                    tr("Ładowanie", "Charging")
                                } else {
                                    tr("Bez ładowania", "Not charging")
                                });
                            }
                            ui.colored_label(
                                muted(),
                                localized!(
                                    "Profil · {}",
                                    "Profile · {}",
                                    banks[&d.identity].current().name
                                ),
                            );
                        });
                        if ui.button(tr("Konfiguruj", "Configure")).clicked() {
                            pick = Some(d.identity.clone())
                        }
                        if devices.len() > 1 {
                            ui.collapsing(tr("Interfejsy", "Interfaces"), |ui| {
                                for other in devices {
                                    if ui
                                        .selectable_label(
                                            other.identity == selected,
                                            format!("{} · {}", other.name, other.path),
                                        )
                                        .clicked()
                                    {
                                        pick = Some(other.identity.clone())
                                    }
                                }
                            });
                        }
                    })
            });
        }
        pick
    }
}
fn border_active(active: bool) -> egui::Color32 {
    if active { accent() } else { muted() }
}
pub fn details(ui: &mut Ui, d: &Controller, p: &mut Preferences) {
    ui.collapsing(
        format!(
            "{} · {}",
            tr("Szczegóły i nazwa", "Details and name"),
            d.info.model
        ),
        |ui| {
            ui.label(format!("{} · {} · {}", d.name, d.ids, d.path));
            ui.label(localized!(
                "Przyciski · {}",
                "Buttons · {}",
                d.buttons.len()
            ));
            ui.horizontal_wrapped(|ui| {
                for a in &d.axes {
                    ui.monospace(format!("{:?}", a.code));
                }
            });
            if d.info.kind.pad() {
                ui.label(tr(
                    "Analogi · triggery · test zakresu",
                    "Sticks · triggers · range test",
                ));
                if d.info.touch {
                    ui.label(if d.info.contact.is_some() {
                        tr(
                            "Panel dotykowy · odczyt aktywny",
                            "Touchpad · reading enabled",
                        )
                    } else {
                        tr("Panel dotykowy · brak odczytu", "Touchpad · no data")
                    });
                }
            } else {
                ui.label(tr(
                    "Kalibracja osi · mapowanie przycisków",
                    "Axis calibration · button mapping",
                ));
                if d.can_grab {
                    ui.label(tr("Dostępny tryb wyłączny", "Exclusive mode available"));
                }
            }
            let mut name = p.names.get(&d.identity).cloned().unwrap_or_default();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut name)
                        .hint_text(tr("Własna nazwa", "Custom name"))
                        .char_limit(64),
                )
                .changed()
            {
                if name.is_empty() {
                    p.names.remove(&d.identity);
                } else {
                    p.names.insert(d.identity.clone(), name);
                }
            }
        },
    );
}

#[derive(Clone, Copy, PartialEq)]
pub struct Contact {
    pub down: bool,
    pub xy: Option<[f32; 2]>,
}
// Only a matching Sony HID sibling, never a global pointer or keyboard.
pub struct Touch(Device);
impl Touch {
    pub fn open(d: &Controller) -> Option<Self> {
        if d.info.kind != Kind::PlayStation || !d.ids.starts_with("054c:") {
            return None;
        }
        let path = d.info.touch_path.as_ref()?;
        let file = fs::File::open(path).ok()?;
        let device = Device::from_fd(file.into()).ok()?;
        let id = device.input_id();
        let node = fs::canonicalize(Path::new("/sys/class/input").join(path.file_name()?)).ok()?;
        if d.info.parent.is_empty()
            || !node.starts_with(&d.info.parent)
            || format!("{:04x}:{:04x}", id.vendor(), id.product()) != d.ids
            || !device.name()?.to_lowercase().contains("touchpad")
            || !device.supported_keys()?.contains(KeyCode::BTN_TOUCH)
        {
            return None;
        }
        Some(Self(device))
    }
    pub fn sample(&self) -> Option<Contact> {
        let keys = self.0.get_key_state().ok()?;
        let mut contact = Contact {
            down: keys.contains(KeyCode::BTN_LEFT),
            xy: None,
        };
        if keys.contains(KeyCode::BTN_TOUCH) {
            let mut xy = [None; 2];
            for (code, v) in self.0.get_absinfo().ok()? {
                let i = match code {
                    A::ABS_X => 0,
                    A::ABS_Y => 1,
                    _ => continue,
                };
                let span = v.maximum() as f32 - v.minimum() as f32;
                if span > 0. {
                    xy[i] = Some(((v.value() as f32 - v.minimum() as f32) / span).clamp(0., 1.));
                }
            }
            if let [Some(x), Some(y)] = xy {
                contact.xy = Some([x, y]);
            }
        }
        Some(contact)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn range_requires_a_wheel_and_an_explicit_hid_attribute() {
        let root = std::env::temp_dir().join(format!("apexinput-range-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::write(root.join("range"), "1080\n").unwrap();
        assert_eq!(wheel_range(Kind::Wheel, &root), None);
        fs::write(root.join("report_descriptor"), "").unwrap();
        assert_eq!(wheel_range(Kind::Wheel, &root), Some(1080));
        assert_eq!(wheel_range(Kind::Pad, &root), None);
        for invalid in ["", "0", "2521", "65535", "-180", "900 270"] {
            fs::write(root.join("range"), invalid).unwrap();
            assert_eq!(wheel_range(Kind::Wheel, &root), None);
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn pad_with_pedal_trigger_codes() {
        assert_eq!(
            classify("1234:abcd", "USB Gamepad", true, false, true, false).0,
            Kind::Pad
        );
    }
    #[test]
    fn models() {
        for (id, name, kind, m) in [
            (
                "054c:0ce6",
                "Wireless Controller",
                Kind::PlayStation,
                "DualSense PS5",
            ),
            (
                "045e:0b13",
                "Xbox",
                Kind::Xbox,
                "Xbox Series X/S Controller",
            ),
            (
                "0079:1864",
                "Wired Wheel",
                Kind::Wheel,
                "DragonRise Wired Wheel",
            ),
            ("0079:1864", "Cobra GT900", Kind::Wheel, "Cobra Rally GT900"),
            ("11ff:0511", "PXN V900", Kind::Wheel, "PXN V900"),
            ("1234:abcd", "Generic", Kind::Pad, ""),
        ] {
            assert_eq!(classify(id, name, true, false, false, false), (kind, m))
        }
        assert_eq!(
            classify("0079:1864", "Generic", false, false, false, false).0,
            Kind::Unknown
        );
    }
    #[test]
    fn dualsense_auxiliary_nodes() {
        for name in [
            "Motion Sensors",
            "Wireless Controller Touchpad",
            "Headset Jack",
        ] {
            assert!(auxiliary(name))
        }
        assert!(!auxiliary("Wireless Controller"))
    }
}
