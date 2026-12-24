use crate::preview::Calibration;
use eframe::egui::{self, Color32, RichText};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, Weak},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Gaming::Input::{GameControllerSwitchPosition, RawGameController},
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::Result,
};

#[derive(Clone)]
struct Device {
    id: String,
    name: String,
    axes: Vec<f64>,
    buttons: Vec<bool>,
    switches: Vec<GameControllerSwitchPosition>,
}
fn scan() -> Result<Vec<(RawGameController, Device)>> {
    let list = RawGameController::RawGameControllers()?;
    let mut devices = vec![];
    for i in 0..list.Size()? {
        let handle = list.GetAt(i)?;
        let id = handle.NonRoamableId()?.to_string();
        let name = format!(
            "{} · {:04X}:{:04X}",
            handle.DisplayName()?,
            handle.HardwareVendorId()?,
            handle.HardwareProductId()?
        );
        let d = Device {
            id,
            name,
            axes: vec![0.; handle.AxisCount()? as usize],
            buttons: vec![false; handle.ButtonCount()? as usize],
            switches: vec![GameControllerSwitchPosition::Center; handle.SwitchCount()? as usize],
        };
        devices.push((handle, d));
    }
    Ok(devices)
}
type Snapshot = std::result::Result<Vec<Device>, String>;
type Feed = Mutex<Option<Snapshot>>;
fn monitor(feed: Weak<Feed>) {
    let publish = |msg| {
        let feed = feed.upgrade()?;
        *feed.lock().ok()? = Some(msg);
        Some(())
    };
    // This worker owns the WinRT apartment and drops its controllers before teardown.
    if let Err(e) = unsafe { RoInitialize(RO_INIT_MULTITHREADED) } {
        let _ = publish(Err(e.to_string()));
        return;
    }
    {
        let mut devices = vec![];
        let mut next = Instant::now();
        loop {
            if Instant::now() >= next {
                match scan() {
                    Ok(found) => devices = found,
                    Err(e) => {
                        if publish(Err(e.to_string())).is_none() {
                            break;
                        }
                        thread::sleep(Duration::from_secs(1));
                        continue;
                    }
                }
                next = Instant::now() + Duration::from_secs(1);
            }
            let sample = devices
                .iter_mut()
                .map(|(h, d)| {
                    h.GetCurrentReading(&mut d.buttons, &mut d.switches, &mut d.axes)
                        .map_err(|e| e.to_string())?;
                    Ok(d.clone())
                })
                .collect();
            if publish(sample).is_none() {
                break;
            }
            thread::sleep(Duration::from_millis(if devices.is_empty() {
                250
            } else {
                15
            }));
        }
    }
    unsafe { RoUninitialize() };
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Options {
    english: bool,
    selected: String,
    axes: BTreeMap<String, Vec<Calibration>>,
}
struct App {
    options: Options,
    feed: Arc<Feed>,
    data: Snapshot,
}
impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "controllers", &self.options);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        if let Some(msg) = self.feed.lock().ok().and_then(|mut data| data.take()) {
            self.data = msg;
        }
        ui.ctx().request_repaint_after(Duration::from_millis(
            if self.data.as_ref().is_ok_and(|d| !d.is_empty()) {
                16
            } else {
                250
            },
        ));
        let o = &mut self.options;
        let accent = Color32::from_rgb(73, 219, 192);
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("ApexInput").size(26.).strong().color(accent));
                ui.weak("Windows · 1.0.3 Preview 1");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.selectable_value(&mut o.english, true, "EN");
                    ui.selectable_value(&mut o.english, false, "PL");
                });
            });
            crate::license_notice(ui);
            let en = o.english;
            let tr = |pl: &'static str, us: &'static str| if en { us } else { pl };
            ui.label(tr(
                "Kalibracja zmienia tylko podgląd w aplikacji. Gry otrzymują oryginalny sygnał.",
                "Calibration affects this preview only. Games receive the original input.",
            ));
            ui.separator();
            let devices = match &self.data {
                Ok(d) => d,
                Err(e) => {
                    ui.colored_label(Color32::LIGHT_RED, e);
                    return;
                }
            };
            if devices.is_empty() {
                ui.heading(tr("Oczekiwanie na kontroler…", "Waiting for a controller…"));
                return;
            }
            ui.horizontal_wrapped(|ui| {
                for (i, d) in devices.iter().enumerate() {
                    ui.selectable_value(
                        &mut o.selected,
                        d.id.clone(),
                        format!("{}  {}", i + 1, d.name),
                    );
                }
            });
            if o.selected.is_empty() {
                o.selected = devices[0].id.clone();
            }
            let Some(d) = devices.iter().find(|d| d.id == o.selected) else {
                ui.label(tr(
                    "Urządzenie odłączone. Wybierz inne lub podłącz je ponownie.",
                    "Device disconnected. Select another or reconnect it.",
                ));
                return;
            };
            let axes = o.axes.entry(d.id.clone()).or_default();
            if axes.len() < d.axes.len() {
                axes.resize(d.axes.len(), Calibration::default());
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading(tr("Osie", "Axes"));
                for (i, (&raw, c)) in d.axes.iter().zip(axes).enumerate() {
                    ui.push_id((&d.id, i), |ui| {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(format!("{} {}", tr("Oś", "Axis"), i + 1));
                                ui.monospace(format!("{} {raw:.4}", tr("Odczyt", "Raw")));
                                ui.checkbox(&mut c.pedal, tr("Pedał", "Pedal"));
                                ui.checkbox(&mut c.invert, tr("Odwróć", "Invert"));
                                if ui.button("Reset").clicked() {
                                    *c = Default::default();
                                }
                            });
                            if let Some(v) = c.apply(raw) {
                                let amount = if c.pedal { v } else { (v + 1.) / 2. };
                                ui.add(
                                    egui::ProgressBar::new(amount as f32)
                                        .fill(accent)
                                        .text(format!("{:.2} %", v * 100.)),
                                );
                            } else {
                                ui.colored_label(
                                    Color32::LIGHT_RED,
                                    tr("Sprawdź zakres i środek osi.", "Check range and center."),
                                );
                            }
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(format!("Min {:.3}", c.low)).clicked() {
                                    c.low = raw;
                                }
                                if !c.pedal
                                    && ui
                                        .button(format!(
                                            "{} {:.3}",
                                            tr("Środek", "Center"),
                                            c.center
                                        ))
                                        .clicked()
                                {
                                    c.center = raw;
                                }
                                if ui.button(format!("Max {:.3}", c.high)).clicked() {
                                    c.high = raw;
                                }
                                ui.add(
                                    egui::Slider::new(&mut c.dead, 0.0..=0.4)
                                        .text(tr("Martwa strefa", "Dead zone")),
                                );
                            });
                        });
                    });
                }
                ui.label(tr(
                    "Ustaw oś w danej pozycji i kliknij Min, Środek lub Max, aby zapisać odczyt.",
                    "Move the axis, then click Min, Center or Max to capture the reading.",
                ));
                ui.heading(tr("Przyciski", "Buttons"));
                ui.horizontal_wrapped(|ui| {
                    for (i, &down) in d.buttons.iter().enumerate() {
                        ui.label(
                            RichText::new(format!(" {:02} ", i + 1))
                                .monospace()
                                .background_color(if down {
                                    accent
                                } else {
                                    Color32::from_gray(52)
                                })
                                .color(if down { Color32::BLACK } else { Color32::WHITE }),
                        );
                    }
                });
                for (i, s) in d.switches.iter().enumerate() {
                    ui.heading(format!(
                        "POV {}   {}",
                        i + 1,
                        ["·", "↑", "↗", "→", "↘", "↓", "↙", "←", "↖"]
                            .get(s.0 as usize)
                            .unwrap_or(&"?")
                    ));
                }
            });
        });
    }
}
pub fn run() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../packaging/swcc.png"))
        .expect("app icon");
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size([920., 720.]),
        ..Default::default()
    };
    eframe::run_native(
        "ApexInput",
        native,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            let options = cc
                .storage
                .and_then(|s| eframe::get_value(s, "controllers"))
                .unwrap_or_default();
            let feed = Arc::new(Mutex::new(None));
            let tx = Arc::downgrade(&feed);
            thread::spawn(move || monitor(tx));
            Ok(Box::new(App {
                options,
                feed,
                data: Ok(vec![]),
            }))
        }),
    )
}
