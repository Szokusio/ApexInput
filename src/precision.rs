use crate::{
    i18n::tr,
    input::Axis,
    mapping::{Calibration, Role},
    settings::Settings,
    stabilization::{Gate, Stage},
};
use eframe::egui::{self, Ui};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, PartialEq, Clone, Copy)]
pub struct Config {
    pub enabled: bool,
    dead: u16,
    enter: u16,
    exit: u16,
    adaptive: bool,
    strength: u8,
    spikes: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            dead: 64,
            enter: 32,
            exit: 64,
            adaptive: true,
            strength: 50,
            spikes: true,
        }
    }
}
impl Config {
    pub fn valid(self) -> bool {
        self.enter <= self.exit && self.exit <= 4096 && self.dead <= 4096 && self.strength <= 100
    }
}
#[derive(Default)]
pub struct Filter {
    config: Option<Config>,
    gate: Gate,
    last: Option<(Instant, f32)>,
    pending: Option<(Instant, f32)>,
    velocity: f32,
    output: f32,
}
impl Filter {
    fn update(&mut self, c: Config, x: f32, now: Instant) -> f32 {
        if self.config != Some(c) {
            *self = Self {
                config: Some(c),
                ..Default::default()
            };
        }
        if !c.enabled {
            return x;
        }
        let enter = c.enter as f32 / 32767.;
        let exit = c.dead.max(c.exit) as f32 / 32767.;
        let mut alpha = 1.;
        if let Some((time, previous)) = self.last {
            let delta = (x - previous).abs();
            // Confirm an isolated jump with the next event or a fresh kernel snapshot.
            let continuing = (x - previous) * self.velocity > 0.
                && delta <= self.velocity.abs() * 2.
                && now.duration_since(time) < Duration::from_millis(20);
            if c.spikes && !continuing && delta > 0.015625 && x.abs() > exit {
                match self.pending {
                    Some((start, v))
                        if (v - previous) * (x - previous) > 0. && (x - v).abs() <= delta =>
                    {
                        if x == v && now.duration_since(start) < Duration::from_millis(5) {
                            return self.output;
                        }
                    }
                    _ => {
                        self.pending = Some((now, x));
                        return self.output;
                    }
                }
            }
            self.pending = None;
            if x == previous {
                return self.output;
            }
            self.velocity = x - previous;
            let dt = now.duration_since(time).as_secs_f32().clamp(0.001, 0.016);
            if c.adaptive && x.abs() < 1. && x * previous >= 0. {
                let speed = delta / dt;
                let tau = 0.00016 * c.strength as f32 / (1. + (speed / 0.18).powi(2));
                alpha = dt / (dt + tau);
            }
        }
        self.last = Some((now, x));
        let target = self.gate.update(x, enter, exit, 1., 0.);
        // Do not keep turning in the old direction while the driver reverses.
        if (target - self.output) * self.velocity < 0. {
            alpha = 1.;
        }
        self.output = if target == 0. || alpha == 1. {
            target
        } else {
            self.output + alpha * (target - self.output)
        };
        self.output
    }
    pub fn apply(&mut self, c: Config, a: &mut Axis, cal: Calibration, now: Instant) {
        let corrected = cal.normalize(Role::Steering, a.value);
        let input = self.update(c, corrected, now);
        a.stages[0] = Some(Stage {
            input,
            corrected,
            advanced: true,
            snapped: input == 0.,
        });
        a.filtered = None;
    }
}

#[derive(Default, Clone, Copy)]
pub struct Batch {
    n: u32,
    sum: f64,
    min: i32,
    max: i32,
    low: [f32; 2],
    high: [f32; 2],
    last: [f32; 2],
    raw: i32,
}
impl Batch {
    pub fn observe(&mut self, a: &Axis) {
        if let Some(stage) = a.stages[0] {
            let pair = [stage.corrected, stage.input];
            self.merge(Self {
                n: 1,
                sum: a.value as f64,
                min: a.value,
                max: a.value,
                low: pair,
                high: pair,
                last: pair,
                raw: a.value,
            });
        }
    }
    fn merge(&mut self, b: Self) {
        if b.n == 0 {
            return;
        }
        if self.n == 0 {
            *self = b;
            return;
        }
        self.n += b.n;
        self.sum += b.sum;
        self.min = self.min.min(b.min);
        self.max = self.max.max(b.max);
        for i in 0..2 {
            self.low[i] = self.low[i].min(b.low[i]);
            self.high[i] = self.high[i].max(b.high[i]);
        }
        self.last = b.last;
        self.raw = b.raw;
    }
    fn estimate(self, mut cal: Calibration) -> Option<(i32, u16)> {
        if self.n == 0
            || self.low[0] < -0.02
            || self.high[0] > 0.02
            || self.high[0] - self.low[0] > 0.005
        {
            return None;
        }
        cal.center = (self.sum / self.n as f64).round() as i32;
        if cal.center <= cal.min || cal.center >= cal.max {
            return None;
        }
        let radius = [self.min, self.max]
            .map(|x| cal.normalize(Role::Steering, x).abs())
            .into_iter()
            .fold(0., f32::max);
        Some((cal.center, (radius * 32768. * 1.25).ceil() as u16 + 4))
    }
}

#[derive(Default, Clone)]
pub struct Signal {
    config: Option<Config>,
    window: std::collections::VecDeque<(Instant, Batch)>,
    output: Option<i32>,
    measurement: Option<(Instant, Batch, bool)>,
}
impl Signal {
    pub fn push(&mut self, c: Option<Config>, b: Batch, output: Option<i32>, failed: bool) {
        if self.config != c || failed || b.n == 0 {
            *self = Self {
                config: c,
                ..Default::default()
            };
        }
        if failed || b.n == 0 {
            return;
        }
        self.output = output;
        let now = Instant::now();
        if let Some((start, total, done)) = &mut self.measurement
            && !*done
        {
            total.merge(b);
            *done = now.duration_since(*start) >= Duration::from_secs(4);
        }
        while self
            .window
            .front()
            .is_some_and(|(t, _)| now.duration_since(*t) >= Duration::from_secs(4))
        {
            self.window.pop_front();
        }
        if let Some((t, last)) = self.window.back_mut()
            && now.duration_since(*t) < Duration::from_millis(20)
        {
            last.merge(b)
        } else {
            self.window.push_back((now, b))
        }
    }
    pub fn show(&self, ui: &mut Ui, s: &Settings) {
        use crate::diagnostics::{chart, metrics, number};
        use crate::theme::{card, muted};
        let Some((end, _)) = self.window.back() else {
            return;
        };
        if self.config != s.precision {
            return;
        }
        let mut all = Batch::default();
        for (_, b) in &self.window {
            all.merge(*b)
        }
        let half = s.rotation.physical as f32 / 2.;
        let degrees = |v: f32| format!("{}°", number(v * half, 4));
        let jitter = |i: usize| degrees(all.high[i] - all.low[i]);
        let colors = [muted(), crate::theme::color(10)];
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(tr("Skręt na żywo", "Live steering"));
                ui.colored_label(
                    muted(),
                    format!("4 s   ·   min {}   max {}", all.min, all.max),
                );
            });
            metrics(
                ui,
                &[
                    ("evdev", all.raw.to_string()),
                    (tr("Po kalibracji", "Calibrated"), number(all.last[0], 6)),
                    (tr("Po filtracji", "Filtered"), number(all.last[1], 6)),
                    (
                        "uinput ABS_X",
                        self.output.map_or("—".into(), |x| x.to_string()),
                    ),
                ],
            );
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(colors[0], tr("• Przed filtracją", "• Before filtering"));
                ui.colored_label(colors[1], tr("• Po filtracji", "• After filtering"));
            });
            let amplitude = all
                .low
                .into_iter()
                .chain(all.high)
                .map(f32::abs)
                .fold(0., f32::max);
            let (rect, response) = chart(ui, 112.);
            if ui.is_rect_visible(rect) {
                let painter = ui.painter_at(rect);
                let scale = (rect.height() / 2. - 4.) / amplitude.max(f32::EPSILON);
                let x = |t: Instant| {
                    rect.right() - rect.width() * end.duration_since(t).as_secs_f32() / 4.
                };
                for (i, color) in colors.into_iter().enumerate() {
                    let mut line = Vec::with_capacity(self.window.len());
                    for (t, b) in &self.window {
                        let point = |y: f32| egui::pos2(x(*t), rect.center().y - y * scale);
                        if b.low[i] != b.high[i] {
                            painter.line_segment([point(b.low[i]), point(b.high[i])], (1., color));
                        }
                        line.push(point(b.last[i]));
                    }
                    if let Some(&last) = line.last() {
                        painter.circle_filled(last, 2., color);
                    }
                    painter.add(egui::Shape::line(line, (1.6, color)));
                }
                if let Some(cursor) = response.hover_pos()
                    && let Some((t, b)) = self.window.iter().min_by(|(a, _), (b, _)| {
                        (x(*a) - cursor.x)
                            .abs()
                            .total_cmp(&(x(*b) - cursor.x).abs())
                    })
                    && (x(*t) - cursor.x).abs() < rect.width() * 0.03
                {
                    painter.vline(x(*t), rect.y_range(), (1., muted()));
                    response.on_hover_text(format!(
                        "−{:.3} s   ·   evdev {} … {}\n{} → {}",
                        end.duration_since(*t).as_secs_f32(),
                        b.min,
                        b.max,
                        degrees(b.last[0]),
                        degrees(b.last[1])
                    ));
                }
            }
            ui.horizontal_wrapped(|ui| {
                ui.weak("−4 s … 0 s");
                ui.weak(format!("{} ±{}", tr("Skala", "Scale"), degrees(amplitude)));
            });
            metrics(
                ui,
                &[
                    (
                        tr("Drgania w spoczynku (p-p)", "Rest jitter (p-p)"),
                        format!("{} → {}", jitter(0), jitter(1)),
                    ),
                    (
                        tr("Błąd środka", "Center error"),
                        format!("{} → {}", degrees(all.last[0]), degrees(all.last[1])),
                    ),
                ],
            );
            ui.weak(tr(
                "Porównaj wartości przy nieruchomym kole. Kreska przy uinput oznacza brak raportu.",
                "Compare values with the wheel still. A dash for uinput means no report.",
            ));
        });
    }
}

fn controls(ui: &mut Ui, selection: &mut Option<Config>) {
    ui.strong(tr(
        "Zaawansowane filtrowanie skrętu",
        "Advanced Steering Filtering",
    ));
    ui.horizontal_wrapped(|ui| {
        for (name, value, hint) in [
            (
                tr("Surowe wejście", "Raw Input"),
                Some(Config {
                    enabled: false,
                    ..Default::default()
                }),
                tr(
                    "Zachowuje kalibrację i mapowanie.",
                    "Keeps calibration and mapping.",
                ),
            ),
            (
                "Balanced",
                Some(Config::default()),
                tr(
                    "Strefa 64, progi 32 i 64.",
                    "Deadzone 64, thresholds 32 and 64.",
                ),
            ),
            (
                tr("Precyzja", "Precision"),
                Some(Config {
                    dead: 96,
                    exit: 96,
                    enter: 48,
                    strength: 85,
                    ..Default::default()
                }),
                tr(
                    "Szersza strefa i mocniejsze wygładzanie.",
                    "Wider deadzone and stronger smoothing.",
                ),
            ),
            (
                tr("Klasyczny", "Legacy"),
                None,
                tr(
                    "Przywraca wcześniejsze filtry i progi w stopniach.",
                    "Restores legacy filters and thresholds in degrees.",
                ),
            ),
        ] {
            ui.selectable_value(selection, value, name)
                .on_hover_text(hint);
        }
    });
    let Some(c) = selection else { return };
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(
            &mut c.enabled,
            tr("Włącz Anti-Jitter", "Enable Anti-Jitter"),
        );
        if ui
            .button(tr("Przywróć domyślne", "Reset to Defaults"))
            .on_hover_text(tr(
                "Przywróć Balanced bez zmiany kalibracji.",
                "Restore Balanced without changing calibration.",
            ))
            .clicked()
        {
            *c = Config::default();
        }
    });
    ui.add_enabled_ui(c.enabled, |ui| {
        ui.label(tr(
            "Martwa strefa środka · jednostki int16",
            "Center Deadzone · int16 units",
        ));
        ui.spacing_mut().slider_width = (ui.available_width() - 96.).clamp(72., 320.);
        ui.add(egui::Slider::new(&mut c.dead, 0..=4096))
            .on_hover_text(tr(
                "Próg skaluje się do zakresu po każdej stronie środka.",
                "The threshold scales to each side of the calibrated center.",
            ));
        ui.collapsing(
            tr("Histereza i wygładzanie", "Hysteresis and smoothing"),
            |ui| {
                ui.spacing_mut().slider_width = (ui.available_width() - 166.).clamp(56., 274.);
                ui.strong(tr(
                    "Histereza środka · jednostki int16",
                    "Center Hysteresis · int16 units",
                ));
                ui.add(egui::Slider::new(&mut c.enter, 0..=4096).text(tr("Wejście", "Entry")));
                c.exit = c.exit.max(c.enter);
                ui.add(egui::Slider::new(&mut c.exit, c.enter..=4096).text(tr("Wyjście", "Exit")));
                ui.weak(tr(
                    "Wyjście ze środka wyznacza większy z progów martwej strefy i wyjścia.",
                    "Center release uses the larger of deadzone and exit.",
                ));
                ui.checkbox(
                    &mut c.adaptive,
                    tr("Wygładzanie adaptacyjne", "Adaptive Smoothing"),
                )
                .on_hover_text(tr(
                    "Szybszy skręt zmniejsza siłę wygładzania.",
                    "Faster steering reduces smoothing.",
                ));
                ui.add_enabled(
                    c.adaptive,
                    egui::Slider::new(&mut c.strength, 0..=100)
                        .suffix("%")
                        .text(tr("Siła", "Strength")),
                );
                ui.checkbox(&mut c.spikes, tr("Odrzucanie skoków", "Spike Rejection"))
                    .on_hover_text(tr(
                        "Potwierdzenie dużego skoku może opóźnić początek gwałtownego skrętu.",
                        "Confirming a large step may delay the start of a sudden turn.",
                    ));
            },
        );
    });
}

pub fn editor(ui: &mut Ui, s: &mut Settings, id: &str, monitor: &crate::input::Monitor) {
    use crate::theme::{card, warning};
    card(ui, |ui| controls(ui, &mut s.precision));
    let Some(c) = &mut s.precision else { return };
    let Some((signal, rate)) = monitor.records.lock().ok().and_then(|records| {
        let r = records.get(id)?;
        Some((r.signal.clone(), r.steering_rate()))
    }) else {
        ui.weak(tr("Oczekiwanie na odczyt osi…", "Waiting for axis data…"));
        return;
    };
    card(ui, |ui| {
        ui.strong(tr(
            "Automatyczne wykrywanie szumu",
            "Automatic Noise Detection",
        ));
        ui.weak(tr(
            "Pozostaw kierownicę nieruchomo na środku przez 4 s.",
            "Keep the wheel still at center for 4 s.",
        ));
        let current = signal.config == Some(*c) && !signal.window.is_empty();
        let measuring = signal.measurement.is_some_and(|(_, _, done)| !done);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    current && !measuring,
                    egui::Button::new(tr("Kalibruj szum", "Calibrate Noise")),
                )
                .clicked()
                && let Ok(mut records) = monitor.records.lock()
                && let Some(r) = records.get_mut(id)
                && r.signal.config == Some(*c)
            {
                r.signal.measurement = Some((Instant::now(), Batch::default(), false));
            }
            if let Some(rate) = rate {
                ui.label(localized!(
                    "Skręt evdev · {rate:.1} zmian/s",
                    "Steering evdev · {rate:.1} changes/s"
                ));
            }
        });
        if current
            && let Some((start, b, done)) = signal.measurement
            && let Some(binding) = s.bindings.get_mut(&Role::Steering)
        {
            if !done {
                ui.add(
                    egui::ProgressBar::new((start.elapsed().as_secs_f32() / 4.).min(1.))
                        .show_percentage(),
                );
            } else if let Some((center, dead)) = b.estimate(binding.calibration) {
                ui.label(format!(
                    "{} {} … {}   →   {} {}   ±{}",
                    tr("Szum", "Noise"),
                    b.min,
                    b.max,
                    tr("Środek", "Center"),
                    center,
                    dead
                ));
                if ui
                    .button(tr("Zastosuj pomiar", "Apply measurement"))
                    .clicked()
                {
                    binding.calibration.center = center;
                    s.manual_center = true;
                    s.revision = s.revision.wrapping_add(1);
                    c.dead = dead;
                    c.exit = dead;
                    c.enter = dead / 2;
                    c.enabled = true;
                }
            } else {
                ui.colored_label(
                    warning(),
                    tr(
                        "Wykryto ruch lub przesunięcie. Powtórz pomiar.",
                        "Motion or offset detected. Repeat measurement.",
                    ),
                );
            }
        }
    });
    signal.show(ui, s);
}

#[cfg(test)]
mod tests {
    use super::*;
    const REST: [i32; 15] = [0, -22, 0, 7, 10, 7, 45, 0, 11, 8, 6, 14, 16, 8, 0];
    fn axis() -> Axis {
        Axis {
            code: evdev::AbsoluteAxisCode::ABS_X,
            min: -32768,
            max: 32767,
            value: 0,
            filtered: None,
            stages: Default::default(),
            smoothed: Default::default(),
            adaptive: Default::default(),
        }
    }
    fn trace(c: Config, values: &[i32]) -> Vec<f32> {
        let start = Instant::now();
        let mut f = Filter::default();
        let mut a = axis();
        let cal = Calibration::from_axis(&a);
        values
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                a.value = v;
                f.apply(c, &mut a, cal, start + Duration::from_millis(i as u64 * 4));
                a.stages[0].unwrap().input
            })
            .collect()
    }
    #[test]
    fn gt900_rest_is_zero_through_mapping() {
        let mut a = axis();
        for degrees in [270, 900] {
            let mut s = Settings::new(std::slice::from_ref(&a));
            s.precision = Some(Config::default());
            s.rotation.set_physical(degrees);
            let mut preview = crate::idle::Preview::new(s).unwrap();
            for v in REST {
                a.value = v;
                assert_eq!(preview.sample(&a, Instant::now()), Some(0));
            }
            assert_eq!(preview.changes, 0);
        }
    }
    #[test]
    fn hysteresis_requires_release_then_reentry() {
        let v = trace(Config::default(), &[0, 64, 65, 48, 32, 45, 64, -64, -65, 0]);
        assert_eq!(&v[..2], &[0., 0.]);
        assert!(v[2] > 0. && v[3] > 0.);
        assert_eq!(&v[4..8], &[0.; 4]);
        assert!(v[8] < 0.);
        assert_eq!(v[9], 0.);
    }
    #[test]
    fn isolated_jump_and_fast_turn() {
        let v = trace(
            Config::default(),
            &[0, 10000, 0, 5000, 10000, 15000, 20000, 0],
        );
        assert_eq!(v[..3], [0.; 3]);
        for (actual, raw) in v[4..7].iter().zip([10000., 15000., 20000.]) {
            assert!((actual - raw / 32767.).abs() < 0.003)
        }
        assert_eq!(v[7], 0.);
    }
    #[test]
    fn slow_turn_is_continuous_and_holds_still() {
        let mut values: Vec<_> = (64..180).collect();
        values.extend([179; 8]);
        let v = trace(Config::default(), &values);
        assert!(
            v[..116]
                .windows(2)
                .all(|p| p[1] > p[0] && p[1] - p[0] < 0.00004)
        );
        assert!(v[116..].iter().all(|x| *x == v[115]));
    }
    #[test]
    fn endpoints_survive_asymmetric_calibration_and_inversion() {
        for (min, center, max) in [(-32768, 0, 32767), (0, 128, 255), (10, 900, 4095)] {
            for inverted in [true, false] {
                let cal = Calibration {
                    min,
                    center,
                    max,
                    inverted,
                };
                let mut a = Axis { min, max, ..axis() };
                let mut f = Filter::default();
                let now = Instant::now();
                for (i, value) in [center, min, min, center, max, max, center]
                    .into_iter()
                    .enumerate()
                {
                    a.value = value;
                    f.apply(
                        Config::default(),
                        &mut a,
                        cal,
                        now + Duration::from_millis(i as u64 * 8),
                    );
                    if i != 1 && i != 4 {
                        assert_eq!(
                            a.stages[0].unwrap().input,
                            cal.normalize(Role::Steering, value)
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn raw_bypasses_gate_spikes_and_smoothing() {
        let v = trace(
            Config {
                enabled: false,
                ..Default::default()
            },
            &[0, 7, -22, 32767, -32768, 0],
        );
        assert_eq!(v, [0., 7. / 32767., -22. / 32768., 1., -1., 0.]);
    }
    #[test]
    fn batch_keeps_extremes_and_rejects_movement() {
        let mut a = axis();
        let cal = Calibration::from_axis(&a);
        let mut f = Filter::default();
        let mut b = Batch::default();
        for x in REST {
            a.value = x;
            f.apply(Config::default(), &mut a, cal, Instant::now());
            b.observe(&a);
        }
        assert_eq!((b.min, b.max, b.low[1], b.high[1]), (-22, 45, 0., 0.));
        let (center, dead) = b.estimate(cal).unwrap();
        assert!((0..=12).contains(&center) && dead >= 45);
        for x in [3000, 0] {
            a.value = x;
            f.apply(Config::default(), &mut a, cal, Instant::now());
            b.observe(&a);
        }
        assert!(b.estimate(cal).is_none());
    }
    #[test]
    fn filter_controls_and_live_graph_fit_narrow_and_hidpi_views() {
        use crate::{
            customize::{Appearance, palette},
            i18n::{self, Language},
        };
        let mut a = axis();
        let mut s = Settings::new(std::slice::from_ref(&a));
        s.precision = Some(Config::default());
        let initial = s.clone();
        let mut signal = Signal {
            config: s.precision,
            ..Default::default()
        };
        let mut filter = Filter::default();
        let now = Instant::now();
        for (i, v) in REST.into_iter().enumerate() {
            a.value = v;
            let cal = Calibration::from_axis(&a);
            filter.apply(Config::default(), &mut a, cal, now);
            let mut batch = Batch::default();
            batch.observe(&a);
            signal
                .window
                .push_back((now + Duration::from_millis(i as u64 * 40), batch));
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
            ctx.memory_mut(|m| m.set_everything_is_visible(true));
            for (width, scale) in [(340., 2.), (548., 1.), (1010., 1.5), (1600., 1.)] {
                let mut input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 1800.),
                    )),
                    ..Default::default()
                };
                if let Some(viewport) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
                    viewport.native_pixels_per_point = Some(scale);
                }
                let output = ctx.run_ui(input, |ui| {
                    crate::theme::card(ui, |ui| controls(ui, &mut s.precision));
                    signal.show(ui, &s);
                    assert!(
                        ui.min_rect().right() <= width + 1.,
                        "width {width}, right {}",
                        ui.min_rect().right()
                    );
                });
                output.drop_without_applying_deltas();
            }
        }
        assert!(initial == s);
        i18n::set(Language::Pl);
    }
}
