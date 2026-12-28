use crate::adaptive::{Adaptive, Reference, Status};
use crate::anti_jitter::{AntiJitter, FilterConfig};
use crate::exclusive::Mode;
use crate::{
    output::{self, Wheel},
    settings::Settings,
};
use evdev::{AbsoluteAxisCode as Code, AttributeSetRef, Device, KeyCode};
use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, PartialEq)]
pub struct Axis {
    pub code: Code,
    /// Original evdev value for calibration and diagnostics.
    pub value: i32,
    /// Steering signal after hysteresis, in the same integer units.
    pub filtered: Option<i32>,
    pub adaptive: Status,
    pub stages: [Option<crate::stabilization::Stage>; 4],
    pub smoothed: [Option<f32>; 4],
    pub min: i32,
    pub max: i32,
}
impl Axis {
    pub fn fraction(&self) -> Option<f32> {
        let span = f64::from(self.max) - f64::from(self.min);
        (span > 0.)
            .then(|| ((f64::from(self.value) - f64::from(self.min)) / span).clamp(0., 1.) as f32)
    }
}

#[derive(Clone, PartialEq)]
pub struct Controller {
    pub path: String,
    pub identity: String,
    pub name: String,
    pub ids: String,
    pub axes: Vec<Axis>,
    pub buttons: Vec<KeyCode>,
    pub pad: crate::pad::Sample,
    pub info: crate::devices::Info,
    pub can_grab: bool,
    pub pressed: Vec<KeyCode>,
}
impl Controller {
    pub(crate) fn sample(&mut self, device: &Device) -> io::Result<()> {
        self.axes = device
            .get_absinfo()?
            .map(|(code, info)| Axis {
                code,
                value: info.value(),
                filtered: None,
                adaptive: Default::default(),
                stages: Default::default(),
                smoothed: Default::default(),
                min: info.minimum(),
                max: info.maximum(),
            })
            .collect();
        if device.supported_keys().is_some() {
            self.pressed = device
                .get_key_state()?
                .iter()
                .filter(|k| k.0 >= 0x100)
                .collect();
        }
        Ok(())
    }
}

fn candidate(device: &Device) -> bool {
    if output::is_ours(device) {
        return false;
    }
    let Some(axes) = device.supported_absolute_axes() else {
        return crate::exclusive::eligible(device)
            && device
                .supported_keys()
                .is_some_and(|keys| keys.iter().any(|k| output::game_button(k.0)));
    };
    let buttons = device.supported_keys().is_some_and(|keys| {
        keys.iter()
            .any(|k| matches!(k.0,0x120..=0x13f|0x150..=0x15f|0x2c0..=0x2ff))
    });
    let name = device.name().unwrap_or_default().to_lowercase();
    axes.iter().any(|a| {
        matches!(
            a,
            Code::ABS_WHEEL | Code::ABS_GAS | Code::ABS_BRAKE | Code::ABS_RUDDER
        )
    }) || buttons
        || ["wheel", "racing", "pedal", "steering"]
            .iter()
            .any(|s| name.contains(s))
        || (axes.iter().any(|a| a.0 <= 6)
            && !axes.iter().any(|a| a.0 >= 0x2f)
            && !device.supported_keys().is_some_and(|keys| {
                keys.contains(KeyCode::BTN_TOUCH) || keys.contains(KeyCode::BTN_LEFT)
            }))
}

#[derive(Default, Clone, PartialEq)]
pub struct State {
    pub devices: Vec<Controller>,
    pub output: output::Status,
    pub errors: Vec<Diagnostic>,
    pub motion: HashMap<String, Instant>,
}

impl State {
    pub fn group_moving(&self, id: &str, s: &Settings) -> bool {
        std::iter::once(id)
            .chain(s.sources.iter().flatten().map(String::as_str))
            .any(|source| {
                self.motion
                    .get(source)
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(300))
                    || self
                        .devices
                        .iter()
                        .any(|d| d.identity == source && !d.pressed.is_empty())
            })
    }
}

#[derive(Clone, PartialEq)]
pub enum Diagnostic {
    Io(String),
    Access(String),
    Lost(String),
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(reason) => f.write_str(reason),
            Self::Lost(reason) => write!(f, "{} {reason}", crate::i18n::tr("Utracono odczyt", "Lost input from")),
            Self::Access(nodes) => f.write_str(&localized!("Brak dostępu do {nodes}. Mogą to być inne urządzenia. Sprawdź regułę udev w README.md.", "Access denied to {nodes}. These may be unrelated devices. See the udev rule in README.md.")),
        }
    }
}

// A single physical device can expose several event nodes with the same phys.
// Include interface metadata, but never live values or volatile event numbers
// when evdev supplies a physical location or a unique name.
fn interface_id(
    ids: &str,
    name: &str,
    physical: Option<&str>,
    unique: Option<&str>,
    axes: Option<&AttributeSetRef<Code>>,
    path: &str,
) -> String {
    let physical = physical.unwrap_or_default();
    let unique = unique.unwrap_or_default();
    let location = if physical.is_empty() && unique.is_empty() {
        path
    } else {
        physical
    };
    format!("{ids}:{location:?}:{unique:?}:{name:?}:{axes:?}")
}

fn distinguish_duplicates(devices: &mut [Controller]) {
    let mut counts = HashMap::new();
    for device in devices.iter() {
        *counts.entry(device.identity.clone()).or_insert(0) += 1;
    }
    // When even the capabilities match, qualify every copy so that no two
    // interfaces can edit the same calibration in this session.
    for device in devices {
        if counts[&device.identity] > 1 {
            device.identity.push_str(&device.path);
        }
    }
}

pub(crate) fn scan(state: &mut State) -> Vec<Device> {
    state.devices.clear();
    state.errors.clear();
    let mut handles = Vec::new();
    let entries = match fs::read_dir("/dev/input") {
        Ok(entries) => entries,
        Err(e) => {
            state
                .errors
                .push(Diagnostic::Io(format!("/dev/input — {e}")));
            return handles;
        }
    };
    let mut paths: Vec<_> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_name().as_encoded_bytes().starts_with(b"event"))
        .map(|e| e.path())
        .collect();
    paths.sort();
    let mut blocked = Vec::new();
    for path in paths {
        let label = path.display().to_string();
        match Device::open(&path) {
            Ok(device) if candidate(&device) => {
                if let Err(e) = device.set_nonblocking(true) {
                    state.errors.push(Diagnostic::Io(format!("{label} — {e}")));
                    continue;
                }
                let id = device.input_id();
                let ids = format!("{:04x}:{:04x}", id.vendor(), id.product());
                let name = device.name().unwrap_or("Kontroler");
                let Some(info) = crate::devices::inspect(&device, &path, &ids, name) else {
                    continue;
                };
                state.devices.push(Controller {
                    identity: interface_id(
                        &ids,
                        name,
                        device.physical_path(),
                        device.unique_name(),
                        device.supported_absolute_axes(),
                        &label,
                    ),
                    path: label,
                    name: name.into(),
                    ids,
                    axes: vec![],
                    buttons: device
                        .supported_keys()
                        .map(|keys| keys.iter().filter(|k| output::game_button(k.0)).collect())
                        .unwrap_or_default(),
                    can_grab: !info.kind.pad() && crate::exclusive::eligible(&device),
                    pad: Default::default(),
                    info,
                    pressed: vec![],
                });
                handles.push(device);
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                blocked.push(path.file_name().unwrap().to_string_lossy().into_owned())
            }
            Err(e) => state.errors.push(Diagnostic::Io(format!("{label} — {e}"))),
        }
    }
    distinguish_duplicates(&mut state.devices);
    if !blocked.is_empty() {
        state.errors.push(Diagnostic::Access(blocked.join(", ")));
    }
    handles
}

// This state outlives the periodic rescan, but never a disconnection,
// remapping or filter change. Process each poll before publishing to any consumer.
pub(crate) struct SteeringFilter {
    code: Code,
    config: FilterConfig,
    reference: Reference,
    precision: crate::precision::Filter,
    adaptive: Adaptive,
    history: Option<AntiJitter>,
    range: (i32, i32),
}

impl SteeringFilter {
    pub(crate) fn new(code: Code, reference: Reference, config: FilterConfig) -> Self {
        Self {
            code,
            reference,
            precision: Default::default(),
            adaptive: Adaptive::default(),
            config,
            history: None,
            range: (0, 0),
        }
    }

    fn reset(&mut self) {
        self.precision = Default::default();
        self.adaptive = Adaptive::default();
        self.history = None;
    }

    fn configure(&mut self, code: Code, reference: Reference, config: FilterConfig) {
        if self.code != code || self.reference != reference {
            *self = Self::new(code, reference, config);
        } else if self.config != config {
            self.config = config;
            self.history = None;
        }
    }

    #[cfg(test)]
    fn process(&mut self, axes: &mut [Axis], now: Instant) {
        self.run(axes, now, None)
    }
    pub(crate) fn run(
        &mut self,
        axes: &mut [Axis],
        now: Instant,
        setup: Option<(&Settings, &mut crate::stabilization::Runtime)>,
    ) {
        let Some(axis) = axes.iter_mut().find(|a| a.code == self.code) else {
            self.reset();
            return;
        };
        if self.range != (axis.min, axis.max) {
            self.reset();
            self.range = (axis.min, axis.max);
        }
        if self
            .reference
            .calibration
            .validate(crate::mapping::Role::Steering, axis)
            .is_ok()
        {
            if let Some((s, _)) = &setup
                && let Some(c) = s.precision
            {
                self.precision
                    .apply(c, axis, self.reference.calibration, now);
                return;
            }
            self.precision = Default::default();
            axis.adaptive = self.adaptive.update(now, axis.value, self.reference);
        }
        let limit = self.config.threshold(axis.min, axis.max);
        let threshold = if self.config.automatic {
            self.adaptive.threshold(limit)
        } else {
            limit
        };
        axis.adaptive.threshold = threshold;
        if let Some((s, runtime)) = setup
            && runtime.steering(axis, s, &mut self.history, threshold)
        {
            return;
        }
        if !self.config.enabled {
            axis.filtered = None;
            return;
        }
        let filter = self
            .history
            .get_or_insert_with(|| AntiJitter::new(axis.value));
        axis.filtered = Some(filter.update(axis.value, threshold));
    }
}

enum Command {
    Refresh,
    Configure(String, Box<Settings>),
    Start(String, Box<Settings>, Mode),
    Stop,
    Shutdown,
}

pub struct Monitor {
    pub state: Arc<Mutex<State>>,
    commands: mpsc::Sender<Command>,
    pub records: Arc<Mutex<crate::diagnostics::Records>>,
    worker: Option<thread::JoinHandle<()>>,
}

pub fn list() -> io::Result<()> {
    let mut out = io::stdout().lock();
    let mut state = State::default();
    let handles = scan(&mut state);
    for (device, handle) in state.devices.iter_mut().zip(handles) {
        writeln!(out, "{}  {}  {}", device.path, device.ids, device.name)?;
        match device.sample(&handle) {
            Ok(()) => {
                for a in &device.axes {
                    writeln!(out, "  {:?} = {}  [{} … {}]", a.code, a.value, a.min, a.max)?;
                }
            }
            Err(error) => eprintln!("{error}"),
        }
    }
    for error in state.errors {
        eprintln!("{error}");
    }
    out.flush()
}

impl Monitor {
    // Drop the receiving end: GUI tests cannot start a real worker or capture a device.
    #[cfg(test)]
    pub(crate) fn isolated() -> Self {
        Self {
            state: Default::default(),
            commands: mpsc::channel().0,
            records: Default::default(),
            worker: None,
        }
    }

    pub fn refresh(&self) {
        let _ = self.commands.send(Command::Refresh);
    }

    pub fn configure(&self, identity: &str, settings: &Settings) {
        let _ = self.commands.send(Command::Configure(
            identity.into(),
            Box::new(settings.clone()),
        ));
    }

    pub fn enable(&self, identity: &str, settings: &Settings, exclusive: Mode) {
        let _ = self.commands.send(Command::Start(
            identity.into(),
            Box::new(settings.clone()),
            exclusive,
        ));
    }

    pub fn emergency_stop(&self) -> Box<dyn Fn() + Send + Sync> {
        let tx = self.commands.clone();
        Box::new(move || {
            let _ = tx.send(Command::Stop);
        })
    }
    pub fn disable(&self) {
        let _ = self.commands.send(Command::Stop);
    }

    pub fn start() -> Self {
        let (commands, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::default()));
        let shared = state.clone();
        let records = Arc::new(Mutex::new(crate::diagnostics::Records::default()));
        let history = records.clone();
        let worker = thread::spawn(move || {
            let mut smoothing = HashMap::<String, crate::smoothing::Smoothing>::new();
            let mut runtimes = HashMap::<String, crate::stabilization::Runtime>::new();
            let mut profiles = HashMap::<String, Settings>::new();
            let mut wheel: Option<Wheel> = None;
            let mut filters = HashMap::<String, SteeringFilter>::new();
            let mut current = State::default();
            let mut handles = Vec::new();
            let mut touch = HashMap::<String, crate::devices::Touch>::new();
            let mut next = Instant::now();
            loop {
                if Instant::now() >= next {
                    let previous = std::mem::take(&mut current.devices);
                    let mut fresh = scan(&mut current);
                    // Preserve the evdev queue, particularly the descriptor holding EVIOCGRAB.
                    for (device, handle) in current.devices.iter().zip(&mut fresh) {
                        if let Some(index) = previous.iter().position(|old| {
                            old.path == device.path && old.identity == device.identity
                        }) {
                            std::mem::swap(handle, &mut handles[index]);
                        }
                    }
                    for d in &mut current.devices {
                        if let Some(old) = previous
                            .iter()
                            .find(|old| old.identity == d.identity && old.path == d.path)
                        {
                            d.pad = old.pad;
                        }
                    }
                    touch.clear();
                    for d in &current.devices {
                        if let Some(t) = crate::devices::Touch::open(d) {
                            touch.insert(d.identity.clone(), t);
                        }
                    }
                    handles = fresh;
                    if let Some(active) = &wheel
                        && let Err(fault) = active.capture.verify()
                    {
                        wheel = None;
                        current.output = output::Status::Failed(fault);
                    }
                    for (id, filter) in &mut filters {
                        let same_node = |device: &Controller| {
                            device.identity == *id
                                && previous
                                    .iter()
                                    .any(|last| last.identity == *id && last.path == device.path)
                        };
                        if !current.devices.iter().any(same_node) {
                            filter.reset();
                            runtimes.remove(id);
                            smoothing.remove(id);
                        }
                    }
                    next = Instant::now() + Duration::from_secs(2);
                }
                let start = Instant::now();
                let mut counts = vec![(0, 0, false); handles.len()];
                let mut batches = vec![crate::precision::Batch::default(); handles.len()];
                let mut received = vec![Vec::new(); handles.len()];
                // Read current kernel state, including axes that haven't moved since startup.
                for i in (0..handles.len()).rev() {
                    if let Err(e) = current.devices[i].sample(&handles[i]) {
                        let removed = current.devices.remove(i);
                        handles.remove(i);
                        runtimes.remove(&removed.identity);
                        smoothing.remove(&removed.identity);
                        counts.remove(i);
                        received.remove(i);
                        batches.remove(i);
                        if let Some(filter) = filters.get_mut(&removed.identity) {
                            filter.reset();
                        }
                        current
                            .errors
                            .push(Diagnostic::Lost(format!("{} — {e}", removed.path)));
                    } else {
                        let device = &mut current.devices[i];
                        let steering = profiles
                            .get(&device.identity)
                            .and_then(Settings::steering)
                            .map(|v| v.0.0);
                        // Drain complete reports without blocking the other interfaces.
                        for _ in 0..16 {
                            match handles[i].fetch_events() {
                                Ok(events) => {
                                    let mut any = false;
                                    for event in events {
                                        any = true;
                                        if event.event_type() != evdev::EventType::SYNCHRONIZATION {
                                            counts[i].0 += 1;
                                            if event.event_type() == evdev::EventType::KEY
                                                && output::game_button(event.code())
                                            {
                                                let key = KeyCode(event.code());
                                                match event.value() {
                                                    0 => device.pressed.retain(|k| *k != key),
                                                    1 if !device.pressed.contains(&key) => {
                                                        device.pressed.push(key)
                                                    }
                                                    _ => {}
                                                }
                                            }
                                            if event.event_type() == evdev::EventType::ABSOLUTE
                                                && let Some(axis) = device
                                                    .axes
                                                    .iter_mut()
                                                    .find(|a| a.code.0 == event.code())
                                            {
                                                axis.value = event.value();
                                            }
                                            received[i].push(event);
                                        }
                                        if event.event_type() == evdev::EventType::ABSOLUTE
                                            && Some(event.code()) == steering
                                        {
                                            counts[i].1 += 1;
                                        }
                                    }
                                    if !any {
                                        break;
                                    }
                                }
                                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                                Err(e) => {
                                    counts[i].2 = true;
                                    current
                                        .errors
                                        .push(Diagnostic::Io(format!("{} — {e}", device.path)));
                                    break;
                                }
                            }
                        }
                        if let Some(settings) = profiles.get(&device.identity) {
                            if device.info.kind.pad() {
                                device.info.contact =
                                    touch.get(&device.identity).and_then(|t| t.sample());
                                let mut next = device.pad;
                                next.update(settings.pad, device);
                                device.pad = next;
                                continue;
                            }
                            let runtime = runtimes.entry(device.identity.clone()).or_default();
                            if let Some(filter) = filters.get_mut(&device.identity) {
                                let mut sampled = false;
                                if settings.precision.is_some()
                                    && let Some(axis) =
                                        device.axes.iter_mut().find(|a| a.code == filter.code)
                                {
                                    for ev in &received[i] {
                                        if ev.event_type() == evdev::EventType::ABSOLUTE
                                            && ev.code() == filter.code.0
                                        {
                                            axis.value = ev.value();
                                            filter.run(
                                                std::slice::from_mut(axis),
                                                Instant::now(),
                                                Some((settings, runtime)),
                                            );
                                            batches[i].observe(axis);
                                            sampled = true;
                                        }
                                    }
                                }
                                // A held evdev axis sends no events. Its kernel snapshot
                                // can confirm a pending step without re-filtering a batch.
                                if !sampled {
                                    filter.run(
                                        &mut device.axes,
                                        Instant::now(),
                                        Some((settings, runtime)),
                                    );
                                    if settings.precision.is_some()
                                        && let Some(axis) =
                                            device.axes.iter().find(|a| a.code == filter.code)
                                    {
                                        batches[i].observe(axis);
                                    }
                                }
                            }
                            runtime.pedals(&mut device.axes, settings);
                        }
                    }
                }
                let interval = if handles.is_empty() {
                    Duration::from_secs(2)
                } else if current.devices.iter().any(|d| {
                    !d.info.kind.pad()
                        && profiles
                            .get(&d.identity)
                            .is_some_and(|s| s.precision.is_some() && s.steering().is_some())
                }) {
                    Duration::from_millis(4)
                } else {
                    Duration::from_millis(16)
                };
                let deadline = Instant::now() + interval;
                let mut sample = true;
                let command = loop {
                    let now = Instant::now();
                    let mut moving = false;
                    for d in &mut current.devices {
                        if let Some(s) = profiles.get(&d.identity) {
                            if d.info.kind.pad() {
                                continue;
                            }
                            moving |= smoothing.entry(d.identity.clone()).or_default().update(
                                &mut d.axes,
                                s,
                                now,
                                sample,
                            );
                        }
                    }
                    current
                        .motion
                        .retain(|id, _| current.devices.iter().any(|d| d.identity == *id));
                    for d in &current.devices {
                        if let Some(s) = profiles.get(&d.identity)
                            && !crate::games::neutral(d, s)
                        {
                            current.motion.insert(d.identity.clone(), Instant::now());
                        }
                    }
                    let mut sent = vec![];
                    let output = match wheel
                        .as_mut()
                        .map(|w| w.send(&current.devices, &profiles, &received, &mut sent))
                    {
                        Some(Ok(report)) => Some(report),
                        Some(Err(fault)) => {
                            wheel = None;
                            current.output = output::Status::Failed(fault);
                            None
                        }
                        None => None,
                    };
                    let latency = start.elapsed();
                    {
                        let mut records = history.lock().unwrap();
                        records.retain(|id, _| current.devices.iter().any(|d| &d.identity == id));
                        for (index, ((d, (events, changes, failed)), input)) in current
                            .devices
                            .iter()
                            .zip(counts.iter().copied())
                            .zip(&received)
                            .enumerate()
                        {
                            if let Some(settings) = profiles.get(&d.identity) {
                                if d.info.kind.pad() {
                                    if sample {
                                        records
                                            .entry(d.identity.clone())
                                            .or_default()
                                            .pad
                                            .observe(d.pad, settings.pad);
                                    }
                                    continue;
                                }
                                let report = output
                                    .filter(|_| wheel.as_ref().is_some_and(|w| w.id == d.identity));
                                let record = records.entry(d.identity.clone()).or_default();
                                if sample {
                                    record.push(
                                        d,
                                        settings,
                                        events,
                                        changes,
                                        report.map(|v| (sent.len(), v)),
                                        latency,
                                    );
                                    record.signal.push(
                                        settings.precision,
                                        batches[index],
                                        report,
                                        failed,
                                    );
                                    record.read_error = failed;
                                } else {
                                    record.add_output(report.map_or(0, |_| sent.len()));
                                }
                                record.activity.update(
                                    d,
                                    settings,
                                    input,
                                    report.map(|_| sent.as_slice()),
                                );
                            }
                        }
                    }
                    {
                        let mut published = shared.lock().unwrap();
                        if *published != current {
                            published.clone_from(&current);
                        }
                    }
                    let left = deadline.saturating_duration_since(Instant::now());
                    let wait = if moving {
                        left.min(Duration::from_millis(2))
                    } else {
                        left
                    };
                    let result = rx.recv_timeout(wait);
                    if !moving
                        || Instant::now() >= deadline
                        || !matches!(result, Err(mpsc::RecvTimeoutError::Timeout))
                    {
                        break result;
                    }
                    if sample {
                        for queue in &mut received {
                            queue.clear()
                        }
                    }
                    sample = false;
                };
                match command {
                    Ok(Command::Refresh) => next = Instant::now(),
                    Ok(Command::Configure(id, settings)) => {
                        if let Some(old) = profiles.get(&id)
                            && let Some(runtime) = runtimes.get_mut(&id)
                        {
                            runtime.reconfigure(old, &settings);
                        }
                        if profiles.get(&id) != Some(&settings) {
                            if let Some(d) = current.devices.iter_mut().find(|d| d.identity == id) {
                                d.pad = Default::default();
                            }
                            smoothing.remove(&id);
                        }
                        profiles.insert(id.clone(), (*settings).clone());
                        if let Some(active) = &mut wheel
                            && active.id == id
                        {
                            if active.settings.sources != settings.sources {
                                wheel = None;
                                current.output = output::Status::Off;
                            } else {
                                active.settings = (*settings).clone();
                            }
                        }
                        if let Some((code, reference, config)) = settings.steering()
                            && !current
                                .devices
                                .iter()
                                .any(|d| d.identity == id && d.info.kind.pad())
                        {
                            filters
                                .entry(id)
                                .and_modify(|f| f.configure(code, reference, config))
                                .or_insert_with(|| SteeringFilter::new(code, reference, config));
                        } else {
                            filters.remove(&id);
                        }
                    }
                    Ok(Command::Start(id, settings, exclusive)) => {
                        if wheel.is_some() {
                            continue;
                        }
                        let source = current
                            .devices
                            .iter()
                            .zip(&handles)
                            .find(|(d, _)| d.identity == id);
                        let Some((source, handle)) = source else {
                            current.output = output::Status::Failed(output::Fault::Disconnected);
                            continue;
                        };
                        if source.info.kind.pad()
                            || !output::links_ready(&settings, &current.devices, &profiles)
                        {
                            current.output = output::Status::Failed(output::Fault::Calibration);
                            continue;
                        }
                        match Wheel::start(
                            source,
                            handle,
                            *settings,
                            exclusive,
                            &current.devices,
                            &handles,
                        ) {
                            Ok(active) => {
                                current.output = active.status(source);
                                wheel = Some(active);
                            }
                            Err(fault) => current.output = output::Status::Failed(fault),
                        }
                    }
                    Ok(Command::Stop) => {
                        wheel = None;
                        current.output = output::Status::Off;
                    }
                    Ok(Command::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
        });
        Self {
            state,
            commands,
            records,
            worker: Some(worker),
        }
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_tracks_interfaces_after_event_renumbering() {
        let identify = |path, axis| {
            let axes = evdev::AttributeSet::from_iter([axis]);
            interface_id("0079:1864", "Wheel", Some("usb-A"), None, Some(&axes), path)
        };
        let original = identify("event3", Code::ABS_X);
        assert_eq!(original, identify("event9", Code::ABS_X));
        assert_ne!(original, identify("event9", Code::ABS_BRAKE));
    }

    #[test]
    fn identical_interfaces_use_separate_keys_regardless_of_scan_order() {
        let controller = |path: &str| Controller {
            path: path.into(),
            identity: "shared".into(),
            name: "Wheel".into(),
            ids: "0079:1864".into(),
            axes: vec![],
            buttons: vec![],
            pad: Default::default(),
            info: Default::default(),
            can_grab: false,
            pressed: vec![],
        };
        let mut devices = [controller("event3"), controller("event4")];
        let mut reversed = [controller("event4"), controller("event3")];
        distinguish_duplicates(&mut devices);
        distinguish_duplicates(&mut reversed);
        assert_ne!(devices[0].identity, devices[1].identity);
        assert_eq!(devices[0].identity, reversed[1].identity);
        assert_eq!(devices[1].identity, reversed[0].identity);
    }

    #[test]
    fn filtered_signal_drives_output_without_altering_raw_or_pedals() {
        use crate::{
            mapping::{Calibration, Role},
            settings::Settings,
        };
        let mut axes = [Axis {
            code: Code::ABS_X,
            value: 128,
            min: 0,
            max: 255,
            filtered: None,
            adaptive: Default::default(),
            stages: Default::default(),
            smoothed: Default::default(),
        }];
        let mut settings = Settings::new(&axes);
        settings
            .assign(Role::Throttle, &axes[0], Calibration::from_axis(&axes[0]))
            .unwrap();
        let mut filter =
            SteeringFilter::new(Code::ABS_X, settings.steering().unwrap().1, settings.filter);
        filter.process(&mut axes, Instant::now());
        axes[0].value = 129;
        filter.process(&mut axes, Instant::now());
        // Reading the same snapshot repeatedly (e.g. at 144 Hz) must not
        // advance the filter or affect the future controller signal.
        for _ in 0..10 {
            let reading = settings.reading(Role::Steering, &axes).unwrap();
            assert_eq!((reading.raw, reading.filtered), (129, 128));
            assert!(reading.raw_input > 0.);
            assert_eq!(reading.output, 0.);
            assert_eq!(
                settings.reading(Role::Throttle, &axes).unwrap().filtered,
                129
            );
        }
        settings.filter.enabled = false;
        let bypass = settings.reading(Role::Steering, &axes).unwrap();
        assert_eq!(bypass.raw_input, bypass.output);
        settings.filter.enabled = true;
        axes[0].value = 160;
        filter.process(&mut axes, Instant::now());
        let reading = settings.reading(Role::Steering, &axes).unwrap();
        assert_eq!(reading.filtered, 160);
        assert!(reading.output > 0.);
        settings
            .bindings
            .get_mut(&Role::Steering)
            .unwrap()
            .response
            .dead_zone = 0.4;
        let dead = settings.reading(Role::Steering, &axes).unwrap();
        assert_eq!(dead.filtered, 160);
        assert_eq!(dead.output, 0.);
    }

    #[test]
    fn adaptive_state_is_separate_from_manual_calibration_snap_and_output() {
        use crate::{
            mapping::{Calibration, Role},
            settings::Settings,
        };
        let start = Instant::now();
        let mut axes = [Axis {
            code: Code::ABS_X,
            min: -45000,
            max: 45000,
            value: 20,
            filtered: None,
            adaptive: Status::default(),
            stages: Default::default(),
            smoothed: Default::default(),
        }];
        let mut settings = Settings::new(&axes);
        let role = Role::Steering;
        let manual = Calibration::from_axis(&axes[0]);
        assert!(!settings.steering().unwrap().1.enabled);
        settings.assign(role, &axes[0], manual).unwrap();
        settings.filter.enabled = false;
        settings.rotation.snap_tenths = 5;
        let (code, reference, config) = settings.steering().unwrap();
        let mut processor = SteeringFilter::new(code, reference, config);
        for tick in 0..=300 {
            processor.process(&mut axes, start + Duration::from_millis(tick * 20));
        }
        let status = axes[0].adaptive;
        assert!(status.offset > 0.09 && status.offset < 0.11);
        assert!(status.last_correction.is_some());
        assert_eq!(settings.reading(role, &axes).unwrap().output, 0.);
        settings.rotation.snap_tenths = 0;
        let r = settings.reading(role, &axes).unwrap();
        assert!(r.input > 0. && r.input < r.raw_input);
        assert_eq!(r.output, r.input);
        assert_eq!(axes[0].value, 20);

        settings.filter.enabled = true;
        let (code, reference, config) = settings.steering().unwrap();
        processor.configure(code, reference, config);
        axes[0].value = -45000;
        processor.process(&mut axes, start + Duration::from_millis(6020));
        assert_eq!(axes[0].adaptive.offset, status.offset);
        assert_eq!(settings.reading(role, &axes).unwrap().output, -1.);

        settings.revision += 1;
        let (code, reference, config) = settings.steering().unwrap();
        processor.configure(code, reference, config);
        processor.process(&mut axes, start + Duration::from_millis(6040));
        assert_eq!(axes[0].adaptive.offset, 0.);
        assert!(axes[0].adaptive.noise.is_none());
        assert!(axes[0].adaptive.last_correction.is_none());
        assert_eq!(settings.bindings[&role].calibration, manual);
    }

    #[test]
    fn range_changes_and_missing_axes_discard_history() {
        let mut x = [Axis {
            code: Code::ABS_X,
            min: 0,
            max: 255,
            value: 50,
            filtered: None,
            adaptive: Default::default(),
            stages: Default::default(),
            smoothed: Default::default(),
        }];
        let mut f = SteeringFilter::new(
            Code::ABS_X,
            crate::settings::Settings::new(&x).steering().unwrap().1,
            FilterConfig::default(),
        );
        f.process(&mut x, Instant::now());
        x[0].min = -32768;
        x[0].max = 32767;
        x[0].value = 51;
        f.process(&mut x, Instant::now());
        assert_eq!(x[0].filtered, Some(51));
        f.process(&mut [], Instant::now());
        x[0].value = 49;
        f.process(&mut x, Instant::now());
        assert_eq!(x[0].filtered, Some(49));
    }

    #[test]
    fn ranges() {
        for (min, max) in [(0, 255), (-32768, 32767), (i32::MIN, i32::MAX)] {
            let mut a = Axis {
                code: Code::ABS_X,
                min,
                max,
                value: min,
                filtered: None,
                adaptive: Default::default(),
                stages: Default::default(),
                smoothed: Default::default(),
            };
            assert_eq!(a.fraction(), Some(0.));
            a.value = max;
            assert_eq!(a.fraction(), Some(1.));
            a.min = max;
            assert_eq!(a.fraction(), None);
        }
    }

    #[test]
    fn calibrated_return_discards_actual_hysteresis_memory() {
        use crate::{
            mapping::Role,
            stabilization::{Config, Preset, Runtime},
        };
        let mut axes = [Axis {
            code: Code::ABS_X,
            min: -32768,
            max: 32767,
            value: 133,
            filtered: Some(178),
            adaptive: Status::default(),
            stages: Default::default(),
            smoothed: Default::default(),
        }];
        let mut s = Settings::new(&axes);
        s.stabilization = Config::preset(Preset::Balanced, true);
        let (code, reference, config) = s.steering().unwrap();
        let mut filter = SteeringFilter::new(code, reference, config);
        filter.range = (-32768, 32767);
        filter.history = Some(AntiJitter::new(178));
        let mut runtime = Runtime::default();
        filter.run(&mut axes, Instant::now(), Some((&s, &mut runtime)));
        let reading = s.reading(Role::Steering, &axes).unwrap();
        assert_eq!(
            (reading.raw, reading.filtered, reading.input, reading.output),
            (133, 0, 0., 0.)
        );
        assert!(filter.history.is_none());
        axes[0].value = 365;
        filter.run(&mut axes, Instant::now(), Some((&s, &mut runtime)));
        assert_eq!(axes[0].filtered, Some(365));
        assert!(s.reading(Role::Steering, &axes).unwrap().output > 0.);
    }
}
