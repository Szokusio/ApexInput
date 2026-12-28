use eframe::egui::{self, Color32, RichText, Ui, pos2, vec2};

use crate::customize::{Appearance, ORIGINAL, rgb};
use std::cell::Cell;
thread_local! {
static COLORS: Cell<[u32;22]>=const{Cell::new(ORIGINAL)};
static RADIUS: Cell<u8>=const{Cell::new(14)};
static COMPACT:Cell<bool>=const{Cell::new(false)};
}
pub fn color(i: usize) -> Color32 {
    rgb(COLORS.get()[i])
}
pub fn accent() -> Color32 {
    color(2)
}
pub fn muted() -> Color32 {
    color(18)
}
pub fn warning() -> Color32 {
    color(19)
}
pub fn track() -> Color32 {
    color(4)
}
pub fn panel() -> Color32 {
    color(1)
}
#[cfg(test)]
pub fn install(ctx: &egui::Context) {
    apply(ctx, &Appearance::default())
}
pub fn apply(ctx: &egui::Context, a: &Appearance) {
    COLORS.set(a.colors);
    RADIUS.set(a.corners);
    COMPACT.set(a.compact);
    let light = color(0).intensity() > 0.55;
    ctx.set_theme(if light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    });
    ctx.set_zoom_factor(f32::from(a.scale) / 100.);
    let mut v = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.panel_fill = color(0);
    v.window_fill = panel();
    v.faint_bg_color = panel();
    v.extreme_bg_color = color(0);
    v.selection.bg_fill = panel().lerp_to_gamma(accent(), 0.21);
    v.hyperlink_color = accent();
    v.warn_fg_color = warning();
    v.error_fg_color = if light {
        Color32::from_rgb(170, 38, 46)
    } else {
        Color32::from_rgb(255, 136, 135)
    };
    v.slider_trailing_fill = true;
    v.selection.stroke.color = accent();
    v.override_text_color = Some(color(3));
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.bg_stroke.color = track();
        w.corner_radius = (a.corners / 2).into();
        w.fg_stroke.color = color(3);
    }
    v.widgets.noninteractive.bg_fill = track();
    v.widgets.inactive.bg_fill = track();
    v.widgets.hovered.bg_fill = track().lerp_to_gamma(accent(), 0.45);
    v.widgets.active.bg_fill = accent();
    v.widgets.open.bg_fill = panel();
    v.widgets.inactive.weak_bg_fill = color(5);
    v.widgets.hovered.weak_bg_fill = color(5).lerp_to_gamma(accent(), 0.25);
    v.widgets.active.weak_bg_fill = accent().lerp_to_gamma(panel(), 0.4);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.animation_time = if a.animations && a.hover { 0.12 } else { 0. };
        s.spacing.item_spacing = if a.compact {
            vec2(6., 4.)
        } else {
            vec2(9., 7.)
        };
        s.spacing.button_padding = vec2(11., 6.);
        s.spacing.interact_size.y = if a.compact { 25. } else { 28. };
        s.spacing.slider_width = 140.;
        for (style, font) in &mut s.text_styles {
            font.size = match style {
                egui::TextStyle::Heading => 20.,
                egui::TextStyle::Small => 12.,
                _ => 14.,
            };
        }
    });
}

pub fn card(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(color(20))
        .corner_radius(RADIUS.get())
        .stroke((1., color(20).lerp_to_gamma(track(), 0.70)))
        .inner_margin(if COMPACT.get() { 8 } else { 16 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().slider_width = (ui.available_width() - 213.).clamp(62., 230.);
            contents(ui);
        });
}

pub fn primary(text: &str) -> egui::Button<'_> {
    egui::Button::new(
        RichText::new(text)
            .color(if accent().intensity() > 0.51 {
                Color32::from_rgb(10, 18, 27)
            } else {
                Color32::WHITE
            })
            .strong(),
    )
    .fill(accent())
    .corner_radius(RADIUS.get() / 2)
}

pub fn meter(ui: &mut Ui, value: f32, signed: bool, color: Color32) {
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width().max(1.), 8.), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 4, track());
    let start = if signed { rect.center().x } else { rect.left() };
    let end = start + (rect.right() - start) * value.clamp(if signed { -1. } else { 0. }, 1.);
    let fill = egui::Rect::from_two_pos(pos2(start, rect.top()), pos2(end, rect.bottom()));
    p.rect_filled(fill, 4, color);
    if signed {
        p.vline(start, rect.expand(2.).y_range(), (1., muted()));
    }
}

pub fn badge(ui: &mut Ui, label: &str, ink: Color32) {
    egui::Frame::new()
        .fill(panel().lerp_to_gamma(ink, 0.13))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .corner_radius(10)
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(12.).color(ink));
        });
}
