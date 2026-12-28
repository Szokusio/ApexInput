use crate::{input::Axis, mapping::Role, settings::Settings};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Smoothing([Option<Ramp>; 4]);

struct Ramp {
    start: Instant,
    from: f32,
    target: f32,
    duration: Duration,
    direction: f32,
}

impl Ramp {
    fn value(&self, now: Instant) -> f32 {
        let elapsed = now.duration_since(self.start);
        if elapsed >= self.duration {
            return self.target;
        }
        self.from + (self.target - self.from) * elapsed.as_secs_f32() / self.duration.as_secs_f32()
    }

    fn set(&mut self, now: Instant, target: f32, ms: u8, scale: f32) {
        if target == self.target {
            return;
        }
        let delta = target - self.target;
        let dt = now
            .duration_since(self.start)
            .as_secs_f32()
            .clamp(0.001, 0.032);
        let speed = delta.abs() * scale / dt;
        let reverse = delta * self.direction < 0.
            && now.duration_since(self.start) < Duration::from_millis(100);
        let immediate = target == 0. || target * self.target < 0. || reverse;
        let factor = if immediate {
            0.
        } else {
            ((1000. - speed) / 700.).clamp(0., 1.)
        };
        *self = Self {
            start: now,
            from: self.value(now),
            target,
            direction: delta.signum(),
            duration: Duration::from_secs_f32(factor * f32::from(ms.min(50)) / 1000.),
        };
    }
}

impl Smoothing {
    pub fn update(&mut self, axes: &mut [Axis], s: &Settings, now: Instant, sample: bool) -> bool {
        let mut moving = false;
        for role in Role::ALL {
            let i = role as usize;
            let Some(binding) = s.bindings.get(&role) else {
                self.0[i] = None;
                continue;
            };
            let Some(axis) = axes.iter_mut().find(|a| a.code == binding.code) else {
                self.0[i] = None;
                continue;
            };
            if sample {
                axis.smoothed[i] = None;
                let ms = s.smoothing_ms[i];
                if ms == 0 || (i == 0 && s.precision.is_some()) {
                    self.0[i] = None;
                    continue;
                }
                let Some(r) = binding.read(role, axis, s.rotation, s.filter) else {
                    self.0[i] = None;
                    continue;
                };
                let scale = if role == Role::Steering {
                    f32::from(s.rotation.mapped) * 0.5
                } else {
                    100.
                };
                self.0[i]
                    .get_or_insert(Ramp {
                        start: now,
                        from: r.output,
                        target: r.output,
                        duration: Duration::ZERO,
                        direction: 0.,
                    })
                    .set(now, r.output, ms, scale);
            }
            if let Some(ramp) = &self.0[i] {
                let v = ramp.value(now);
                axis.smoothed[i] = Some(v);
                moving |= v != ramp.target;
            }
        }
        moving
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fast_turn_and_reversal_are_immediate() {
        let start = Instant::now();
        let mut ramp = Ramp {
            start,
            from: 0.,
            target: 0.,
            duration: Duration::ZERO,
            direction: 0.,
        };
        for (i, target) in [0.8, 0.795, -0.01, 0.].into_iter().enumerate() {
            let time = start + Duration::from_millis((i as u64 + 1) * 16);
            ramp.set(time, target, 50, 450.);
            assert_eq!(ramp.value(time), target);
        }
    }
    #[test]
    fn optional_settings_roundtrip_and_legacy_defaults() {
        let mut s = Settings::default();
        s.sources[1] = Some("usb pedals".into());
        s.smoothing_ms = [12, 6, 0, 25];
        let mut json = serde_json::to_value(&s).unwrap();
        assert!(serde_json::from_value::<Settings>(json.clone()).unwrap() == s);
        json.as_object_mut().unwrap().remove("sources");
        json.as_object_mut().unwrap().remove("smoothing_ms");
        assert!(serde_json::from_value::<Settings>(json).unwrap() == Settings::default());
    }
}
