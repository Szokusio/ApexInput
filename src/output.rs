//! Virtual wheel output. Created and driven exclusively by the input worker.
use crate::exclusive::{Capture, Mode};
use crate::{i18n::tr, input::Controller, mapping::Role, settings::Settings};
use evdev::{
    AbsInfo, AbsoluteAxisCode as Code, AbsoluteAxisEvent, AttributeSet, BusType, Device,
    InputEvent, InputId, KeyCode, KeyEvent, UinputAbsSetup, uinput::VirtualDevice,
};
use std::{fmt, io};

pub const NAME: &str = "SWCC Virtual Wheel";
const VENDOR: u16 = 0x5357;
const PRODUCT: u16 = 0x4343;
pub const BUTTONS: u8 = 32;

pub fn is_ours(device: &Device) -> bool {
    let id = device.input_id();
    own_id(device.name(), id.vendor(), id.product())
}

fn own_id(name: Option<&str>, v: u16, p: u16) -> bool {
    name == Some(NAME) || (v == VENDOR && p == PRODUCT)
}
#[test]
fn virtual_exclusion() {
    assert!(own_id(None, VENDOR, PRODUCT));
    assert!(own_id(Some(NAME), 0, 1));
    assert!(!own_id(None, 0x054c, 0x0ce6));
}
pub fn game_button(code: u16) -> bool {
    matches!(code, 0x100..=0x109 | 0x120..=0x13e | 0x150..=0x151 | 0x220..=0x223 | 0x2c0..=0x2e7)
}

pub fn destination(settings: &Settings, index: usize, code: KeyCode) -> u8 {
    settings.buttons.get(&code.0).copied().unwrap_or_else(|| {
        if index < usize::from(BUTTONS) {
            index as u8 + 1
        } else {
            0
        }
    })
}

// The first 12 standardized joystick keys, followed by extra joystick buttons.
// Never advertise or emit keyboard or mouse events, including for imported maps.
pub fn output_key(index: u8) -> KeyCode {
    if index < 12 {
        KeyCode(KeyCode::BTN_TRIGGER.0 + u16::from(index))
    } else {
        KeyCode(KeyCode::BTN_TRIGGER_HAPPY1.0 + u16::from(index - 12))
    }
}

#[derive(Clone, PartialEq, Default)]
pub enum Status {
    #[default]
    Off,
    Active {
        id: String,
        source: String,
        captured: Vec<String>,
        skipped: Vec<String>,
    },
    Failed(Fault),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    Disconnected,
    Calibration,
    UnsafeGrab,
    Grab(String),
    Output(String),
    Permission,
}

impl From<io::Error> for Fault {
    fn from(e: io::Error) -> Self {
        if e.kind() == io::ErrorKind::PermissionDenied {
            Self::Permission
        } else {
            Self::Output(e.to_string())
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disconnected => f.write_str(tr(
                "Odłączono źródło. Po podłączeniu włącz wyjście ponownie.",
                "Source disconnected. Enable output again after reconnecting.",
            )),
            Self::Calibration => f.write_str(tr(
                "Przypisz kierownicę i sprawdź kalibrację wszystkich przypisanych osi.",
                "Assign steering and check all assigned axis calibrations.",
            )),
            Self::Permission => f.write_str(tr(
                "Brak dostępu do /dev/uinput. Sprawdź instrukcję w README.md.",
                "Access to /dev/uinput denied. See README.md.",
            )),
            Self::UnsafeGrab => f.write_str(tr(
                "Tryb wyłączny wymaga osobnego interfejsu kontrolera.",
                "Exclusive mode requires a dedicated controller interface.",
            )),
            Self::Grab(reason) => write!(
                f,
                "{} — {reason}",
                tr("Nie można przejąć urządzenia", "Unable to grab the device")
            ),
            Self::Output(reason) => write!(f, "uinput — {reason}"),
        }
    }
}

pub const AXES: [(Code, i32, i32); 6] = [
    (Code::ABS_X, -32768, 32767),
    (Code::ABS_GAS, 0, 65535),
    (Code::ABS_BRAKE, 0, 65535),
    (Code::ABS_Z, 0, 65535),
    (Code::ABS_HAT0X, -1, 1),
    (Code::ABS_HAT0Y, -1, 1),
];

#[derive(Default)]
struct Edges {
    held: Vec<KeyCode>,
    released: std::collections::HashMap<KeyCode, std::time::SystemTime>,
}
impl Edges {
    fn replay(
        &mut self,
        source: &Controller,
        s: &Settings,
        previous: &Report,
        events: &[InputEvent],
    ) -> Vec<Report> {
        let mut reports = Vec::new();
        let mut state = previous.clone();
        for e in events {
            match e.event_type() {
                evdev::EventType::KEY => {
                    let key = KeyCode(e.code());
                    if !source.buttons.contains(&key) {
                        continue;
                    }
                    match e.value() {
                        0 => {
                            self.held.retain(|k| *k != key);
                            self.released.insert(key, e.timestamp());
                        }
                        1 if !self.held.contains(&key) => {
                            let window = std::time::Duration::from_millis(
                                s.stabilization.debounce_ms.into(),
                            );
                            if !s.stabilization.exempt.contains(&key.0)
                                && self.released.get(&key).is_some_and(|last| {
                                    e.timestamp()
                                        .duration_since(*last)
                                        .is_ok_and(|dt| dt < window)
                                })
                            {
                                continue;
                            }
                            self.held.push(key);
                        }
                        _ => continue,
                    }
                    state.buttons = button_mask(source, s, &self.held);
                }
                evdev::EventType::ABSOLUTE => {
                    let code = Code(e.code());
                    if !matches!(code, Code::ABS_HAT0X | Code::ABS_HAT0Y)
                        || s.bindings.values().any(|b| b.code == code)
                    {
                        continue;
                    }
                    if let Some(axis) = source.axes.iter().find(|a| a.code == code) {
                        let mut sample = axis.clone();
                        sample.value = e.value();
                        if let Some(v) = sample.fraction() {
                            state.axes[if code == Code::ABS_HAT0X { 4 } else { 5 }] =
                                (v * 2. - 1.).round() as i32;
                        }
                    }
                }
                _ => continue,
            }
            if &state != reports.last().unwrap_or(previous) {
                reports.push(state.clone());
            }
        }
        self.held.clone_from(&source.pressed);
        reports
    }
}

fn button_mask(source: &Controller, settings: &Settings, pressed: &[KeyCode]) -> u32 {
    let mut mask = 0;
    for (index, &key) in source.buttons.iter().enumerate() {
        if pressed.contains(&key) {
            let target = destination(settings, index, key);
            if (1..=BUTTONS).contains(&target) {
                mask |= 1 << (target - 1);
            }
        }
    }
    mask
}

#[derive(Default, Debug, PartialEq, Clone)]
struct Report {
    axes: [i32; 6],
    buttons: u32,
}

pub fn axis_value(index: usize, value: f32) -> i32 {
    let (_, min, max) = AXES[index];
    let scale = if value < 0. { -min } else { max };
    (value * scale as f32).round().clamp(min as f32, max as f32) as i32
}
impl Report {
    fn read(source: &Controller, settings: &Settings) -> Result<Self, Fault> {
        let mut report = Self::default();
        for (i, role) in Role::ALL.into_iter().enumerate() {
            if role != Role::Steering && !settings.bindings.contains_key(&role) {
                continue;
            }
            let value = settings
                .reading(role, &source.axes)
                .ok_or(Fault::Calibration)?
                .output;
            report.axes[i] = axis_value(i, value);
        }
        for (i, &(code, _, _)) in AXES.iter().enumerate().skip(4) {
            if !settings.bindings.values().any(|b| b.code == code)
                && let Some(hat) = source.axes.iter().find(|a| a.code == code)
                && let Some(pos) = hat.fraction()
            {
                report.axes[i] = (pos * 2. - 1.).round() as i32;
            }
        }
        report.buttons = button_mask(source, settings, &source.pressed);
        Ok(report)
    }

    fn changes(&self, previous: &Self) -> Vec<InputEvent> {
        let mut events = Vec::new();
        for (i, &(code, _, _)) in AXES.iter().enumerate() {
            if self.axes[i] != previous.axes[i] {
                events.push(*AbsoluteAxisEvent::new(code, self.axes[i]));
            }
        }
        let changed = self.buttons ^ previous.buttons;
        for i in 0..BUTTONS {
            if changed & (1 << i) != 0 {
                events.push(*KeyEvent::new(
                    output_key(i),
                    i32::from(self.buttons & (1 << i) != 0),
                ));
            }
        }
        events
    }
}

type Profiles = std::collections::HashMap<String, Settings>;

pub fn links_ready(s: &Settings, devices: &[Controller], profiles: &Profiles) -> bool {
    s.sources.iter().enumerate().all(|(i, id)| {
        let Some(id) = id else { return true };
        let Some(d) = devices.iter().find(|d| &d.identity == id) else {
            return false;
        };
        if d.info.kind.pad() {
            return false;
        }
        let Some(settings) = profiles.get(id) else {
            return false;
        };
        if i == 0 {
            !d.buttons.is_empty() && d.pressed.is_empty()
        } else {
            settings
                .reading(Role::ALL[i], &d.axes)
                .is_some_and(|r| r.output <= 0.02 && r.raw_input <= 0.015)
        }
    })
}

#[derive(Default)]
struct Links {
    nodes: [Option<(String, String)>; 4],
    buttons: Edges,
}
impl Links {
    fn new(source: &Controller, s: &Settings, devices: &[Controller]) -> Result<Self, Fault> {
        let mut links = Self::default();
        for (i, id) in s.sources.iter().enumerate() {
            let Some(id) = id else { continue };
            let d = devices
                .iter()
                .find(|d| d.identity == *id && id != &source.identity)
                .ok_or(Fault::Disconnected)?;
            if i == 0 {
                if d.buttons.is_empty() {
                    return Err(Fault::Calibration);
                }
                links.buttons.held.clone_from(&d.pressed);
            }
            links.nodes[i] = Some((id.clone(), d.path.clone()));
        }
        Ok(links)
    }

    fn merge(
        &mut self,
        devices: &[Controller],
        profiles: &Profiles,
        events: &[Vec<InputEvent>],
        previous: &Report,
        report: &mut Report,
        mut edges: Vec<Report>,
    ) -> Result<Vec<Report>, Fault> {
        for (i, node) in self.nodes.iter().enumerate() {
            let Some((id, path)) = node else { continue };
            let (index, d) = find_source(devices, id, path)?;
            if d.info.kind.pad() {
                return Err(Fault::Calibration);
            }
            let settings = profiles.get(id).ok_or(Fault::Calibration)?;
            if i != 0 {
                let v = settings
                    .reading(Role::ALL[i], &d.axes)
                    .ok_or(Fault::Calibration)?;
                report.axes[i] = axis_value(i, v.output);
                continue;
            }
            let held = button_mask(d, settings, &self.buttons.held);
            for edge in &mut edges {
                edge.buttons |= held;
            }
            let base = report.buttons;
            let mut state = edges.last().unwrap_or(previous).clone();
            for edge in self.buttons.replay(d, settings, previous, &events[index]) {
                state.buttons = base | edge.buttons;
                if edges.last().unwrap_or(previous) != &state {
                    edges.push(state.clone());
                }
            }
            report.buttons |= button_mask(d, settings, &d.pressed);
        }
        Ok(edges)
    }
}

pub struct Wheel {
    links: Links,
    device: VirtualDevice,
    // Keep the grab on the original open file across periodic enumeration.
    // evdev::Device releases EVIOCGRAB on drop, including error paths.
    pub capture: Capture,
    pub id: String,
    path: String,
    pub settings: Settings,
    previous: Report,
    edges: Edges,
}

fn find_source<'a>(
    sources: &'a [Controller],
    id: &str,
    path: &str,
) -> Result<(usize, &'a Controller), Fault> {
    sources
        .iter()
        .enumerate()
        .find(|(_, d)| d.identity == id && d.path == path)
        .ok_or(Fault::Disconnected)
}

impl Wheel {
    pub fn start(
        source: &Controller,
        handle: &Device,
        settings: Settings,
        mode: Mode,
        devices: &[Controller],
        handles: &[Device],
    ) -> Result<Self, Fault> {
        if source.info.kind.pad() || is_ours(handle) {
            return Err(Fault::Disconnected);
        }
        Report::read(source, &settings)?;
        if mode != Mode::Shared && !crate::exclusive::eligible(handle) {
            return Err(Fault::UnsafeGrab);
        }
        let links = Links::new(source, &settings, devices)?;
        let keys: AttributeSet<KeyCode> = (0..BUTTONS).map(output_key).collect();
        let mut builder = VirtualDevice::builder()?
            .name(NAME)
            .input_id(InputId::new(BusType::BUS_VIRTUAL, VENDOR, PRODUCT, 1))
            .with_keys(&keys)?;
        for (code, min, max) in AXES {
            builder = builder.with_absolute_axis(&UinputAbsSetup::new(
                code,
                AbsInfo::new(0, min, max, 0, 0, 0),
            ))?;
        }
        let device = builder.build()?;
        let capture = Capture::start(mode, source, handle, devices, handles)?;
        Ok(Self {
            device,
            links,
            capture,
            id: source.identity.clone(),
            path: source.path.clone(),
            settings,
            previous: Report::default(),
            edges: Edges {
                held: source.pressed.clone(),
                ..Default::default()
            },
        })
    }

    pub fn status(&self, source: &Controller) -> Status {
        Status::Active {
            id: self.id.clone(),
            source: source.name.clone(),
            captured: self.capture.paths(),
            skipped: self.capture.skipped.clone(),
        }
    }

    pub fn send(
        &mut self,
        sources: &[Controller],
        profiles: &Profiles,
        events: &[Vec<InputEvent>],
        sent: &mut Vec<InputEvent>,
    ) -> Result<i32, Fault> {
        let (index, source) = find_source(sources, &self.id, &self.path)?;
        let mut report = Report::read(source, &self.settings)?;
        let primary = self
            .edges
            .replay(source, &self.settings, &self.previous, &events[index]);
        for edge in self.links.merge(
            sources,
            profiles,
            events,
            &self.previous,
            &mut report,
            primary,
        )? {
            self.emit(edge, sent)?;
        }
        self.emit(report, sent)?;
        Ok(self.previous.axes[0])
    }

    fn emit(&mut self, report: Report, sent: &mut Vec<InputEvent>) -> io::Result<()> {
        let events = report.changes(&self.previous);
        if !events.is_empty() {
            self.device.emit(&events)?;
            sent.extend(events);
        }
        self.previous = report;
        Ok(())
    }
}

impl Drop for Wheel {
    fn drop(&mut self) {
        let _ = self.emit(Report::default(), &mut Vec::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        input::{Axis, Monitor},
        mapping::Calibration,
    };
    use std::{
        thread,
        time::{Duration, Instant},
    };

    fn axis(code: Code, value: i32) -> Axis {
        Axis {
            code,
            min: 0,
            max: 255,
            value,
            filtered: None,
            adaptive: Default::default(),
            stages: Default::default(),
            smoothed: Default::default(),
        }
    }

    fn controller() -> Controller {
        Controller {
            name: String::new(),
            path: String::new(),
            identity: String::new(),
            ids: String::new(),
            axes: vec![
                axis(Code::ABS_X, 128),
                axis(Code::ABS_GAS, 0),
                axis(Code::ABS_BRAKE, 0),
            ],
            buttons: vec![KeyCode::BTN_SOUTH, KeyCode::BTN_EAST],
            pad: Default::default(),
            info: Default::default(),
            can_grab: false,
            pressed: vec![],
        }
    }

    #[test]
    fn report_uses_calibrated_filtered_output_and_unassigned_axes_rest() {
        let mut d = controller();
        let mut settings = Settings::new(&d.axes);
        assert_eq!(Report::read(&d, &settings).unwrap(), Report::default());
        d.axes[0].value = 255;
        d.axes[0].filtered = Some(64);
        d.axes[1].value = 255;
        d.axes[2].value = 255;
        settings
            .bindings
            .get_mut(&Role::Brake)
            .unwrap()
            .calibration
            .inverted = true;
        settings.rotation.mapped = 450;
        let r = Report::read(&d, &settings).unwrap();
        assert_eq!(r.axes, [-32768, 65535, 0, 0, 0, 0]);
        assert!(r.changes(&r).is_empty());
        assert_eq!(r.changes(&Report::default()).len(), 2);
        settings.filter.enabled = false;
        assert_eq!(Report::read(&d, &settings).unwrap().axes[0], 32767);
        settings.bindings.remove(&Role::Steering);
        assert_eq!(Report::read(&d, &settings), Err(Fault::Calibration));
    }

    #[test]
    fn button_merging_remapping_and_releases() {
        let mut d = controller();
        let mut s = Settings::new(&d.axes);
        d.pressed = d.buttons.clone();
        let original = Report::read(&d, &s).unwrap();
        assert_eq!(original.buttons, 3);
        for k in &d.buttons {
            s.buttons.insert(k.0, 32);
        }
        let merged = Report::read(&d, &s).unwrap();
        assert_eq!(merged.buttons, 1 << 31);
        assert_eq!(merged.changes(&original).len(), 3);
        d.pressed.pop();
        assert_eq!(Report::read(&d, &s).unwrap(), merged);
        s.buttons.insert(d.pressed[0].0, 0);
        let release = Report::read(&d, &s).unwrap().changes(&merged);
        assert_eq!(release.len(), 1);
        assert_eq!(release[0].code(), output_key(31).0);
        assert_eq!(release[0].value(), 0);
        assert!(!game_button(KeyCode::KEY_A.0));
        assert!(!game_button(KeyCode::BTN_LEFT.0));
        assert!((0..BUTTONS).all(|n| game_button(output_key(n).0)));
    }

    #[test]
    fn hats_pass_through_only_if_not_used_for_another_role() {
        let mut d = controller();
        d.axes.push(axis(Code::ABS_HAT0Y, 255));
        let mut s = Settings::new(&d.axes);
        assert_eq!(Report::read(&d, &s).unwrap().axes[5], 1);
        s.assign(Role::Clutch, &d.axes[3], Calibration::from_axis(&d.axes[3]))
            .unwrap();
        assert_eq!(Report::read(&d, &s).unwrap().axes, [0, 0, 0, 65535, 0, 0]);
    }

    // Opt in explicitly. The integration test only forwards real hardware
    // readings, in shared mode, and verifies them through a second evdev fd.
    #[test]
    #[ignore = "requires SWCC_TEST_SOURCE pointing to a real wheel and /dev/uinput"]
    fn real_wheel_round_trip() {
        let path = std::env::var("SWCC_TEST_SOURCE").unwrap();
        let monitor = Monitor::start();
        let start = Instant::now();
        let source = loop {
            if let Some(d) = monitor
                .state
                .lock()
                .unwrap()
                .devices
                .iter()
                .find(|d| d.path == path)
                .cloned()
            {
                break d;
            }
            assert!(start.elapsed() < Duration::from_secs(3), "wheel not found");
            thread::sleep(Duration::from_millis(25));
        };
        let settings = Settings::new(&source.axes);
        monitor.configure(&source.identity, &settings);
        monitor.enable(&source.identity, &settings, Mode::Shared);
        let mut matches = 0;
        let mut node = None;
        for i in 0..130 {
            thread::sleep(Duration::from_millis(25));
            let state = monitor.state.lock().unwrap().clone();
            assert!(state.devices.iter().all(|d| d.name != NAME));
            if let Status::Failed(e) = state.output {
                panic!("{e}");
            }
            if i == 50 {
                monitor.refresh();
            }
            if node.is_none() {
                node = evdev::enumerate().find(|(_, d)| is_ours(d));
            }
            if let Some((_, dev)) = &node {
                let current = state
                    .devices
                    .iter()
                    .find(|s| s.identity == source.identity)
                    .unwrap();
                let expected = Report::read(current, &settings).unwrap();
                let actual = dev.get_abs_state().unwrap();
                if AXES
                    .iter()
                    .enumerate()
                    .all(|(i, (key, _, _))| actual[key.0 as usize].value == expected.axes[i])
                {
                    matches += 1;
                }
            }
        }
        let (virtual_path, device) = node.expect("virtual evdev device");
        eprintln!(
            "{} • {} matching snapshots",
            virtual_path.display(),
            matches
        );
        assert!(matches > 10);
        monitor.disable();
        drop(device);
        for _ in 0..60 {
            thread::sleep(Duration::from_millis(25));
            if !virtual_path.exists() && matches!(monitor.state.lock().unwrap().output, Status::Off)
            {
                return;
            }
        }
        panic!("virtual wheel did not stop");
    }
    // Synthetic input stays in tests. Exercise the same worker filters and
    // integer report conversion as the real device.
    struct Rig {
        d: Controller,
        s: Settings,
        filter: crate::input::SteeringFilter,
        runtime: crate::stabilization::Runtime,
        now: Instant,
    }
    impl Rig {
        fn new() -> Self {
            let mut d = controller();
            d.ids = "11ff:0511".into();
            d.identity = "11ff:0511:usb-test".into();
            d.axes[0].min = -32768;
            d.axes[0].max = 32767;
            d.axes[0].value = 0;
            d.axes.push(axis(Code::ABS_Z, 0));
            for a in &mut d.axes[1..] {
                a.max = 10000;
            }
            let mut s = Settings::new(&d.axes);
            s.stabilization =
                crate::stabilization::Config::preset(crate::stabilization::Preset::Balanced, true);
            s.assign(Role::Clutch, &d.axes[3], Calibration::from_axis(&d.axes[3]))
                .unwrap();
            let (code, reference, config) = s.steering().unwrap();
            Self {
                d,
                s,
                filter: crate::input::SteeringFilter::new(code, reference, config),
                runtime: Default::default(),
                now: Instant::now(),
            }
        }
        fn sample(&mut self, values: [i32; 4]) -> Report {
            for (a, value) in self.d.axes.iter_mut().zip(values) {
                a.value = value;
                a.filtered = None;
                a.stages = Default::default();
                a.smoothed = Default::default();
                a.adaptive = Default::default();
            }
            self.filter.run(
                &mut self.d.axes,
                self.now,
                Some((&self.s, &mut self.runtime)),
            );
            self.runtime.pedals(&mut self.d.axes, &self.s);
            self.now += Duration::from_millis(16);
            let report = Report::read(&self.d, &self.s).unwrap();
            let gui = self.s.reading(Role::Steering, &self.d.axes).unwrap();
            assert_eq!(
                report.axes[0],
                (gui.output * if gui.output < 0. { 32768. } else { 32767. }).round() as i32
            );
            report
        }
    }

    #[test]
    fn rotation_presets_reach_quantized_endpoints_and_return_to_zero() {
        for physical in crate::settings::Rotation::PRESETS.into_iter().chain([812]) {
            for precision in [None, Some(crate::precision::Config::default())] {
                for mapped in [physical, physical / 2] {
                    let mut rig = Rig::new();
                    rig.s.rotation.set_physical(physical);
                    rig.s.rotation.mapped = mapped;
                    rig.s.precision = precision;
                    let (code, reference, config) = rig.s.steering().unwrap();
                    rig.filter = crate::input::SteeringFilter::new(code, reference, config);
                    for value in [0, -32768, 0, 32767, 0] {
                        // A second snapshot confirms a fast movement in Balanced.
                        let _ = rig.sample([value, 0, 0, 0]);
                        let report = rig.sample([value, 0, 0, 0]);
                        assert_eq!(
                            report.axes,
                            [value, 0, 0, 0, 0, 0],
                            "{physical}° → {mapped}°"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn sixty_seconds_of_idle_noise_have_zero_output_events() {
        let mut rig = Rig::new();
        let start = rig.now;
        let mut previous = Report::default();
        for n in 0..3750 {
            let report = rig.sample([133 + n % 83 - 41, n % 81, (n * 11) % 81, (n * 7) % 81]);
            assert!(report.changes(&previous).is_empty());
            previous = report;
        }
        assert_eq!(rig.now - start, Duration::from_secs(60));
    }

    #[test]
    fn raw_133_wins_over_stale_178_and_exit_is_continuous() {
        let mut rig = Rig::new();
        let mut old = crate::anti_jitter::AntiJitter::new(178);
        assert_eq!(old.update(133, 132), 178);
        let mut frozen = rig.d.axes[0].clone();
        frozen.value = 133;
        frozen.filtered = Some(178);
        let before = rig.s.reading(Role::Steering, &[frozen]).unwrap();
        assert!((before.raw_input * 450. - 1.83).abs() < 0.01);
        assert!((before.input * 450. - 2.44).abs() < 0.01);
        assert!((before.output * 100. - 0.5).abs() < 0.05);
        rig.sample([800, 0, 0, 0]);
        assert_eq!(rig.sample([133, 0, 0, 0]).axes[0], 0);
        let r = rig.s.reading(Role::Steering, &rig.d.axes).unwrap();
        assert_eq!((r.raw, r.filtered, r.input, r.output), (133, 0, 0., 0.));
        assert_eq!(rig.sample([364, 0, 0, 0]).axes[0], 0);
        assert!((1..=2).contains(&rig.sample([365, 0, 0, 0]).axes[0]));
    }

    #[test]
    fn rapid_countersteer_held_turn_and_neutral_release() {
        let mut rig = Rig::new();
        assert_eq!(rig.sample([32767, 0, 0, 0]).axes[0], 32767);
        assert_eq!(rig.sample([-32768, 0, 0, 0]).axes[0], -32768);
        let turn = rig.sample([2000, 0, 0, 0]);
        assert!(turn.axes[0] > 0);
        for _ in 0..750 {
            assert_eq!(rig.sample([2000, 0, 0, 0]), turn);
        }
        let zero = rig.sample([0, 0, 0, 0]);
        assert_eq!(zero, Report::default());
        assert_eq!(zero.changes(&turn).len(), 1);
    }

    #[test]
    fn gradual_throttle_and_gentle_then_full_brake() {
        let mut rig = Rig::new();
        for n in 0..=150 {
            assert_eq!(rig.sample([0, n, 0, 0]).axes[1], 0);
        }
        let mut last = 0;
        for n in 151..=10000 {
            let value = rig.sample([0, n, 0, 0]).axes[1];
            assert!(value > 0 && value >= last);
            last = value;
        }
        assert_eq!(last, 65535);
        assert!(rig.sample([0, 0, 151, 0]).axes[2] > 0);
        assert_eq!(rig.sample([0, 0, 10000, 0]).axes[2], 65535);
        assert!(rig.sample([0, 0, 125, 0]).axes[2] > 0);
        assert_eq!(rig.sample([0, 0, 100, 0]).axes[2], 0);
        assert_eq!(rig.sample([0, 0, 149, 0]).axes[2], 0);
    }

    #[test]
    fn shared_inverted_pedals_and_simultaneous_axes() {
        let mut rig = Rig::new();
        let a = &rig.d.axes[1];
        rig.s
            .assign(
                Role::Throttle,
                a,
                Calibration {
                    min: 5000,
                    ..Calibration::from_axis(a)
                },
            )
            .unwrap();
        rig.s
            .assign(
                Role::Brake,
                a,
                Calibration {
                    max: 5000,
                    inverted: true,
                    ..Calibration::from_axis(a)
                },
            )
            .unwrap();
        assert_eq!(
            rig.sample([32767, 10000, 0, 10000]).axes,
            [32767, 65535, 0, 65535, 0, 0]
        );
        assert_eq!(
            rig.sample([-32768, 0, 0, 10000]).axes,
            [-32768, 0, 65535, 65535, 0, 0]
        );
        assert_eq!(rig.sample([0, 5010, 0, 0]), Report::default());
    }

    #[test]
    fn short_paddles_repeat_and_hat_release_between_snapshots() {
        let mut rig = Rig::new();
        rig.d.axes.push(Axis {
            min: -1,
            max: 1,
            ..axis(Code::ABS_HAT0X, 0)
        });
        let key = rig.d.buttons[0];
        let mut events = vec![];
        for _ in 0..6 {
            for value in [1, 2, 1, 0, 0] {
                events.push(*KeyEvent::new(key, value))
            }
        }
        for value in [1, 1, 0] {
            events.push(*AbsoluteAxisEvent::new(Code::ABS_HAT0X, value));
        }
        let replay = |s: &Settings| Edges::default().replay(&rig.d, s, &Report::default(), &events);
        let reports = replay(&rig.s);
        assert_eq!(reports.len(), 14);
        assert_eq!(reports.last(), Some(&Report::default()));
        rig.s.stabilization.debounce_ms = 5;
        assert_eq!(replay(&rig.s).len(), 4);
        rig.s.stabilization.exempt.insert(key.0);
        assert_eq!(replay(&rig.s), reports);
    }

    #[test]
    fn unplug_during_activity_does_not_follow_reused_node() {
        let mut rig = Rig::new();
        let active = rig.sample([17000, 6000, 0, 0]);
        let id = rig.d.identity.clone();
        assert!(matches!(
            find_source(&[], &id, ""),
            Err(Fault::Disconnected)
        ));
        rig.d.identity = "unrelated".into();
        assert!(matches!(
            find_source(&[rig.d], &id, ""),
            Err(Fault::Disconnected)
        ));
        let releases = Report::default().changes(&active);
        assert_eq!(releases.len(), 2);
        assert!(releases.iter().all(|e| e.value() == 0));
    }

    #[test]
    fn smoothing_interpolates_real_steps_and_clears_244_degree_offset() {
        let mut rig = Rig::new();
        let mut smooth = crate::smoothing::Smoothing::default();
        rig.s.smoothing_ms[0] = 12;
        rig.sample([0; 4]);
        assert!(!smooth.update(&mut rig.d.axes, &rig.s, rig.now, true));
        let end = rig.sample([600, 10000, 0, 0]);
        assert!(smooth.update(&mut rig.d.axes, &rig.s, rig.now, true));
        let mut prev = 0;
        for ms in (2..=12).step_by(2) {
            let active = smooth.update(
                &mut rig.d.axes,
                &rig.s,
                rig.now + Duration::from_millis(ms),
                false,
            );
            let report = Report::read(&rig.d, &rig.s).unwrap();
            assert_eq!(active, ms < 12);
            assert!(report.axes[0] > prev);
            assert_eq!(report.axes[1], 65535);
            assert_eq!(rig.d.axes[0].value, 600);
            prev = report.axes[0];
        }
        assert_eq!(prev, end.axes[0]);
        for raw in [178, 133, 178, 0] {
            rig.sample([raw, 0, 0, 0]);
            assert!(!smooth.update(&mut rig.d.axes, &rig.s, rig.now, true));
            assert_eq!(Report::read(&rig.d, &rig.s).unwrap(), Report::default());
        }
    }

    #[test]
    fn merge_pedals_shifter_short_press_and_unplug() {
        let mut rig = Rig::new();
        let mut pedals = controller();
        pedals.identity = "pedals".into();
        pedals.path = "p".into();
        pedals.axes[1].value = 255;
        let mut shifter = controller();
        shifter.identity = "shifter".into();
        shifter.path = "s".into();
        shifter.axes.clear();
        let key = shifter.buttons[0];
        let mut buttons = Settings::default();
        buttons.buttons.insert(key.0, 12);
        let profiles = Profiles::from([
            (pedals.identity.clone(), Settings::new(&pedals.axes)),
            (shifter.identity.clone(), buttons),
        ]);
        rig.s.sources = [Some("shifter".into()), Some("pedals".into()), None, None];
        let mut devices = vec![pedals, shifter];
        assert!(!links_ready(&rig.s, &devices, &profiles));
        devices[0].axes[1].value = 0;
        assert!(links_ready(&rig.s, &devices, &profiles));
        devices[0].axes[1].value = 255;
        let mut links = Links::new(&rig.d, &rig.s, &devices).unwrap();
        let events = vec![vec![], vec![*KeyEvent::new(key, 1), *KeyEvent::new(key, 0)]];
        let mut report = Report {
            buttons: 1,
            ..Default::default()
        };
        let edges = links
            .merge(
                &devices,
                &profiles,
                &events,
                &Report::default(),
                &mut report,
                vec![],
            )
            .unwrap();
        assert_eq!(
            edges.iter().map(|e| e.buttons).collect::<Vec<_>>(),
            [2049, 1]
        );
        assert_eq!(report.axes[1], 65535);
        assert_eq!(report.buttons, 1);
        devices[0].path = "other".into();
        assert!(matches!(
            links.merge(
                &devices,
                &profiles,
                &events,
                &Report::default(),
                &mut report,
                vec![]
            ),
            Err(Fault::Disconnected)
        ));
    }
}
