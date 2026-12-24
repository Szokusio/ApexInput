//! Read-only gamepad signal path. Each hardware sample is processed once in the worker.
use crate::{
    customize::Appearance,
    devices::Kind,
    i18n::tr,
    input::Controller,
    theme::{self, card, color},
};
use eframe::egui::{self, Color32, Ui, Vec2, vec2};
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
                    u.monospace(format!(
                        "{:+.2} {:+.2} → {:+.2} {:+.2}",
                        raw.x, raw.y, v.x, v.y
                    ));
                    let [l, r, t, b] = self.peaks[i].map(|v| (100. * v).round() as i32);
                    u.small(format!("←{l}% →{r}% ↑{t}% ↓{b}%"));
                } else {
                    u.label(tr("Brak pary osi", "No axis pair"));
                }
                if let Some(v) = r.pressure[i] {
                    u.monospace(format!(
                        "{}  {:.0}% → {:.0}%   max {:.0}%",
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
    let ps = d.info.kind == Kind::PlayStation;
    let r = d.pad;
    match k {
        0 => card(ui, |ui| {
            ui.vertical_centered(|ui| {
                if !a.photos || !crate::pad_photo::draw(ui, d, a, r.triggers) {
                    draw(ui, d, a);
                }
            });
        }),
        1 => card(ui, |ui| {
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
fn draw(ui: &mut Ui, d: &Controller, a: &Appearance) {
    let ps = d.info.kind == Kind::PlayStation;
    let xbox = d.info.kind == Kind::Xbox;
    let w = ui.available_width().min(a.pad_size as f32).max(1.);
    let s = w / 520.;
    let (rect, _) = ui.allocate_exact_size(vec2(w, 296. * s), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let at = |x, y| rect.min + vec2(x, y) * s;
    let body = color(14);
    let cap = color(15);
    let button = color(16);
    let on = color(17);
    let ink = |c: Color32| {
        if c.intensity() > 0.6 {
            Color32::BLACK
        } else {
            Color32::WHITE
        }
    };
    let text = |x, y, t: &str, bg| {
        if a.labels {
            p.text(
                at(x, y),
                egui::Align2::CENTER_CENTER,
                t,
                egui::FontId::proportional((12. * s).max(7.)),
                ink(bg),
            );
        }
    };
    let active = |code: u16, down: bool| {
        if a.animations && a.highlight {
            button.lerp_to_gamma(
                on,
                ui.ctx()
                    .animate_bool_with_time(ui.scope_id().with(("pressed", code)), down, 0.07),
            )
        } else if down {
            on
        } else {
            button
        }
    };
    let plate = |x, y, w, h, c| {
        p.rect_filled(
            egui::Rect::from_center_size(at(x, y), vec2(w, h) * s),
            (s * h * 0.28) as u8,
            c,
        );
    };
    let minimal = a.pad == 2;
    let modern = a.pad == 1;
    for i in 0..2 {
        let sign = if i == 0 { -1. } else { 1. };
        let x = 260. + sign * 144.;
        if !minimal {
            let b = at(x, 120.);
            let end = at(260. + sign * 188., 232.);
            p.line_segment([b, end], (101. * s, body));
            p.circle_filled(b, 84. * s, body);
            p.line_segment([at(x, 124.), at(260. + sign * 178., 220.)], (80. * s, body));
            if modern {
                p.line_segment(
                    [at(x + sign * 52., 150.), at(x + sign * 76., 219.)],
                    (4. * s, on),
                );
            }
        }
    }
    if !minimal {
        plate(260., 121., 315., 161., body);
        if modern {
            plate(260., 48., 114., 4., on);
        }
    }
    for i in 0..2 {
        let x = if i == 0 { 116. } else { 404. };
        let shoulder = 0x136 + i as u16;
        if d.buttons.contains(&KeyCode(shoulder)) {
            let c = active(shoulder, key(d, shoulder));
            plate(x, 42., 84., 19., c);
            text(
                x,
                42.,
                if ps { ["L1", "R1"][i] } else { ["LB", "RB"][i] },
                c,
            );
        }
        if let Some(v) = d.pad.triggers[i] {
            plate(x, 17., 69., 19., button);
            plate(x - 34.5 * (1. - v), 17., 69. * v, 19., on);
            text(
                x,
                17.,
                if ps { ["L2", "R2"][i] } else { ["LT", "RT"][i] },
                button,
            );
        }
    }
    if ps && d.info.touch {
        plate(
            260.,
            86.,
            112.,
            62.,
            if d.info.contact.is_some_and(|c| c.down) {
                on
            } else {
                button
            },
        );
        for i in 0..9 {
            for j in 0..4 {
                p.circle_filled(at(212. + 12. * i as f32, 67. + 12. * j as f32), s, cap);
            }
        }
    }
    if let Some([x, y]) = d.info.contact.and_then(|c| c.xy) {
        p.circle_filled(at(209. + 102. * x, 60. + 52. * y), 5. * s, on);
    }
    let face = ["A", "B", "X", "Y"];
    for (i, (x, y, code)) in [
        (404., 158., 0x130),
        (442., 120., 0x131),
        (366., 120., if xbox { 0x133 } else { 0x134 }),
        (404., 82., if xbox { 0x134 } else { 0x133 }),
    ]
    .into_iter()
    .enumerate()
    {
        if !d.buttons.contains(&KeyCode(code)) {
            continue;
        }
        let c = active(code, key(d, code));
        p.circle_filled(at(x, y), 16. * s, c);
        p.circle_stroke(
            at(x, y),
            16. * s,
            (
                1.5 * s,
                if ps {
                    [
                        Color32::LIGHT_BLUE,
                        Color32::LIGHT_RED,
                        Color32::LIGHT_GRAY,
                        Color32::LIGHT_GREEN,
                    ][i]
                } else {
                    cap
                },
            ),
        );
        let label = if xbox {
            face[i].to_owned()
        } else {
            format!(
                "{}",
                1 + d.buttons.iter().position(|k| k.0 == code).unwrap_or(i)
            )
        };
        if ps && a.labels {
            let ring = |dx: f32, dy: f32| at(x + dx * 6., y + dy * 6.);
            let stroke = egui::Stroke::new(s * 1.6, ink(c));
            match i {
                0 => {
                    for v in [-1., 1.] {
                        p.line_segment([ring(-1., v), ring(1., -v)], stroke);
                    }
                }
                1 => {
                    p.circle_stroke(at(x, y), 6. * s, stroke);
                }
                2 => {
                    p.add(egui::Shape::closed_line(
                        vec![ring(-1., -1.), ring(1., -1.), ring(1., 1.), ring(-1., 1.)],
                        stroke,
                    ));
                }
                _ => {
                    p.add(egui::Shape::closed_line(
                        vec![ring(0., -1.1), ring(1., 0.9), ring(-1., 0.9)],
                        stroke,
                    ));
                }
            }
        } else {
            text(x, y, &label, c);
        }
    }
    let (dx, dy) = if xbox { (194., 180.) } else { (116., 120.) };
    for (i, (x, y, t)) in [
        (0., -22., "↑"),
        (0., 22., "↓"),
        (-22., 0., "←"),
        (22., 0., "→"),
    ]
    .into_iter()
    .enumerate()
    {
        let code = 0x220 + i as u16;
        let axis = axis(d, if i < 2 { A::ABS_HAT0Y } else { A::ABS_HAT0X });
        if axis.is_none() && !d.buttons.contains(&KeyCode(code)) {
            continue;
        }
        let down =
            key(d, code) || axis.is_some_and(|v| if i % 2 == 0 { v < 0.25 } else { v > 0.75 });
        let c = active(code, down);
        plate(dx + x, dy + y, 23., 23., c);
        text(dx + x, dy + y, t, c);
    }
    for (i, (x, y)) in [if xbox { (116., 120.) } else { (194., 180.) }, (326., 180.)]
        .into_iter()
        .enumerate()
    {
        let Some(v) = d.pad.sticks[i] else { continue };
        let code = 0x13d + i as u16;
        p.circle_filled(at(x, y), 39. * s, button);
        p.circle_stroke(at(x, y), 39. * s, (2. * s, cap));
        let pt = at(x, y) + v * 16. * s;
        let c = if key(d, code) { on } else { cap };
        p.circle_filled(pt, 23. * s, c);
        p.circle_stroke(pt, 18. * s, (1.5 * s, button));
        if d.buttons.contains(&KeyCode(code)) {
            text(
                x + v.x * 16.,
                y + v.y * 16.,
                if ps { ["L3", "R3"][i] } else { ["LS", "RS"][i] },
                c,
            );
        }
    }
    for (i, keycode) in d
        .buttons
        .iter()
        .filter(|k| !matches!(k.0,0x130|0x131|0x133|0x134|0x136..=0x13e|0x220..=0x223))
        .take(8)
        .enumerate()
    {
        let x = 260. + (i as f32 - 3.5) * 32.;
        let c = active(keycode.0, key(d, keycode.0));
        plate(x, 249., 29., 20., c);
        text(x, 249., &format!("+{}", i + 1), c);
    }
    let names = if ps && d.ids == "054c:0268" {
        ["Select", "Start", "PS"]
    } else if ps {
        [
            if d.ids == "054c:05c4" || d.ids == "054c:09cc" {
                "Share"
            } else {
                "Create"
            },
            "Options",
            "PS",
        ]
    } else {
        ["View", "Menu", "Xbox"]
    };
    for (i, (x, y)) in [(173., 75.), (347., 75.), (260., 154.)]
        .into_iter()
        .enumerate()
    {
        let code = 0x13a + i as u16;
        if !d.buttons.contains(&KeyCode(code)) {
            continue;
        }
        let c = active(code, key(d, code));
        plate(x, y, 54., 22., c);
        text(
            x,
            y,
            if xbox || ps {
                names[i]
            } else {
                ["Select", "Start", "Home"][i]
            },
            c,
        );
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
