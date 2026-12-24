//! Photographic pad viewer. Coordinates and clipping belong only to the renderer.
use crate::{
    customize::Appearance,
    devices::Kind,
    input::Controller,
    pad_layout::{Layout, find},
    theme::color,
};
use eframe::egui::{self, Color32, Pos2, Vec2, pos2, vec2};
use evdev::{AbsoluteAxisCode as A, KeyCode};

#[derive(Clone)]
struct Photo {
    model: String,
    texture: egui::TextureHandle,
}
fn outline(layout: &Layout) -> Vec<Vec2> {
    let points = layout.outline;
    let n = points.len();
    let get = |i: usize| {
        let (x, y) = points[i % n];
        vec2(x as f32, y as f32)
    };
    let mut line = Vec::with_capacity(n * 20);
    for i in 0..n {
        let (a, b, c, d) = (get(i + n - 1), get(i), get(i + 1), get(i + 2));
        for j in 0..20 {
            let t = j as f32 / 20.;
            let u = 1. - t;
            line.push(
                b * (u * u * (1. + 2. * t))
                    + c * (t * t * (1. + 2. * u))
                    + (c - a) * (0.5 * t * u * u)
                    - (d - b) * (0.5 * t * t * u),
            );
        }
    }
    line
}
// Rasterize the silhouette once per model. Never modify the source JPEG.
fn surface(layout: &Layout) -> Option<egui::ColorImage> {
    let image = image::load_from_memory_with_format(layout.jpg, image::ImageFormat::Jpeg)
        .ok()?
        .into_rgb8();
    let (w, h) = (image.width() as usize, image.height() as usize);
    let ratio = w as f32 / 480.;
    let mut pixels = vec![Color32::TRANSPARENT; w * h];
    let path = outline(layout);
    let mut rows = vec![Vec::<f32>::new(); h];
    for (a, b) in path.iter().zip(path.iter().cycle().skip(1)) {
        let (a, b) = (*a * ratio, *b * ratio);
        for (y, row) in rows
            .iter_mut()
            .enumerate()
            .take((a.y.max(b.y) - 0.5).ceil() as usize)
            .skip((a.y.min(b.y) - 0.5).ceil() as usize)
        {
            row.push(a.x + (y as f32 + 0.5 - a.y) * (b.x - a.x) / (b.y - a.y));
        }
    }
    for (y, row) in rows.iter_mut().enumerate() {
        row.sort_by(f32::total_cmp);
        for span in row.as_chunks::<2>().0 {
            for x in span[0] as usize..w.min(span[1].ceil() as usize) {
                let [r, g, b] = image.get_pixel(x as u32, y as u32).0;
                let alpha = ((x as f32 + 1. - span[0])
                    .min(span[1] - x as f32)
                    .clamp(0., 1.)
                    * 255.) as u8;
                pixels[y * w + x] = Color32::from_rgba_unmultiplied(r, g, b, alpha);
            }
        }
    }
    Some(egui::ColorImage::new([w, h], pixels))
}
fn texture(ui: &egui::Ui, model: &str, layout: &Layout) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique("swcc.pad.photo");
    if let Some(cached) = ui.ctx().data(|d| d.get_temp::<Photo>(id))
        && cached.model == model
    {
        return Some(cached.texture);
    }
    let texture = ui
        .ctx()
        .load_texture(model, surface(layout)?, egui::TextureOptions::LINEAR);
    ui.ctx().data_mut(|d| {
        d.insert_temp(
            id,
            Photo {
                model: model.into(),
                texture: texture.clone(),
            },
        )
    });
    Some(texture)
}
pub fn draw(ui: &mut egui::Ui, d: &Controller, a: &Appearance, triggers: [Option<f32>; 2]) -> bool {
    let Some(layout) = find(&d.info.model) else {
        return false;
    };
    let Some(texture) = texture(ui, &d.info.model, &layout) else {
        return false;
    };
    let w = ui.available_width().min(a.pad_size as f32).max(1.);
    let s = w / 480.;
    let h = w * texture.aspect_ratio().recip();
    let (rect, _) = ui.allocate_exact_size(vec2(w, h + 36. * s), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let origin = rect.min + vec2(0., 36. * s);
    let at = |(x, y): (u16, u16)| origin + vec2(x as f32, y as f32) * s;
    let tint = color(17);
    let ps = d.info.kind == Kind::PlayStation;
    let held = |code| d.pressed.contains(&KeyCode(code));
    let level = |code: u16, down: bool| {
        if a.animations && a.highlight {
            ui.ctx()
                .animate_bool_with_time(ui.scope_id().with(("photo", code)), down, 0.07)
        } else {
            u8::from(down) as f32
        }
    };
    for i in 0..2 {
        let x = if i == 0 { 78. } else { 402. };
        let shoulder = 0x136 + i as u16;
        let bars = if ps {
            [["L1", "L2"], ["R1", "R2"]]
        } else {
            [["LB", "LT"], ["RB", "RT"]]
        };
        for (j, label) in bars[i].iter().enumerate() {
            let progress = if j == 0 {
                if !d.buttons.contains(&KeyCode(shoulder)) {
                    continue;
                }
                level(shoulder, held(shoulder))
            } else if let Some(v) = triggers[i] {
                v
            } else {
                continue;
            };
            let center = rect.min + vec2(x + (j as f32 - 0.5) * 68., 18.) * s;
            let bar = egui::Rect::from_center_size(center, vec2(61., 24.) * s);
            p.rect_filled(bar, (8. * s) as u8, color(16));
            p.rect_stroke(
                bar,
                (8. * s) as u8,
                (1., color(15).gamma_multiply(0.7)),
                egui::StrokeKind::Inside,
            );
            if progress > 0. {
                let mut clip = bar;
                clip.max.x = clip.min.x + bar.width() * progress;
                p.with_clip_rect(clip.intersect(rect))
                    .rect_filled(bar, (8. * s) as u8, tint);
            }
            if a.labels {
                p.text(
                    center,
                    egui::Align2::CENTER_CENTER,
                    *label,
                    egui::FontId::proportional(12. * s),
                    if progress >= 0.5 && tint.intensity() > 0.55 {
                        Color32::BLACK
                    } else {
                        Color32::WHITE
                    },
                );
            }
        }
    }
    let uv = egui::Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
    let photo = egui::Rect::from_min_size(origin, vec2(w, h));
    p.image(
        texture.id(),
        photo.translate(vec2(0., 5. * s)),
        uv,
        Color32::from_black_alpha(95),
    );
    p.image(texture.id(), photo, uv, Color32::WHITE);
    let glow = |pos: Pos2, r: f32, v: f32| {
        if v <= 0.001 {
            return;
        }
        for (k, alpha) in [(1.6, 0.10), (1.24, 0.18), (1., 0.48)] {
            p.circle_filled(pos, r * s * k, tint.gamma_multiply(alpha * v));
        }
        p.circle_stroke(pos, r * s, (2.3 * s, tint.gamma_multiply(v)));
    };
    let xbox = d.info.kind == Kind::Xbox;
    let codes = if xbox {
        [0x130, 0x131, 0x133, 0x134]
    } else {
        [0x130, 0x131, 0x134, 0x133]
    };
    for (point, code) in layout.face.into_iter().zip(codes) {
        glow(at(point), 15., level(code, held(code)));
    }
    for (i, point) in layout.hat.into_iter().enumerate() {
        let code = 0x220 + i as u16;
        let axis = if i < 2 { A::ABS_HAT0Y } else { A::ABS_HAT0X };
        let down = held(code)
            || d.axes
                .iter()
                .find(|v| v.code == axis)
                .and_then(|v| v.fraction())
                .is_some_and(|v| if i % 2 == 0 { v < 0.25 } else { v > 0.75 });
        glow(at(point), 11., level(code, down));
    }
    for (i, point) in layout.menu.into_iter().enumerate() {
        let code = 0x13a + i as u16;
        glow(
            at(point),
            if i == 2 { 14. } else { 10. },
            level(code, held(code)),
        );
    }
    for (i, point) in layout.sticks.into_iter().enumerate() {
        let code = 0x13d + i as u16;
        let center = at(point);
        glow(center, 24., level(code, held(code)));
        if let Some(v) = d.pad.position(i) {
            let pos = center + v * 22. * s;
            p.circle_stroke(center, 23. * s, (1.2 * s, tint.gamma_multiply(0.53)));
            p.line_segment([center, pos], (2.5 * s, tint));
            p.circle_filled(pos, 5. * s, Color32::from_black_alpha(180));
            p.circle_filled(pos, 3.7 * s, tint);
        }
    }
    if let Some(quad) = layout.touch
        && let Some(contact) = d.info.contact
    {
        let corners = quad.map(at);
        if contact.down {
            p.add(egui::Shape::convex_polygon(
                corners.to_vec(),
                tint.gamma_multiply(0.38),
                (1.5 * s, tint),
            ));
        }
        if let Some([x, y]) = contact.xy {
            glow(
                corners[0]
                    .lerp(corners[1], x)
                    .lerp(corners[3].lerp(corners[2], x), y),
                6.,
                1.,
            );
        }
    }
    true
}

#[test]
fn photo_anchors_are_inside_the_controller() {
    assert!(find("Generic USB Gamepad").is_none());
    for model in [
        "DualSense Edge",
        "DualShock 3",
        "DualShock 4",
        "Xbox One Controller",
        "DualSense PS5",
        "Xbox 360 Controller",
        "Xbox Elite Controller",
        "Xbox Series X/S Controller",
    ] {
        let layout = find(model).unwrap();
        let img = surface(&layout).unwrap();
        assert_eq!(img.width(), 960);
        assert_eq!(img[(0, 0)], Color32::TRANSPARENT);
        for (x, y) in layout
            .hat
            .into_iter()
            .chain(layout.face)
            .chain(layout.sticks)
            .chain(layout.menu)
        {
            assert_eq!(
                img[(x as usize * 2, y as usize * 2)].a(),
                255,
                "{model} ({x},{y})"
            );
        }
    }
}
