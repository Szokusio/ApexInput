use super::{missing_reading, role_header};
use crate::{
    customize::Appearance,
    i18n::tr,
    input::Controller,
    mapping::Role,
    settings::Settings,
    theme::{card, color, meter, muted, track, warning},
};
use eframe::egui::{self, Color32, Rect, RichText, Ui, vec2};

/// A pedal rotates away from the viewer as travel increases. Project its
/// length and position directly from the mapped sample, without GUI easing.
fn draw(ui: &mut Ui, role: Role, travel: f32, ink: Color32, height: f32) {
    let scale = height / 90.;
    let (frame, _) = ui.allocate_exact_size(vec2(53. * scale, height), egui::Sense::hover());
    if !ui.is_rect_visible(frame) {
        return;
    }
    let p = ui.painter_at(frame);
    let at = |x, y| frame.center_top() + vec2(x, y) * scale;
    let v = travel.clamp(0., 1.);
    let (w, h) = match role {
        Role::Throttle => (26., 62.),
        Role::Brake => (43., 41.),
        _ => (36., 46.),
    };
    let top = 6. + v * 24.;
    let h = h * (1. - v * 0.25);
    let metal = color(12);
    let rim = color(11);
    p.rect_filled(
        Rect::from_center_size(at(0., 80.), vec2(38., 9.) * scale),
        3,
        track(),
    );
    p.line_segment([at(0., top + h * 0.5), at(0., 80.)], (12. * scale, rim));
    p.line_segment([at(0., top + h * 0.5), at(0., 80.)], (6. * scale, metal));
    p.circle(at(0., 80.), 5. * scale, rim, (1., metal));
    let face = Rect::from_min_max(at(-w * 0.5, top), at(w * 0.5, top + h));
    p.rect_filled(face.translate(vec2(0., 4. * scale)), 6, rim);
    p.rect(
        face,
        6,
        metal.lerp_to_gamma(rim, 0.2),
        (1., metal),
        egui::StrokeKind::Inside,
    );
    let grip = face.shrink(4. * scale);
    p.rect_filled(grip, 3, rim);
    let active = Rect::from_min_max(
        grip.left_bottom() - vec2(0., grip.height() * v),
        grip.right_bottom(),
    );
    if v > 0. {
        p.rect_filled(active, 3, ink);
    }
    let ribs = if role == Role::Throttle { 7 } else { 4 };
    for i in 1..=ribs {
        let y = grip.top() + grip.height() * (i as f32) / (ribs as f32 + 1.);
        p.hline(
            grip.shrink(3. * scale).x_range(),
            y,
            (1.6 * scale, if y > active.top() { rim } else { metal }),
        );
    }
}

pub(super) fn pedals(
    ui: &mut Ui,
    d: &Controller,
    s: &Settings,
    a: &Appearance,
    linked: &[Option<f32>; 4],
) -> Option<Role> {
    let mut action = None;
    card(ui, |ui| {
        ui.label(
            RichText::new(tr("Pedały po korektach", "Adjusted pedals"))
                .size(17.)
                .strong(),
        );
        let mut visible = false;
        for (role, index) in [(Role::Throttle, 7), (Role::Brake, 8), (Role::Clutch, 9)] {
            let external = s.sources[role as usize].is_some();
            if a.assigned && !external && !s.bindings.contains_key(&role) {
                continue;
            }
            let reading = s.reading(role, &d.axes);
            // External axes come exclusively from the linked profile. Never show a
            // stale local reading when the selected USB source has disappeared.
            let output = if external {
                linked[role as usize]
            } else {
                reading.as_ref().map(|r| r.output)
            };
            let ink = color(index);
            if visible {
                ui.separator();
            }
            visible = true;
            let height = if a.compact { 94. } else { 107. };
            let icon = ui.available_width() > 255.;
            ui.horizontal_top(|ui| {
                if icon && let Some(v) = output {
                    draw(ui, role, v, ink, height);
                }
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(height);
                    ui.add_space(if a.compact { 3. } else { 7. });
                    if external {
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(role.label());
                            ui.colored_label(muted(), tr("Zewnętrzne źródło", "External source"));
                        });
                    } else {
                        action = role_header(ui, role, s).or(action);
                    }
                    match output {
                        Some(value) => {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!("{:.1}%", value * 100.))
                                        .monospace()
                                        .size(21.)
                                        .strong()
                                        .color(
                                            if color(20).intensity() > 0.6 && ink.intensity() > 0.5
                                            {
                                                ink.lerp_to_gamma(color(3), 0.4)
                                            } else {
                                                ink
                                            },
                                        ),
                                );
                                if !a.filtered
                                    && !external
                                    && let Some(r) = &reading
                                {
                                    ui.colored_label(
                                        muted(),
                                        localized!(
                                            "Wejście {:.1}%",
                                            "Input {:.1}%",
                                            r.input * 100.
                                        ),
                                    );
                                }
                            });
                            meter(ui, value, false, ink);
                        }
                        None if external => {
                            ui.colored_label(
                                warning(),
                                tr(
                                    "Brak odczytu z przypisanego źródła",
                                    "Linked input unavailable",
                                ),
                            );
                        }
                        None => missing_reading(ui, role, s),
                    }
                });
            });
        }
        if !visible {
            ui.colored_label(
                muted(),
                tr("Brak przypisanych pedałów", "No pedals assigned"),
            );
        }
    });
    action
}
