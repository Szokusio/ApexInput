use crate::i18n::tr;
use crate::{
    input::Controller,
    mapping::Role,
    settings::{Reading, Settings},
    theme::{accent, card, meter, muted},
};
use eframe::egui::{self, Align, Color32, Layout, RichText, Stroke, Ui, Vec2};

use crate::{customize::Appearance, theme::color};
pub fn show(
    ui: &mut Ui,
    d: &Controller,
    settings: &Settings,
    a: &Appearance,
    logo: Option<&egui::TextureHandle>,
) -> Option<Role> {
    let panels: Vec<_> = a.order.iter().copied().filter(|&i| a.visible[i]).collect();
    let mut action = None;
    let render = |ui: &mut Ui, k: usize| -> Option<Role> {
        if d.info.kind.pad() {
            crate::pad::panel(ui, d, a, k);
            return None;
        }
        match k {
            0 => return steering(ui, d, settings, a, logo),
            1 => return pedals(ui, d, settings, a),
            2 => buttons(ui, d, a),
            _ if !a.filtered => card(ui, |ui| raw_axes(ui, d)),
            _ => {}
        }
        None
    };
    let pair = !d.info.kind.pad()
        && ui.available_width() >= 600.
        && matches!(panels.as_slice(), [0, 1, ..] | [1, 0, ..]);
    if pair {
        action = ui.columns_const(|[l, r]| render(l, panels[0]).or(render(r, panels[1])));
    }
    for &k in panels.iter().skip(if pair { 2 } else { 0 }) {
        action = render(ui, k).or(action);
    }
    action
}
pub fn buttons(ui: &mut Ui, d: &Controller, a: &Appearance) {
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Przyciski", "Buttons"));
            if a.active && d.pressed.is_empty() {
                ui.label(tr("Brak wciśniętych", "None pressed"));
            }
            for key in &d.buttons {
                let down = d.pressed.contains(key);
                if down || !a.active {
                    ui.colored_label(
                        if down { color(6) } else { muted() },
                        RichText::new(format!("{key:?}")).monospace(),
                    );
                }
            }
        })
        .inner
    });
}

fn role_header(ui: &mut Ui, role: Role, settings: &Settings) -> Option<Role> {
    let binding = settings.bindings.get(&role);
    let mut action = None;
    ui.horizontal(|ui| {
        ui.strong(role.label());
        if let Some(binding) = binding {
            ui.colored_label(
                muted(),
                RichText::new(format!("{:?}", binding.code)).monospace(),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let label = if binding.is_some() {
                tr("Kalibruj", "Calibrate")
            } else {
                tr("Przypisz", "Assign")
            };
            if ui.small_button(label).clicked() {
                action = Some(role);
            }
        });
    });
    action
}

fn missing_reading(ui: &mut Ui, role: Role, settings: &Settings) {
    if settings.bindings.contains_key(&role) {
        ui.colored_label(
            Color32::LIGHT_YELLOW,
            tr("Sprawdź oś i kalibrację", "Check the axis and calibration"),
        );
    } else {
        ui.colored_label(muted(), tr("Nie przypisano osi", "No axis assigned"));
    }
}

fn steering(
    ui: &mut Ui,
    d: &Controller,
    settings: &Settings,
    a: &Appearance,
    logo: Option<&egui::TextureHandle>,
) -> Option<Role> {
    let mut action = None;
    card(ui, |ui| {
        let role = Role::Steering;
        action = role_header(ui, role, settings);
        let Some(reading) = settings.reading(role, &d.axes) else {
            ui.add_space(16.0);
            missing_reading(ui, role, settings);
            return;
        };
        if crate::stabilization::test_device(&d.ids)
            && (!settings.stabilization.idle || !settings.stabilization.steering)
        {
            ui.colored_label(crate::warning(),tr("Stabilizacja skrętu jest wyłączona. Sprawdź Balanced 4° / 5° w zakładce Stabilizacja wejścia.","Steering stabilization is off. Try Balanced 4° / 5° in Input Stabilization."));
        }
        let angle = reading.input * f32::from(settings.rotation.physical) * 0.5;
        ui.vertical_centered(|ui| {
            wheel(ui, angle, a, logo);
            if !a.angle {
                return;
            }
            ui.colored_label(
                muted(),
                localized!(
                    "Szacowany kąt przy obrocie {}°",
                    "Estimated angle at {}° rotation",
                    settings.rotation.physical
                ),
            );
        });
        if a.angle && !a.filtered {
            steering_readings(
                ui,
                &reading,
                settings.rotation.physical,
                settings.filter.enabled,
            );
        } else if a.angle {
            ui.monospace(format!("{angle:+.2}°"));
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(localized!(
                "Po mapowaniu na {}°",
                "Mapped to {}°",
                settings.rotation.mapped
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.monospace(format!("{:+.1}%", reading.output * 100.0));
            });
        });
        meter(ui, reading.output, true, accent());
    });
    action
}

pub(crate) fn steering_readings(ui: &mut Ui, reading: &Reading, physical: u16, enabled: bool) {
    let half_turn = f32::from(physical) * 0.5;
    let filtered_label = if enabled {
        tr("Po korektach", "Adjusted")
    } else {
        tr("Bez Anti-Jitter", "Anti-Jitter off")
    };
    let samples = [
        (tr("Surowy", "Raw"), reading.raw, reading.raw_input, muted()),
        (filtered_label, reading.filtered, reading.input, accent()),
    ];
    ui.columns(2, |columns| {
        for (column, (label, value, input, color)) in columns.iter_mut().zip(samples) {
            column.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                ui.colored_label(color, label);
                let angle = input * half_turn;
                ui.label(
                    RichText::new(format!("{angle:+.2}°"))
                        .size(21.)
                        .strong()
                        .color(color),
                );
                ui.colored_label(muted(), RichText::new(format!("evdev {value}")).monospace());
            });
        }
    });
}

fn pedals(ui: &mut Ui, d: &Controller, settings: &Settings, a: &Appearance) -> Option<Role> {
    let mut action = None;
    card(ui, |ui| {
        ui.strong(tr("Pedały po korektach", "Adjusted pedals"));
        for (role, color) in [
            (Role::Throttle, color(7)),
            (Role::Brake, color(8)),
            (Role::Clutch, color(9)),
        ] {
            if a.assigned && !settings.bindings.contains_key(&role) {
                continue;
            }
            ui.add_space(9.0);
            ui.separator();
            ui.add_space(6.0);
            action = role_header(ui, role, settings).or(action);
            if let Some(reading) = settings.reading(role, &d.axes) {
                ui.horizontal(|ui| {
                    if !a.filtered {
                        ui.colored_label(
                            muted(),
                            localized!("Wejście {:.1}%", "Input {:.1}%", reading.input * 100.0),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.colored_label(
                            color,
                            RichText::new(format!("{:.1}%", reading.output * 100.0)).monospace(),
                        );
                    });
                });
                meter(ui, reading.output, false, color);
            } else {
                missing_reading(ui, role, settings);
                ui.add_space(10.0);
            }
        }
    });
    action
}

fn raw_axes(ui: &mut Ui, d: &Controller) {
    ui.strong(tr("Surowe wartości osi", "Raw axis values"));
    if d.axes.is_empty() {
        ui.colored_label(muted(), tr("Brak odczytów osi", "No axis readings"));
    }
    for axis in &d.axes {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let code = format!("{:?}", axis.code);
            ui.monospace(format!("{code:<14} {:>6}", axis.value));
            ui.colored_label(muted(), format!("{} … {}", axis.min, axis.max));
        });
        if let Some(fraction) = axis.fraction() {
            meter(ui, fraction, false, muted());
        } else {
            ui.colored_label(
                Color32::LIGHT_YELLOW,
                tr("Nieprawidłowy zakres", "Invalid range"),
            );
        }
    }
}

fn rotate(x: f32, y: f32, angle: f32) -> Vec2 {
    egui::emath::Rot2::from_angle(angle.to_radians()) * egui::vec2(x, y)
}
pub fn wheel(ui: &mut Ui, angle: f32, a: &Appearance, logo: Option<&egui::TextureHandle>) {
    let size = ui.available_width().min(a.size as f32).max(1.);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let center = rect.center();
    let r = size * 0.42;
    let point = |x, y| center + rotate(x, y, angle) * r;
    let polar = |deg: f32, scale: f32| {
        let v = rotate(0., -scale, deg);
        point(v.x, v.y)
    };
    let rim = color(11);
    let metal = color(12);
    let mark = color(13);
    let width = (a.thickness as f32 * size / 176.).min(r * 0.35);
    if a.wheel == 0 {
        for i in 0..36 {
            let v = rotate(0., -r, (i * 10) as f32);
            p.line_segment(
                [
                    center + v * if i % 3 == 0 { 1.10 } else { 1.14 },
                    center + v * 1.18,
                ],
                (1.5, if i == 0 { accent() } else { muted() }),
            );
        }
    }
    let spokes: &[f32] = match a.wheel {
        0 => &[80., 180., 280.],
        1 => &[90., 180., 270.],
        2 => &[67., 113., 247., 293.],
        3 => &[60., 180., 300.],
        4 => &[70., 135., 225., 290.],
        _ => &[],
    };
    for &deg in spokes {
        let end = polar(deg, if a.wheel == 2 { 0.95 } else { 1. });
        let w = if a.wheel == 3 { 0.13 } else { 0.21 } * r;
        p.line_segment([center, end], (w, metal));
        if a.wheel == 0 || a.wheel == 4 {
            p.line_segment([center, end], (w * 0.6, rim));
        }
        if a.wheel == 3 {
            for s in [0.46, 0.65, 0.82] {
                p.circle_filled(polar(deg, s), r * 0.04, rim);
            }
        }
    }
    let top = if a.wheel == 2 { 0.59 } else { 1. };
    let line: Vec<_> = (0..128)
        .map(|i| {
            let (y, x) = (i as f32 * std::f32::consts::TAU / 128.).sin_cos();
            let shape = |v: f32| v.signum() * v.abs().sqrt();
            match a.wheel {
                2 => point(shape(x) * 0.95, shape(y) * top),
                1 => point(x, y.min(0.84)),
                _ => point(x, y),
            }
        })
        .collect();
    p.add(egui::Shape::closed_line(
        line.clone(),
        Stroke::new(width, metal),
    ));
    p.add(egui::Shape::closed_line(
        line,
        Stroke::new(width * 0.72, rim),
    ));
    if a.wheel == 2 {
        for sign in [-1., 1.] {
            p.line_segment(
                [point(sign * 0.93, -0.36), point(sign * 0.93, 0.36)],
                (width * 1.5, rim),
            );
            for j in 0..3 {
                p.circle_filled(
                    point(sign * 0.59, (j as f32 - 1.) * 0.18),
                    r * 0.06,
                    if j == 0 { mark } else { metal },
                );
            }
        }
    }
    if a.marker {
        p.line_segment(
            [point(0., -top + 0.1), point(0., -top - 0.1)],
            (width * 0.5, mark),
        );
    }
    if a.wheel != 5 {
        let hub = if a.wheel == 4 { 0.46 } else { 0.35 } * r;
        p.circle_filled(center, hub, rim);
        p.circle_stroke(center, hub, (2., metal));
        if logo.is_none() {
            for deg in [0., 120., 240.] {
                p.circle_filled(polar(deg, 0.24), r * 0.027, metal);
            }
            p.circle_filled(center, r * 0.065, mark);
        }
    }
    if let Some(texture) = logo {
        let sz = texture.resolution_vec2();
        let sz = sz / sz.max_elem() * r * (a.logo_size as f32 / 100.);
        egui::Image::new(texture)
            .rotate(angle.to_radians(), Vec2::splat(0.5))
            .paint_at(ui, egui::Rect::from_center_size(center, sz));
    }
}
#[test]
fn marker_starts_at_noon() {
    assert_eq!(rotate(0., -1., 0.), Vec2::new(0., -1.));
    assert!((rotate(0., -1., 90.) - Vec2::X).length() < 0.00001)
}
