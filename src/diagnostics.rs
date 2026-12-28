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
    legacy_angle: Option<f32>,
    output: Option<i32>,
}
#[derive(Default, Clone)]
pub struct Record {
    pub signal: crate::precision::Signal,
    pub pad: crate::pad::Lab,
    pub read_error: bool,
    pub activity: crate::activity::Activity,
    history: VecDeque<Point>,
    range: Option<(i32, i32)>,
    counts: [usize; 3],
    rates: [f64; 3],
    rates_ready: bool,
    since: Option<Instant>,
    latency: f64,
    pub started: Option<Instant>,
    result: Option<Stats>,
    key: Option<(u16, i32, i32, u64, u16)>,
}
impl Record {
    pub fn steering_rate(&self) -> Option<f64> {
        self.rates_ready.then_some(self.rates[2])
    }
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
            self.rates_ready = true;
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
        while self.history.len() >= if s.precision.is_some() { 16384 } else { 4096 }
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
            legacy_angle: s
                .precision
                .is_none()
                .then_some(r.physical_input * s.rotation.physical as f32 * 0.5),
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
    path: String,
    driver: std::sync::Arc<std::sync::OnceLock<Option<String>>>,
    exporting: Option<std::thread::JoinHandle<io::Result<String>>>,
    seconds: u64,
    live: Option<Record>,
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
            "Surowy {} → kalibracja {}{unit} → korekta {}{unit}",
            "Raw {} → calibrated {}{unit} → corrected {}{unit}",
            r.raw,
            number(r.raw_input * factor, 4),
            number(corrected * factor, 4)
        ));
        if stage.is_some_and(|p| p.snapped) {
            ui.colored_label(accent(), tr("Wymuszone zero", "Snapped to zero"));
        }
        if role == Role::Steering && s.precision.is_none() {
            ui.label(localized!(
                "Po filtrze {} · próg {} kroków",
                "Filtered {} · threshold {} steps",
                r.filtered,
                axis.adaptive.threshold
            ));
        }
        ui.label(localized!(
            "Po stabilizacji {}{unit} → mapowanie {}% → cel {:?} = {}",
            "Stabilized {}{unit} → mapped {}% → target {:?} = {}",
            number(r.input * factor, 4),
            number(r.output * 100., 4),
            output::AXES[i].0,
            output::axis_value(i, r.output)
        ));
    }
}

/// A nonzero sensor deviation must never be shown as an exact zero.
pub fn number(v: f32, digits: usize) -> String {
    if v != 0. && v.abs() < 10_f32.powi(-(digits as i32)) {
        format!("{v:.3e}")
    } else {
        format!("{v:.digits$}")
    }
}

pub fn metrics(ui: &mut Ui, values: &[(&str, String)]) {
    let count = if values.len() == 2 && ui.available_width() < 450. {
        1
    } else if ui.available_width() >= 154. * values.len() as f32 {
        values.len()
    } else if values.len().is_multiple_of(2) && ui.available_width() >= 265. {
        2
    } else {
        1
    };
    for row in values.chunks(count.max(1)) {
        ui.columns(count, |columns| {
            for (column, (label, value)) in columns.iter_mut().zip(row) {
                column.spacing_mut().item_spacing.y = 2.;
                column.label(
                    egui::RichText::new(*label)
                        .color(crate::theme::muted())
                        .small(),
                );
                column.label(egui::RichText::new(value).monospace().strong());
            }
        });
    }
}
pub fn chart(ui: &mut Ui, height: f32) -> (egui::Rect, egui::Response) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(1.), height),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    let surface = crate::theme::color(21);
    painter.rect_filled(
        rect,
        7.,
        if surface.intensity() > 0.55 {
            surface.lerp_to_gamma(crate::theme::track(), 0.24)
        } else {
            surface
        },
    );
    let rect = rect.shrink(5.);
    let guide = egui::Stroke::new(1., crate::theme::track().gamma_multiply(0.55));
    painter.hline(rect.x_range(), rect.center().y, guide);
    for step in 1..4 {
        painter.vline(
            rect.left() + rect.width() * step as f32 / 4.,
            rect.y_range(),
            guide,
        );
    }
    (rect, response)
}

// Ask sysfs for the closest bound driver. Names and VID:PID do not identify
// the kernel module, in particular on devices supporting multiple protocols.
fn driver_name(path: &str) -> Option<String> {
    let event = std::path::Path::new(path).file_name()?;
    event.to_str()?.strip_prefix("event")?.parse::<u32>().ok()?;
    let link = std::fs::read_link(
        std::path::Path::new("/sys/class/input")
            .join(event)
            // The input node points directly to its parent device. Do
            // not climb to unrelated bus or hub drivers if this is absent.
            .join("device/device/driver"),
    )
    .ok()?;
    Some(link.file_name()?.to_str()?.to_owned())
}

fn connection(
    ui: &mut Ui,
    d: &Controller,
    status: &output::Status,
    driver: &str,
    rec: Option<&Record>,
) {
    use crate::theme::{card, muted};
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong(&d.name);
            if rec.is_some_and(|r| r.read_error) {
                crate::theme::badge(ui, tr("Błąd odczytu evdev", "evdev read error"), warning());
            } else {
                crate::theme::badge(ui, tr("Połączono · evdev", "Connected · evdev"), accent());
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.monospace(format!("VID:PID {}", d.ids));
            ui.label(&d.info.bus);
            ui.label(format!("{} · {driver}", tr("Sterownik", "Driver")));
            ui.colored_label(muted(), &d.path);
        });
        let Some(rec) = rec else {
            crate::pad::notice(ui);
            return;
        };
        match status {
            output::Status::Active {
                id,
                captured,
                source,
                ..
            } => {
                let here = id == &d.identity;
                ui.colored_label(
                    if here { accent() } else { muted() },
                    format!(
                        "uinput · {source} · {} · {}",
                        if here {
                            tr("ten interfejs", "this interface")
                        } else {
                            tr("inny interfejs", "other interface")
                        },
                        if captured.is_empty() {
                            tr("bez przechwytywania", "no grab")
                        } else {
                            tr("tryb wyłączny", "exclusive mode")
                        }
                    ),
                );
            }
            output::Status::Off => {
                ui.colored_label(
                    muted(),
                    tr(
                        "uinput i tryb wyłączny wyłączone",
                        "uinput and exclusive mode off",
                    ),
                );
            }
            output::Status::Failed(e) => {
                ui.colored_label(
                    warning(),
                    if matches!(e, output::Fault::Grab(_) | output::Fault::UnsafeGrab) {
                        tr("Błąd trybu wyłącznego", "Exclusive Mode Failed")
                    } else {
                        tr("Błąd wyjścia uinput", "uinput error")
                    },
                );
                ui.label(e.to_string());
            }
        }
        let [input, out, changes] = rec.rates;
        let rate = |v: f64| {
            if rec.rates_ready {
                format!("{v:.1}/s")
            } else {
                "—".to_owned()
            }
        };
        ui.separator();
        metrics(
            ui,
            &[
                (tr("Wejście evdev", "evdev input"), rate(input)),
                (
                    tr("Zmiany skrętu", "Steering changes"),
                    if rec.key.is_some() {
                        rate(changes)
                    } else {
                        "—".into()
                    },
                ),
                (
                    tr("Wyjście uinput", "uinput output"),
                    if matches!(status,output::Status::Active{id,..} if id==&d.identity) {
                        rate(out)
                    } else {
                        "—".into()
                    },
                ),
                (
                    tr("Przetwarzanie", "Processing"),
                    format!("{:.1} µs", rec.latency),
                ),
            ],
        );
        ui.weak(tr(
            "Liczba zdarzeń na sekundę bez SYN. Częstotliwość USB jest niezależna.",
            "Events per second excluding SYN. USB polling is independent.",
        ));
    });
}

// Reduce only display geometry, preserving extrema, discontinuities and
// their order. Full samples remain available for the test, CSV and hover.
fn plot(ui: &mut Ui, points: &[Point], i: usize, seconds: f32, min: i32, max: i32) {
    let Some(end) = points.last() else { return };
    let (label, color) = match i {
        0 => (tr("Surowy sygnał", "Raw input"), crate::theme::muted()),
        1 => (
            tr("Po filtracji", "Filtered input"),
            crate::theme::color(10),
        ),
        _ => ("uinput ABS_X", crate::theme::color(3)),
    };
    let value = |p: &Point| match i {
        0 => Some(p.raw),
        1 => Some(p.filtered),
        _ => p.output,
    };
    let text = |p: &Point| value(p).map_or("—".into(), |v| v.to_string());
    let (lo, hi) = if i == 2 { (-32768, 32767) } else { (min, max) };
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(color, format!("• {label}"));
        ui.monospace(text(end));
        ui.weak(format!("[{lo} … {hi}]"));
    });
    let (rect, response) = chart(ui, 70.);
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    if i == 2 && !points.iter().any(|p| p.output.is_some()) {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            tr("Brak raportów uinput", "No uinput reports"),
            egui::FontId::proportional(13.),
            crate::theme::muted(),
        );
        return;
    }
    let elapsed = |p: &Point| end.time.duration_since(p.time).as_secs_f32();
    let x = |p: &Point| rect.right() - rect.width() * elapsed(p) / seconds;
    let pos = |p: &Point, v: i32| {
        let y = (v as f64 - lo as f64) / hi.abs_diff(lo).max(1) as f64;
        egui::pos2(x(p), rect.bottom() - y as f32 * rect.height())
    };
    let stroke = egui::Stroke::new(1.6, color);
    let width = (rect.width() * ui.ctx().pixels_per_point()).ceil().max(1.) as usize;
    let mut line = Vec::<egui::Pos2>::with_capacity(points.len().min(width * 4));
    let draw = |line: &mut Vec<egui::Pos2>| {
        if line.len() == 1 {
            painter.circle_filled(line[0], 1.7, color);
            line.clear();
        } else if !line.is_empty() {
            painter.add(egui::Shape::line(std::mem::take(line), stroke));
        }
    };
    for block in points.chunks(points.len().div_ceil(width)) {
        let mut low = 0;
        let mut high = 0;
        if block.len() > 4 && block.iter().all(|p| value(p).is_some()) {
            for (j, p) in block.iter().enumerate().skip(1) {
                if value(p) < value(&block[low]) {
                    low = j;
                }
                if value(p) > value(&block[high]) {
                    high = j;
                }
            }
        }
        for (j, p) in block.iter().enumerate() {
            if low != high && j != 0 && j != low && j != high && j != block.len() - 1 {
                continue;
            }
            if let Some(v) = value(p) {
                let point = pos(p, v);
                let n = line.len();
                if n > 1 && line[n - 1].y == point.y && line[n - 2].y == point.y {
                    line[n - 1] = point;
                } else {
                    line.push(point);
                }
            } else {
                draw(&mut line);
            }
        }
    }
    draw(&mut line);
    if let Some(cursor) = response.hover_pos()
        && cursor.x >= x(&points[0])
    {
        let index = points
            .partition_point(|p| x(p) < cursor.x)
            .min(points.len() - 1);
        let sample = &points[index];
        painter.vline(x(sample), rect.y_range(), (1., crate::theme::muted()));
        response.on_hover_text(format!(
            "−{:.3} s · {label}   {}",
            elapsed(sample),
            text(sample)
        ));
    }
}

fn sampled_steering(ui: &mut Ui, rec: &Record) {
    let Some(end) = rec.history.back() else {
        return;
    };
    let Some(filtered) = end.legacy_angle else {
        return;
    };
    let last = [end.angle as f32, filtered];
    let mut low = last;
    let mut high = last;
    for p in rec.history.iter().rev() {
        let Some(angle) = p.legacy_angle else { break };
        if end.time.duration_since(p.time) > Duration::from_secs(4) {
            break;
        }
        for (i, v) in [p.angle as f32, angle].into_iter().enumerate() {
            low[i] = low[i].min(v);
            high[i] = high[i].max(v);
        }
    }
    let pair = |a: f32, b: f32| format!("{}° → {}°", number(a, 4), number(b, 4));
    crate::theme::card(ui, |ui| {
        ui.strong(tr("Próbki skrętu · 4 s", "Steering samples · 4 s"));
        metrics(
            ui,
            &[
                (
                    tr("Drgania w spoczynku (p-p)", "Rest jitter (p-p)"),
                    pair(high[0] - low[0], high[1] - low[1]),
                ),
                (tr("Błąd środka", "Center error"), pair(last[0], last[1])),
            ],
        );
        ui.weak(tr("Przed i po filtracji. W trybie klasycznym krótkie skoki między próbkami mogą być niewidoczne.","Before and after filtering. Legacy mode can miss spikes between samples."));
    });
}

impl Panel {
    fn history(&mut self, ui: &mut Ui, min: i32, max: i32) {
        let Some(rec) = &mut self.live else { return };
        if self.frozen.as_ref().is_some_and(|r| r.key != rec.key) {
            self.frozen = None;
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Historia osi", "Axis history"));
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
        let view = self.frozen.as_mut().unwrap_or(rec);
        let Some(end) = view.history.back().copied() else {
            return;
        };
        let seconds = self.seconds as f32;
        let points = view.history.make_contiguous();
        let start =
            points.partition_point(|p| end.time.duration_since(p.time).as_secs_f32() > seconds);
        let points = &points[start..];
        for i in 0..3 {
            plot(ui, points, i, seconds, min, max);
        }
        ui.horizontal_wrapped(|ui| {
            ui.weak(format!("−{} s … 0 s", self.seconds));
            if ui
                .add_enabled(
                    self.exporting.is_none(),
                    egui::Button::new(tr("Eksportuj CSV", "Export CSV")),
                )
                .clicked()
            {
                let snapshot = points.to_vec();
                match std::thread::Builder::new().spawn(move || export(&snapshot)) {
                    Ok(job) => self.exporting = Some(job),
                    Err(e) => self.message = e.to_string(),
                }
            }
        });
        if self.exporting.as_ref().is_some_and(|job| job.is_finished())
            && let Some(job) = self.exporting.take()
        {
            self.message = job.join().map_or_else(
                |_| tr("Błąd zapisu CSV", "CSV export failed").into(),
                |result| result.unwrap_or_else(|e| e.to_string()),
            );
        }
        if self.exporting.is_some() {
            ui.spinner();
        } else if !self.message.is_empty() {
            ui.label(&self.message);
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        d: &Controller,
        s: &mut Settings,
        status: &output::Status,
        monitor: &crate::input::Monitor,
    ) -> bool {
        if self.id != d.identity || self.path != d.path || self.seconds == 0 {
            *self = Self {
                id: d.identity.clone(),
                path: d.path.clone(),
                seconds: 15,
                ..Default::default()
            };
            let path = d.path.clone();
            let driver = self.driver.clone();
            if std::thread::Builder::new()
                .spawn(move || {
                    let _ = driver.set(driver_name(&path));
                })
                .is_err()
            {
                let _ = self.driver.set(None);
            }
        }
        let driver = match self.driver.get() {
            Some(Some(name)) => name.as_str(),
            Some(None) => tr("niedostępny", "unavailable"),
            None => "…",
        };
        if d.info.kind.pad() {
            // Gamepads only collect stick history, never wheel telemetry.
            connection(ui, d, status, driver, None);
            crate::theme::card(ui, |ui| crate::dashboard::raw_axes(ui, d));
            return false;
        }
        // A busy input thread should never stall rendering. Reuse the
        // preceding snapshot when the worker is updating telemetry.
        if let Ok(records) = monitor.records.try_lock() {
            if let Some(record) = records.get(&d.identity) {
                let snapshot = self.live.get_or_insert_with(Record::default);
                // Reuse the largest allocation while the diagnostic page is visible.
                snapshot.history.clone_from(&record.history);
                snapshot.key = record.key;
                snapshot.rates = record.rates;
                snapshot.rates_ready = record.rates_ready;
                snapshot.started = record.started;
                snapshot.result.clone_from(&record.result);
                snapshot.range = record.range;
                snapshot.latency = record.latency;
                snapshot.read_error = record.read_error;
                snapshot.signal.clone_from(&record.signal);
                snapshot.activity.clone_from(&record.activity);
            } else {
                self.live = None;
            }
        }
        let Some(rec) = &self.live else {
            ui.weak(tr(
                "Oczekiwanie na dane wejściowe…",
                "Waiting for input data…",
            ));
            return false;
        };
        let mut changed = false;
        connection(ui, d, status, driver, Some(rec));
        if s.precision.is_some() {
            rec.signal.show(ui, s);
        } else {
            sampled_steering(ui, rec);
        }
        crate::theme::card(ui, |ui| {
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
                changed = true;
            }
            ui.collapsing(
                tr("Etapy przetwarzania osi", "Axis processing stages"),
                |ui| stages(ui, d, s),
            );
        });
        let Some((code, min, max, _, _)) = rec.key else {
            ui.weak(tr(
                "Przypisz skręt, aby zobaczyć wykresy kierownicy.",
                "Assign steering to view wheel graphs.",
            ));
            return changed;
        };
        let Some(axis) = d.axes.iter().find(|a| a.code.0 == code) else {
            return changed;
        };
        let span = max.abs_diff(min);
        let range = rec.range;
        let started = rec.started;
        let result = rec.result.clone();
        crate::theme::card(ui, |ui| {
            if let Some((low, high)) = range {
                ui.weak(localized!(
                    "{:?} · {} poziomów nominalnie · min {low} · max {high}",
                    "{:?} · {} nominal levels · min {low} · max {high}",
                    axis.code,
                    u64::from(span) + 1
                ));
            }
            if s.precision.is_none() {
                ui.label(localized!(
                    "Szum · {}   Przesunięcie środka · {}°",
                    "Sensor noise · {}   Center offset · {}°",
                    axis.adaptive
                        .noise
                        .map(|n| format!("{}°", number(n, 4)))
                        .unwrap_or("—".into()),
                    number(axis.adaptive.offset, 4)
                ));
            }
            self.history(ui, min, max);
        });
        ui.separator();
        ui.strong(tr("Stabilność środka", "Center stability"));
        ui.label(tr("Pozostaw kierownicę nieruchomo na środku przez 10 s. Ruch wpływa na wynik. Pomiar nie ocenia zużycia.","Keep the wheel still at center for 10 s. Movement affects results. This does not assess wear."));
        if let Some(start) = started {
            ui.add(egui::ProgressBar::new(
                (start.elapsed().as_secs_f32() / 10.).min(1.),
            ));
        } else if ui
            .button(tr("Test stabilności · 10 s", "Stability test · 10 s"))
            .clicked()
            && let Ok(mut records) = monitor.records.lock()
            && let Some(r) = records.get_mut(&d.identity)
        {
            r.result = None;
            r.started = Some(Instant::now());
        }
        if let Some(v) = result {
            let when = v.samples[0].0;
            if ui
                .button(tr("Porównaj z Balanced", "Compare with Balanced"))
                .on_hover_text(tr(
                    "Porównaj skręt bez zmiany profilu.",
                    "Preview steering without changing the profile.",
                ))
                .clicked()
            {
                let mut balanced = s.clone();
                if let Some(c) = &mut balanced.precision {
                    *c = Default::default();
                } else {
                    balanced.stabilization.balanced_steering(&d.ids);
                }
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
                    if let Some(c) = &mut s.precision {
                        *c = Default::default();
                    } else {
                        s.stabilization.balanced_steering(&d.ids);
                    }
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
            ui.label(localized!(
                "Mediana {:.2} · σ {:.3} · rozstęp {:.0} · maks. odchylenie {:.2} · szum σ ≈ {}°",
                "Median {:.2} · σ {:.3} · peak-to-peak {:.0} · max deviation {:.2} · noise σ ≈ {}°",
                v.median,
                v.sd,
                v.jitter,
                v.deviation,
                number(v.degrees as f32, 5)
            ));
            if s.precision.is_some() {
                return changed;
            }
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
        legacy_angle: None,
        output: None,
    });
    let v = stats(&points).unwrap();
    assert_eq!((v.median, v.jitter, v.deviation), (2., 4., 3.));
    assert!((v.sd - 1.5).abs() < 1e-8);
    assert_eq!(v.degrees, 0.75);
}

#[test]
fn bounded_history_only_has_output_while_active() {
    let d = wheel_fixture();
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

#[cfg(test)]
fn wheel_fixture() -> Controller {
    Controller {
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
    }
}

#[test]
fn narrow_and_wide_diagnostics_keep_values_visible() {
    use crate::{
        customize::{Appearance, palette},
        i18n::{self, Language},
    };
    let d = wheel_fixture();
    let s = Settings::new(&d.axes);
    let mut record = Record::default();
    let first = Instant::now();
    for i in 0..4000 {
        record.push(
            &d,
            &s,
            1,
            1,
            (i % 300 != 0).then_some((1, i)),
            Duration::from_micros(50),
        );
        if let Some(p) = record.history.back_mut() {
            p.time = first + Duration::from_millis(i as u64);
            p.raw = if i % 19 == 0 { 255 } else { 128 };
        }
    }
    for (preset, language) in [(0, Language::Pl), (6, Language::En)] {
        i18n::set(language);
        let ctx = egui::Context::default();
        crate::theme::apply(
            &ctx,
            &Appearance {
                preset,
                colors: palette(preset),
                ..Default::default()
            },
        );
        for width in [340., 548., 1010., 1600.] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 1800.),
                )),
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| {
                let mut panel = Panel {
                    live: Some(record.clone()),
                    seconds: 5,
                    ..Default::default()
                };
                connection(ui, &d, &output::Status::Off, "test", Some(&record));
                sampled_steering(ui, &record);
                record.activity.show(ui, false);
                crate::theme::card(ui, |ui| panel.history(ui, 0, 255));
                assert!(
                    ui.min_rect().right() <= width + 1.,
                    "width {width}, right {}",
                    ui.min_rect().right()
                );
            });
            output.drop_without_applying_deltas();
        }
    }
    i18n::set(Language::Pl);
}

#[test]
fn tiny_offsets_remain_visible() {
    assert_eq!(number(0., 4), "0.0000");
    assert_ne!(number(0.000001, 4), "0.0000");
}
