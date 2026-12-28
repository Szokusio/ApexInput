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
                crate::tuning::show(ui, axes, self.role, &mut self.settings, None);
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

pub(crate) fn gamepad_fixture() -> crate::input::Controller {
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

use crate::{App, Page, desktop::Desktop, devices::Kind, input::Monitor, profiles::Profiles};

pub(crate) const PAGES: [Page; 13] = [
    Page::Dashboard,
    Page::Details,
    Page::Tuning,
    Page::Calibration,
    Page::Stabilization,
    Page::Mapping,
    Page::Output,
    Page::Diagnostics,
    Page::Profiles,
    Page::Customize,
    Page::Preferences,
    Page::About,
    Page::Gamepad,
];

pub(crate) fn isolated_app() -> App {
    let mut pad = gamepad_fixture();
    pad.axes[0].value = 175;
    pad.axes[4].value = 80;
    pad.axes[5].value = 211;
    pad.path = "test-pad".into();
    let mut sample = crate::pad::Sample::default();
    sample.update(Default::default(), &pad);
    pad.pad = sample;
    let mut wheel = pad.clone();
    wheel.info.kind = Kind::Wheel;
    wheel.name = "Cobra Rally GT900".into();
    wheel.info.model = wheel.name.clone();
    wheel.info.vendor = "Cobra".into();
    wheel.info.touch = false;
    wheel.ids = "11ff:0511".into();
    wheel.path = "test-wheel".into();
    wheel.identity = "11ff:0511:test".into();
    wheel.axes[0].value = 142;
    wheel.axes[1].code = Code::ABS_GAS;
    wheel.axes[1].value = 170;
    wheel.axes[2].code = Code::ABS_BRAKE;
    wheel.axes[2].value = 59;
    wheel.axes[3].value = 123;
    wheel.axes.truncate(4);
    let mut app = App::new(
        None,
        Profiles::isolated(),
        Desktop::isolated(),
        Monitor::isolated(),
    );
    app.monitor.state.lock().unwrap().devices = vec![wheel.clone(), pad];
    app.tick();
    let s = app
        .sessions
        .get_mut(&wheel.identity)
        .unwrap()
        .settings_mut();
    let clutch = &wheel.axes[3];
    s.assign(
        Role::Clutch,
        clutch,
        crate::mapping::Calibration::from_axis(clutch),
    )
    .unwrap();
    let mut records = app.monitor.records.lock().unwrap();
    let r = records.entry(wheel.identity.clone()).or_default();
    r.push(&wheel, s, 0, 0, None, Default::default());
    drop(records);
    app
}

#[test]
fn pages_fit_windows_and_handle_disconnect() {
    let mut app = isolated_app();
    let wheel = app.selected.clone();
    for (w, h, dpi) in [
        (800., 600., 1.),
        (800., 600., 2.),
        (1280., 720., 1.),
        (1920., 1080., 1.5),
        (2560., 1440., 2.),
    ] {
        let ctx = Context::default();
        for preset in [0, 6] {
            let a = &mut app.prefs.appearance;
            a.colors = crate::customize::palette(preset);
            a.preset = preset;
            a.animations = false;
            theme::apply(&ctx, a);
            crate::i18n::set(if preset == 0 {
                crate::i18n::Language::Pl
            } else {
                crate::i18n::Language::En
            });
            for page in PAGES {
                app.selected = if page == Page::Gamepad {
                    "controller-one".into()
                } else {
                    wheel.clone()
                };
                app.navigate(page, Role::Steering);
                let mut input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h) / dpi)),
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(dpi);
                let output = ctx.run_ui(input, |ui| app.render(ui));
                assert_eq!(app.page, page);
                for shape in &output.shapes {
                    if let Shape::Text(t) = &shape.shape {
                        let bounds = t.visual_bounding_rect();
                        if bounds.intersects(shape.clip_rect) {
                            assert!(
                                bounds.right() <= w / dpi + 1.,
                                "{page:?} {w} {dpi} {:?} {bounds:?}",
                                t.galley.text()
                            );
                        }
                    }
                }
                output.drop_without_applying_deltas();
            }
        }
    }
    crate::i18n::set(crate::i18n::Language::Pl);
    let ctx = Context::default();
    theme::install(&ctx);
    let disconnected = std::mem::take(&mut app.monitor.state.lock().unwrap().devices);
    ctx.run_ui(Default::default(), |ui| app.render(ui))
        .drop_without_applying_deltas();
    assert_eq!(app.page, Page::Dashboard);
    app.monitor.state.lock().unwrap().devices = disconnected;
    ctx.run_ui(Default::default(), |ui| app.render(ui))
        .drop_without_applying_deltas();
    assert_eq!(app.selected, "controller-one");
    assert!(!Page::Output.available(Some(true)));
    assert!(app.dirty.is_empty());
}

#[test]
fn detected_rotation_waits_for_neutral_and_respects_manual_override() {
    let mut app = isolated_app();
    let id = app.selected.clone();
    app.monitor.state.lock().unwrap().devices[0]
        .info
        .rotation_range = Some(540);
    app.tick();
    assert_eq!(app.sessions[&id].current().settings.rotation.physical, 900);
    {
        let mut state = app.monitor.state.lock().unwrap();
        let d = &mut state.devices[0];
        d.pressed.clear();
        for a in &mut d.axes {
            a.value = if a.code == Code::ABS_X { 127 } else { 0 };
        }
    }
    app.tick();
    let r = &mut app.sessions.get_mut(&id).unwrap().settings_mut().rotation;
    assert_eq!((r.physical, r.mapped), (540, 540));
    r.auto_range = false;
    r.set_physical(672);
    app.tick();
    assert_eq!(app.sessions[&id].current().settings.rotation.physical, 672);
}

#[test]
fn range_menu_changes_only_rotation() {
    let mut editor = Editor::new(Role::Steering);
    editor.click("ABS_Z");
    editor.click("Zastosuj kalibrację");
    editor.tuning = true;
    let original = editor.settings.bindings.clone();
    editor.settings.rotation.auto_range = true;
    editor.click("Auto");
    editor.click("540°");
    assert_eq!(editor.settings.rotation.physical, 540);
    assert!(!editor.settings.rotation.auto_range);
    editor.settings.rotation.mapped = 270;
    editor.click("1 : 1");
    assert_eq!(editor.settings.rotation.mapped, 540);
    assert!(editor.settings.bindings == original);
}

#[test]
fn pad_lab_clear_is_independent_of_profile_and_wheel_diagnostics() {
    let mut app = isolated_app();
    app.selected = "controller-one".into();
    app.prefs.appearance.animations = false;
    let ctx = Context::default();
    theme::apply(&ctx, &app.prefs.appearance);
    let id = app.selected.clone();
    let before = app.sessions[&id].clone();
    let sample = app.monitor.state.lock().unwrap().devices[1].pad;
    app.monitor
        .records
        .lock()
        .unwrap()
        .entry(id.clone())
        .or_default()
        .pad
        .observe(sample, before.current().settings.pad);
    let frame = |app: &mut App, events| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100., 850.))),
            events,
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| app.render(ui));
        let labels: std::collections::HashMap<String, Pos2> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some((
                    t.galley.text().to_owned(),
                    t.visual_bounding_rect().center(),
                )),
                _ => None,
            })
            .collect();
        output.drop_without_applying_deltas();
        labels
    };
    app.navigate(Page::Gamepad, Role::Steering);
    let labels = frame(&mut app, vec![]);
    let pos = labels["Wyczyść pomiary"];
    assert!(labels.keys().any(|label| label.starts_with("←0% →38%")));
    let click = |pressed| Event::PointerButton {
        pos,
        pressed,
        button: egui::PointerButton::Primary,
        modifiers: Default::default(),
    };
    frame(&mut app, vec![Event::PointerMoved(pos), click(true)]);
    frame(&mut app, vec![click(false)]);
    let cleared = frame(&mut app, vec![]);
    assert!(!cleared.keys().any(|label| label.starts_with("←0% →38%")));
    assert!(app.sessions[&id] == before);
    app.navigate(Page::Diagnostics, Role::Steering);
    let labels = frame(&mut app, vec![]);
    assert!(labels.contains_key("Surowe wartości osi"));
    assert!(!labels.contains_key("Zmiany skrętu"));
}
