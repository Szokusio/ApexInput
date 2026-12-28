use crate::{
    customize::Appearance,
    theme::{accent, color, muted},
};
use eframe::egui::{self, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2, emath::Rot2, vec2};

/// Every moving detail uses the same center, radius and orientation as the rim.
struct Rotor {
    center: Pos2,
    radius: f32,
    turn: Rot2,
}

impl Rotor {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.center + self.turn * vec2(x, y) * self.radius
    }

    fn radial(&self, degrees: f32) -> Self {
        Self {
            turn: self.turn * Rot2::from_angle(degrees.to_radians()),
            ..*self
        }
    }

    fn spokes(&self, p: &Painter, style: usize) {
        let spokes: &[f32] = match style {
            0 => &[81., 180., 279.],
            1 => &[92., 180., 268.],
            2 => &[68., 112., 248., 292.],
            3 => &[60., 180., 300.],
            4 => &[72., 139., 221., 288.],
            _ => &[],
        };
        let metal = color(12);
        let rim = color(11);
        for &direction in spokes {
            let arm = self.radial(direction);
            let len = if style == 1 && direction == 180. {
                0.84
            } else {
                1.
            };
            let w = match style {
                2 => 0.1,
                3 => 0.085,
                _ => 0.14,
            };
            p.add(Shape::convex_polygon(
                vec![
                    arm.at(-w * 0.68, -len),
                    arm.at(w * 0.68, -len),
                    arm.at(w, -0.27),
                    arm.at(0., -0.09),
                    arm.at(-w, -0.27),
                ],
                metal,
                Stroke::NONE,
            ));
            if style == 3 {
                for s in [0.45, 0.61, 0.77] {
                    p.circle_filled(arm.at(0., -s), self.radius * 0.043, rim);
                }
            } else {
                p.line_segment(
                    [arm.at(0., -0.28), arm.at(0., -len * 0.87)],
                    (w * self.radius * 0.73, rim),
                );
            }
        }
    }

    fn rim(&self, p: &Painter, a: &Appearance, width: f32) {
        let metal = color(12);
        let rim = color(11);
        let top = if a.wheel == 2 { 0.59 } else { 1. };
        let paint = |stroke: Stroke| {
            if matches!(a.wheel, 1 | 2) {
                let points = (0..128)
                    .map(|i| {
                        let (y, x) = (i as f32 * std::f32::consts::TAU / 128.).sin_cos();
                        let round_square = |v: f32| v.signum() * v.abs().sqrt();
                        if a.wheel == 2 {
                            self.at(round_square(x) * 0.95, round_square(y) * top)
                        } else {
                            self.at(x, y.min(0.84))
                        }
                    })
                    .collect();
                p.add(Shape::closed_line(points, stroke));
            } else {
                p.circle_stroke(self.center, self.radius - stroke.width * 0.5, stroke);
            }
        };
        paint(Stroke::new(width, metal.lerp_to_gamma(rim, 0.25)));
        paint(Stroke::new((width - 2.).max(width * 0.64), rim));
        match a.wheel {
            0 | 1 | 4 => {
                for side in [-90., 90.] {
                    let points = (0..25)
                        .map(|i| self.radial(side + i as f32 * 2. - 24.).at(0., -1.))
                        .collect();
                    p.add(Shape::line(
                        points,
                        (width * 0.78, rim.lerp_to_gamma(metal, 0.24)),
                    ));
                }
            }
            2 => {
                for x in [-0.95, 0.95] {
                    p.line_segment([self.at(x, -0.36), self.at(x, 0.36)], (width * 1.35, rim));
                    p.line_segment(
                        [self.at(x, -0.32), self.at(x, 0.32)],
                        (width * 0.7, rim.lerp_to_gamma(metal, 0.22)),
                    );
                }
            }
            _ => {}
        }
        if a.marker {
            let half = width / self.radius * 0.5;
            p.line_segment(
                [self.at(0., -top - half), self.at(0., -top + half)],
                (width.max(3.).min(self.radius * 0.125), color(13)),
            );
        }
    }

    fn hub(&self, p: &Painter, style: usize, has_logo: bool) {
        if style == 5 {
            return;
        }
        let rim = color(11);
        let metal = color(12);
        let hub = self.radius * if style == 4 { 0.42 } else { 0.335 };
        p.circle(self.center, hub, rim, (self.radius * 0.035, metal));
        p.circle_filled(
            self.center,
            hub * 0.75,
            rim.lerp_to_gamma(egui::Color32::BLACK, 0.35),
        );
        if !has_logo {
            for i in 0..6 {
                p.circle_filled(
                    self.radial(i as f32 * 60.)
                        .at(0., -hub / self.radius * 0.81),
                    self.radius * 0.019,
                    metal,
                );
            }
            // Small inset chevron, visibly aligned with the twelve o'clock stripe.
            p.add(Shape::line(
                vec![
                    self.at(-0.115, 0.056),
                    self.at(0., -0.088),
                    self.at(0.115, 0.056),
                ],
                (self.radius * 0.044, color(13)),
            ));
        }
    }
}

pub fn wheel(ui: &mut Ui, angle: f32, a: &Appearance, logo: Option<&egui::TextureHandle>) {
    let size = ui.available_width().min(a.size as f32).max(1.);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    if size < 64. || !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter_at(rect);
    let center = rect.center();
    let width = (a.thickness as f32 * size / 176.).min(size * 0.135);
    let radius = if a.wheel == 2 {
        size * 0.417 - width * 0.55
    } else {
        size * 0.45 - width * 0.5
    };
    let rotor = Rotor {
        center,
        radius,
        turn: Rot2::from_angle(angle.to_radians()),
    };
    if a.wheel == 0 {
        // The stationary dial is independent of the rotation of the wheel.
        for i in 0..48 {
            let v = Rot2::from_angle(i as f32 * std::f32::consts::TAU / 48.) * vec2(0., -size);
            let tick = if i % 4 == 0 { 0.46 } else { 0.479 };
            let tint = if i == 0 {
                accent()
            } else {
                muted().gamma_multiply(if i % 4 == 0 { 0.88 } else { 0.42 })
            };
            p.line_segment(
                [center + v * tick, center + v * 0.49],
                (if i == 0 { 2. } else { 1. }, tint),
            );
        }
    }
    rotor.spokes(&p, a.wheel);
    rotor.rim(&p, a, width);
    rotor.hub(&p, a.wheel, logo.is_some());
    if let Some(texture) = logo {
        let sz = texture.resolution_vec2();
        let sz = sz / sz.max_elem() * radius * (a.logo_size as f32 / 100.);
        egui::Image::new(texture)
            .rotate(angle.to_radians(), Vec2::splat(0.5))
            .paint_at(ui, Rect::from_center_size(center, sz));
    }
}

#[test]
fn marker_starts_at_noon() {
    let rotor = Rotor {
        center: egui::pos2(127., 122.),
        radius: 37.,
        turn: Rot2::IDENTITY,
    };
    assert_eq!(rotor.at(0., -1.), rotor.center - Vec2::Y * rotor.radius);
    assert!(
        (rotor.radial(90.).at(0., -1.) - rotor.center - Vec2::X * rotor.radius).length() < 0.0001
    );
    for angle in [-450., -135., 135., 450.] {
        assert_eq!(rotor.radial(angle).at(0., 0.), rotor.center);
    }
}
