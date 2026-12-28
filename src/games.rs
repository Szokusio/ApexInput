use crate::{input::Controller, profile::Bank, settings::Settings};
use std::{
    collections::HashSet,
    fs,
    os::unix::fs::MetadataExt,
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Process {
    names: Vec<String>,
    ids: Vec<u32>,
    start: u64,
}
fn basename(s: &str) -> &str {
    s.trim_matches('"').rsplit(['/', '\\']).next().unwrap_or("")
}
impl Process {
    fn parse(exe: &str, args: &str, env: &str, start: u64) -> Self {
        let mut p = Self {
            start,
            ..Default::default()
        };
        for arg in std::iter::once(exe).chain(args.split('\0')) {
            if !basename(arg).is_empty() {
                p.names.push(basename(arg).to_owned());
            }
            if let Some(id) = arg
                .strip_prefix("SteamLaunch AppId=")
                .or_else(|| arg.strip_prefix("steam://run/"))
                .and_then(|n| n.parse().ok())
            {
                p.ids.push(id)
            }
        }
        for var in env.split('\0') {
            if let Some(("SteamAppId" | "SteamGameId" | "STEAM_COMPAT_APP_ID", n)) =
                var.split_once('=')
                && let Ok(id) = n.parse()
            {
                p.ids.push(id)
            }
        }
        p
    }
}
#[derive(Default)]
struct Rules {
    names: HashSet<String>,
    ids: HashSet<u32>,
}
impl Rules {
    fn from_banks<'a>(banks: impl Iterator<Item = &'a Bank>) -> Self {
        let mut rules = Self::default();
        for p in banks.flat_map(Bank::entries) {
            if !basename(&p.process).is_empty() {
                rules
                    .names
                    .insert(basename(&p.process).to_ascii_lowercase());
            }
            if let Some(id) = p.app_id {
                rules.ids.insert(id);
            }
        }
        rules
    }
}
fn scan(rules: Rules) -> std::io::Result<Vec<Process>> {
    if rules.names.is_empty() && rules.ids.is_empty() {
        return Ok(vec![]);
    }
    let uid = fs::metadata("/proc/self")?.uid();
    let mut list = vec![];
    for entry in fs::read_dir("/proc")?.flatten() {
        let path = entry.path();
        if entry.file_name().to_string_lossy().parse::<u32>().is_err()
            || !entry.metadata().is_ok_and(|m| m.uid() == uid)
        {
            continue;
        }
        let Ok(stat) = fs::read_to_string(path.join("stat")) else {
            continue;
        };
        let Some(start) = stat
            .rsplit_once(')')
            .and_then(|(_, s)| s.split_whitespace().nth(19))
            .and_then(|n| n.parse().ok())
        else {
            continue;
        };
        let read = |file: &str| {
            String::from_utf8_lossy(&fs::read(path.join(file)).unwrap_or_default()).into_owned()
        };
        let args = read("cmdline");
        if args.is_empty() {
            continue;
        }
        let mut process = Process::parse(
            &fs::read_link(path.join("exe"))
                .unwrap_or_default()
                .to_string_lossy(),
            &args,
            &if rules.ids.is_empty() {
                String::new()
            } else {
                read("environ")
            },
            start,
        );
        // Retain only configured identifiers beyond this iteration.
        process
            .names
            .retain(|name| rules.names.contains(&name.to_ascii_lowercase()));
        process.ids.retain(|id| rules.ids.contains(id));
        if !process.names.is_empty() || !process.ids.is_empty() {
            list.push(process)
        }
    }
    Ok(list)
}
pub struct Scanner {
    tx: mpsc::Sender<Rules>,
    rx: mpsc::Receiver<std::io::Result<Vec<Process>>>,
    next: Instant,
    busy: bool,
    pub list: Option<Vec<Process>>,
    pub error: Option<String>,
}
impl Scanner {
    pub fn new() -> Self {
        let (tx, requests) = mpsc::channel();
        let (results, rx) = mpsc::channel();
        std::thread::spawn(move || {
            while let Ok(rules) = requests.recv() {
                if results.send(scan(rules)).is_err() {
                    break;
                }
            }
        });
        Self {
            tx,
            rx,
            next: Instant::now(),
            busy: false,
            list: None,
            error: None,
        }
    }
    pub fn tick<'a>(&mut self, enabled: bool, banks: impl Iterator<Item = &'a Bank>) {
        if let Ok(result) = self.rx.try_recv() {
            self.busy = false;
            match result {
                Ok(list) => {
                    self.list = Some(list);
                    self.error = None
                }
                Err(e) => self.error = Some(e.to_string()),
            }
        }
        if !enabled {
            self.list = None;
            return;
        }
        if !self.busy && Instant::now() >= self.next {
            self.busy = self.tx.send(Rules::from_banks(banks)).is_ok();
            self.next = Instant::now() + Duration::from_secs(2)
        }
    }
}
fn winner(bank: &Bank, list: &[Process]) -> Option<usize> {
    bank.entries()
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            list.iter()
                .filter(|proc| {
                    (!basename(&p.process).is_empty()
                        && proc
                            .names
                            .iter()
                            .any(|n| n.eq_ignore_ascii_case(basename(&p.process))))
                        || p.app_id.is_some_and(|id| proc.ids.contains(&id))
                })
                .map(|proc| proc.start)
                .max()
                .map(|t| (t, std::cmp::Reverse(i)))
        })
        .max()
        .map(|(_, i)| i.0)
}
pub fn neutral(d: &Controller, s: &Settings) -> bool {
    if d.info.kind.pad() {
        return crate::pad::Sample::neutral(d, s.pad);
    }
    d.pressed.is_empty()
        && s.bindings.keys().all(|&r| {
            s.reading(r, &d.axes)
                .is_some_and(|v| v.raw_input.abs() <= 0.015 && v.output.abs() <= 0.02)
        })
}
// A target profile must not reuse stages calculated with the active calibration.
pub fn target_neutral(d: &Controller, s: &Settings) -> bool {
    if d.info.kind.pad() {
        return crate::pad::Sample::neutral(d, s.pad);
    }
    if !d.pressed.is_empty() {
        return false;
    }
    let mut axes = d.axes.clone();
    for axis in &mut axes {
        axis.stages = Default::default();
        axis.smoothed = Default::default();
        axis.filtered = None;
        axis.adaptive = Default::default();
    }
    let mut runtime = crate::stabilization::Runtime::default();
    if let Some((code, _, _)) = s.steering()
        && let Some(axis) = axes.iter_mut().find(|a| a.code == code)
    {
        if let Some(c) = s.precision {
            crate::precision::Filter::default().apply(
                c,
                axis,
                s.bindings[&crate::mapping::Role::Steering].calibration,
                Instant::now(),
            );
        } else {
            runtime.steering(axis, s, &mut None, 0);
        }
    }
    runtime.pedals(&mut axes, s);
    s.bindings.keys().all(|&role| {
        s.reading(role, &axes)
            .is_some_and(|v| v.raw_input.abs() <= 0.015 && v.output.abs() <= 0.02)
    })
}
#[derive(Default)]
pub struct Switch {
    pub base: Option<usize>,
    pub manual: Option<usize>,
    pending: Option<(usize, Instant)>,
    override_game: Option<usize>,
}
impl Switch {
    pub fn manual_choice(&mut self, bank: &Bank, list: &[Process]) {
        *self = Self {
            override_game: winner(bank, list),
            ..Default::default()
        };
    }
    pub fn interrupt(&mut self) {
        self.pending = None;
    }
    pub fn tick(&mut self, bank: &mut Bank, d: &Controller, list: &[Process]) -> bool {
        let game = winner(bank, list);
        if game != self.override_game {
            self.override_game = None;
        }
        if self.override_game.is_some() && self.manual.is_none() {
            return false;
        }
        let target = self.manual.or(game).or(self.base);
        let Some(i) = target.filter(|&i| i < bank.entries().len() && i != bank.index()) else {
            self.pending = None;
            if game.is_none() {
                self.base = None
            }
            self.manual = None;
            return false;
        };
        if !neutral(d, &bank.current().settings) || !target_neutral(d, &bank.entries()[i].settings)
        {
            self.pending = None;
            return false;
        }
        if self.pending.is_none_or(|(j, _)| i != j) {
            self.pending = Some((i, Instant::now()));
            return false;
        }
        if self.pending.unwrap().1.elapsed() < Duration::from_millis(300) {
            return false;
        }
        if self.manual.take().is_some() {
            self.override_game = game;
            self.base = None;
        } else if game.is_none() {
            self.base = None
        } else {
            self.base.get_or_insert(bank.index());
        }
        bank.activate(i);
        self.pending = None;
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proc_matches_executable_argument_and_steam_environment() {
        use std::{os::unix::process::CommandExt, process::Command};
        let unique = format!("swcc-test-{}.exe", std::process::id());
        let mut child = Command::new("sleep")
            .arg0(&unique)
            .arg("10")
            .env("SteamAppId", "123456789")
            .spawn()
            .unwrap();
        // A single /proc walk can race with exec. Wait for all three fields
        // from the same process, just as the periodic scanner does.
        let deadline = Instant::now() + Duration::from_secs(2);
        let matched = loop {
            let result = scan(Rules {
                names: HashSet::from(["sleep".into(), unique.clone()]),
                ids: HashSet::from([123456789]),
            });
            match result {
                Err(e) => break Err(e),
                Ok(list)
                    if list.iter().any(|p| {
                        p.names.contains(&unique)
                            && p.names.iter().any(|n| n == "sleep")
                            && p.ids.contains(&123456789)
                    }) =>
                {
                    break Ok(true);
                }
                _ if Instant::now() >= deadline => break Ok(false),
                _ => std::thread::sleep(Duration::from_millis(25)),
            }
        };
        let _ = child.kill();
        child.wait().unwrap();
        assert!(matched.unwrap());
    }
    #[test]
    fn newest_match() {
        let mut b = Bank::new(Settings::default());
        b.associate("race.exe", None);
        b.create("Linux", "").unwrap();
        b.associate("", Some(123));
        let mut list = vec![
            Process::parse("/bin/wine", "wine\0C:\\Games\\Race.exe\0", "", 4),
            Process::parse("game", "", "SteamAppId=123\0", 7),
        ];
        assert_eq!(winner(&b, &list), Some(1));
        list.pop();
        assert_eq!(winner(&b, &list), Some(0));
        assert_eq!(winner(&b, &[]), None);
    }
}

#[cfg(test)]
mod transition_tests {
    use super::*;
    use crate::input::Axis;
    use evdev::AbsoluteAxisCode as Code;
    #[test]
    fn switch_waits_for_neutral_and_restores_after_last_game() {
        let axis = |code| Axis {
            code,
            min: 0,
            max: 1000,
            value: 0,
            filtered: None,
            adaptive: Default::default(),
            stages: Default::default(),
            smoothed: Default::default(),
        };
        let mut d = Controller {
            path: String::new(),
            identity: String::new(),
            name: String::new(),
            ids: String::new(),
            buttons: vec![],
            pressed: vec![],
            pad: Default::default(),
            info: Default::default(),
            can_grab: false,
            axes: vec![axis(Code::ABS_X), axis(Code::ABS_GAS)],
        };
        let mut bank = Bank::new(Settings::new(&d.axes));
        bank.create("A", "").unwrap();
        bank.associate("a.exe", None);
        bank.create("B", "").unwrap();
        bank.associate("b", None);
        bank.activate(0);
        let mut games = vec![
            Process::parse("/bin/wine", "a.exe", "", 1),
            Process::parse("/opt/b", "", "", 2),
        ];
        let mut switch = Switch::default();
        assert!(!switch.tick(&mut bank, &d, &games));
        assert!(switch.pending.is_none());
        d.axes[0].value = 500;
        d.axes[1].value = 100;
        assert!(!switch.tick(&mut bank, &d, &games));
        assert!(switch.pending.is_none());
        d.axes[1].value = 0;
        for expected in [2, 1, 0] {
            assert!(!switch.tick(&mut bank, &d, &games));
            switch.pending.as_mut().unwrap().1 -= Duration::from_secs(1);
            assert!(switch.tick(&mut bank, &d, &games));
            assert_eq!(bank.index(), expected);
            games.pop();
        }
        assert_eq!(switch.base, None);
    }
}
