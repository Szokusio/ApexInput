use crate::{
    i18n::tr,
    input::{Axis, Controller},
    mapping::{Calibration, Role},
    settings::Settings,
};
use eframe::egui::{self, Ui};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Preset {
    Off,
    Low,
    Balanced,
    Strong,
    Custom,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub struct Pedal {
    pub enabled: bool,
    pub noise: f32,
    pub rest: f32,
    pub maximum: f32,
    pub hysteresis: f32,
}
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Config {
    pub preset: Preset,
    pub idle: bool,
    pub steering: bool,
    pub pedals: bool,
    pub monitor: bool,
    pub enter: f32,
    pub exit: f32,
    pub pedal: [Pedal; 3],
    pub debounce_ms: u8,
    #[serde(default)]
    pub exempt: std::collections::BTreeSet<u16>,
}
impl Default for Config {
    fn default() -> Self {
        Self::preset(Preset::Balanced, false)
    }
}
impl Config {
    pub fn legacy() -> Self {
        Self::preset(Preset::Off, false)
    }
    pub fn preset(preset: Preset, test: bool) -> Self {
        let enabled = preset != Preset::Off;
        let (enter, exit, noise) = match preset {
            Preset::Low => (0.25, 0.4, 0.03),
            Preset::Strong if test => (5., 6., 0.25),
            Preset::Strong => (2., 2.5, 0.25),
            _ if test => (4., 5., 0.1),
            _ => (0.6, 0.9, 0.1),
        };
        Self {
            preset,
            idle: enabled,
            steering: enabled,
            pedals: enabled,
            monitor: enabled,
            enter,
            exit,
            debounce_ms: 0,
            exempt: Default::default(),
            pedal: [Pedal {
                enabled: true,
                noise,
                rest: 1.,
                maximum: 0.,
                hysteresis: 0.5,
            }; 3],
        }
    }
    pub fn balanced_steering(&mut self, ids: &str) {
        let balanced = Self::preset(Preset::Balanced, test_device(ids));
        self.pedals &= self.idle;
        self.idle = true;
        self.steering = true;
        self.enter = balanced.enter;
        self.exit = balanced.exit;
        self.preset = Preset::Custom;
    }
    pub fn valid(&self) -> bool {
        (0.0..=10.).contains(&self.enter)
            && (self.enter..=10.).contains(&self.exit)
            && self.debounce_ms <= 20
            && self.pedal.iter().all(|p| {
                [
                    p.rest,
                    p.maximum,
                    p.noise,
                    p.hysteresis,
                    p.rest + p.hysteresis,
                ]
                .iter()
                .all(|v| (0.0..=10.00001).contains(v))
            })
    }
}
#[derive(Default, Clone, Copy, PartialEq)]
pub struct Stage {
    pub advanced: bool,
    pub input: f32,
    pub snapped: bool,
    pub corrected: f32,
}

// Track the peak of each excursion. The outbound curve starts at the exit
// threshold. The return curve joins that peak and reaches zero at entry.
#[derive(Default)]
pub(crate) struct Gate {
    peak: f32,
    sign: f32,
    accepted: f32,
}
impl Gate {
    pub(crate) fn update(
        &mut self,
        v: f32,
        enter: f32,
        exit: f32,
        maximum: f32,
        noise: f32,
    ) -> f32 {
        let x = v.abs();
        if x <= enter || self.sign != v.signum() {
            *self = Self::default();
        }
        if x <= enter || (self.peak == 0. && x <= exit) {
            return 0.;
        }
        self.sign = v.signum();
        let x = x.min(maximum);
        if x != maximum
            && self.peak > 0.
            && (x - self.accepted).abs() <= noise
            && self.accepted < maximum
            && x > exit
        {
            return self.value(enter, exit, maximum);
        }
        self.accepted = x;
        self.peak = self.peak.max(x);
        self.value(enter, exit, maximum)
    }
    fn value(&self, enter: f32, exit: f32, maximum: f32) -> f32 {
        self.sign
            * ((self.peak - exit) / (maximum - exit))
            * ((self.accepted - enter) / (self.peak - enter))
    }
}
#[derive(Default)]
pub struct Runtime {
    pedals: [Gate; 3],
    steering: Gate,
}
impl Runtime {
    // Switching the event monitor or remapping a button must not disturb
    // a held axis or reopen its hysteresis gate.
    pub fn reconfigure(&mut self, old: &Settings, new: &Settings) {
        let a = &old.stabilization;
        let b = &new.stabilization;
        if old.revision != new.revision || a.idle != b.idle {
            *self = Self::default();
            return;
        }
        let role = Role::Steering;
        if a.steering != b.steering
            || a.enter != b.enter
            || a.exit != b.exit
            || old.rotation != new.rotation
            || old.bindings.get(&role) != new.bindings.get(&role)
        {
            self.steering = Gate::default();
        }
        for (i, role) in Role::ALL.into_iter().skip(1).enumerate() {
            if a.pedals != b.pedals
                || a.pedal[i] != b.pedal[i]
                || old.bindings.get(&role) != new.bindings.get(&role)
            {
                self.pedals[i] = Gate::default();
            }
        }
    }

    pub fn pedals(&mut self, axes: &mut [Axis], s: &Settings) {
        if !s.stabilization.idle || !s.stabilization.pedals {
            return;
        }
        for (i, role) in Role::ALL.into_iter().skip(1).enumerate() {
            let p = s.stabilization.pedal[i];
            let Some(b) = s.bindings.get(&role) else {
                continue;
            };
            let Some(axis) = axes.iter_mut().find(|a| a.code == b.code) else {
                continue;
            };
            if !p.enabled {
                continue;
            }
            let raw = b.calibration.normalize(role, axis.value);
            let enter = (p.rest / 100.).max(b.response.dead_zone);
            let exit = ((p.rest + p.hysteresis) / 100.).max(enter);
            let input =
                self.pedals[i].update(raw, enter, exit, 1. - p.maximum / 100., p.noise / 100.);
            axis.stages[i + 1] = Some(Stage {
                advanced: false,
                input,
                snapped: input == 0.,
                corrected: raw,
            });
        }
    }
    pub fn steering(
        &mut self,
        axis: &mut Axis,
        s: &Settings,
        history: &mut Option<crate::anti_jitter::AntiJitter>,
        threshold: u32,
    ) -> bool {
        use crate::anti_jitter::AntiJitter;
        axis.stages[0] = None;
        let c = &s.stabilization;
        let enabled = c.idle && c.steering;
        if !enabled && s.rotation.snap_tenths == 0 {
            return false;
        }
        let role = Role::Steering;
        let Some(b) = s.bindings.get(&role) else {
            return false;
        };
        let rot = s.rotation;
        let raw = b.calibration.normalize(role, axis.value);
        let corrected = rot.adjust(raw, axis.adaptive.offset);
        let half = f32::from(rot.physical) * 0.5;
        let radius = f32::from(rot.snap_tenths) / 10.;
        let scale = rot.scale(role);
        let dead = b.response.dead_zone / scale;
        let enter = if enabled {
            (radius.max(c.enter) / half).max(dead)
        } else {
            radius / half
        };
        let exit = if enabled {
            (c.exit / half).max(enter)
        } else {
            enter
        };
        let limit = 1. / scale;
        let enter = enter.min(limit * 0.95);
        let exit = exit.min(limit * 0.95);
        // Decide from the calibrated sample, before consulting the last accepted step.
        let crossing = self.steering.sign != corrected.signum();
        if corrected.abs() <= enter
            || ((crossing || self.steering.peak == 0.) && corrected.abs() <= exit)
        {
            self.steering = Gate::default();
            *history = None;
            axis.filtered = Some(b.calibration.center);
            axis.stages[0] = Some(Stage {
                advanced: false,
                input: 0.,
                snapped: true,
                corrected,
            });
            return true;
        }
        if crossing {
            *history = None;
        }
        axis.filtered = s.filter.enabled.then(|| {
            history
                .get_or_insert_with(|| AntiJitter::new(axis.value))
                .update(axis.value, threshold)
        });
        let filtered = rot.adjust(
            b.calibration
                .normalize(role, axis.filtered.unwrap_or(axis.value)),
            axis.adaptive.offset,
        );
        let input = self.steering.update(filtered, enter, exit, limit, 0.) * limit;
        if enabled {
            axis.stages[0] = Some(Stage {
                advanced: false,
                input,
                snapped: false,
                corrected,
            });
        }
        true
    }
}
pub fn test_device(id: &str) -> bool {
    id.starts_with("11ff:0511:") || id == "11ff:0511"
}
pub fn set_center(s: &mut Settings, axes: &[Axis]) -> Result<(), &'static str> {
    let role = Role::Steering;
    let b = s
        .bindings
        .get(&role)
        .ok_or(tr("Przypisz skręt", "Assign steering"))?;
    let axis = axes
        .iter()
        .find(|a| a.code == b.code)
        .ok_or(tr("Brak osi", "Missing axis"))?;
    s.assign(
        role,
        axis,
        Calibration {
            center: axis.value,
            ..b.calibration
        },
    )
}
pub fn show(ui: &mut Ui, d: &Controller, s: &mut Settings) -> bool {
    let old = s.clone();
    ui.heading(if s.precision.is_some() {
        tr("Pedały i przyciski", "Pedals and buttons")
    } else {
        tr("Stabilizacja wejścia", "Input Stabilization")
    });
    let c = &mut s.stabilization;
    ui.horizontal_wrapped(|ui| {
        for (preset, name) in [
            (Preset::Off, "OFF"),
            (Preset::Low, tr("Niska", "Low")),
            (Preset::Balanced, tr("Zrównoważona", "Balanced")),
            (Preset::Strong, tr("Silna", "Strong")),
            (Preset::Custom, tr("Własna", "Custom")),
        ] {
            if ui.selectable_label(c.preset == preset, name).clicked() {
                if preset == Preset::Custom {
                    c.preset = preset
                } else {
                    *c = Config::preset(preset, test_device(&d.ids));
                }
            }
        }
    });
    if s.precision.is_none() && (!c.idle || !c.steering) {
        ui.colored_label(
            crate::warning(),
            tr(
                "Stabilizacja skrętu jest wyłączona. Monitor tylko rejestruje zdarzenia.",
                "Steering stabilization is off. The monitor only records events.",
            ),
        );
        if ui
            .button(tr(
                "Zastosuj Balanced tylko dla skrętu",
                "Apply Balanced to steering only",
            ))
            .clicked()
        {
            c.balanced_steering(&d.ids);
        }
    }
    let before = c.clone();
    if ui
        .checkbox(
            &mut c.idle,
            tr("Tłumienie wejścia w spoczynku", "Idle Input Suppression"),
        )
        .changed()
        && c.idle
        && !c.steering
        && !c.pedals
    {
        c.steering = true;
        c.pedals = true;
        if test_device(&d.ids) && (before.enter, before.exit) == (0.6, 0.9) {
            c.enter = 4.;
            c.exit = 5.;
        }
    }
    ui.checkbox(
        &mut c.monitor,
        tr(
            "Monitor aktywności w diagnostyce",
            "Input Activity Monitor in Diagnostics",
        ),
    );
    ui.label(tr(
        "Eliminacja drgań przycisków · 0 wyłącza",
        "Button debounce · 0 disables",
    ));
    ui.add(egui::Slider::new(&mut c.debounce_ms, 0..=20).suffix(" ms"));
    ui.label(tr(
        "Zwolnienia są natychmiastowe. Dla szybkich łopatek pozostaw 0 ms.",
        "Releases are immediate. Keep 0 ms for fast paddles.",
    ));
    if c.debounce_ms > 0 {
        ui.collapsing(
            tr("Pomiń debounce dla łopatek", "Bypass debounce for paddles"),
            |ui| {
                for key in &d.buttons {
                    let mut exempt = c.exempt.contains(&key.0);
                    if ui.checkbox(&mut exempt, format!("{key:?}")).changed() {
                        if exempt {
                            c.exempt.insert(key.0);
                        } else {
                            c.exempt.remove(&key.0);
                        }
                    }
                }
            },
        );
    }
    ui.separator();
    ui.add_enabled_ui(c.idle, |ui| {
        if s.precision.is_none() {
            ui.checkbox(
                &mut c.steering,
                tr("Stabilizacja kierownicy", "Steering Stabilization"),
            );
            ui.add(
                egui::Slider::new(&mut c.enter, 0.0..=10.)
                    .suffix("°")
                    .text(tr("Wejście w środek", "Center entry")),
            );
            c.exit = c.exit.max(c.enter);
            ui.add(
                egui::Slider::new(&mut c.exit, c.enter..=10.)
                    .suffix("°")
                    .text(tr("Wyjście ze środka", "Center exit")),
            );
            ui.label(tr(
                "Z Center Snap i martwej strefy obowiązuje największy próg.",
                "The largest threshold applies across Center Snap and dead zone.",
            ));
        }
        ui.separator();
        ui.checkbox(
            &mut c.pedals,
            tr("Stabilizacja pedałów", "Pedal Stabilization"),
        );
        for (i, role) in Role::ALL.into_iter().skip(1).enumerate() {
            ui.collapsing(role.label(), |ui| {
                let p = &mut c.pedal[i];
                ui.checkbox(
                    &mut p.enabled,
                    tr("Włącz Anti-Jitter", "Enable Anti-Jitter"),
                );
                let mut slider = |value: &mut f32, max: f32, label: &str| {
                    ui.add(egui::Slider::new(value, 0.0..=max).suffix("%").text(label));
                };
                slider(&mut p.noise, 10., tr("Próg szumu", "Noise Threshold"));
                slider(&mut p.rest, 10., tr("Strefa spoczynku", "Rest Deadzone"));
                slider(
                    &mut p.maximum,
                    10.,
                    tr("Strefa maksymalna", "Maximum Deadzone"),
                );
                p.hysteresis = p.hysteresis.min(10. - p.rest);
                slider(
                    &mut p.hysteresis,
                    10. - p.rest,
                    tr("Histereza", "Hysteresis"),
                );
                ui.label(localized!(
                    "Wyjście ze spoczynku {:.2}%",
                    "Rest exit {:.2}%",
                    p.rest + p.hysteresis
                ));
                if let Some(b) = s.bindings.get_mut(&role) {
                    ui.checkbox(&mut b.calibration.inverted, tr("Odwróć oś", "Invert Axis"));
                } else {
                    ui.label(tr(
                        "Przypisz oś w kalibracji",
                        "Assign an axis in Calibration",
                    ));
                }
            });
        }
    });
    if *c != before {
        c.preset = Preset::Custom
    }

    *s != old
}

pub fn center_button(ui: &mut Ui, s: &mut Settings, axes: &[Axis]) {
    let message_id = ui.make_persistent_id("center_status");
    if let Some(b) = s.bindings.get(&Role::Steering)
        && let Some(axis) = axes.iter().find(|a| a.code == b.code)
    {
        ui.label(localized!(
            "Odczyt {} · zapisany środek {}",
            "Reading {} · saved center {}",
            axis.value,
            b.calibration.center
        ));
    }
    if ui
        .button(tr(
            "Ustaw aktualną pozycję jako środek",
            "Set current position as center",
        ))
        .clicked()
    {
        let result = set_center(s, axes);
        ui.data_mut(|data| {
            data.insert_temp(
                message_id,
                result
                    .err()
                    .unwrap_or(tr("Ustawiono środek", "Center set"))
                    .to_string(),
            )
        });
    }
    if let Some(msg) = ui.data(|data| data.get_temp::<String>(message_id)) {
        ui.label(msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn monitor_change_keeps_held_pedal_hysteresis() {
        let mut runtime = Runtime::default();
        let old = Settings::default();
        let mut new = old.clone();
        new.stabilization.monitor = false;
        runtime.pedals[0].update(0.9, 0.01, 0.015, 1., 0.001);
        let held = runtime.pedals[0].update(0.012, 0.01, 0.015, 1., 0.001);
        assert!(held > 0.);
        runtime.reconfigure(&old, &new);
        assert_eq!(
            runtime.pedals[0].update(0.012, 0.01, 0.015, 1., 0.001),
            held
        );
    }
    #[test]
    fn deadzone_limits_and_invalid_imports() {
        let mut gate = Gate::default();
        assert_eq!(gate.update(0.98, 0.01, 0.015, 0.98, 0.001), 1.);
        assert_eq!(gate.update(0.01, 0.01, 0.015, 0.98, 0.001), 0.);
        let mut config = Config::default();
        config.pedal[1].rest = 10.;
        assert!(!config.valid());
        config.pedal[1].hysteresis = 0.;
        assert!(config.valid());
        config.exit = 0.;
        assert!(!config.valid());
    }
}
