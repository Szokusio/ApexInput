//! Compare two steering configurations using the same real samples, without uinput.
use crate::{
    i18n::tr,
    input::{Axis, SteeringFilter},
    mapping::Role,
    output,
    settings::Settings,
    stabilization::{Config, Preset, Runtime},
};
use std::time::Instant;

pub struct Preview {
    settings: Settings,
    filter: SteeringFilter,
    runtime: Runtime,
    pub changes: usize,
    pub nonzero: usize,
    pub max: i32,
    last: Option<i32>,
}
impl Preview {
    pub fn new(settings: Settings) -> Option<Self> {
        let (code, reference, config) = settings.steering()?;
        Some(Self {
            settings,
            filter: SteeringFilter::new(code, reference, config),
            runtime: Default::default(),
            changes: 0,
            nonzero: 0,
            max: 0,
            last: None,
        })
    }
    pub fn sample(&mut self, axis: &Axis, now: Instant) -> Option<i32> {
        let mut clean = axis.clone();
        clean.adaptive = Default::default();
        clean.filtered = None;
        clean.stages = Default::default();
        clean.smoothed = Default::default();
        let axes = std::slice::from_mut(&mut clean);
        self.filter
            .run(axes, now, Some((&self.settings, &mut self.runtime)));
        let value = output::axis_value(0, self.settings.reading(Role::Steering, axes)?.output);
        if self.last.is_some_and(|v| v != value) {
            self.changes += 1;
        }
        self.last = Some(value);
        self.nonzero += usize::from(value != 0);
        self.max = self.max.max(value.abs());
        Some(value)
    }
    pub fn summary(&self) -> String {
        localized!(
            "zmiany ABS_X {} · próbki poza zerem {} · maks. |ABS_X| {}",
            "ABS_X changes {} · nonzero samples {} · max |ABS_X| {}",
            self.changes,
            self.nonzero,
            self.max
        )
    }
}

pub fn compare(path: &str, profiles: &mut crate::profiles::Profiles) -> Result<(), String> {
    use crate::input::{State, scan};
    use std::time::Duration;
    let mut state = State::default();
    let handles = scan(&mut state);
    let (d, device) = state
        .devices
        .iter_mut()
        .zip(handles)
        .find(|(d, _)| d.path == path)
        .ok_or_else(|| {
            tr(
                "Brak dostępnego kontrolera pod podaną ścieżką",
                "No accessible controller at this path",
            )
            .to_owned()
        })?;
    d.sample(&device).map_err(|e| e.to_string())?;
    let bank = profiles.restore_device(d);
    if let Some(error) = profiles.error(&d.identity) {
        return Err(error.to_owned());
    }
    let mut s = bank.current().settings.clone();
    let missing = tr(
        "Przypisz i skalibruj oś skrętu",
        "Assign and calibrate steering",
    );
    let code = s.steering().ok_or(missing)?.0;
    let mut active = Preview::new(s.clone()).ok_or(missing)?;
    if let Some(c) = &mut s.precision {
        *c = Default::default();
    }
    s.stabilization = Config::preset(Preset::Balanced, crate::stabilization::test_device(&d.ids));
    let mut balanced = Preview::new(s).ok_or(missing)?;
    println!(
        "{} · {} · {:?} · {}",
        d.name,
        d.ids,
        code,
        tr(
            "Pozostaw koło nieruchomo przez 10 s",
            "Hold the wheel still for 10 s"
        )
    );
    let start = Instant::now();
    let (mut low, mut high, mut n) = (i32::MAX, i32::MIN, 0);
    while start.elapsed() < Duration::from_secs(10) {
        d.sample(&device).map_err(|e| e.to_string())?;
        let axis = d.axes.iter().find(|a| a.code == code).ok_or(missing)?;
        let now = Instant::now();
        active.sample(axis, now).ok_or(missing)?;
        balanced.sample(axis, now).ok_or(missing)?;
        low = low.min(axis.value);
        high = high.max(axis.value);
        n += 1;
        std::thread::sleep(Duration::from_millis(16));
    }
    println!("{} {n} · evdev {low} … {high}", tr("Próbki", "Samples"));
    println!("{} · {}", bank.current().name, active.summary());
    println!("Balanced · {}", balanced.summary());
    println!(
        "{}",
        tr(
            "Podgląd bez zapisu i bez uinput.",
            "Preview only, no writes or uinput."
        )
    );
    Ok(())
}

#[test]
fn pxn_comparison_counts_held_bias_and_motion_separately() {
    let mut axis = Axis {
        code: evdev::AbsoluteAxisCode::ABS_X,
        min: -32768,
        max: 32767,
        value: 178,
        filtered: None,
        stages: Default::default(),
        smoothed: Default::default(),
        adaptive: Default::default(),
    };
    let mut settings = Settings::new(std::slice::from_ref(&axis));
    settings
        .bindings
        .get_mut(&Role::Steering)
        .unwrap()
        .calibration
        .center = 37;
    settings.rotation.snap_tenths = 15;
    settings.stabilization = Config::legacy();
    let mut original = Preview::new(settings.clone()).unwrap();
    settings.stabilization = Config::preset(Preset::Balanced, true);
    let mut balanced = Preview::new(settings).unwrap();
    let now = Instant::now();
    for _ in 0..5 {
        assert!(original.sample(&axis, now).unwrap() > 0);
        assert_eq!(balanced.sample(&axis, now), Some(0));
    }
    assert_eq!((original.nonzero, original.changes), (5, 0));
    axis.value = 1000;
    assert!(balanced.sample(&axis, now).unwrap() > 0);
    assert_eq!(balanced.changes, 1);
}
