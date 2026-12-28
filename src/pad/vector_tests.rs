use super::{Config, Sample, shell::Model, vector};
use crate::{
    customize::{Appearance, palette},
    devices::{Contact, Kind},
    input::Controller,
    theme,
    ui_tests::gamepad_fixture,
};
use eframe::egui::{self, Context, Pos2, RawInput, Rect, Shape, vec2};
use evdev::{AbsoluteAxisCode as A, KeyCode};

fn fixture() -> (Controller, Config) {
    let mut d = gamepad_fixture();
    for axis in &mut d.axes {
        axis.value = match axis.code {
            A::ABS_X => 232,
            A::ABS_Y => 53,
            A::ABS_RY => 193,
            A::ABS_RX => 82,
            A::ABS_Z => 105,
            A::ABS_RZ => 219,
            A::ABS_HAT0Y => 0,
            _ => axis.value,
        };
    }
    d.pressed.extend([KeyCode::BTN_THUMBR, KeyCode::BTN_TL]);
    d.info.contact = Some(Contact {
        xy: Some([0.6, 0.3]),
        down: false,
    });
    let mut config = Config::default();
    config.controls[0].inner = 0.15;
    config.controls[0].outer = 0.08;
    let mut sample = Sample::default();
    sample.update(config, &d);
    d.pad = sample;
    (d, config)
}

#[test]
fn automatic_and_manual_skins_leave_the_button_map_alone() {
    let (mut d, _) = fixture();
    for (model, expected) in [
        ("DualShock 4", Model::Ds4),
        ("DualSense PS5", Model::DualSense),
        ("Xbox 360 Controller", Model::X360),
        ("Xbox One Controller", Model::One),
        ("Xbox Series X/S Controller", Model::Series),
        ("Unknown", Model::Universal),
    ] {
        d.info.model = model.into();
        assert_eq!(Model::select(&d, 0), expected);
        assert_eq!(Model::select(&d, 3), Model::X360);
        assert_eq!(
            vector::face_codes(d.info.kind),
            [0x130, 0x131, 0x134, 0x133]
        );
    }
    d.info.kind = Kind::Xbox;
    d.name = "USB Xbox One Controller".into();
    assert_eq!(Model::select(&d, 0), Model::One);
    assert_eq!(
        vector::face_codes(d.info.kind),
        [0x130, 0x131, 0x133, 0x134]
    );
    assert_eq!(vector::hat(&d, 0), Some(true));
    assert_eq!(vector::hat(&d, 1), Some(false));
    d.axes.clear();
    assert_eq!(vector::hat(&d, 0), None);
    d.buttons.push(KeyCode::BTN_DPAD_RIGHT);
    d.pressed.push(KeyCode::BTN_DPAD_RIGHT);
    assert_eq!(vector::hat(&d, 3), Some(true));
}

#[test]
fn vector_models_fit_desktop_sizes_and_hidpi() {
    let (mut d, cfg) = fixture();
    for preset in [0, 6] {
        let ctx = Context::default();
        for window in [
            vec2(800., 600.),
            vec2(1280., 720.),
            vec2(1920., 1080.),
            vec2(2560., 1440.),
        ] {
            for scale in [1., 1.5, 2.] {
                let screen = window / scale;
                for pad_model in 1..=6 {
                    let a = Appearance {
                        preset,
                        colors: palette(preset),
                        pad_model,
                        animations: false,
                        ..Default::default()
                    };
                    d.info.kind = match pad_model {
                        1 | 2 => Kind::PlayStation,
                        3..=5 => Kind::Xbox,
                        _ => Kind::Pad,
                    };
                    theme::apply(&ctx, &a);
                    let mut input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
                        ..Default::default()
                    };
                    if let Some(viewport) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
                        viewport.native_pixels_per_point = Some(scale);
                    }
                    let width = (screen.x - 230.).max(260.);
                    let before = d.clone();
                    let out = ctx.run_ui(input, |ui| {
                        ui.set_width(width);
                        ui.vertical_centered(|ui| vector::draw(ui, &d, &a, cfg));
                        assert!(ui.min_rect().width() <= width + 1.);
                    });
                    assert!(d == before);
                    assert!((out.pixels_per_point - scale).abs() < 0.01);
                    assert!(out.shapes.iter().any(|s|matches!(&s.shape,Shape::Mesh(mesh) if mesh.is_valid() && mesh.vertices.len()>100)));
                    assert!(
                        out.shapes.iter().any(
                            |s| matches!(&s.shape,Shape::Circle(c) if c.fill==theme::color(17))
                        )
                    );
                    assert!(out.shapes.iter().any(
                        |s| matches!(&s.shape,Shape::Circle(c) if c.stroke.color==theme::color(19))
                    ));
                    for shape in &out.shapes {
                        if shape.shape != Shape::Noop {
                            let rect = shape.shape.visual_bounding_rect();
                            assert!(
                                shape.clip_rect.expand(2.).contains_rect(rect),
                                "{pad_model} {screen:?} {rect:?} {:?}",
                                shape.clip_rect
                            );
                        }
                    }
                    out.drop_without_applying_deltas();
                }
            }
        }
    }
}

#[test]
fn unavailable_channels_have_no_live_marks() {
    let (mut d, cfg) = fixture();
    d.buttons.clear();
    d.pressed.clear();
    d.axes.clear();
    d.info.touch = false;
    d.info.contact = None;
    d.pad = Sample::default();
    let ctx = Context::default();
    let a = Appearance {
        animations: false,
        ..Default::default()
    };
    theme::apply(&ctx, &a);
    let out = ctx.run_ui(RawInput::default(), |ui| vector::draw(ui, &d, &a, cfg));
    for shape in &out.shapes {
        match &shape.shape {
            Shape::Text(text) => panic!("missing channel: {}", text.galley.text()),
            Shape::Circle(circle) => {
                assert_ne!(circle.fill, theme::color(17));
                assert_ne!(circle.stroke.color, theme::color(19));
            }
            _ => {}
        }
    }
    out.drop_without_applying_deltas();
}
