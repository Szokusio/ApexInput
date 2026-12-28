//! Front elevations in one coordinate system. Each outline runs from the top
//! centre, around the left grip and back to the middle of the bridge.
use super::vector::Canvas;
use crate::{input::Controller, theme::color};
use eframe::egui::{self, Mesh, Pos2, Shape, pos2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Model {
    Ds4,
    DualSense,
    X360,
    One,
    Series,
    Universal,
}

// Control, control, end. The right grip is mirrored at x = 280.
type Cubic = [i16; 6];
pub(super) struct Layout {
    top: i16,
    outline: &'static [Cubic],
    seam_start: [i16; 2],
    seam: &'static [Cubic],
    pub(super) face: Pos2,
    pub(super) stick: Pos2,
    pub(super) menu: Pos2,
    pub(super) home_y: f32,
    pub(super) shoulder: f32,
    pub(super) height: f32,
}

impl Model {
    pub(super) fn select(d: &Controller, manual: usize) -> Self {
        match manual {
            1 => Self::Ds4,
            2 => Self::DualSense,
            3 => Self::X360,
            4 => Self::One,
            5 => Self::Series,
            6 => Self::Universal,
            // devices::inspect already resolves VID/PID into info.model.
            _ => match d.info.model.as_str() {
                "DualShock 4" => Self::Ds4,
                "DualSense PS5" | "DualSense Edge" => Self::DualSense,
                "Xbox 360 Controller" => Self::X360,
                "Xbox One Controller" | "Xbox Elite Controller" => Self::One,
                "Xbox Series X/S Controller" => Self::Series,
                _ => {
                    let name = d.name.to_ascii_lowercase();
                    if name.contains("dualshock 4") || name.contains("dualshock4") {
                        Self::Ds4
                    } else if name.contains("dualsense") {
                        Self::DualSense
                    } else if name.contains("xbox 360") {
                        Self::X360
                    } else if name.contains("xbox one") {
                        Self::One
                    } else if name.contains("xbox series") {
                        Self::Series
                    } else {
                        Self::Universal
                    }
                }
            },
        }
    }

    pub(super) fn sony(self) -> bool {
        matches!(self, Self::Ds4 | Self::DualSense)
    }

    pub(super) fn xbox(self) -> bool {
        matches!(self, Self::X360 | Self::One | Self::Series)
    }

    pub(super) fn layout(self) -> Layout {
        match self {
            Self::Ds4 => Layout {
                top: 65,
                outline: &[
                    [218, 65, 185, 71, 154, 60],
                    [102, 39, 62, 70, 47, 123],
                    [28, 187, 10, 248, 13, 290],
                    [16, 337, 66, 358, 101, 314],
                    [116, 295, 126, 258, 143, 239],
                    [172, 271, 207, 258, 232, 241],
                    [246, 235, 260, 235, 280, 235],
                ],
                seam_start: [17, 274],
                seam: &[[27, 224, 53, 203, 87, 201], [123, 198, 144, 211, 149, 232]],
                face: pos2(112., 133.),
                stick: pos2(193., 207.),
                menu: pos2(182., 95.),
                home_y: 202.,
                shoulder: 124.,
                height: 346.,
            },
            Self::DualSense => Layout {
                top: 54,
                outline: &[
                    [212, 54, 166, 57, 127, 55],
                    [91, 52, 73, 69, 54, 111],
                    [23, 178, 7, 237, 11, 307],
                    [12, 340, 42, 359, 69, 361],
                    [92, 361, 102, 290, 143, 259],
                    [160, 247, 215, 254, 280, 254],
                ],
                seam_start: [69, 360],
                seam: &[[136, 157, 166, 231, 189, 145], [194, 127, 195, 99, 198, 55]],
                face: pos2(114., 132.),
                stick: pos2(196., 203.),
                menu: pos2(178., 88.),
                home_y: 197.,
                shoulder: 126.,
                height: 371.,
            },
            Self::X360 => Layout {
                top: 67,
                outline: &[
                    [214, 67, 196, 39, 119, 56],
                    [69, 67, 42, 124, 25, 197],
                    [10, 266, 5, 335, 46, 345],
                    [81, 354, 96, 304, 131, 277],
                    [165, 250, 232, 258, 280, 258],
                ],
                seam_start: [49, 148],
                seam: &[[28, 260, 94, 215, 119, 283]],
                face: pos2(117., 139.),
                stick: pos2(196., 200.),
                menu: pos2(208., 132.),
                home_y: 130.,
                shoulder: 135.,
                height: 357.,
            },
            Self::One => Layout {
                top: 57,
                outline: &[
                    [218, 57, 196, 57, 147, 53],
                    [83, 46, 64, 87, 43, 149],
                    [19, 229, 10, 270, 17, 319],
                    [22, 353, 56, 368, 81, 335],
                    [113, 294, 120, 262, 154, 262],
                    [210, 262, 247, 262, 280, 262],
                ],
                seam_start: [75, 333],
                seam: &[[86, 265, 87, 255, 124, 224], [140, 209, 149, 189, 154, 180]],
                face: pos2(122., 140.),
                stick: pos2(202., 205.),
                menu: pos2(239., 145.),
                home_y: 90.,
                shoulder: 133.,
                height: 364.,
            },
            Self::Series => Layout {
                top: 58,
                outline: &[
                    [221, 58, 191, 55, 146, 54],
                    [89, 52, 64, 87, 43, 151],
                    [17, 233, 11, 282, 20, 317],
                    [29, 352, 62, 355, 88, 323],
                    [112, 292, 125, 259, 149, 259],
                    [196, 259, 234, 257, 280, 257],
                ],
                seam_start: [70, 336],
                seam: &[
                    [95, 268, 114, 252, 131, 230],
                    [139, 217, 144, 190, 154, 176],
                ],
                face: pos2(121., 137.),
                stick: pos2(201., 201.),
                menu: pos2(237., 138.),
                home_y: 92.,
                shoulder: 132.,
                height: 355.,
            },
            Self::Universal => Layout {
                top: 62,
                outline: &[
                    [221, 62, 181, 62, 124, 62],
                    [47, 62, 26, 132, 21, 187],
                    [16, 238, 17, 297, 53, 310],
                    [93, 325, 117, 263, 140, 254],
                    [161, 246, 244, 250, 280, 250],
                ],
                seam_start: [28, 197],
                seam: &[[57, 231, 96, 226, 137, 252]],
                face: pos2(105., 141.),
                stick: pos2(198., 201.),
                menu: pos2(231., 131.),
                home_y: 96.,
                shoulder: 114.,
                height: 325.,
            },
        }
    }
}

pub(super) fn mirror(v: Pos2) -> Pos2 {
    pos2(560. - v.x, v.y)
}

fn curve(start: [i16; 2], segments: &[Cubic]) -> Vec<Pos2> {
    let point = |x: i16, y: i16| pos2(x as f32, y as f32);
    let mut a = point(start[0], start[1]);
    let mut path = Vec::with_capacity(segments.len() * 16 + 1);
    path.push(a);
    for &[bx, by, cx, cy, dx, dy] in segments {
        let b = point(bx, by);
        let c = point(cx, cy);
        let d = point(dx, dy);
        for i in 1..=16 {
            let t = i as f32 / 16.;
            let u = 1. - t;
            path.push(
                (a.to_vec2() * u.powi(3)
                    + b.to_vec2() * (3. * t * u * u)
                    + c.to_vec2() * (3. * t * t * u)
                    + d.to_vec2() * t.powi(3))
                .to_pos2(),
            );
        }
        a = d;
    }
    path
}

impl Layout {
    pub(super) fn shell(&self, c: &Canvas, model: Model) {
        let half = curve([280, self.top], self.outline);
        let seam = curve(self.seam_start, self.seam);
        let base = color(14);
        let border = base.lerp_to_gamma(color(15), 0.75);
        // Each grip can be tessellated independently as a triangle fan.
        // Fill to the shared midline, stroke the outer contour only.
        let mut mesh = Mesh::default();
        for left in [true, false] {
            let xform = |pt| c.at(if left { pt } else { mirror(pt) });
            let center = mesh.vertices.len() as u32;
            mesh.colored_vertex(xform(pos2(116., 142.)), base);
            for (i, &v) in half.iter().enumerate() {
                mesh.colored_vertex(xform(v), base);
                if i > 0 {
                    let n = center + i as u32;
                    mesh.add_triangle(center, n, n + 1);
                }
            }
            mesh.add_triangle(center, center + half.len() as u32, center + 1);
        }
        c.p.add(mesh);
        let edge = half.iter().copied().chain(
            half.iter()
                .rev()
                .skip(1)
                .take(half.len() - 2)
                .copied()
                .map(mirror),
        );
        let outline = Shape::closed_line(edge.map(|v| c.at(v)).collect(), c.stroke(1.7, border));
        if c.style == 2 {
            c.p.add(outline);
            return;
        }
        let detail = base.lerp_to_gamma(color(16), 0.7);
        let accent = if c.style == 1 {
            color(17)
        } else if model == Model::DualSense {
            color(15)
        } else {
            border
        };
        for left in [true, false] {
            let xform = |pt| c.at(if left { pt } else { mirror(pt) });
            if model == Model::DualSense {
                // Wrap the contrasting wing from its upper shoulder to the
                // tip of the grip. The inner edge follows the seam exactly.
                let side = curve(
                    [198, 55],
                    &[
                        [174, 55, 142, 56, 127, 55],
                        self.outline[1],
                        self.outline[2],
                        self.outline[3],
                    ],
                );
                let mut wing = Mesh::default();
                let fill = base.lerp_to_gamma(color(15), 0.50);
                wing.colored_vertex(xform(pos2(98., 145.)), fill);
                for (i, &v) in side.iter().chain(&seam).enumerate() {
                    wing.colored_vertex(xform(v), fill);
                    if i > 0 {
                        wing.add_triangle(0, i as u32, i as u32 + 1);
                    }
                }
                c.p.add(wing);
            }
            c.p.add(Shape::line(
                seam.iter().copied().map(xform).collect(),
                c.stroke(if model == Model::DualSense { 4. } else { 2. }, accent),
            ));
            if model == Model::Series {
                for col in 0..6 {
                    for row in 0..8 {
                        let y = row as f32 * 6.;
                        let pt = pos2(
                            47. + col as f32 * 6. - y * 0.25,
                            242. + y + col as f32 * 1.5,
                        );
                        c.p.circle_filled(xform(pt), c.s * 1.2, detail);
                    }
                }
            }
        }
        c.p.add(outline);
        match model {
            Model::One => {
                let v = [
                    pos2(149., 55.),
                    pos2(411., 55.),
                    pos2(349., 112.),
                    pos2(211., 112.),
                ];
                c.p.add(Shape::convex_polygon(
                    v.map(|p| c.at(p)).to_vec(),
                    detail,
                    egui::Stroke::NONE,
                ));
            }
            Model::Ds4 | Model::DualSense => {
                for row in 0..2 {
                    for i in 0..(5 + row) {
                        let pos = pos2(
                            280. + (i as f32 - (4 + row) as f32 * 0.5) * 7.,
                            161. + row as f32 * 6.,
                        );
                        c.p.circle_filled(c.at(pos), c.s * 1.65, detail);
                    }
                }
            }
            _ => {}
        }
    }
}
