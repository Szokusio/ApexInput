use crate::theme::{accent, muted, warning};
use crate::{i18n::tr, input::Controller, output, settings::Settings};
use eframe::egui::{self, Ui};
use evdev::{AbsoluteAxisCode as Code, EventType, InputEvent, KeyCode};
use std::{
    collections::VecDeque,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
#[derive(Clone, Copy)]
struct Entry {
    time: SystemTime,
    kind: EventType,
    code: u16,
    value: i32,
}
impl Entry {
    fn new(event: &InputEvent, physical: bool) -> Self {
        Self {
            time: if physical {
                event.timestamp()
            } else {
                SystemTime::now()
            },
            kind: event.event_type(),
            code: event.code(),
            value: event.value(),
        }
    }
    fn name(self) -> String {
        match self.kind {
            EventType::ABSOLUTE => format!("{:?}", Code(self.code)),
            EventType::KEY => format!("{:?}", KeyCode(self.code)),
            kind => format!("{kind:?} {}", self.code),
        }
    }
    fn stamp(&self) -> String {
        let t = self.time.duration_since(UNIX_EPOCH).unwrap_or_default();
        let s = t.as_secs();
        format!(
            "{:02}:{:02}:{:02}.{:03} UTC",
            s / 3600 % 24,
            s / 60 % 60,
            s % 60,
            t.subsec_millis()
        )
    }
}
#[derive(Default, Clone)]
pub struct Activity {
    input: VecDeque<Entry>,
    output: VecDeque<Entry>,
    last: Option<Entry>,
    idle_since: Option<Instant>,
    since: Option<Instant>,
    last_noise: Option<Instant>,
    last_active: Option<Instant>,
    count: u64,
    total: u64,
    rate: f64,
}
fn add(log: &mut VecDeque<Entry>, item: Entry) {
    if log.len() == 100 {
        log.pop_front();
    }
    log.push_back(item)
}
// Count mapped physical events with no corresponding virtual change in this cycle.
// Do not count stationary samples, SYN, unassigned axes or unrelated buttons.
fn targets(e: &InputEvent, d: &Controller, s: &Settings) -> Vec<(EventType, u16)> {
    let mut targets = vec![];
    match e.event_type() {
        EventType::ABSOLUTE => {
            for (i, role) in crate::mapping::Role::ALL.into_iter().enumerate() {
                if s.bindings.get(&role).is_some_and(|b| b.code.0 == e.code()) {
                    targets.push((EventType::ABSOLUTE, output::AXES[i].0.0))
                }
            }
            if targets.is_empty() && matches!(Code(e.code()), Code::ABS_HAT0X | Code::ABS_HAT0Y) {
                targets.push((EventType::ABSOLUTE, e.code()));
            }
        }
        EventType::KEY => {
            if let Some(i) = d.buttons.iter().position(|k| k.0 == e.code()) {
                let target = output::destination(s, i, KeyCode(e.code()));
                if (1..=output::BUTTONS).contains(&target) {
                    targets.push((EventType::KEY, output::output_key(target - 1).0))
                }
            }
        }
        _ => {}
    }
    targets
}
impl Activity {
    pub fn update(
        &mut self,
        d: &Controller,
        s: &Settings,
        input: &[InputEvent],
        output: Option<&[InputEvent]>,
    ) {
        if !s.stabilization.monitor {
            *self = Self::default();
            return;
        }
        let now = Instant::now();
        self.idle_since.get_or_insert(now);
        let mut unmatched: Vec<_> = output
            .unwrap_or_default()
            .iter()
            .map(|e| (e.event_type(), e.code()))
            .collect();
        let relevant = |e: &&InputEvent| match e.event_type() {
            EventType::ABSOLUTE => true,
            EventType::KEY => crate::output::game_button(e.code()),
            _ => false,
        };
        for e in input.iter().filter(relevant) {
            add(&mut self.input, Entry::new(e, true));
        }
        // When the worker sees several updates for one axis it emits the latest.
        let mut latest = None;
        for e in input.iter().rev().filter(relevant) {
            let candidates = targets(e, d, s);
            if candidates.is_empty() {
                continue;
            }
            if let Some(i) = unmatched.iter().position(|t| candidates.contains(t)) {
                unmatched.swap_remove(i);
            } else if output.is_some() {
                self.count += 1;
                self.total += 1;
                if e.event_type() == EventType::ABSOLUTE {
                    self.last_noise = Some(now);
                }
                continue;
            }
            latest.get_or_insert_with(|| Entry::new(e, true));
        }
        if let Some(entry) = latest {
            self.last = Some(entry);
            self.last_active = Some(now);
            self.idle_since = Some(now);
        }
        for e in output.unwrap_or_default() {
            add(&mut self.output, Entry::new(e, false));
            self.last_active = Some(now);
            self.idle_since = Some(now);
        }
        let elapsed = self.since.get_or_insert(now).elapsed().as_secs_f64();
        if elapsed >= 1. {
            self.rate = self.count as f64 / elapsed;
            self.count = 0;
            self.since = Some(now);
        }
    }
    pub fn show(&self, ui: &mut Ui, failed: bool) {
        let recent = |t: Option<Instant>| t.is_some_and(|t| t.elapsed().as_millis() < 650);
        let (color, label) = if failed {
            (
                warning(),
                tr("Błąd wejścia lub wyjścia", "Input or output error"),
            )
        } else if recent(self.last_active) {
            (accent(), tr("Aktywne wejście", "Active Input"))
        } else if recent(self.last_noise) {
            (
                warning(),
                tr(
                    "Wykryto możliwy szum czujnika",
                    "Sensor Noise Detected (possible)",
                ),
            )
        } else {
            (muted(), tr("Spoczynek / stabilny", "Idle / Stable"))
        };
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Monitor aktywności", "Activity Monitor"));
            crate::theme::badge(ui, label, color);
        });
        let idle = self.idle_since.map_or(0., |t| t.elapsed().as_secs_f64());
        ui.label(localized!(
            "Bezczynność {idle:.1} s · Stłumione {:.1}/s · Łącznie {}",
            "Idle duration {idle:.1} s · Suppressed {:.1}/s · Total suppressed {}",
            self.rate,
            self.total
        ));
        if let Some(last) = &self.last {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(muted(), tr("Ostatnie wejście", "Last input"));
                ui.monospace(format!("{}  {}", last.name(), last.value));
                ui.weak(last.stamp());
            });
        } else {
            ui.weak(tr("Ostatnie aktywne wejście —", "Last active input —"));
        }
        for (label, log) in [
            (tr("Wejście fizyczne", "Physical input"), &self.input),
            (tr("Wyjście wirtualne", "Virtual output"), &self.output),
        ] {
            ui.collapsing(label, |ui| {
                if log.is_empty() {
                    ui.weak(tr("Brak zdarzeń", "No events"));
                    return;
                }
                egui::ScrollArea::vertical()
                    .id_salt(label)
                    .max_height(165.)
                    .show(ui, |ui| {
                        for e in log.iter().rev() {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    egui::RichText::new(e.stamp())
                                        .monospace()
                                        .small()
                                        .color(muted()),
                                );
                                ui.monospace(e.name());
                                ui.label(
                                    egui::RichText::new(e.value.to_string())
                                        .monospace()
                                        .color(accent()),
                                );
                            });
                        }
                    });
            });
        }
    }
}

#[test]
fn activity_counts_only_mapped_events_and_keeps_last_hundred() {
    use evdev::AbsoluteAxisEvent;
    let d = Controller {
        identity: String::new(),
        ids: String::new(),
        path: String::new(),
        name: String::new(),
        pressed: vec![],
        buttons: vec![],
        pad: Default::default(),
        info: Default::default(),
        can_grab: false,
        axes: vec![crate::input::Axis {
            code: Code::ABS_X,
            min: 0,
            max: 255,
            value: 128,
            filtered: None,
            stages: Default::default(),
            smoothed: Default::default(),
            adaptive: Default::default(),
        }],
    };
    let s = Settings::new(&d.axes);
    let mut activity = Activity::default();
    let raw: Vec<_> = (0..125)
        .map(|v| *AbsoluteAxisEvent::new(Code::ABS_X, v))
        .collect();
    activity.update(&d, &s, &raw, Some(&[]));
    assert_eq!(activity.total, 125);
    assert_eq!(activity.input.len(), 100);
    assert_eq!(activity.input.front().unwrap().value, 25);
    assert!(activity.last.is_none());
    activity.update(
        &d,
        &s,
        &[*AbsoluteAxisEvent::new(Code::ABS_Y, 1)],
        Some(&[]),
    );
    activity.update(&d, &s, &raw, None);
    activity.update(&d, &s, &raw, Some(&raw));
    assert_eq!(activity.total, 125);
    assert_eq!(activity.output.len(), 100);
    assert_eq!(activity.last.unwrap().value, 124);
}
