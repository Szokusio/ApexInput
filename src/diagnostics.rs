use crate::{
    accent, i18n::tr, input::Controller, mapping::Role, output, settings::Settings, warning,
};
use eframe::egui::{self, Ui};
use std::{
    collections::{HashMap, VecDeque},
    io::{self, Write},
    time::{Duration, Instant},
};
pub type Records = HashMap<String, Record>;
#[derive(Clone, Copy)]
struct Point {
    time: Instant,
    raw: i32,
    filtered: i32,
    angle: f64,
    output: Option<i32>,
}
#[derive(Default, Clone)]
pub struct Record {
    pub pad: crate::pad::Lab,
    pub read_error: bool,
    pub activity: crate::activity::Activity,
    history: VecDeque<Point>,
    range: Option<(i32, i32)>,
    counts: [usize; 3],
    rates: [f64; 3],
    since: Option<Instant>,
    latency: f64,
    pub started: Option<Instant>,
    result: Option<Stats>,
    key: Option<(u16, i32, i32, u64, u16)>,
}
impl Record {
    pub fn add_output(&mut self, n: usize) {
        self.counts[1] += n;
    }
    pub fn push(
        &mut self,
        d: &Controller,
        s: &Settings,
        input: usize,
        changes: usize,
        output: Option<(usize, i32)>,
        latency: Duration,
    ) {
        let now = Instant::now();
        let axis = s
            .bindings
            .get(&Role::Steering)
            .and_then(|b| d.axes.iter().find(|a| a.code == b.code));
        let key = axis.map(|a| (a.code.0, a.min, a.max, s.revision, s.rotation.physical));
        if self.key != key {
            *self = Self {
                activity: std::mem::take(&mut self.activity),
                key,
                ..Default::default()
            }
        }
        self.latency = latency.as_secs_f64() * 1e6;
        self.counts[0] += input;
        self.counts[1] += output.map_or(0, |v| v.0);
        self.counts[2] += changes;
        let elapsed = now
            .duration_since(*self.since.get_or_insert(now))
            .as_secs_f64();
        if elapsed >= 1. {
            self.rates = self.counts.map(|n| n as f64 / elapsed);
            self.counts = [0; 3];
            self.since = Some(now)
        }
        let Some(r) = s.reading(Role::Steering, &d.axes) else {
            return;
        };
        let range = self.range.get_or_insert((r.raw, r.raw));
        range.0 = range.0.min(r.raw);
        range.1 = range.1.max(r.raw);
        while self.history.len() >= 4096
            || self
                .history
                .front()
                .is_some_and(|p| now.duration_since(p.time) > Duration::from_secs(60))
        {
            self.history.pop_front();
        }
        self.history.push_back(Point {
            time: now,
            raw: r.raw,
            filtered: r.filtered,
            angle: f64::from(r.raw_input) * f64::from(s.rotation.physical) / 2.,
            output: output.map(|v| v.1),
        });
        if let Some(start) = self.started
            && now.duration_since(start) >= Duration::from_secs(10)
        {
            self.started = None;
            let samples: Vec<_> = self
                .history
                .iter()
                .filter(|p| {
                    p.time >= start && p.time.duration_since(start) <= Duration::from_secs(10)
                })
                .copied()
                .collect();
            self.result = stats(&samples);
        }
    }
}
#[derive(Clone)]
struct Stats {
    samples: std::sync::Arc<[(Instant, i32)]>,
    median: f64,
    sd: f64,
    jitter: f64,
    deviation: f64,
    degrees: f64,
}
fn stats(points: &[Point]) -> Option<Stats> {
    if points.len() < 2 {
        return None;
    }
    let mut v: Vec<_> = points.iter().map(|p| f64::from(p.raw)).collect();
    v.sort_by(f64::total_cmp);
    let n = v.len();
    let median = (v[n / 2] + v[(n - 1) / 2]) / 2.;
    let sd = |values: &[f64]| {
        let mean = values.iter().sum::<f64>() / n as f64;
        (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64).sqrt()
    };
    Some(Stats {
        samples: points.iter().map(|p| (p.time, p.raw)).collect(),
        median,
        sd: sd(&v),
        jitter: v[n - 1] - v[0],
        deviation: (median - v[0]).max(v[n - 1] - median),
        degrees: sd(&points.iter().map(|p| p.angle).collect::<Vec<_>>()),
    })
}
#[derive(Default)]
pub struct Panel {
    seconds: u64,
    frozen: Option<Record>,
    id: String,
    message: String,
    comparison: Option<(Instant, String, String)>,
}
fn export(points: &[Point]) -> io::Result<String> {
    let path = std::env::current_dir()?.join(format!(
        "swcc-{}.csv",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
    ));
    let mut file = io::BufWriter::new(std::fs::File::create_new(&path)?);
    writeln!(file, "seconds,raw,filtered,virtual_abs_x")?;
    for p in points {
        writeln!(
            file,
            "{:.6},{},{},{}",
            p.time.duration_since(points[0].time).as_secs_f64(),
            p.raw,
            p.filtered,
            p.output.map(|n| n.to_string()).unwrap_or_default()
        )?;
    }
    file.flush()?;
    Ok(path.display().to_string())
}
fn stages(ui: &mut Ui, d: &Controller, s: &Settings) {
    for (i, role) in Role::ALL.into_iter().enumerate() {
        let Some(r) = s.reading(role, &d.axes) else {
            continue;
        };
        let b = s.bindings[&role];
        let Some(axis) = d.axes.iter().find(|a| a.code == b.code) else {
            continue;
        };
        let stage = axis.stages[i];
        let factor = if i == 0 {
            f32::from(s.rotation.physical) * 0.5
        } else {
            100.
        };
        let unit = if i == 0 { "°" } else { "%" };
        let corrected = if i == 0 {
            s.rotation.adjust(r.raw_input, axis.adaptive.offset)
        } else {
            r.raw_input
        };
        let corrected = stage.map_or(corrected, |v| v.corrected);
        ui.strong(format!("{} · {:?}", role.label(), b.code));
        ui.label(localized!(
            "Surowy {} → kalibracja {:.3}{unit} → korekta {:.3}{unit}",
            "Raw {} → calibrated {:.3}{unit} → corrected {:.3}{unit}",
            r.raw,
            r.raw_input * factor,
            corrected * factor
        ));
        if stage.is_some_and(|p| p.snapped) {
            ui.colored_label(accent(), tr("Wymuszone zero", "Snapped to zero"));
        }
        if role == Role::Steering {
            ui.label(localized!(
                "Po filtrze {} · próg {} kroków",
                "Filtered {} · threshold {} steps",
                r.filtered,
                axis.adaptive.threshold
            ));
        }
        ui.label(localized!(
            "Po stabilizacji {:.3}{unit} → mapowanie {:.3}% → cel {:?} = {}",
            "Stabilized {:.3}{unit} → mapped {:.3}% → target {:?} = {}",
            r.input * factor,
            r.output * 100.,
            output::AXES[i].0,
            output::axis_value(i, r.output)
        ));
    }
}

impl Panel {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        d: &Controller,
        s: &mut Settings,
        status: &output::Status,
        monitor: &crate::input::Monitor,
    ) -> bool {
        if self.id != d.identity {
            *self = Self {
                id: d.identity.clone(),
                seconds: 15,
                ..Default::default()
            }
        }
        let mut changed = false;
        ui.heading(tr("Diagnostyka", "Diagnostics"));
        ui.label(tr("Połączono", "Connected"));
        match status {
            output::Status::Active {
                id,
                captured,
                source,
                ..
            } => {
                ui.label(format!(
                    "uinput ✓ {source} · {} {} · {}",
                    tr("Tryb wyłączny", "Exclusive mode"),
                    if !captured.is_empty() { "✓" } else { "–" },
                    if id == &d.identity {
                        tr("ten interfejs", "this interface")
                    } else {
                        tr("inny interfejs", "other interface")
                    }
                ));
            }
            output::Status::Off => {
                ui.label(tr(
                    "uinput i tryb wyłączny wyłączone",
                    "uinput and exclusive mode off",
                ));
            }
            output::Status::Failed(e) => {
                if matches!(e, output::Fault::Grab(_) | output::Fault::UnsafeGrab) {
                    ui.colored_label(
                        warning(),
                        tr("Błąd trybu wyłącznego", "Exclusive Mode Failed"),
                    );
                }
                ui.colored_label(warning(), e.to_string());
            }
        }
        let Some(rec) = monitor.records.lock().unwrap().get(&d.identity).cloned() else {
            return false;
        };
        let [input, out, changes] = rec.rates;
        ui.label(localized!(
            "Wejście fizyczne {input:.1} zd./s · Wyjście wirtualne {out:.1} zd./s · Przetwarzanie {:.1} µs",
            "Physical Input {input:.1} events/s · Virtual Output {out:.1} events/s · Processing latency {:.1} µs",
            rec.latency
        ));
        ui.label(tr(
            "Zdarzenia evdev i uinput bez SYN. To nie jest częstotliwość USB.",
            "evdev and uinput events excluding SYN. This is not USB polling rate.",
        ));
        if s.stabilization.monitor {
            rec.activity.show(
                ui,
                rec.read_error || matches!(status, output::Status::Failed(_)),
            );
        } else if ui
            .button(tr(
                "Włącz monitor aktywności wejścia",
                "Enable Input Activity Monitor",
            ))
            .clicked()
        {
            s.stabilization.monitor = true;
            s.stabilization.preset = crate::stabilization::Preset::Custom;
            return true;
        }
        ui.collapsing(
            tr("Etapy przetwarzania osi", "Axis processing stages"),
            |ui| stages(ui, d, s),
        );
        let Some((code, min, max, _, _)) = rec.key else {
            ui.label(tr("Przypisz skręt", "Assign steering"));
            return false;
        };
        let Some(axis) = d.axes.iter().find(|a| a.code.0 == code) else {
            return false;
        };
        if self.frozen.as_ref().is_some_and(|r| r.key != rec.key) {
            self.frozen = None;
        }
        let span = max.abs_diff(min);
        if let Some((low, high)) = rec.range {
            ui.label(localized!("Oś skrętu · {} poziomów nominalnie · min {low} · max {high} · {changes:.1} zmian/s","Steering · {} nominal levels · min {low} · max {high} · {changes:.1} changes/s",u64::from(span)+1));
        }
        ui.label(localized!(
            "Szum · {}   Przesunięcie środka · {:.3}°",
            "Sensor noise · {}   Center offset · {:.3}°",
            axis.adaptive
                .noise
                .map(|n| format!("{n:.3}°"))
                .unwrap_or("—".into()),
            axis.adaptive.offset
        ));
        ui.horizontal_wrapped(|ui| {
            for t in [5, 15, 30, 60] {
                ui.selectable_value(&mut self.seconds, t, format!("{t} s"));
            }
            if ui
                .button(if self.frozen.is_some() {
                    tr("Wznów", "Resume")
                } else {
                    tr("Zatrzymaj", "Pause")
                })
                .clicked()
            {
                self.frozen = if self.frozen.is_some() {
                    None
                } else {
                    Some(rec.clone())
                };
            }
        });
        let view = self.frozen.as_ref().unwrap_or(&rec);
        if let Some(end) = view.history.back() {
            let seconds = self.seconds as f32;
            let points: Vec<_> = view
                .history
                .iter()
                .filter(|p| end.time.duration_since(p.time).as_secs_f32() <= seconds)
                .copied()
                .collect();
            for (i, label) in [
                tr("Surowy sygnał", "Raw input"),
                tr("Po filtracji", "Filtered input"),
                tr("Wyjście wirtualne", "Virtual output"),
            ]
            .iter()
            .enumerate()
            {
                let value = match i {
                    0 => Some(end.raw),
                    1 => Some(end.filtered),
                    _ => end.output,
                };
                let (lo, hi) = if i == 2 { (-32768, 32767) } else { (min, max) };
                ui.horizontal(|ui| {
                    ui.strong(*label);
                    ui.colored_label(accent(), value.map(|n| n.to_string()).unwrap_or("—".into()));
                    ui.weak(format!("[{lo} … {hi}]"));
                });
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 65.),
                    egui::Sense::hover(),
                );
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 4., crate::theme::color(21));
                let guide = egui::Stroke::new(1., egui::Color32::from_gray(53));
                painter.hline(rect.x_range(), rect.center().y, guide);
                for step in 1..5 {
                    painter.vline(
                        rect.left() + rect.width() * step as f32 / 5.,
                        rect.y_range(),
                        guide,
                    );
                }
                let pos = |p: &Point| -> Option<egui::Pos2> {
                    let y = if i == 2 {
                        (p.output? as f32 + 32768.) / 65535.
                    } else {
                        ((if i == 0 { p.raw } else { p.filtered }) as f32 - min as f32)
                            / span.max(1) as f32
                    };
                    Some(egui::pos2(
                        rect.right()
                            - rect.width() * end.time.duration_since(p.time).as_secs_f32()
                                / seconds,
                        rect.bottom() - y * rect.height(),
                    ))
                };
                let mut line = vec![];
                for p in &points {
                    if let Some(v) = pos(p) {
                        line.push(v)
                    } else if !line.is_empty() {
                        painter.add(egui::Shape::line(
                            std::mem::take(&mut line),
                            egui::Stroke::new(1.5, crate::theme::color(10)),
                        ));
                    }
                }
                if !line.is_empty() {
                    painter.add(egui::Shape::line(
                        line,
                        egui::Stroke::new(1.5, crate::theme::color(10)),
                    ));
                }
            }
            ui.horizontal(|ui| {
                ui.weak(format!("−{} s", self.seconds));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak("0 s");
                });
            });
            if ui.button(tr("Eksportuj CSV", "Export CSV")).clicked() {
                self.message = export(&points).unwrap_or_else(|e| e.to_string());
            }
            ui.label(&self.message);
        }
        ui.separator();
        ui.label(tr("Pozostaw kierownicę nieruchomo na środku przez 10 s. Ruch wpływa na wynik. Pomiar nie ocenia zużycia.","Keep the wheel still at center for 10 s. Movement affects results. This does not assess wear."));
        if let Some(start) = rec.started {
            ui.add(egui::ProgressBar::new(
                (start.elapsed().as_secs_f32() / 10.).min(1.),
            ));
        } else if ui
            .button(tr("Test stabilności · 10 s", "Stability test · 10 s"))
            .clicked()
            && let Some(r) = monitor.records.lock().unwrap().get_mut(&d.identity)
        {
            r.result = None;
            r.started = Some(Instant::now());
        }
        if let Some(v) = rec.result {
            let when = v.samples[0].0;
            if ui
                .button(tr(
                    "Porównaj skręt z Balanced bez zmiany profilu",
                    "Preview Balanced steering without changing the profile",
                ))
                .clicked()
            {
                let mut balanced = s.clone();
                balanced.stabilization.balanced_steering(&d.ids);
                let replay = |settings: Settings| -> Option<String> {
                    let mut preview = crate::idle::Preview::new(settings)?;
                    let mut sample = axis.clone();
                    for &(time, value) in v.samples.iter() {
                        sample.value = value;
                        preview.sample(&sample, time)?;
                    }
                    Some(preview.summary())
                };
                self.comparison = replay(s.clone())
                    .zip(replay(balanced))
                    .map(|(old, new)| (when, old, new));
            }
            if let Some((id, current, balanced)) = &self.comparison
                && *id == when
            {
                ui.label(localized!(
                    "Profil w momencie porównania · {current}",
                    "Profile at comparison time · {current}"
                ));
                ui.label(format!("Balanced · {balanced}"));
                if ui
                    .button(tr(
                        "Zastosuj Balanced tylko dla skrętu",
                        "Apply Balanced to steering only",
                    ))
                    .clicked()
                {
                    s.stabilization.balanced_steering(&d.ids);
                    changed = true;
                }
            }
            let strength = (v.jitter * 12500. / f64::from(span.max(1)))
                .ceil()
                .clamp(1., 100.) as u8;
            let snap = (30. * v.degrees).ceil().min(20.) as u8;
            let config = crate::anti_jitter::FilterConfig {
                strength,
                automatic: false,
                enabled: true,
            };
            ui.label(localized!("Mediana {:.2} · σ {:.3} · rozstęp {:.0} · maks. odchylenie {:.2} · szum σ ≈ {:.3}°","Median {:.2} · σ {:.3} · peak-to-peak {:.0} · max deviation {:.2} · noise σ ≈ {:.3}°",v.median,v.sd,v.jitter,v.deviation,v.degrees));
            ui.label(format!(
                "Anti-Jitter {} ({strength}%) · Center Snap {:.1}°",
                config.threshold(min, max),
                f32::from(snap) / 10.
            ));
            if ui
                .button(tr("Zastosuj zalecenia", "Apply recommendations"))
                .clicked()
            {
                s.filter = config;
                s.rotation.snap_tenths = snap;
                changed = true
            }
        }
        changed
    }
}
#[test]
fn measurement() {
    let points = [1, 2, 2, 5].map(|raw| Point {
        time: Instant::now(),
        raw,
        filtered: raw,
        angle: raw as f64 / 2.,
        output: None,
    });
    let v = stats(&points).unwrap();
    assert_eq!((v.median, v.jitter, v.deviation), (2., 4., 3.));
    assert!((v.sd - 1.5).abs() < 1e-8);
    assert_eq!(v.degrees, 0.75);
}

#[test]
fn bounded_history_only_has_output_while_active() {
    let d = Controller {
        path: String::new(),
        identity: String::new(),
        name: String::new(),
        ids: String::new(),
        buttons: vec![],
        pressed: vec![],
        pad: Default::default(),
        info: Default::default(),
        can_grab: false,
        axes: vec![crate::input::Axis {
            code: evdev::AbsoluteAxisCode::ABS_X,
            min: 0,
            max: 255,
            value: 128,
            filtered: Some(127),
            adaptive: Default::default(),
            stages: Default::default(),
            smoothed: Default::default(),
        }],
    };
    let mut record = Record::default();
    let mut settings = Settings::new(&d.axes);
    for _ in 0..4100 {
        record.push(&d, &settings, 0, 0, None, Duration::ZERO)
    }
    assert_eq!(record.history.len(), 4096);
    assert!(record.history.iter().all(|p| p.output.is_none()));
    record.push(
        &d,
        &settings,
        1,
        1,
        Some((1, -256)),
        Duration::from_micros(20),
    );
    assert_eq!(record.history.back().unwrap().output, Some(-256));
    settings.revision += 1;
    record.push(&d, &settings, 0, 0, None, Duration::ZERO);
    assert_eq!(record.history.len(), 1);
}
