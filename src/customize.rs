use crate::{i18n::tr, theme};
use eframe::egui::{self, Color32, Ui};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::Path,
};

#[derive(Default, Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Preferences {
    pub appearance: Appearance,
    pub names: BTreeMap<String, String>,
    pub last: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Appearance {
    pub preset: usize,
    pub colors: [u32; 22],
    pub custom: Option<[u32; 22]>,
    pub corners: u8,
    pub wheel: usize,
    pub thickness: u8,
    pub size: u16,
    pub marker: bool,
    pub angle: bool,
    pub logo: String,
    pub logo_size: u8,
    pub pad: usize,
    pub photos: bool,
    pub pad_size: u16,
    pub labels: bool,
    pub values: bool,
    pub visible: [bool; 4],
    pub order: [usize; 4],
    pub compact: bool,
    pub assigned: bool,
    pub active: bool,
    pub filtered: bool,
    pub scale: u16,
    pub animations: bool,
    pub fade: bool,
    pub hover: bool,
    pub highlight: bool,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            preset: 0,
            colors: palette(0),
            custom: None,
            corners: 14,
            wheel: 0,
            thickness: 14,
            size: 176,
            marker: true,
            angle: true,
            logo: String::new(),
            logo_size: 55,
            pad: 0,
            photos: true,
            pad_size: 580,
            labels: true,
            values: true,
            visible: [true; 4],
            order: [0, 1, 2, 3],
            compact: false,
            assigned: false,
            active: true,
            filtered: false,
            scale: 100,
            animations: true,
            fade: true,
            hover: true,
            highlight: true,
        }
    }
}
pub const PRESETS: [&str; 8] = [
    "Original",
    "Midnight",
    "AMOLED",
    "Cyberpunk",
    "Racing Red",
    "Emerald",
    "Arctic",
    "Custom",
];
pub const WHEELS: [&str; 6] = ["Classic", "Sport", "Formula", "Drift", "Truck", "Minimal"];
pub const PADS: [&str; 3] = ["Classic", "Modern", "Minimal"];
pub const ORIGINAL: [u32; 22] = [
    0x0d131e, 0x151d2a, 0x49e2be, 0xe4ecf8, 0x344357, 0x344357, 0x86cfff, 0x49e2be, 0xff8b6e,
    0x82adff, 0x49e2be, 0x2d3b4e, 0x92a4ba, 0x49e2be, 0x344357, 0x91a3bc, 0x142034, 0x49e2be,
    0xa2b4cb, 0xffc373, 0x1c2636, 0x171717,
];
fn palette(i: usize) -> [u32; 22] {
    let mut c = ORIGINAL;
    let (bg, panel, surface, accent, button) = match i {
        1 => (0x030711, 0x080f20, 0x101b31, 0x729cff, 0x243758),
        2 => (0, 0, 0, 0x41ffff, 0x191919),
        3 => (0x100922, 0x201038, 0x301549, 0x32f6e2, 0x69319c),
        4 => (0x0f090c, 0x1c1014, 0x2b161b, 0xff5360, 0x652431),
        5 => (0x051612, 0x0b231b, 0x133228, 0x58ec98, 0x22513d),
        6 => {
            c[3] = 0x13263b;
            c[18] = 0x435567;
            c[19] = 0x9b4317;
            c[21] = 0xf8fbff;
            (0xeef5fa, 0xffffff, 0xf9fcff, 0x006999, 0xd1e4f2)
        }
        _ => return c,
    };
    c[0] = bg;
    c[1] = panel;
    c[20] = surface;
    c[4] = button;
    c[5] = button;
    for k in [2, 6, 7, 10, 13, 17] {
        c[k] = accent
    }
    c
}
pub fn rgb(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
impl Appearance {
    pub fn valid(&self) -> bool {
        let mut order = self.order;
        order.sort();
        order == [0, 1, 2, 3]
            && self.preset < 8
            && self.pad < 3
            && self.wheel < 6
            && (75..=150).contains(&self.scale)
            && (4..=30).contains(&self.thickness)
            && (100..=460).contains(&self.size)
            && (260..=900).contains(&self.pad_size)
            && self.corners <= 30
            && (10..=100).contains(&self.logo_size)
            && self
                .custom
                .is_none_or(|colors| colors.iter().all(|n| *n <= 0xffffff))
            && self.colors.iter().all(|n| *n <= 0xffffff)
    }
    fn reset_layout(&mut self) {
        let a = Self::default();
        self.order = a.order;
        self.visible = a.visible;
        self.scale = a.scale;
        self.compact = a.compact;
        self.filtered = a.filtered;
        self.assigned = a.assigned;
        self.active = a.active;
    }
}
#[derive(Default)]
pub struct Editor {
    path: String,
    message: String,
    hex: BTreeMap<usize, String>,
    loaded: String,
    pub texture: Option<egui::TextureHandle>,
    error: String,
}
fn export(path: &Path, a: &Appearance) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(a)?;
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?;
    let saved = f.write_all(&bytes).and_then(|_| f.sync_all());
    if saved.is_err() {
        let _ = fs::remove_file(path);
    }
    saved
}
fn import(path: &Path) -> io::Result<Appearance> {
    if !path.is_file() || path.metadata()?.len() > 65536 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let v: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
    if v.get("colors").is_none() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let a: Appearance = serde_json::from_value(v)?;
    if !a.valid() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(a)
}
fn logo(path: &Path) -> io::Result<egui::ColorImage> {
    if !path.is_file() || path.metadata()?.len() > 4194304 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let bytes = fs::read(path)?;
    if bytes.len() < 24
        || !bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || [16, 20]
            .iter()
            .any(|&i| u32::from_be_bytes(bytes[i..i + 4].try_into().unwrap()) > 2048)
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let icon = eframe::icon_data::from_png_bytes(&bytes).map_err(io::Error::other)?;
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    ))
}
impl Editor {
    pub fn load(&mut self, ctx: &egui::Context, a: &Appearance) {
        if self.loaded == a.logo {
            return;
        }
        self.loaded = a.logo.clone();
        self.texture = None;
        self.error.clear();
        if !a.logo.is_empty() {
            match logo(Path::new(&a.logo)) {
                Ok(img) => {
                    self.texture = Some(ctx.load_texture("wheel logo", img, Default::default()))
                }
                Err(e) => {
                    self.error = localized!("Nie można wczytać PNG · {e}", "Cannot load PNG · {e}")
                }
            }
        }
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        a: &mut Appearance,
        selected: Option<&crate::input::Controller>,
        angle: Option<f32>,
    ) {
        ui.heading(tr("Personalizacja", "Customization"));
        ui.horizontal_wrapped(|ui| {
            for (i, label) in PRESETS.iter().enumerate() {
                if ui.selectable_label(a.preset == i, *label).clicked() {
                    if a.preset == 7 {
                        a.custom = Some(a.colors)
                    }
                    a.preset = i;
                    a.colors = if i == 7 {
                        a.custom.unwrap_or(a.colors)
                    } else {
                        palette(i)
                    };
                    self.hex.clear();
                }
            }
        });
        ui.add(
            egui::Slider::new(&mut a.scale, 75..=150)
                .suffix("%")
                .text(tr("Skala interfejsu", "UI scale")),
        );
        ui.add(egui::Slider::new(&mut a.corners, 0..=30).text(tr("Zaokrąglenie", "Corner radius")));
        ui.collapsing(tr("Kolory i HEX", "Colors and HEX"), |ui| {
            for (i, (pl, en)) in [
                ("Tło", "Background"),
                ("Panel", "Panel"),
                ("Akcent", "Accent"),
                ("Tekst", "Text"),
                ("Obramowanie", "Border"),
                ("Przyciski", "Buttons"),
                ("Aktywność", "Activity"),
                ("Gaz", "Throttle"),
                ("Hamulec", "Brake"),
                ("Sprzęgło", "Clutch"),
                ("Wykres", "Graph"),
                ("Obręcz", "Rim"),
                ("Ramiona", "Spokes"),
                ("Znacznik", "Marker"),
                ("Obudowa pada", "Gamepad body"),
                ("Analogi", "Sticks"),
                ("Przyciski pada", "Pad buttons"),
                ("Wciśnięty", "Pressed"),
                ("Tekst pomocniczy", "Secondary text"),
                ("Ostrzeżenie", "Warning"),
                ("Karty", "Cards"),
                ("Tło wykresu", "Graph background"),
            ]
            .into_iter()
            .enumerate()
            {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        let v = &mut a.colors[i];
                        let mut bytes = rgb(*v).to_array();
                        if ui
                            .color_edit_button_srgb((&mut bytes[..3]).try_into().unwrap())
                            .changed()
                        {
                            *v = u32::from_be_bytes([0, bytes[0], bytes[1], bytes[2]]);
                            self.hex.remove(&i);
                            a.preset = 7
                        }
                        let text = self.hex.entry(i).or_insert_with(|| format!("#{:06X}", *v));
                        let r = ui.add(
                            egui::TextEdit::singleline(text)
                                .desired_width(85.)
                                .char_limit(7),
                        );
                        let h = text.trim_start_matches('#');
                        if r.changed()
                            && h.len() == 6
                            && let Ok(value) = u32::from_str_radix(h, 16)
                        {
                            *v = value;
                            a.preset = 7
                        }
                        if r.lost_focus() {
                            *text = format!("#{:06X}", *v)
                        }
                        ui.label(tr(pl, en));
                    })
                });
            }
        });
        ui.collapsing(tr("Kierownica", "Wheel"), |ui| {
            ui.horizontal_wrapped(|ui| {
                for (i, l) in WHEELS.iter().enumerate() {
                    ui.selectable_value(&mut a.wheel, i, *l);
                }
            });
            ui.add(egui::Slider::new(&mut a.thickness, 4..=30).text(tr("Grubość", "Thickness")));
            ui.add(egui::Slider::new(&mut a.size, 100..=460).text(tr("Rozmiar", "Size")));
            ui.checkbox(&mut a.marker, tr("Znacznik środka", "Center marker"));
            ui.checkbox(&mut a.angle, tr("Wartość kąta", "Angle value"));
            ui.label(tr(
                "Ścieżka PNG · maks. 4 MiB, 2048 × 2048",
                "PNG path · max 4 MiB, 2048 × 2048",
            ));
            ui.text_edit_singleline(&mut a.logo);
            if ui.button(tr("Wczytaj ponownie", "Reload")).clicked() {
                self.loaded.clear();
            }
            if !self.error.is_empty() {
                ui.colored_label(theme::warning(), &self.error);
            }
            ui.add(
                egui::Slider::new(&mut a.logo_size, 10..=100)
                    .suffix("%")
                    .text(tr("Rozmiar logo", "Logo size")),
            );
            ui.vertical_centered(|ui| {
                crate::dashboard::wheel(ui, angle.unwrap_or(0.), a, self.texture.as_ref());
                if let Some(angle) = angle {
                    if a.angle {
                        ui.monospace(format!("{angle:+.2}°"));
                    }
                } else {
                    ui.small(tr(
                        "Podgląd stylu w pozycji środkowej",
                        "Style preview at center",
                    ));
                }
            });
        });
        ui.collapsing(tr("Pad", "Gamepad"), |ui| {
            ui.checkbox(
                &mut a.photos,
                tr(
                    "Zdjęcie z podświetleniem przycisków",
                    "Photo with live controls",
                ),
            );
            ui.small(tr(
    "Zdjęcia zachowują oryginalne kolory. Poniżej wybierzesz styl wektorowy.",
    "Photos keep their original colors. Pick a style below to switch to vector graphics.",
));
            ui.horizontal_wrapped(|ui| {
                for (i, l) in PADS.iter().enumerate() {
                    if ui.selectable_label(!a.photos && a.pad == i, *l).clicked() {
                        a.photos = false;
                        a.pad = i;
                    }
                }
            });
            ui.add(egui::Slider::new(&mut a.pad_size, 260..=900).text(tr("Rozmiar", "Size")));
            ui.checkbox(&mut a.labels, tr("Oznaczenia", "Labels"));
            ui.checkbox(&mut a.values, tr("Wartości liczbowe", "Numeric values"));
            if let Some(d) = selected.filter(|d| d.info.kind.pad()) {
                if a.photos && crate::pad_layout::find(&d.info.model).is_none() {
                    ui.label(tr(
                        "Brak zdjęcia modelu. Pokazano styl wektorowy.",
                        "No matching photo. Showing the vector style.",
                    ));
                }
                crate::pad::panel(ui, d, a, 0);
            } else {
                ui.small(tr(
                    "Wybierz podłączony pad, aby zobaczyć podgląd.",
                    "Select a connected gamepad for live preview.",
                ));
            }
        });
        ui.collapsing(tr("Układ pulpitu", "Dashboard layout"), |ui| {
            let labels = [
                tr("Kierownica / pad", "Wheel / gamepad"),
                tr("Pedały / triggery", "Pedals / triggers"),
                tr("Przyciski", "Buttons"),
                tr("Osie", "Axes"),
            ];
            for (i, k) in a.order.into_iter().enumerate() {
                ui.push_id(k, |ui| {
                    ui.horizontal(|ui| {
                        if ui.add_enabled(i > 0, egui::Button::new("↑")).clicked() {
                            a.order.swap(i, i - 1)
                        }
                        if ui.add_enabled(i < 3, egui::Button::new("↓")).clicked() {
                            a.order.swap(i, i + 1)
                        }
                        ui.checkbox(&mut a.visible[k], labels[k]);
                    })
                });
            }
            ui.checkbox(&mut a.compact, tr("Widok kompaktowy", "Compact mode"));
            ui.checkbox(
                &mut a.assigned,
                tr("Ukryj nieprzypisane pedały", "Hide unassigned pedals"),
            );
            ui.checkbox(
                &mut a.active,
                tr("Tylko aktywne przyciski", "Active buttons only"),
            );
            ui.checkbox(&mut a.filtered, tr("Tylko po korektach", "Adjusted only"));
            if ui.button(tr("Domyślny układ", "Default layout")).clicked() {
                a.reset_layout()
            }
        });
        ui.checkbox(&mut a.animations, tr("Animacje", "Animations"));
        ui.add_enabled_ui(a.animations, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut a.fade, tr("Przejścia", "Transitions"));
                ui.checkbox(&mut a.hover, tr("Przyciski", "Buttons"));
                ui.checkbox(&mut a.highlight, tr("Podświetlenia", "Highlights"));
            })
        });
        ui.label(tr("Ścieżka motywu JSON", "Theme JSON path"));
        ui.text_edit_singleline(&mut self.path);
        ui.horizontal_wrapped(|ui| {
            let p = Path::new(self.path.trim());
            if ui.button(tr("Eksportuj", "Export")).clicked() {
                self.message = export(p, a)
                    .map(|_| tr("Zapisano", "Saved").into())
                    .unwrap_or_else(|e| e.to_string())
            }
            if ui.button(tr("Importuj", "Import")).clicked() {
                match import(p) {
                    Ok(new) => {
                        *a = new;
                        self.hex.clear();
                        self.message.clear()
                    }
                    Err(e) => self.message = e.to_string(),
                }
            }
            if ui
                .button(tr("Przywróć wygląd", "Reset appearance"))
                .clicked()
            {
                *a = Appearance::default();
                self.hex.clear();
                self.message.clear()
            }
        });
        ui.label(&self.message);
    }
}
#[test]
fn theme_roundtrip() {
    let p = std::env::temp_dir().join(format!("swcc-theme-{}.json", std::process::id()));
    let a = Appearance {
        colors: palette(4),
        preset: 4,
        ..Default::default()
    };
    export(&p, &a).unwrap();
    assert!(export(&p, &a).is_err());
    assert!(import(&p).unwrap() == a);
    fs::remove_file(p).unwrap();
    assert!(!Appearance { order: [0; 4], ..a }.valid());
}

#[test]
fn logo_fallback_and_valid_bundled_png() {
    assert!(logo(Path::new("packaging/swcc.png")).is_ok());
    assert!(logo(Path::new("packaging/swcc.svg")).is_err());
    assert!(logo(Path::new("packaging/absent-logo.png")).is_err());
}

#[test]
fn theme_presets_and_arctic_contrast() {
    let ctx = egui::Context::default();
    for i in 0..7 {
        let a = Appearance {
            preset: i,
            colors: palette(i),
            ..Default::default()
        };
        assert!(a.valid());
        theme::apply(&ctx, &a);
        assert_eq!(theme::accent(), rgb(a.colors[2]));
        assert_ne!(a.colors[0], a.colors[3]);
    }
    assert_eq!(palette(2)[0], 0);
    assert!(rgb(palette(6)[0]).intensity() > 0.55);
}
