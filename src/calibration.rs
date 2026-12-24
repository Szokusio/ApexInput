use crate::i18n::tr;
use crate::{
    input::Axis,
    mapping::{Calibration, Role},
    settings::Settings,
    theme::{accent, card, meter, muted, primary, warning},
};
use eframe::egui::{self, RichText, Ui};
use evdev::AbsoluteAxisCode as Code;

#[derive(Default)]
pub enum Wizard {
    #[default]
    Choose,
    Measure {
        code: Code,
        samples: Vec<i32>,
    },
    Review {
        code: Code,
        draft: Calibration,
    },
}

fn instructions(role: Role) -> Vec<&'static str> {
    if role == Role::Steering {
        vec![
            tr("Skręć do końca w lewo.", "Turn fully left."),
            tr("Ustaw kierownicę na wprost.", "Center the wheel."),
            tr("Skręć do końca w prawo.", "Turn fully right."),
        ]
    } else {
        vec![
            tr("Zwolnij pedał.", "Release the pedal."),
            tr(
                "Wciśnij pedał do końca.",
                "Press the pedal all the way down.",
            ),
        ]
    }
}

// Capture in physical order so descending axes work without prior configuration.
fn measured(samples: &[i32]) -> Calibration {
    let first = samples[0];
    let last = samples[samples.len() - 1];
    Calibration {
        min: first.min(last),
        center: samples[1],
        max: first.max(last),
        inverted: first > last,
    }
}

impl Wizard {
    pub fn show(&mut self, ui: &mut Ui, axes: &[Axis], role: Role, settings: &mut Settings) {
        let code = match self {
            Self::Choose => {
                self.choose(ui, axes, role, settings);
                return;
            }
            Self::Measure { code, .. } | Self::Review { code, .. } => *code,
        };
        let Some(axis) = axes.iter().find(|a| a.code == code) else {
            *self = Self::Choose;
            ui.colored_label(
                warning(),
                tr(
                    "Oś zniknęła. Wybierz dostępne źródło.",
                    "Axis disconnected. Choose an available source.",
                ),
            );
            return;
        };
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading(format!("{}   /   {code:?}", role.label()));
                ui.colored_label(
                    muted(),
                    localized!(
                        "Zakres evdev   {} … {}",
                        "evdev range   {} … {}",
                        axis.min,
                        axis.max
                    ),
                );
            });
            ui.label(
                RichText::new(format!("{}", axis.value))
                    .monospace()
                    .size(28.)
                    .color(accent()),
            );
            if let Some(value) = axis.fraction() {
                meter(ui, value, false, accent());
            }
            for other in Role::ALL {
                if other != role
                    && settings
                        .bindings
                        .get(&other)
                        .is_some_and(|b| b.code == code)
                {
                    ui.colored_label(
                        warning(),
                        localized!(
                            "Ta oś obsługuje też funkcję „{}”. Sprawdź, czy to wspólna oś.",
                            "This axis is also assigned to {}. Check if the axis is shared.",
                            other.label()
                        ),
                    );
                }
            }
        });
        ui.add_space(6.);
        card(ui, |ui| match self {
            Self::Measure { samples, .. } => {
                let steps = instructions(role);
                ui.colored_label(
                    accent(),
                    localized!(
                        "POMIAR   {} / {}",
                        "MEASUREMENT   {} / {}",
                        samples.len() + 1,
                        steps.len()
                    ),
                );
                ui.heading(steps[samples.len()]);
                ui.label(tr(
                    "Przytrzymaj pozycję i pobierz bieżący odczyt.",
                    "Hold the position and capture the current reading.",
                ));
                if !samples.is_empty() {
                    ui.monospace(localized!(
                        "Zebrane wartości   {samples:?}",
                        "Captured values   {samples:?}"
                    ));
                }
                ui.add_space(8.);
                if ui
                    .add(primary(tr("Pobierz odczyt", "Capture reading")))
                    .clicked()
                {
                    samples.push(axis.value);
                    if samples.len() == steps.len() {
                        *self = Self::Review {
                            code,
                            draft: measured(samples),
                        };
                    }
                } else if !samples.is_empty()
                    && ui
                        .button(tr("Cofnij ostatni pomiar", "Undo last reading"))
                        .clicked()
                {
                    samples.pop();
                }
            }
            Self::Review { draft, .. } => {
                ui.heading(tr("Punkty kalibracji", "Calibration points"));
                ui.label(tr(
                    "Wykonaj pomiar albo wpisz wartości ręcznie.",
                    "Measure the axis or enter the values manually.",
                ));
                if ui
                    .add(primary(tr("Rozpocznij pomiar", "Start measurement")))
                    .clicked()
                {
                    *self = Self::Measure {
                        code,
                        samples: vec![],
                    };
                    return;
                }
                ui.add_space(6.);
                ui.horizontal_wrapped(|ui| {
                    point(ui, "Minimum", &mut draft.min);
                    if role == Role::Steering {
                        point(ui, tr("Środek", "Center"), &mut draft.center);
                    }
                    point(ui, tr("Maksimum", "Maximum"), &mut draft.max);
                });
                ui.checkbox(&mut draft.inverted, tr("Odwróć oś", "Invert axis"));
                if ui
                    .button(tr("Przywróć zakres z evdev", "Restore evdev range"))
                    .clicked()
                {
                    *draft = Calibration::from_axis(axis);
                }
                ui.separator();
                match draft.validate(role, axis) {
                    Err(message) => {
                        ui.colored_label(warning(), message);
                    }
                    Ok(()) => {
                        let value = draft.normalize(role, axis.value);
                        ui.label(localized!(
                            "Po kalibracji, przed korektą reakcji   {:.1}%",
                            "Calibrated, before response curve   {:.1}%",
                            value * 100.
                        ));
                        meter(ui, value, role == Role::Steering, accent());
                        ui.add_space(6.);
                        if ui
                            .add(primary(tr("Zastosuj kalibrację", "Apply calibration")))
                            .clicked()
                            && settings.assign(role, axis, *draft).is_ok()
                        {
                            *self = Self::Choose;
                        }
                    }
                }
            }
            Self::Choose => {}
        });
        if !matches!(self, Self::Choose)
            && ui
                .button(tr(
                    "Anuluj i wróć do listy osi",
                    "Cancel and return to axes",
                ))
                .clicked()
        {
            *self = Self::Choose;
        }
    }

    fn choose(&mut self, ui: &mut Ui, axes: &[Axis], role: Role, settings: &mut Settings) {
        let current = settings.bindings.get(&role).copied();
        card(ui, |ui| {
            if let Some(binding) = current {
                let c = binding.calibration;
                ui.horizontal_wrapped(|ui| {
                    ui.heading(format!("{}   /   {:?}", role.label(), binding.code));
                    if ui.button(tr("Usuń przypisanie", "Unassign")).clicked() {
                        settings.bindings.remove(&role);
                    }
                });
                let center = if role == Role::Steering {
                    localized!("  ·  środek {}", "  ·  center {}", c.center)
                } else {
                    String::new()
                };
                let direction = if c.inverted {
                    tr("odwrócona", "inverted")
                } else {
                    tr("normalna", "normal")
                };
                ui.colored_label(
                    muted(),
                    localized!(
                        "Min {}{center}  ·  maks {}  ·  oś {direction}",
                        "Min {}{center}  ·  max {}  ·  {direction} axis",
                        c.min,
                        c.max
                    ),
                );
            } else {
                ui.heading(localized!(
                    "{}   /   brak przypisania",
                    "{}   /   unassigned",
                    role.label()
                ));
            }
        });
        ui.add_space(6.);
        ui.heading(tr(
            "Wybierz oś do kalibracji",
            "Select an axis to calibrate",
        ));
        ui.label(tr(
            "Porusz tylko wybranym elementem i kliknij nazwę osi, której pasek się zmienia.",
            "Move only the selected control and click the axis whose bar changes.",
        ));
        card(ui, |ui| {
            for axis in axes {
                let existing = current.filter(|b| b.code == axis.code);
                ui.horizontal(|ui| {
                    let button =
                        egui::Button::new(RichText::new(format!("{:?}", axis.code)).monospace())
                            .selected(existing.is_some());
                    if ui.add_sized([128., 30.], button).clicked() {
                        let draft = existing
                            .map(|b| b.calibration)
                            .unwrap_or_else(|| Calibration::from_axis(axis));
                        *self = Self::Review {
                            code: axis.code,
                            draft,
                        };
                    }
                    ui.monospace(format!("{:>6}", axis.value));
                    if let Some(value) = axis.fraction() {
                        meter(ui, value, false, accent());
                    } else {
                        ui.colored_label(warning(), tr("Brak zakresu", "No range"));
                    }
                });
            }
        });
    }
}

fn point(ui: &mut Ui, label: &str, value: &mut i32) {
    ui.vertical(|ui| {
        ui.colored_label(muted(), label);
        ui.add_sized([104., 28.], egui::DragValue::new(value));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reversed_wheel_and_pedals_are_detected_from_physical_order() {
        let wheel = measured(&[244, 115, 3]);
        assert!(wheel.inverted);
        assert_eq!(wheel.normalize(Role::Steering, 244), -1.);
        assert_eq!(wheel.normalize(Role::Steering, 115), 0.);
        assert_eq!(wheel.normalize(Role::Steering, 3), 1.);
        let brake = measured(&[255, 16]);
        assert!(brake.inverted);
        assert_eq!(brake.normalize(Role::Brake, 255), 0.);
        assert_eq!(brake.normalize(Role::Brake, 16), 1.);
    }
}
