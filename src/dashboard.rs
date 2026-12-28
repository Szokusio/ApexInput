mod pedals;
#[cfg(test)]
mod tests;
mod wheel;
pub use wheel::wheel;

use crate::{
    customize::Appearance,
    i18n::tr,
    input::Controller,
    mapping::Role,
    settings::{Reading, Settings},
    theme::{accent, card, color, meter, muted, warning},
};
use eframe::egui::{self, RichText, Ui};

#[cfg(test)]
pub fn show(
    ui: &mut Ui,
    d: &Controller,
    settings: &Settings,
    a: &Appearance,
    logo: Option<&egui::TextureHandle>,
) -> Option<Role> {
    show_linked(ui, d, settings, a, logo, &[None; 4])
}

pub fn show_linked(
    ui: &mut Ui,
    d: &Controller,
    settings: &Settings,
    a: &Appearance,
    logo: Option<&egui::TextureHandle>,
    linked: &[Option<f32>; 4],
) -> Option<Role> {
    let mut panels = a.order.into_iter().filter(|&i| a.visible[i]);
    let render = |ui: &mut Ui, k: usize| -> Option<Role> {
        if d.info.kind.pad() {
            crate::pad::configured_panel(ui, d, a, k, settings.pad);
            return None;
        }
        match k {
            0 => return steering(ui, d, settings, a, logo),
            1 => return pedals::pedals(ui, d, settings, a, linked),
            2 => buttons(ui, d, a),
            _ if !a.filtered => card(ui, |ui| raw_axes(ui, d)),
            _ => {}
        }
        None
    };
    let mut action = None;
    if !d.info.kind.pad()
        && ui.available_width() >= 654.
        && matches!(
            (panels.clone().next(), panels.clone().nth(1)),
            (Some(0), Some(1)) | (Some(1), Some(0))
        )
    {
        action = ui.columns_const(|[l, r]| {
            let first = panels.next().and_then(|k| render(l, k));
            let second = panels.next().and_then(|k| render(r, k));
            first.or(second)
        });
    }
    for k in panels {
        action = render(ui, k).or(action);
    }
    action
}

pub fn buttons(ui: &mut Ui, d: &Controller, a: &Appearance) {
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("Przyciski", "Buttons")).size(16.).strong());
            ui.colored_label(
                muted(),
                format!("{} / {}", d.pressed.len(), d.buttons.len()),
            );
            if a.active && d.pressed.is_empty() {
                ui.colored_label(muted(), tr("Brak wciśniętych", "None pressed"));
            }
            for key in &d.buttons {
                let down = d.pressed.contains(key);
                if down || !a.active {
                    let tint = color(6);
                    egui::Frame::new()
                        .corner_radius(5)
                        .inner_margin(egui::Margin::symmetric(7, 3))
                        .fill(if down {
                            color(20).lerp_to_gamma(tint, 0.16)
                        } else {
                            color(1)
                        })
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{key:?}"))
                                    .monospace()
                                    .color(if down { tint } else { muted() }),
                            );
                        });
                }
            }
        });
    });
}

fn role_header(ui: &mut Ui, role: Role, settings: &Settings) -> Option<Role> {
    let binding = settings.bindings.get(&role);
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(role.label())
                .size(if role == Role::Steering { 17. } else { 15. })
                .strong(),
        );
        if let Some(binding) = binding {
            ui.label(
                RichText::new(format!("{:?}", binding.code))
                    .monospace()
                    .color(muted())
                    .size(12.),
            );
        }
        let label = if binding.is_some() {
            tr("Kalibruj", "Calibrate")
        } else {
            tr("Przypisz", "Assign")
        };
        let space = ui.available_size_before_wrap().x;
        if space > 90. {
            ui.add_space(space - 90.);
        }
        if ui
            .add_sized(
                [space.clamp(78., 90.), ui.spacing().interact_size.y],
                egui::Button::new(label),
            )
            .clicked()
        {
            action = Some(role);
        }
    });
    action
}

fn missing_reading(ui: &mut Ui, role: Role, settings: &Settings) {
    if settings.bindings.contains_key(&role) {
        ui.colored_label(
            warning(),
            tr("Sprawdź oś i kalibrację", "Check the axis and calibration"),
        );
    } else {
        ui.colored_label(muted(), tr("Nie przypisano osi", "No axis assigned"));
    }
}

fn steering(
    ui: &mut Ui,
    d: &Controller,
    s: &Settings,
    a: &Appearance,
    logo: Option<&egui::TextureHandle>,
) -> Option<Role> {
    let mut action = None;
    card(ui, |ui| {
        let role = Role::Steering;
        action = role_header(ui, role, s);
        let Some(reading) = s.reading(role, &d.axes) else {
            missing_reading(ui, role, s);
            return;
        };
        if s.precision.is_none()
            && crate::stabilization::test_device(&d.ids)
            && (!s.stabilization.idle || !s.stabilization.steering)
        {
            ui.colored_label(warning(),tr("Stabilizacja skrętu jest wyłączona. Sprawdź Balanced 4° / 5° w zakładce Filtry wejścia.","Steering stabilization is off. Try Balanced 4° / 5° in Input filters."));
        }
        let enabled = s.precision.map_or(s.filter.enabled, |c| c.enabled);
        let physical = s.rotation.physical;
        let angle = reading.physical_input * f32::from(physical) * 0.5;
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                muted(),
                localized!("Fizyczny {physical}°", "Physical {physical}°"),
            );
            ui.colored_label(
                if enabled { accent() } else { muted() },
                if enabled {
                    tr("Anti-Jitter włączony", "Anti-Jitter on")
                } else {
                    tr("Anti-Jitter wyłączony", "Anti-Jitter off")
                },
            );
        });
        ui.vertical_centered(|ui| wheel(ui, angle, a, logo));
        if a.angle && !a.filtered {
            steering_readings(ui, &reading, physical, enabled);
        } else if a.angle {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(localized!(
                        "Szacowany kąt {angle:+.2}°",
                        "Estimated angle {angle:+.2}°"
                    ))
                    .monospace()
                    .size(18.)
                    .color(accent()),
                );
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                muted(),
                localized!("Wirtualny {}°", "Virtual {}°", s.rotation.mapped),
            );
            ui.monospace(format!(
                "{:+.1}°  ·  {:+.1}%",
                reading.output * f32::from(s.rotation.mapped) * 0.5,
                reading.output * 100.
            ));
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
        (
            filtered_label,
            reading.filtered,
            reading.physical_input,
            accent(),
        ),
    ];
    let size = if ui.available_width() < 288. {
        17.
    } else {
        21.
    };
    ui.columns_const(|columns: &mut [Ui; 2]| {
        for (i, (column, (label, value, input, tint))) in
            columns.iter_mut().zip(samples).enumerate()
        {
            column.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                ui.colored_label(tint, label);
                ui.label(
                    RichText::new(format!("≈ {:+.2}°", input * half_turn))
                        .size(size)
                        .monospace()
                        .color(tint),
                )
                .on_hover_text(tr(
                    "Szacowany kąt na podstawie zakresu obrotu",
                    "Estimated angle based on rotation range",
                ));
                let source = if i == 0 { "evdev" } else { tr("Oś", "Axis") };
                ui.label(
                    RichText::new(format!("{source} {value}"))
                        .monospace()
                        .color(muted()),
                )
                .on_hover_text(tr("Wartość w jednostkach osi", "Value in axis units"));
            });
        }
    });
}

pub(crate) fn raw_axes(ui: &mut Ui, d: &Controller) {
    ui.label(
        RichText::new(tr("Surowe wartości osi", "Raw axis values"))
            .size(16.)
            .strong(),
    );
    if d.axes.is_empty() {
        ui.colored_label(muted(), tr("Brak odczytów osi", "No axis readings"));
    }
    let n = if ui.available_width() > 970. {
        3
    } else if ui.available_width() > 640. {
        2
    } else {
        1
    };
    for row in d.axes.chunks(n) {
        ui.columns(n, |columns| {
            for (ui, axis) in columns.iter_mut().zip(row) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("{:?}", axis.code))
                            .monospace()
                            .color(muted()),
                    );
                    ui.monospace(axis.value.to_string());
                    ui.label(
                        RichText::new(format!("{} … {}", axis.min, axis.max))
                            .small()
                            .color(muted()),
                    );
                });
                if let Some(fraction) = axis.fraction() {
                    meter(ui, fraction, false, muted());
                } else {
                    ui.colored_label(warning(), tr("Nieprawidłowy zakres", "Invalid range"));
                }
            }
        });
    }
}
