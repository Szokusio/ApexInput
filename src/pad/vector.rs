//! Native controller renderer. No inference from the drawn shape changes the
//! device's evdev mapping. Every moving part reads the last worker snapshot.
use super::{
    A, Config, KeyCode, axis, key,
    shell::{Model, mirror},
};
use crate::{customize::Appearance, devices::Kind, input::Controller, theme::color};
use eframe::egui::{
    self, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2,
};

pub(super) struct Canvas<'a> {
    pub(super) p: Painter,
    pub(super) s: f32,
    pub(super) style: usize,
    origin: Pos2,
    id: egui::Id,
    show_labels: bool,
    animate: bool,
    device: &'a Controller,
    model: Model,
}

fn ink(background: Color32) -> Color32 {
    if background.intensity() > 0.53 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

pub(super) fn face_codes(kind: Kind) -> [u16; 4] {
    if kind == Kind::Xbox {
        [0x130, 0x131, 0x133, 0x134]
    } else {
        [0x130, 0x131, 0x134, 0x133]
    }
}

pub(super) fn hat(d: &Controller, i: usize) -> Option<bool> {
    let code = 0x220 + i as u16;
    let v = axis(d, if i < 2 { A::ABS_HAT0Y } else { A::ABS_HAT0X });
    (v.is_some() || d.buttons.contains(&KeyCode(code))).then(|| {
        key(d, code)
            || v.is_some_and(|x| {
                if i.is_multiple_of(2) {
                    x < 0.25
                } else {
                    x > 0.75
                }
            })
    })
}

impl Canvas<'_> {
    pub(super) fn at(&self, v: Pos2) -> Pos2 {
        self.origin + v.to_vec2() * self.s
    }
    pub(super) fn stroke(&self, w: f32, col: Color32) -> Stroke {
        Stroke::new((self.s * w).max(0.65), col)
    }
    fn text(&self, point: Pos2, label: &str, size: f32, bg: Color32) {
        if self.show_labels {
            self.p.text(
                self.at(point),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional((size * self.s).max(6.)),
                ink(bg),
            );
        }
    }
    fn rect(&self, center: Pos2, size: Vec2, r: f32, fill: Color32) -> Rect {
        let rect = Rect::from_center_size(self.at(center), size * self.s);
        self.p.rect_filled(rect, (r * self.s).round() as u8, fill);
        rect
    }
    fn path(&self, points: &[Pos2], width: f32, col: Color32) {
        self.p.add(Shape::line(
            points.iter().map(|&v| self.at(v)).collect(),
            self.stroke(width, col),
        ));
    }
    fn circle(&self, center: Pos2, r: f32, fill: Color32) {
        self.p.circle_filled(self.at(center), r * self.s, fill);
    }
    fn ring(&self, center: Pos2, r: f32, width: f32, col: Color32) {
        self.p
            .circle_stroke(self.at(center), r * self.s, self.stroke(width, col));
    }
    fn exists(&self, code: u16) -> bool {
        self.device.buttons.contains(&KeyCode(code))
    }
    // Highlight immediately. Only the release fades, never the stick motion.
    fn highlight(&self, code: u16, down: bool, off: Color32) -> Color32 {
        let level = if self.animate {
            let fade = self
                .p
                .ctx()
                .animate_bool_with_time(self.id.with(code), down, 0.07);
            if down { 1. } else { fade }
        } else {
            u8::from(down) as f32
        };
        off.lerp_to_gamma(color(17), level)
    }
    fn button(&self, code: u16) -> Color32 {
        self.highlight(code, key(self.device, code), color(16))
    }

    fn shoulder(&self, i: usize, x: f32) {
        let ps = self.model.sony();
        if let Some(value) = self.device.pad.triggers[i] {
            let progress = value.clamp(0., 1.);
            let center = pos2(x, 16.);
            let base = self.rect(center, vec2(88., 24.), 10., color(16));
            let x0 = base.left() + base.width() * 0.10;
            let x1 = base.right() - base.width() * 0.10;
            let y = base.bottom() - 4. * self.s;
            self.p.hline(x0..=x1, y, self.stroke(2., color(14)));
            if progress > 0. {
                self.p.hline(
                    x0..=x0 + (x1 - x0) * progress,
                    y,
                    self.stroke(3., color(17)),
                );
            }
            self.text(
                pos2(x, 13.),
                if ps { ["L2", "R2"][i] } else { ["LT", "RT"][i] },
                13.,
                color(16),
            );
        }
        let code = 0x136 + i as u16;
        if self.exists(code) {
            let base = self.button(code);
            self.rect(pos2(x, 49.), vec2(97., 34.), 15., base);
            self.text(
                pos2(x, 42.),
                if ps { ["L1", "R1"][i] } else { ["LB", "RB"][i] },
                13.,
                base,
            );
        }
    }

    fn face(&self, center: Pos2) {
        let codes = face_codes(self.device.info.kind);
        if self.model == Model::Ds4 {
            self.circle(center, 59., color(14).lerp_to_gamma(color(16), 0.38));
            self.ring(center, 59., 1.4, color(15));
        }
        let directions = [Vec2::Y, Vec2::X, -Vec2::X, -Vec2::Y];
        for (i, code) in codes.into_iter().enumerate() {
            if !self.exists(code) {
                continue;
            }
            let point = center + directions[i] * 36.;
            let bg = self.button(code);
            self.circle(point, 18., bg);
            self.ring(point, 18., 1.5, color(15).gamma_multiply(0.78));
            if !self.show_labels {
                continue;
            }
            if self.model.sony() {
                let col = ink(bg);
                let pt = |dx, dy| point + vec2(dx, dy) * 7.;
                match i {
                    0 => {
                        for d in [-1., 1.] {
                            self.path(&[pt(-d, -1.), pt(d, 1.)], 2.2, col);
                        }
                    }
                    1 => self.ring(point, 8.5, 2.1, col),
                    2 => self.path(
                        &[
                            pt(-1., -1.),
                            pt(-1., 1.),
                            pt(1., 1.),
                            pt(1., -1.),
                            pt(-1., -1.),
                        ],
                        2.1,
                        col,
                    ),
                    _ => self.path(
                        &[pt(0., -1.25), pt(1.25, 0.9), pt(-1.25, 0.9), pt(0., -1.25)],
                        2.1,
                        col,
                    ),
                }
            } else if self.model.xbox() {
                self.text(point, ["A", "B", "X", "Y"][i], 17., bg);
            } else if let Some(n) = self.device.buttons.iter().position(|k| k.0 == code) {
                self.text(point, &(n + 1).to_string(), 16., bg);
            }
        }
    }

    fn dpad(&self, center: Pos2) {
        let states = [0, 1, 2, 3].map(|i| hat(self.device, i));
        if states.iter().all(Option::is_none) {
            return;
        }
        let sony = self.model.sony();
        let base = color(14).lerp_to_gamma(color(16), 0.5);
        if self.model == Model::Series {
            let points = (0..8)
                .map(|k| {
                    let a = std::f32::consts::FRAC_PI_4 * (k as f32 + 0.5);
                    self.at(center + Vec2::angled(a) * 46.)
                })
                .collect();
            self.p.add(Shape::convex_polygon(
                points,
                base,
                self.stroke(1.5, color(15)),
            ));
        } else if self.model != Model::One {
            let r = if self.model.xbox() { 43. } else { 59. };
            self.circle(center, r, base);
            self.ring(center, r, 1.4, color(15).gamma_multiply(0.65));
        }
        let radius = if self.model.xbox() { 34. } else { 42. };
        if !sony {
            self.rect(center, Vec2::splat(22.), 0., color(16));
        }
        for (i, v) in [-Vec2::Y, Vec2::Y, -Vec2::X, Vec2::X]
            .into_iter()
            .enumerate()
        {
            let Some(down) = states[i] else { continue };
            let bg = self.highlight(0x220 + i as u16, down, color(16));
            let pt = |x, y| center + v.rot90() * x + v * y;
            let inner = if sony { 16. } else { 10. };
            let width = if sony { 13. } else { 11. };
            let points = [
                pt(0., if sony { 4. } else { 9. }),
                pt(-width, inner),
                pt(-width, radius - 3.),
                pt(3. - width, radius),
                pt(width - 3., radius),
                pt(width, radius - 3.),
                pt(width, inner),
            ];
            self.p.add(Shape::convex_polygon(
                points.map(|v| self.at(v)).to_vec(),
                bg,
                Stroke::NONE,
            ));
            if self.show_labels {
                self.path(
                    &[
                        pt(-5., radius - 13.),
                        pt(0., radius - 8.),
                        pt(5., radius - 13.),
                    ],
                    1.9,
                    ink(bg),
                );
            }
        }
    }

    fn stick(&self, i: usize, base: Pos2, cfg: Config) {
        let Some(v) = self.device.pad.position(i) else {
            return;
        };
        let code = 0x13d + i as u16;
        let down = key(self.device, code);
        let cap = base + v * 19.;
        let face = self.highlight(code, down, color(15));
        self.circle(base, 44., color(16));
        self.ring(base, 44., 1.8, color(15));
        self.circle(cap, 23., face);
        self.ring(cap, 18.5, 1.5, color(16).gamma_multiply(0.6));
        let k = cfg.controls[i];
        // Inner and outer radii are drawn in the fixed socket frame, so
        // changing the deadzone cannot move the control's origin.
        for (zone, r) in [(k.inner, k.inner), (k.outer, 1. - k.outer)] {
            if zone > 0. {
                let tone = if self.show_labels && ((base - cap).length() - 42. * r).abs() < 11. {
                    color(19).gamma_multiply(0.56)
                } else {
                    color(19)
                };
                self.ring(base, 42. * r, 1.7, tone);
            }
        }
        if self.exists(code) {
            self.text(
                cap,
                if self.model.sony() {
                    ["L3", "R3"][i]
                } else {
                    ["LS", "RS"][i]
                },
                14.,
                face,
            );
        }
    }

    fn menu(&self, left: Pos2, home_y: f32) {
        for (i, pt) in [left, mirror(left)].into_iter().enumerate() {
            let code = 0x13a + i as u16;
            if !self.exists(code) {
                continue;
            }
            let base = self.button(code);
            if self.model.sony() {
                self.rect(pt, vec2(17., 29.), 8., base);
            } else if self.model == Model::X360 {
                self.rect(pt, vec2(36., 21.), 10., base);
            } else {
                self.circle(pt, 14., base);
            }
            if self.show_labels {
                let col = ink(base);
                let w = if self.model.sony() { 4. } else { 6. };
                if i == 1 {
                    for y in [-4., 0., 4.] {
                        self.path(&[pt + vec2(-w, y), pt + vec2(w, y)], 1.8, col);
                    }
                } else {
                    self.path(
                        &[pt + vec2(0., -5.), pt + vec2(-w, 0.), pt + vec2(0., 5.)],
                        2.,
                        col,
                    );
                    self.path(&[pt + vec2(-w, 0.), pt + vec2(w, 0.)], 2., col);
                }
            }
        }
        if self.exists(0x13c) {
            let center = pos2(280., home_y);
            let r = match self.model {
                Model::X360 => 29.,
                Model::One | Model::Series => 19.,
                _ => 16.,
            };
            let base = self.button(0x13c);
            self.circle(center, r, base);
            self.ring(center, r, 1.5, color(15));
            if self.model == Model::X360 {
                self.ring(center, r - 5., 2., color(15));
            }
            if self.model.sony() {
                self.text(center, "PS", 13., base);
            } else if self.show_labels {
                self.path(
                    &[
                        vec2(-8., 0.),
                        vec2(0., -7.),
                        vec2(8., 0.),
                        vec2(6., 0.),
                        vec2(6., 6.),
                        vec2(-6., 6.),
                        vec2(-6., 0.),
                        vec2(-8., 0.),
                    ]
                    .map(|v| center + v),
                    1.7,
                    ink(base),
                );
            }
        }
    }

    fn touchpad(&self) {
        let info = &self.device.info;
        let contact = if info.touch { info.contact } else { None };
        let down = contact.is_some_and(|c| c.down);
        let center = pos2(280., if self.model == Model::Ds4 { 110. } else { 106. });
        let width = if self.model == Model::Ds4 { 146. } else { 158. };
        let bg = self.highlight(0x14a, down, color(16));
        self.rect(center, vec2(width, 86.), 14., bg);
        if self.style != 2 && info.touch {
            for i in 0..15 {
                for j in 0..8 {
                    self.circle(
                        center + vec2(i as f32 - 7., j as f32 - 3.5) * 8.5,
                        0.85,
                        color(15).gamma_multiply(0.5),
                    );
                }
            }
        }
        if let Some([x, y]) = contact.and_then(|c| c.xy) {
            let point = center + vec2((x - 0.5) * (width - 22.), (y - 0.5) * 64.);
            self.circle(point, 6., if down { ink(bg) } else { color(17) });
            self.ring(point, 9., 1.5, ink(bg));
        }
    }
}

pub(super) fn draw(ui: &mut Ui, d: &Controller, a: &Appearance, cfg: Config) {
    let model = Model::select(d, a.pad_model);
    let layout = model.layout();
    let w = ui.available_width().min(a.pad_size as f32).max(1.);
    let s = w / 560.;
    let (rect, response) = ui.allocate_exact_size(vec2(w, layout.height * s), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let c = Canvas {
        p: ui.painter_at(rect),
        s,
        style: a.pad,
        origin: rect.min,
        id: response.id.with(&d.identity),
        show_labels: a.labels,
        animate: a.animations && a.highlight,
        device: d,
        model,
    };
    c.shoulder(0, layout.shoulder);
    c.shoulder(1, 560. - layout.shoulder);
    layout.shell(&c, model);
    c.menu(layout.menu, layout.home_y);
    if model.sony() {
        c.touchpad();
    }
    c.face(mirror(layout.face));
    let (left_stick, hat) = if model.xbox() {
        (layout.face, layout.stick)
    } else {
        (layout.stick, layout.face)
    };
    c.dpad(hat);
    c.stick(0, left_stick, cfg);
    c.stick(1, mirror(layout.stick), cfg);
}
