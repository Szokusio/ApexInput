//! Hysteresis in evdev units. No render clock, queue or averaging.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilterConfig {
    #[serde(default = "automatic_default")]
    pub automatic: bool,
    pub enabled: bool,
    pub strength: u8,
}

fn automatic_default() -> bool {
    true
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            automatic: true,
            enabled: true,
            strength: Self::PRESETS[0].1,
        }
    }
}

impl FilterConfig {
    pub const PRESETS: [(&'static str, u8); 3] = [("Low", 25), ("Balanced", 50), ("Strong", 100)];

    /// 100% strength covers 0.8% of travel. Quantize upward to a whole
    /// reported step; don't suppress switches or hats with tiny ranges.
    pub fn threshold(self, min: i32, max: i32) -> u32 {
        if !self.enabled || max <= min || max.abs_diff(min) < 8 {
            return 0;
        }
        let span = u64::from(max.abs_diff(min));
        (span * u64::from(self.strength.clamp(1, 100))).div_ceil(12500) as u32
    }
}

pub struct AntiJitter {
    accepted: i32,
    previous: i32,
    last_delta: i64,
    directional_steps: i8,
    equal_steps: u8,
    repeats: u8,
}

impl AntiJitter {
    pub fn new(first: i32) -> Self {
        Self {
            accepted: first,
            previous: first,
            last_delta: 0,
            directional_steps: 0,
            equal_steps: 0,
            repeats: 0,
        }
    }

    /// Call exactly once per hardware poll, including unchanged observations.
    /// Always return a real sample, either the current or the last accepted one.
    pub fn update(&mut self, raw: i32, threshold: u32) -> i32 {
        if threshold == 0 || raw.abs_diff(self.accepted) > threshold {
            *self = Self::new(raw);
            return raw;
        }

        let delta = i64::from(raw) - i64::from(self.previous);
        self.previous = raw;
        if delta == 0 {
            // A held single step matters especially on coarse 8-bit wheels.
            // Repeated samples are not additional steps of a moving ramp.
            self.repeats += 1;
            if self.repeats >= 4 {
                *self = Self::new(raw);
            }
            return self.accepted;
        }
        self.repeats = 0;

        let offset = i64::from(raw) - i64::from(self.accepted);
        if delta.signum() != offset.signum() {
            // Preserve a slow trend across a small backstep (at most one
            // third of the preceding advance), but don't count it as progress.
            if delta.abs() * 3 > self.last_delta.abs()
                || offset.signum() != self.last_delta.signum()
            {
                self.directional_steps = 0;
            }
            self.equal_steps = 0;
        } else {
            let direction = delta.signum() as i8;
            if self.directional_steps.signum() != direction {
                self.directional_steps = 0;
            }
            self.directional_steps += direction;
            self.equal_steps = if delta == self.last_delta {
                self.equal_steps.saturating_add(1)
            } else {
                1
            };
            // Release sooner for a uniform ramp. Once open, follow every
            // further step in that direction until the axis rests or reverses.
            if self.equal_steps >= 3 || self.directional_steps.abs() >= 5 {
                self.directional_steps = 5 * direction;
                self.accepted = raw;
            }
        }
        self.last_delta = delta;
        self.accepted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_follow_reported_steps_instead_of_assuming_sixteen_bits() {
        assert_eq!(FilterConfig::default().strength, 25);
        for ((_, strength), coarse, fine) in [
            (FilterConfig::PRESETS[0], 1, 132),
            (FilterConfig::PRESETS[1], 2, 263),
            (FilterConfig::PRESETS[2], 3, 525),
        ] {
            let config = FilterConfig {
                automatic: true,
                enabled: true,
                strength,
            };
            assert_eq!(config.threshold(0, 255), coarse);
            assert_eq!(config.threshold(-32768, 32767), fine);
            assert_eq!(config.threshold(-1, 1), 0);
            assert_eq!(config.threshold(20, 20), 0);
        }
    }

    #[test]
    fn jitter_is_held_even_when_far_from_center() {
        let threshold = FilterConfig::default().threshold(-32768, 32767);
        // 109 and 218 are roughly +1.5° and +3° for a 900° wheel.
        for anchor in [109, -23500, 31500] {
            let mut f = AntiJitter::new(anchor);
            for offset in [109, 0, 109, 109, -5, 23, 1, -70, 50, 0]
                .into_iter()
                .cycle()
                .take(500)
            {
                assert_eq!(f.update(anchor + offset, threshold), anchor);
            }
        }
    }

    #[test]
    fn abrupt_changes_and_reversals_pass_on_the_same_sample() {
        let mut f = AntiJitter::new(0);
        for value in [30000, -32000, 22000, i32::MIN, i32::MAX, 0] {
            assert_eq!(f.update(value, 525), value);
        }
        assert_eq!(f.update(525, 525), 0);
        assert_eq!(f.update(526, 525), 526);
    }

    #[test]
    fn follows_slow_turns_both_ways_even_inside_the_band() {
        for sign in [1, -1] {
            let mut f = AntiJitter::new(12000);
            for i in 1..=300 {
                let v = 12000 + sign * i;
                let output = f.update(v, 525);
                if i >= 3 {
                    assert_eq!(output, v);
                }
            }
            let end = 12000 + sign * 300;
            assert_eq!(f.update(end - sign, 525), end);
            assert_eq!(f.update(end, 525), end);
        }
    }

    #[test]
    fn variable_slow_turn_releases_and_tracks_each_new_step() {
        let mut f = AntiJitter::new(0);
        for raw in [1, 4, 9, 10] {
            f.update(raw, 132);
        }
        for raw in [14, 17, 18, 19, 21] {
            assert_eq!(f.update(raw, 132), raw);
        }
    }

    #[test]
    fn distinguishes_alternating_jitter_from_a_held_single_step() {
        let mut f = AntiJitter::new(128);
        for v in [129, 128, 127, 128, 129, 129, 128, 129, 128] {
            assert_eq!(f.update(v, 1), 128);
        }
        for _ in 0..5 {
            f.update(129, 1);
        }
        assert_eq!(f.update(128, 1), 129);
    }

    #[test]
    fn small_backsteps_do_not_mask_slow_motion() {
        for sign in [1, -1] {
            let mut f = AntiJitter::new(0);
            for raw in [4, 3, 7, 6, 10, 9, 13, 12] {
                f.update(sign * raw, 132);
            }
            assert_eq!(f.update(sign * 16, 132), sign * 16);
        }
    }

    #[test]
    fn disabled_filter_is_a_lossless_bypass() {
        let mut f = AntiJitter::new(-7);
        let config = FilterConfig {
            automatic: true,
            enabled: false,
            strength: 100,
        };
        let threshold = config.threshold(i32::MIN, i32::MAX);
        for raw in [-6, -7, -8, 0, -1, 1] {
            assert_eq!(f.update(raw, threshold), raw);
        }
    }
}
