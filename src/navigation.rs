//! Navigation is independent of device I/O. Only show actions available for the source.
use crate::{
    i18n::tr,
    theme::{self, accent, muted, track},
};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Ui, vec2};

#[derive(Debug, Clone, Copy, PartialEq, Hash)]
pub enum Page {
    Dashboard,
    Details,
    Diagnostics,
    Gamepad,
    Tuning,
    Calibration,
    Stabilization,
    Mapping,
    Output,
    Profiles,
    Customize,
    Preferences,
    About,
}

impl Page {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dashboard => tr("Pulpit", "Dashboard"),
            Self::Details => tr("Urządzenia", "Devices"),
            Self::Diagnostics => tr("Diagnostyka", "Diagnostics"),
            Self::Gamepad => tr("Test pada", "Gamepad lab"),
            Self::Tuning => tr("Reakcja osi", "Axis settings"),
            Self::Calibration => tr("Kalibracja", "Calibration"),
            Self::Stabilization => tr("Filtry wejścia", "Input filters"),
            Self::Mapping => tr("Przyciski", "Button mapping"),
            Self::Output => tr("Wirtualna kierownica", "Virtual wheel"),
            Self::Profiles => tr("Profile", "Profiles"),
            Self::Customize => tr("Personalizacja", "Customization"),
            Self::Preferences => tr("Ustawienia", "Settings"),
            Self::About => tr("O programie", "About"),
        }
    }
    pub fn available(self, pad: Option<bool>) -> bool {
        match self {
            Self::Gamepad => pad == Some(true),
            Self::Output
            | Self::Mapping
            | Self::Tuning
            | Self::Stabilization
            | Self::Calibration => pad == Some(false),
            Self::Profiles => pad.is_some(),
            _ => true,
        }
    }

    fn icon(self, p: &egui::Painter, m: Pos2, c: Color32) {
        let s = Stroke::new(1.55, c);
        let at = |x, y| m + vec2(x, y);
        let line = |x, y, u, v| {
            p.line_segment([at(x, y), at(u, v)], s);
        };
        let ring = |x, y, r| {
            p.circle_stroke(at(x, y), r, s);
        };
        let rect = |x, y, w, h| {
            p.rect_stroke(
                Rect::from_center_size(at(x, y), vec2(w, h)),
                1.6,
                s,
                egui::StrokeKind::Middle,
            );
        };
        match self {
            Self::Dashboard => {
                for x in [-4.6, 4.6] {
                    for y in [-4.6, 4.6] {
                        rect(x, y, 6., 6.);
                    }
                }
            }
            Self::Details => {
                rect(0., -2., 16., 11.);
                line(0., 4., 0., 7.);
                line(-5., 7., 5., 7.);
            }
            Self::Diagnostics => {
                for [x, y, u, v] in [
                    [-9., 0., -5., 0.],
                    [-5., 0., -2., -7.],
                    [-2., -7., 2., 7.],
                    [2., 7., 5., 0.],
                    [5., 0., 9., 0.],
                ] {
                    line(x, y, u, v);
                }
            }
            Self::Gamepad => {
                rect(0., 0., 17., 11.);
                line(-6., 0., -2., 0.);
                line(-4., -2., -4., 2.);
                ring(3., 1., 0.65);
                ring(5.5, -1., 0.65);
            }
            Self::Tuning => {
                for (y, x) in [(-6., -3.), (0., 4.), (6., -1.)] {
                    line(-8., y, x - 2., y);
                    line(x + 2., y, 8., y);
                    ring(x, y, 2.);
                }
            }
            Self::Calibration => {
                ring(0., 0., 6.5);
                ring(0., 0., 2.);
                for t in [-1., 1.] {
                    line(0., 5. * t, 0., 9. * t);
                    line(5. * t, 0., 9. * t, 0.);
                }
            }
            Self::Stabilization => {
                line(-8., -6., 8., -6.);
                line(-8., -6., -2., 1.);
                line(8., -6., 2., 1.);
                line(-2., 1., -2., 8.);
                line(2., 1., 2., 6.);
                line(-2., 8., 2., 6.);
            }
            Self::Mapping => {
                for t in [-5., 5.] {
                    ring(t, 0., 2.85);
                    ring(0., t, 2.85);
                }
            }
            Self::Output => {
                ring(0., 0., 8.);
                ring(0., 0., 2.);
                line(0., 2., 0., 8.);
                for x in [-1., 1.] {
                    line(2. * x, 0., 8. * x, -2.);
                }
            }
            Self::Profiles => {
                ring(0., -4., 3.5);
                p.add(egui::epaint::CubicBezierShape::from_points_stroke(
                    [at(-7., 8.), at(-7., 0.), at(7., 0.), at(7., 8.)],
                    false,
                    Color32::TRANSPARENT,
                    s,
                ));
            }
            Self::Customize => {
                ring(-3., -2., 5.5);
                ring(3., -2., 5.5);
                ring(0., 3., 5.5);
            }
            Self::Preferences => {
                ring(0., 0., 6.5);
                ring(0., 0., 2.5);
                for k in 0..8 {
                    let d = egui::Vec2::angled(k as f32 * std::f32::consts::FRAC_PI_4);
                    p.line_segment([m + d * 6., m + d * 9.], (2.6, c));
                }
            }
            Self::About => {
                ring(0., 0., 8.);
                line(0., -1., 0., 4.5);
                line(0., -4.5, 0., -3.);
            }
        }
    }

    fn item(self, ui: &mut Ui, selected: bool, narrow: bool, height: f32) -> bool {
        let (r, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, selected, self.label())
        });
        let bg = if selected {
            Some(accent())
        } else if response.hovered() || response.has_focus() {
            Some(muted())
        } else {
            None
        };
        let p = ui.painter();
        if let Some(color) = bg {
            p.rect_filled(r, 8, theme::panel().lerp_to_gamma(color, 0.13));
        }
        let ink = if selected {
            accent()
        } else if response.hovered() {
            theme::color(3)
        } else {
            muted()
        };
        let center = if narrow {
            r.center()
        } else {
            r.left_center() + vec2(20., 0.)
        };
        self.icon(p, center, ink);
        if !narrow {
            p.text(
                r.left_center() + vec2(40., 0.),
                egui::Align2::LEFT_CENTER,
                self.label(),
                egui::FontId::proportional(14.),
                if selected { ink } else { theme::color(3) },
            );
        }
        if selected {
            p.rect_filled(
                Rect::from_center_size(r.left_center() + vec2(1.5, 0.), vec2(3., height * 0.52)),
                2,
                ink,
            );
        }
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let clicked = response.clicked();
        if narrow {
            response.on_hover_text(self.label());
        }
        clicked
    }
}

pub fn menu(ui: &mut Ui, active: Page, pad: Option<bool>, compact: bool) -> Option<Page> {
    use Page::*;
    let narrow = ui.available_width() < 150.;
    let short = compact || ui.available_height() < 690.;
    let mut next = None;
    ui.spacing_mut().item_spacing.y = if short { 2. } else { 4. };
    let (r, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), if short { 38. } else { 54. }),
        egui::Sense::hover(),
    );
    let p = ui.painter();
    let m = if narrow {
        r.center()
    } else {
        r.left_center() + vec2(20., 0.)
    };
    p.circle_stroke(m, 13., (2.5, accent()));
    for v in [vec2(-12., -2.), vec2(12., -2.), vec2(0., 12.)] {
        p.line_segment([m, m + v], (3., theme::color(3)));
    }
    p.circle_filled(m, 4.5, theme::color(3));
    p.circle_filled(m, 2.5, theme::panel());
    p.line_segment(
        [m - vec2(0., 15.), m - vec2(0., 10.)],
        (2., theme::warning()),
    );
    if !narrow {
        p.text(
            m + vec2(24., 0.),
            egui::Align2::LEFT_CENTER,
            "ApexInput",
            egui::FontId::proportional(21.),
            theme::color(3),
        );
        p.text(
            r.right_center() - vec2(9., 0.),
            egui::Align2::RIGHT_CENTER,
            env!("CARGO_PKG_VERSION"),
            egui::FontId::monospace(11.),
            muted(),
        );
    }
    let sections: &[(&str, &[Page])] = &[
        (
            tr("PODGLĄD", "OVERVIEW"),
            &[Dashboard, Details, Diagnostics],
        ),
        (
            tr("KONTROLER", "CONTROLLER"),
            &[
                Gamepad,
                Tuning,
                Calibration,
                Stabilization,
                Mapping,
                Output,
                Profiles,
            ],
        ),
        (
            tr("APLIKACJA", "APPLICATION"),
            &[Customize, Preferences, About],
        ),
    ];
    for &(heading, pages) in sections {
        if !pages.iter().any(|page| page.available(pad)) {
            continue;
        }
        let (r, _) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                if narrow {
                    7.
                } else if short {
                    20.
                } else {
                    29.
                },
            ),
            egui::Sense::hover(),
        );
        if narrow {
            ui.painter().hline(r.x_range(), r.center().y, (1., track()));
        } else {
            ui.painter().text(
                r.left_center() + vec2(10., 1.),
                egui::Align2::LEFT_CENTER,
                heading,
                egui::FontId::proportional(10.5),
                muted(),
            );
        }
        for &page in pages {
            if page.available(pad)
                && page.item(ui, page == active, narrow, if short { 32. } else { 38. })
            {
                next = Some(page);
            }
        }
    }
    next
}
