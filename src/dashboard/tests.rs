use super::*;
use crate::{
    customize::palette,
    devices::{Info, Kind},
    input::Axis,
    mapping::Calibration,
    theme,
};
use egui::{Context, Pos2, RawInput, Rect, Shape, vec2};
use evdev::AbsoluteAxisCode as Code;

fn fixture() -> (Controller, Settings) {
    let axes = [Code::ABS_WHEEL, Code::ABS_GAS, Code::ABS_BRAKE, Code::ABS_Z]
        .into_iter()
        .zip([8123, 4321, 8192, 14502])
        .map(|(code, value)| Axis {
            code,
            value,
            min: if code == Code::ABS_WHEEL { -32768 } else { 0 },
            max: 32767,
            filtered: None,
            stages: Default::default(),
            smoothed: Default::default(),
            adaptive: Default::default(),
        })
        .collect();
    let d = Controller {
        identity: "wheel".into(),
        path: "test".into(),
        name: "Wheel".into(),
        ids: "11ff:0511".into(),
        buttons: vec![evdev::KeyCode::BTN_TRIGGER],
        pressed: vec![evdev::KeyCode::BTN_TRIGGER],
        can_grab: false,
        info: Info {
            kind: Kind::Wheel,
            ..Default::default()
        },
        pad: Default::default(),
        axes,
    };
    let mut s = Settings::new(&d.axes);
    s.assign(Role::Clutch, &d.axes[3], Calibration::from_axis(&d.axes[3]))
        .unwrap();
    s.precision = Some(Default::default());
    (d, s)
}

#[test]
fn wheel_and_pedals_fit_at_desktop_sizes_and_hidpi() {
    let (d, s) = fixture();
    let before = s.clone();
    for preset in [0, 6] {
        let ctx = Context::default();
        for (window, scale) in [
            (vec2(800., 600.), 1.),
            (vec2(1280., 720.), 1.),
            (vec2(1920., 1080.), 1.5),
            (vec2(2560., 1440.), 2.),
            (vec2(800., 600.), 2.),
        ] {
            let screen = window / scale;
            let width = (screen.x - 250.).max(340.);
            for wheel in 0..6 {
                let a = Appearance {
                    preset,
                    colors: palette(preset),
                    wheel,
                    compact: wheel % 2 == 1,
                    ..Default::default()
                };
                theme::apply(&ctx, &a);
                let mut input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
                    ..Default::default()
                };
                if let Some(viewport) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
                    viewport.native_pixels_per_point = Some(scale);
                }
                let output = ctx.run_ui(input, |ui| {
                    ui.set_width(width);
                    let left = ui.cursor().left();
                    show(ui, &d, &s, &a, None);
                    assert!(
                        ui.min_rect().right() <= left + width + 1.,
                        "panel width {} for {width}",
                        ui.min_rect().width()
                    );
                });
                assert!((output.pixels_per_point - scale).abs() < 0.01);
                assert!(
                    output
                        .shapes
                        .iter()
                        .any(|s| matches!(s.shape, Shape::Circle(_)))
                );
                for shape in &output.shapes {
                    if let Shape::Text(t) = &shape.shape {
                        let bounds = t.visual_bounding_rect();
                        assert!(
                            bounds.right() <= width + 2.,
                            "label {} overflows {width} at {bounds:?}",
                            t.galley.text()
                        );
                    }
                }
                output.drop_without_applying_deltas();
            }
        }
    }
    assert!(s == before);
}

#[test]
fn linked_pedal_does_not_fall_back_to_the_local_reading() {
    let (d, mut s) = fixture();
    s.sources[Role::Brake as usize] = Some("external".into());
    let a = Appearance {
        visible: [false, true, false, false],
        ..Default::default()
    };
    let ctx = Context::default();
    theme::apply(&ctx, &a);
    for value in [Some(0.75), None] {
        let linked = [None, None, value, None];
        let out = ctx.run_ui(RawInput::default(), |ui| {
            show_linked(ui, &d, &s, &a, None, &linked);
        });
        let has = |label: &str| {
            out.shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()==label))
        };
        assert_eq!(has("75.0%"), value.is_some());
        assert_eq!(
            has(tr(
                "Brak odczytu z przypisanego źródła",
                "Linked input unavailable"
            )),
            value.is_none()
        );
        assert!(!has("25.0%"));
        out.drop_without_applying_deltas();
    }
}

#[test]
fn each_calibration_button_opens_its_own_axis() {
    let (d, s) = fixture();
    for width in [340., 900.] {
        let ctx = Context::default();
        let a = Appearance::default();
        theme::apply(&ctx, &a);
        let frame = |events| {
            let mut action = None;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 1200.))),
                events,
                ..Default::default()
            };
            let out = ctx.run_ui(input, |ui| {
                action = show(ui, &d, &s, &a, None);
            });
            let buttons: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == tr("Kalibruj", "Calibrate") => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .collect();
            out.drop_without_applying_deltas();
            (buttons, action)
        };
        let buttons = frame(vec![]).0;
        assert_eq!(buttons.len(), 4);
        for (role, pos) in Role::ALL.into_iter().zip(buttons) {
            let press = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(vec![egui::Event::PointerMoved(pos), press(true)]);
            assert_eq!(frame(vec![press(false)]).1, Some(role));
        }
    }
}
