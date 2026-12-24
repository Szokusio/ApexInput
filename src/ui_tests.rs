// Exercise egui locally, without sending events to the desktop or using /dev/input.
use crate::{calibration::Wizard, input::Axis, mapping::Role, settings::Settings, theme};
use eframe::egui::{self, Context, Event, Pos2, RawInput, Rect, Shape, vec2};
use evdev::AbsoluteAxisCode as Code;

struct Editor {
    ctx: Context,
    axis: Axis,
    role: Role,
    wizard: Wizard,
    tuning: bool,
    settings: Settings,
}

impl Editor {
    fn new(role: Role) -> Self {
        let ctx = Context::default();
        theme::install(&ctx);
        Self {
            ctx,
            axis: Axis {
                code: Code::ABS_Z,
                min: 0,
                max: 255,
                value: 128,
                filtered: None,
                adaptive: Default::default(),
                stages: Default::default(),
                smoothed: Default::default(),
            },
            role,
            wizard: Wizard::Choose,
            tuning: false,
            settings: Settings::default(),
        }
    }

    fn frame(&mut self, events: Vec<Event>, label: &str) -> Option<Pos2> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(430., 760.))),
            events,
            ..Default::default()
        };
        let output = self.ctx.run_ui(input, |ui| {
            let axes = std::slice::from_ref(&self.axis);
            if self.tuning {
                crate::tuning::show(ui, axes, self.role, &mut self.settings);
            } else {
                self.wizard.show(ui, axes, self.role, &mut self.settings);
            }
        });
        let center = output.shapes.iter().find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text() == label => Some(t.visual_bounding_rect().center()),
            _ => None,
        });
        output.drop_without_applying_deltas();
        center
    }

    fn click(&mut self, label: &str) {
        let pos = self
            .frame(vec![], label)
            .unwrap_or_else(|| panic!("Missing {label}"));
        let button = |pressed| Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(pos), button(true)], "");
        self.frame(vec![button(false)], "");
    }

    fn measure(&mut self, values: &[i32]) {
        self.click("Rozpocznij pomiar");
        for value in values {
            self.axis.value = *value;
            self.click("Pobierz odczyt");
        }
    }
}

#[test]
fn editor_rejects_bad_center_and_commits_only_on_apply() {
    let mut editor = Editor::new(Role::Steering);
    editor.click("ABS_Z");
    editor.measure(&[10, 10, 244]);
    assert!(editor.frame(vec![], "Zastosuj kalibrację").is_none());
    editor.measure(&[10, 124, 244]);
    assert!(editor.settings.bindings.is_empty());
    editor.click("Zastosuj kalibrację");
    let cal = editor.settings.bindings[&Role::Steering].calibration;
    assert_eq!((cal.min, cal.center, cal.max), (10, 124, 244));
    editor.click("ABS_Z");
    editor.measure(&[3, 118, 253]);
    editor.click("Anuluj i wróć do listy osi");
    assert_eq!(editor.settings.bindings[&Role::Steering].calibration, cal);
}

#[test]
fn editor_handles_reversed_pedal_and_unassignment() {
    let mut editor = Editor::new(Role::Brake);
    editor.click("ABS_Z");
    editor.measure(&[246, 8]);
    editor.click("Zastosuj kalibrację");
    let cal = editor.settings.bindings[&Role::Brake].calibration;
    assert_eq!((cal.min, cal.max, cal.inverted), (8, 246, true));
    editor.click("Usuń przypisanie");
    assert!(editor.settings.bindings.is_empty());
}

#[test]
fn filter_controls_work_independently_of_the_dead_zone() {
    let mut editor = Editor::new(Role::Steering);
    editor.click("ABS_Z");
    editor.click("Zastosuj kalibrację");
    editor.tuning = true;
    editor
        .settings
        .bindings
        .get_mut(&Role::Steering)
        .unwrap()
        .response
        .dead_zone = 0.1;
    assert_eq!(editor.settings.filter.strength, 25);
    for (name, strength) in [("Balanced", 50), ("Strong", 100), ("Low", 25)] {
        editor.click(name);
        assert_eq!(editor.settings.filter.strength, strength);
    }
    editor.click("Adaptive Anti-Jitter");
    assert!(!editor.settings.filter.enabled);
    assert_eq!(
        editor.settings.bindings[&Role::Steering].response.dead_zone,
        0.1
    );
    editor.click("Adaptive Anti-Jitter");
    assert!(editor.settings.filter.enabled);
}

#[test]
fn adaptive_controls_preserve_manual_assignment() {
    let mut editor = Editor::new(Role::Steering);
    editor.click("ABS_Z");
    editor.click("Zastosuj kalibrację");
    editor.tuning = true;
    let original = editor.settings.bindings[&Role::Steering].calibration;
    let revision = editor.settings.revision;
    editor.click("Automatyczny próg co 5 s");
    assert!(!editor.settings.filter.automatic);
    editor.click("Adaptive Center Calibration");
    assert!(!editor.settings.rotation.auto_center);
    editor.click("Center Snap");
    assert!(editor.settings.rotation.snap_tenths > 0);
    editor.click("Resetuj adaptację");
    assert_ne!(editor.settings.revision, revision);
    assert_eq!(
        editor.settings.bindings[&Role::Steering].calibration,
        original
    );
}

#[test]
fn english_calibration_and_filter_controls_are_interactive() {
    use crate::i18n::{self, Language};
    i18n::set(Language::En);
    let mut editor = Editor::new(Role::Steering);
    editor.click("ABS_Z");
    editor.click("Start measurement");
    for raw in [0, 130, 255] {
        editor.axis.value = raw;
        editor.click("Capture reading");
    }
    editor.click("Apply calibration");
    assert_eq!(
        editor.settings.bindings[&Role::Steering].calibration.center,
        130
    );
    editor.tuning = true;
    editor.click("Automatic threshold every 5 s");
    assert!(!editor.settings.filter.automatic);
    i18n::set(Language::Pl);
    assert!(editor.frame(vec![], "Automatyczny próg co 5 s").is_some());
}

#[test]
fn set_current_center_preserves_endpoints_and_rejects_an_endpoint() {
    let mut editor = Editor::new(Role::Steering);
    editor.click("ABS_Z");
    editor.click("Zastosuj kalibrację");
    editor.tuning = true;
    editor.axis.value = 133;
    editor.click("Ustaw aktualną pozycję jako środek");
    let cal = editor.settings.bindings[&Role::Steering].calibration;
    assert_eq!((cal.min, cal.center, cal.max), (0, 133, 255));
    editor.axis.value = 255;
    editor.click("Ustaw aktualną pozycję jako środek");
    assert_eq!(editor.settings.bindings[&Role::Steering].calibration, cal);
}

#[test]
fn application_icon_decodes() {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../packaging/swcc.png")).unwrap();
    assert_eq!((icon.width, icon.height), (256, 256));
}

fn gamepad_fixture() -> crate::input::Controller {
    use crate::devices::{Info, Kind};
    let axes = [
        Code::ABS_X,
        Code::ABS_Y,
        Code::ABS_RX,
        Code::ABS_RY,
        Code::ABS_Z,
        Code::ABS_RZ,
        Code::ABS_HAT0X,
        Code::ABS_HAT0Y,
    ]
    .into_iter()
    .map(|code| Axis {
        code,
        min: 0,
        max: 254,
        value: if matches!(code, Code::ABS_Z | Code::ABS_RZ) {
            0
        } else {
            127
        },
        filtered: None,
        adaptive: Default::default(),
        stages: Default::default(),
        smoothed: Default::default(),
    })
    .collect();
    crate::input::Controller {
        identity: "controller-one".into(),
        path: "eventA".into(),
        name: "Wireless Controller".into(),
        ids: "054c:0ce6".into(),
        axes,
        buttons: (0x130..=0x13e).map(evdev::KeyCode).collect(),
        pressed: vec![evdev::KeyCode::BTN_SOUTH],
        pad: Default::default(),
        can_grab: false,
        info: Info {
            kind: Kind::PlayStation,
            model: "DualSense PS5".into(),
            vendor: "Sony".into(),
            bus: "USB".into(),
            parent: "usb/1/1-2".into(),
            touch: true,
            ..Default::default()
        },
    }
}
#[test]
fn dualsense_groups_by_physical_device_and_separates_twins() {
    use crate::devices::group;
    let d = gamepad_fixture();
    let mut second = d.clone();
    second.path = "eventB".into();
    second.identity = "controller-two".into();
    second.name = "Wireless Controller Touchpad".into();
    assert_eq!(group(&d), group(&second));
    second.info.parent = "usb/1/1-3".into();
    assert_ne!(group(&d), group(&second));
    second.info.parent = d.info.parent.clone();
    second.info.unique = "another serial".into();
    assert_ne!(group(&d), group(&second));
}
#[test]
fn pad_cannot_be_a_virtual_wheel_link() {
    let mut d = gamepad_fixture();
    d.pressed.clear();
    let profiles = std::collections::HashMap::from([(d.identity.clone(), Settings::new(&d.axes))]);
    let mut wheel = Settings::default();
    wheel.sources[0] = Some(d.identity.clone());
    assert!(!crate::output::links_ready(&wheel, &[d], &profiles));
}
#[test]
fn render_dashboards_without_hardware() {
    use crate::{
        customize::{Appearance, Editor},
        devices::Kind,
    };
    let mut d = gamepad_fixture();
    let ctx = Context::default();
    let lab = crate::pad::Lab::default();
    let mut editor = Editor::default();
    let mut settings = Settings::new(&d.axes);
    let before = settings.clone();
    let mut sample = crate::pad::Sample::default();
    sample.update(settings.pad, &d);
    d.pad = sample;
    for (i, kind) in [
        Kind::PlayStation,
        Kind::Xbox,
        Kind::Pad,
        Kind::Wheel,
        Kind::Wheel,
        Kind::Wheel,
        Kind::Wheel,
        Kind::Wheel,
        Kind::Wheel,
    ]
    .into_iter()
    .enumerate()
    {
        d.info.kind = kind;
        let mut a = Appearance {
            wheel: i.saturating_sub(3),
            pad: i % 3,
            scale: if i % 2 == 0 { 75 } else { 150 },
            ..Default::default()
        };
        theme::apply(&ctx, &a);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(920., 1700.))),
            ..Default::default()
        };
        let out = ctx.run_ui(input, |ui| {
            crate::dashboard::show(ui, &d, &settings, &a, None);
            if kind.pad() {
                lab.show(ui, &d, &mut settings.pad, &a);
            }
            editor.show(ui, &mut a, Some(&d), None);
        });
        assert!(!out.shapes.is_empty());
        out.drop_without_applying_deltas();
    }
    assert!(before == settings);
}
