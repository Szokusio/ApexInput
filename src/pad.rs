//! Read-only gamepad signal path. Each hardware sample is processed once in the worker.
mod shell;
mod vector;
#[cfg(test)]
mod vector_tests;
use crate::{
    customize::Appearance,
    devices::Kind,
    i18n::tr,
    input::Controller,
    theme::{self, card, color},
};
use eframe::egui::{self, Ui, Vec2, vec2};
use evdev::{AbsoluteAxisCode as A, KeyCode};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(default)]
pub struct Control {
    inner: f32,
    outer: f32,
    jitter: f32,
    gain: f32,
    curve: f32,
    invert: [bool; 2],
    center: [f32; 2],
    compensate: bool,
    range: [f32; 2],
}
impl Default for Control {
    fn default() -> Self {
        Self {
            inner: 0.,
            outer: 0.,
            jitter: 0.,
            gain: 1.,
            curve: 1.,
            invert: [false; 2],
            center: [0.; 2],
            compensate: true,
            range: [0., 1.],
        }
    }
}
impl Control {
    fn valid(self) -> bool {
        (0.0..=0.45).contains(&self.inner)
            && (0.0..=0.45).contains(&self.outer)
            && (0.0..=0.1).contains(&self.jitter)
            && (0.25..=2.).contains(&self.gain)
            && (0.25..=3.).contains(&self.curve)
            && self.center.iter().all(|v| v.abs() <= 0.5)
            && self.range[0] >= 0.
            && self.range[1] <= 1.
            && self.range[1] - self.range[0] >= 0.05
    }
    fn response(self, x: f32) -> f32 {
        (((x - self.inner) / (1. - self.inner - self.outer))
            .clamp(0., 1.)
            .powf(self.curve)
            * self.gain)
            .min(1.)
    }
    fn stick(self, v: Vec2) -> Vec2 {
        let mut p = v;
        for i in 0..2 {
            let c = if self.compensate { self.center[i] } else { 0. };
            p[i] = (v[i] - c) / if v[i] < c { 1. + c } else { 1. - c };
            if self.invert[i] {
                p[i] = -p[i]
            }
        }
        p.normalized() * self.response(p.length())
    }
    fn trigger(self, v: f32) -> f32 {
        let x = ((v - self.range[0]) / (self.range[1] - self.range[0])).clamp(0., 1.);
        self.response(if self.invert[0] { 1. - x } else { x })
    }
}
#[derive(Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    controls: [Control; 4],
    codes: [Option<u16>; 6],
}
impl Config {
    pub fn valid(self) -> bool {
        self.controls.iter().all(|c| c.valid()) && self.codes.iter().flatten().all(|v| *v < 64)
    }
}
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Sample {
    raw: [Option<Vec2>; 2],
    sticks: [Option<Vec2>; 2],
    pressure: [Option<f32>; 2],
    triggers: [Option<f32>; 2],
}
fn axis(d: &Controller, code: A) -> Option<f32> {
    d.axes.iter().find(|a| a.code == code)?.fraction()
}
fn key(d: &Controller, code: u16) -> bool {
    d.pressed.contains(&KeyCode(code))
}
fn codes(d: &Controller, c: Config) -> [A; 6] {
    let mut v = [
        A::ABS_X,
        A::ABS_Y,
        A::ABS_RX,
        A::ABS_RY,
        A::ABS_Z,
        A::ABS_RZ,
    ];
    if axis(d, A::ABS_RX).is_none()
        && axis(d, A::ABS_RY).is_none()
        && axis(d, A::ABS_HAT0X).is_some()
        && axis(d, A::ABS_Z).is_some()
        && axis(d, A::ABS_RZ).is_some()
        && d.info.kind == Kind::Pad
    {
        v[2] = A::ABS_Z;
        v[3] = A::ABS_RZ;
        v[4] = A::ABS_BRAKE;
        v[5] = A::ABS_GAS;
    }
    for (i, fallback) in [A::ABS_BRAKE, A::ABS_GAS].into_iter().enumerate() {
        if axis(d, v[i + 4]).is_none() && axis(d, fallback).is_some() {
            v[i + 4] = fallback;
        }
    }
    for (i, code) in c.codes.into_iter().enumerate() {
        if let Some(n) = code {
            v[i] = A(n)
        }
    }
    v
}
impl Sample {
    pub fn position(self, i: usize) -> Option<Vec2> {
        self.sticks[i]
    }
    fn read(d: &Controller, c: Config) -> Self {
        let mut r = Self::default();
        let codes = codes(d, c);
        for i in 0..2 {
            if let (Some(x), Some(y)) = (axis(d, codes[2 * i]), axis(d, codes[2 * i + 1])) {
                let raw = vec2(2. * x - 1., 2. * y - 1.);
                r.raw[i] = Some(raw);
                r.sticks[i] = Some(c.controls[i].stick(raw));
            }
            r.pressure[i] = axis(d, codes[4 + i]).or_else(|| {
                let k = 0x138 + i as u16;
                d.buttons
                    .contains(&KeyCode(k))
                    .then(|| u8::from(key(d, k)) as f32)
            });
            r.triggers[i] = r.pressure[i].map(|v| c.controls[2 + i].trigger(v));
        }
        r
    }
    pub fn neutral(d: &Controller, c: Config) -> bool {
        let r = Self::read(d, c);
        d.pressed.is_empty()
            && r.raw.iter().flatten().all(|v| v.length() < 0.18)
            && r.sticks.iter().flatten().all(|v| v.length() < 0.12)
            && r.triggers.iter().flatten().all(|v| *v < 0.04)
            && [A::ABS_HAT0X, A::ABS_HAT0Y]
                .iter()
                .all(|a| axis(d, *a).is_none_or(|x| (x - 0.5).abs() < 0.1))
    }
    pub fn update(&mut self, c: Config, d: &Controller) {
        let mut r = Self::read(d, c);
        for i in 0..2 {
            if let (Some(old), Some(v)) = (self.sticks[i], r.sticks[i])
                && v != Vec2::ZERO
                && v.length() < 1.
                && (old - v).length() <= c.controls[i].jitter
            {
                r.sticks[i] = Some(old)
            }
            if let (Some(old), Some(v)) = (self.triggers[i], r.triggers[i])
                && v > 0.
                && v < 1.
                && (old - v).abs() <= c.controls[i + 2].jitter
            {
                r.triggers[i] = Some(old)
            }
        }
        *self = r
    }
}
pub fn notice(ui: &mut Ui) {
    ui.colored_label(
        theme::accent(),
        tr(
            "Tylko podgląd · korekty nie zmieniają wejścia gry ani Steam Input.",
            "Preview only · adjustments leave game input and Steam Input unchanged.",
        ),
    );
}
#[derive(Default, Clone)]
pub struct Lab {
    history: [VecDeque<Vec2>; 2],
    config: Config,
    peaks: [[f32; 4]; 2],
    triggers: [f32; 2],
}
impl Lab {
    pub fn observe(&mut self, r: Sample, c: Config) {
        if c != self.config {
            *self = Self {
                config: c,
                ..Default::default()
            };
        }
        for i in 0..2 {
            if let (Some(raw), Some(v)) = (r.raw[i], r.sticks[i]) {
                let h = &mut self.history[i];
                if h.back() != Some(&v) {
                    if h.len() >= 160 {
                        h.pop_front();
                    }
                    h.push_back(v);
                }
                for (j, f) in [-raw.x, raw.x, -raw.y, raw.y].into_iter().enumerate() {
                    self.peaks[i][j] = self.peaks[i][j].max(f)
                }
            }
            if let Some(v) = r.pressure[i] {
                self.triggers[i] = self.triggers[i].max(v);
            }
        }
    }
    pub fn show(&self, ui: &mut Ui, d: &Controller, c: &mut Config, a: &Appearance) -> bool {
        let mut clear = false;
        let r = d.pad;
        ui.horizontal_wrapped(|ui| {
            ui.heading(tr("Test pełnego zakresu", "Full range test"));
            if ui
                .button(tr("Wyczyść pomiary", "Clear measurements"))
                .clicked()
            {
                clear = true;
            }
            if ui
                .button(tr("Przywróć ustawienia pada", "Reset pad settings"))
                .clicked()
            {
                *c = Config::default()
            }
        });
        ui.colored_label(
            color(18),
            tr(
                "Surowe wejście · obróć oba analogi i wciśnij triggery",
                "Raw input · rotate both sticks and press both triggers",
            ),
        );
        ui.colored_label(
            color(2),
            tr(
                "Po korektach · kolor akcentowy",
                "Adjusted input · accent color",
            ),
        );
        ui.columns(2, |cols| {
            for (i, u) in cols.iter_mut().enumerate() {
                let name = if i == 0 {
                    tr("Lewy analog", "Left stick")
                } else {
                    tr("Prawy analog", "Right stick")
                };
                u.strong(name);
                if let (Some(raw), Some(v)) = (r.raw[i], r.sticks[i]) {
                    let h = &self.history[i];
                    let w = u.available_width().clamp(60., 240.);
                    let (rect, _) = u.allocate_exact_size(Vec2::splat(w), egui::Sense::hover());
                    let p = u.painter();
                    let mid = rect.center();
                    let radius = w * 0.46;
                    p.circle_filled(mid, radius, color(21));
                    p.circle_stroke(mid, radius, (1., color(18)));
                    p.circle_filled(
                        mid,
                        radius * c.controls[i].inner,
                        color(19).gamma_multiply(0.35),
                    );
                    p.circle_stroke(mid, radius * (1. - c.controls[i].outer), (1., color(4)));
                    for t in [Vec2::X, Vec2::Y] {
                        p.line_segment([mid - t * radius, mid + t * radius], (1., color(4)));
                    }
                    p.add(egui::Shape::line(
                        h.iter().map(|v| mid + *v * radius).collect(),
                        (1.4, color(10).gamma_multiply(0.6)),
                    ));
                    p.circle_stroke(mid + raw * radius, 5., (2., color(18)));
                    p.circle_filled(mid + v * radius, 3., color(2));
                    if u.available_width() < 220. {
                        for (label, before, after) in [("X", raw.x, v.x), ("Y", raw.y, v.y)] {
                            u.label(
                                egui::RichText::new(format!("{label} {before:+.2} → {after:+.2}"))
                                    .monospace()
                                    .size(12.),
                            );
                        }
                    } else {
                        u.monospace(format!(
                            "{:+.2} {:+.2} → {:+.2} {:+.2}",
                            raw.x, raw.y, v.x, v.y
                        ));
                    }
                    let [l, r, t, b] = self.peaks[i].map(|v| (100. * v).round() as i32);
                    u.small(format!("←{l}% →{r}% ↑{t}% ↓{b}%"));
                } else {
                    u.label(tr("Brak pary osi", "No axis pair"));
                }
                if let Some(v) = r.pressure[i] {
                    let gap = if u.available_width() < 220. {
                        "\n"
                    } else {
                        "   "
                    };
                    u.monospace(format!(
                        "{}  {:.0}% → {:.0}%{gap}max {:.0}%",
                        if i == 0 { "LT" } else { "RT" },
                        100. * v,
                        100. * r.triggers[i].unwrap_or_default(),
                        100. * self.triggers[i]
                    ));
                }
            }
        });
        ui.collapsing(tr("Przypisanie osi pada", "Gamepad axis mapping"), |ui| {
            for (i, label) in ["LX", "LY", "RX", "RY", "LT", "RT"].iter().enumerate() {
                egui::ComboBox::from_id_salt(("axis", i))
                    .selected_text(format!("{} · {:?}", label, codes(d, *c)[i]))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut c.codes[i],
                            None,
                            tr("Automatycznie", "Automatic"),
                        );
                        for axis in &d.axes {
                            ui.selectable_value(
                                &mut c.codes[i],
                                Some(axis.code.0),
                                format!("{:?}", axis.code),
                            );
                        }
                    });
            }
        });
        for (i, label) in [
            tr("Lewy analog", "Left stick"),
            tr("Prawy analog", "Right stick"),
            tr("Lewy trigger", "Left trigger"),
            tr("Prawy trigger", "Right trigger"),
        ]
        .iter()
        .enumerate()
        {
            ui.push_id(i, |ui| {
                ui.collapsing(*label, |ui| {
                    let k = &mut c.controls[i];
                    if i < 2 {
                        ui.checkbox(
                            &mut k.compensate,
                            tr("Kompensuj dryf środka", "Compensate stick drift"),
                        );
                        if let Some(v) = r.raw[i]
                            && ui
                                .add_enabled(
                                    v.length() < 0.5,
                                    egui::Button::new(tr("Ustaw środek", "Set center")),
                                )
                                .clicked()
                        {
                            k.center = [v.x, v.y];
                            k.compensate = true;
                        }
                        ui.monospace(format!("X {:+.3}  Y {:+.3}", k.center[0], k.center[1]));
                        ui.checkbox(&mut k.invert[0], tr("Odwróć X", "Invert X"));
                        ui.checkbox(&mut k.invert[1], tr("Odwróć Y", "Invert Y"));
                    } else {
                        ui.checkbox(&mut k.invert[0], tr("Odwróć", "Invert"));
                        if let Some(v) = r.pressure[i - 2] {
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add_enabled(
                                        k.range[1] - v >= 0.05,
                                        egui::Button::new(tr("Ustaw minimum", "Set minimum")),
                                    )
                                    .clicked()
                                {
                                    k.range[0] = v;
                                }
                                if ui
                                    .add_enabled(
                                        v - k.range[0] >= 0.05,
                                        egui::Button::new(tr("Ustaw maksimum", "Set maximum")),
                                    )
                                    .clicked()
                                {
                                    k.range[1] = v;
                                }
                                ui.monospace(format!("{:.3} … {:.3}", k.range[0], k.range[1]));
                            });
                        }
                    }
                    ui.add(egui::Slider::new(&mut k.inner, 0.0..=0.45).text(if i < 2 {
                        tr("Strefa radialna", "Radial deadzone")
                    } else {
                        tr("Strefa spoczynku", "Rest deadzone")
                    }));
                    ui.add(
                        egui::Slider::new(&mut k.outer, 0.0..=0.45)
                            .text(tr("Strefa zewnętrzna", "Outer deadzone")),
                    );
                    ui.add(egui::Slider::new(&mut k.jitter, 0.0..=0.1).text("Anti-Jitter"));
                    ui.add(
                        egui::Slider::new(&mut k.gain, 0.25..=2.)
                            .text(tr("Czułość", "Sensitivity")),
                    );
                    ui.add(
                        egui::Slider::new(&mut k.curve, 0.25..=3.)
                            .text(tr("Wykładnik krzywej", "Curve exponent")),
                    );
                    if ui.button(tr("Domyślne", "Defaults")).clicked() {
                        *k = Control::default()
                    }
                })
            });
        }
        if !a.compact {
            ui.small(tr("Ustaw środek po zwolnieniu drążka. Dla triggerów zapisz oba krańce osobno.","Release the stick before setting center. Capture both trigger endpoints separately."));
        }
        clear
    }
}

pub fn panel(ui: &mut Ui, d: &Controller, a: &Appearance, k: usize) {
    configured_panel(ui, d, a, k, Config::default());
}
pub fn configured_panel(ui: &mut Ui, d: &Controller, a: &Appearance, k: usize, config: Config) {
    let r = d.pad;
    match k {
        0 => card(ui, |ui| {
            ui.vertical_centered(|ui| {
                vector::draw(ui, d, a, config);
            });
        }),
        1 => card(ui, |ui| {
            let ps = shell::Model::select(d, a.pad_model).sony();
            ui.columns(2, |cols| {
                for (i, u) in cols.iter_mut().enumerate() {
                    let label = if ps { ["L2", "R2"] } else { ["LT", "RT"] };
                    if let Some(v) = r.triggers[i] {
                        let mut text = label[i].to_owned();
                        if a.values {
                            if !a.filtered
                                && let Some(raw) = r.pressure[i]
                            {
                                text += &format!("  {:.0}% →", raw * 100.);
                            }
                            text += &format!("  {:.0}%", 100. * v);
                        }
                        u.strong(text);
                        theme::meter(u, v, false, color(17));
                    } else if !a.assigned {
                        u.weak(format!("{} —", label[i]));
                    }
                }
            });
        }),
        2 => crate::dashboard::buttons(ui, d, a),
        _ if a.values => card(ui, |ui| {
            for i in 0..2 {
                if let (Some(raw), Some(v)) = (r.raw[i], r.sticks[i]) {
                    ui.strong(if i == 0 {
                        tr("Lewy analog", "Left stick")
                    } else {
                        tr("Prawy analog", "Right stick")
                    });
                    if !a.filtered {
                        ui.monospace(localized!(
                            "Surowe   X {:+.3}  Y {:+.3}",
                            "Raw      X {:+.3}  Y {:+.3}",
                            raw.x,
                            raw.y
                        ));
                    }
                    ui.monospace(localized!(
                        "Korekta  X {:+.3}  Y {:+.3}",
                        "Adjusted X {:+.3}  Y {:+.3}",
                        v.x,
                        v.y
                    ));
                }
            }
        }),
        _ => {}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_retains_range_but_bounds_memory() {
        let mut lab = Lab::default();
        for n in 0..400 {
            let v = vec2(1. - n as f32 / 200., 0.);
            let mut r = Sample::default();
            r.raw[0] = Some(v);
            r.sticks[0] = Some(v);
            lab.observe(r, Config::default());
        }
        assert_eq!(lab.history[0].len(), 160);
        assert!(lab.history[1].is_empty());
        assert_eq!(lab.peaks[0][1], 1.);
    }
    #[test]
    fn radial_and_drift() {
        let k = Control {
            inner: 0.1,
            outer: 0.15,
            center: [0.1, 0.],
            invert: [true, false],
            ..Default::default()
        };
        assert_eq!(k.stick(vec2(0.13, 0.03)), Vec2::ZERO);
        assert_eq!(k.stick(vec2(1., 0.)), -Vec2::X);
        assert!((k.stick(vec2(1., 1.)).length() - 1.).abs() < 0.0001);
    }
    #[test]
    fn trigger_calibration() {
        let mut k = Control {
            range: [0.2, 0.8],
            ..Default::default()
        };
        assert_eq!(k.trigger(0.1), 0.);
        assert_eq!(k.trigger(0.9), 1.);
        assert!((k.trigger(0.5) - 0.5).abs() < 0.001);
        k.invert[0] = true;
        assert_eq!(k.trigger(0.1), 1.);
        k.range = [0.6, 0.6];
        assert!(!k.valid());
    }
}
