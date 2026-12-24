//! Raw steering observations drive the estimator, never the filtered signal.
use crate::mapping::{Calibration, Role};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

const INTERVAL: Duration = Duration::from_secs(5);
const WINDOW: Duration = Duration::from_secs(3);
const MAX_GAP: Duration = Duration::from_millis(100);
const MAX_OFFSET: f32 = 2.0;
const NEAR: f32 = 2.5;
const RATE: f32 = 0.1; // degrees per second

#[derive(Clone, Copy, PartialEq)]
pub struct Reference {
    pub calibration: Calibration,
    pub physical: u16,
    pub enabled: bool,
    pub revision: u64,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Status {
    pub offset: f32,
    pub noise: Option<f32>,
    pub last_correction: Option<Instant>,
    pub threshold: u32,
    pub near_reference: bool,
}

#[derive(Clone, Copy)]
struct Sample {
    time: Instant,
    angle: f32,
    raw: i32,
}

struct Stable {
    mean: f32,
    min: f32,
    max: f32,
    spread: u32,
}

// A held shallow turn can also be perfectly still. Beyond the immediate
// manual center, require matching rests after returns from opposite sides.
#[derive(Default)]
struct Returns {
    side: i8,
    previous: Option<(i8, f32)>,
    confirmed: Option<f32>,
}

impl Returns {
    fn confirm(&mut self, stable: &Stable) -> bool {
        let side = std::mem::take(&mut self.side);
        if stable.min <= 0.3 && stable.max >= -0.3 {
            self.previous = None;
            self.confirmed = None;
            return true;
        }
        if self
            .confirmed
            .is_some_and(|mean| (mean - stable.mean).abs() <= 0.15)
        {
            return true;
        }
        self.confirmed = None;
        if side != 0 {
            let previous = self.previous.replace((side, stable.mean));
            if let Some((other, mean)) = previous
                && other == -side
                && (mean - stable.mean).abs() <= 0.2
            {
                self.confirmed = Some(stable.mean);
                return true;
            }
        }
        false
    }
}

#[derive(Default)]
pub struct Adaptive {
    samples: VecDeque<Sample>,
    returns: Returns,
    next: Option<Instant>,
    status: Status,
    target: Option<Stable>,
    noise_steps: Option<u32>,
    direction: i8,
    last_motion: Option<Instant>,
}

impl Adaptive {
    // The sample just before the cutoff is retained to prove a full three
    // seconds of uninterrupted observations even at irregular polling rates.
    fn stable(&self, now: Instant, step: f32) -> Option<Stable> {
        if now.duration_since(self.samples.front()?.time) < WINDOW {
            return None;
        }
        let mut sums = [0.0; 6];
        let mut counts = [0; 6];
        let mut rising = false;
        let mut falling = false;
        let mut previous = self.samples.front()?.raw;
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        let (mut low, mut high) = (i32::MAX, i32::MIN);
        for sample in &self.samples {
            rising |= sample.raw > previous;
            falling |= sample.raw < previous;
            previous = sample.raw;
            let bin = (now.duration_since(sample.time).as_millis() / 500).min(5) as usize;
            sums[bin] += sample.angle;
            counts[bin] += 1;
            min = min.min(sample.angle);
            max = max.max(sample.angle);
            low = low.min(sample.raw);
            high = high.max(sample.raw);
        }
        // Reject ramps and transient turns, even if they fit in the center band.
        if rising != falling || max - min > 2.0_f32.max(step * 1.01) || counts.contains(&0) {
            return None;
        }
        let means: [f32; 6] = std::array::from_fn(|i| sums[i] / counts[i] as f32);
        let mean = means.iter().sum::<f32>() / 6.;
        if means.iter().any(|v| (v - mean).abs() > 0.15)
            || (means[0] - means[5]).abs() > 0.10
            || means.windows(2).all(|p| p[0] < p[1])
            || means.windows(2).all(|p| p[0] > p[1])
        {
            return None;
        }
        Some(Stable {
            mean,
            min,
            max,
            spread: high.abs_diff(low),
        })
    }

    fn observe(&mut self, now: Instant, sample: Sample) -> f32 {
        let mut dt = 0.;
        if self
            .last_motion
            .is_some_and(|t| now.duration_since(t) > Duration::from_millis(200))
        {
            self.direction = 0;
        }
        if let Some(last) = self.samples.back().copied() {
            let gap = now.duration_since(last.time);
            if gap > MAX_GAP {
                self.samples.clear();
                self.returns = Returns::default();
                self.status.near_reference = false;
                self.target = None;
                self.direction = 0;
            } else {
                dt = gap.as_secs_f32();
                let sign = (i64::from(sample.raw) - i64::from(last.raw)).signum() as i8;
                if sign != 0 {
                    self.last_motion = Some(now);
                    self.direction = if self.direction.signum() == sign {
                        self.direction.saturating_add(sign)
                    } else {
                        sign
                    };
                }
            }
        }
        if sample.angle.abs() > NEAR {
            self.status.near_reference = false;
            self.returns.side = sample.angle.signum() as i8;
            self.returns.confirmed = None;
        }
        self.samples.push_back(sample);
        while self
            .samples
            .get(1)
            .is_some_and(|s| now.duration_since(s.time) >= WINDOW)
        {
            self.samples.pop_front();
        }
        dt
    }

    pub fn update(&mut self, now: Instant, raw: i32, reference: Reference) -> Status {
        let cal = reference.calibration;
        let half = f32::from(reference.physical) * 0.5;
        let angle = cal.normalize(Role::Steering, raw) * half;
        let dt = self.observe(
            now,
            Sample {
                time: now,
                angle,
                raw,
            },
        );
        let next = self.next.get_or_insert(now + INTERVAL);
        if now >= *next {
            *next = if now.duration_since(*next) >= INTERVAL {
                now + INTERVAL
            } else {
                *next + INTERVAL
            };
            let step = half
                / cal
                    .center
                    .abs_diff(cal.min)
                    .min(cal.center.abs_diff(cal.max)) as f32;
            let stable = self.stable(now, step);
            self.status.noise = stable.as_ref().map(|s| s.max - s.min);
            if let Some(s) = &stable {
                self.noise_steps = Some(s.spread);
            }
            self.target = stable.filter(|s| {
                reference.enabled
                    && s.min >= -NEAR
                    && s.max <= NEAR
                    && step <= MAX_OFFSET
                    && self.returns.confirm(s)
            });
            self.status.near_reference = self.target.is_some();
        }

        // Freeze an in-progress correction immediately on leaving the
        // measured noise envelope. Never keep slewing into the next turn.
        if let Some(target) = &self.target {
            if !self.status.near_reference
                || angle < target.min
                || angle > target.max
                || self.direction.unsigned_abs() >= 3
            {
                self.target = None;
                self.status.near_reference = false;
            } else {
                let bound = MAX_OFFSET.min(half * 0.5);
                let error = target.mean.clamp(-bound, bound) - self.status.offset;
                if error.abs() > 0.005 && dt > 0. {
                    self.status.offset += error.clamp(-RATE * dt, RATE * dt);
                    self.status.last_correction = Some(now);
                }
            }
        }
        self.status
    }

    pub fn threshold(&self, limit: u32) -> u32 {
        // Leave 25% headroom above the observed peak-to-peak noise.
        self.noise_steps
            .map_or(limit, |n| n.saturating_add(n.div_ceil(4)).max(1).min(limit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A deterministic 50 Hz clock and 100 reported counts per degree.
    fn base() -> Reference {
        Reference {
            calibration: Calibration {
                min: -45000,
                center: 0,
                max: 45000,
                inverted: false,
            },
            physical: 900,
            enabled: true,
            revision: 1,
        }
    }

    fn at(start: Instant, tick: u64) -> Instant {
        start + Duration::from_millis(tick * 20)
    }

    #[test]
    fn long_bends_never_redefine_center_even_with_jitter_or_initial_neutral() {
        let start = Instant::now();
        for bend in [-32000, -800, -70, 125, 225, 300, 18000] {
            let mut a = Adaptive::default();
            for tick in 0..=3000 {
                let raw = if tick < 40 {
                    0
                } else {
                    bend + (tick % 3) as i32
                };
                let s = a.update(at(start, tick), raw, base());
                assert_eq!(s.offset, 0.);
                assert_eq!(s.last_correction, None);
            }
        }
    }

    #[test]
    fn stopping_short_of_reference_does_not_arm_calibration() {
        let start = Instant::now();
        let mut a = Adaptive::default();
        for tick in 0..=1500 {
            let raw = if tick < 100 { 25000 } else { 120 };
            let s = a.update(at(start, tick), raw, base());
            assert!(!s.near_reference);
            assert_eq!(s.offset, 0.);
        }
    }

    #[test]
    fn an_active_correction_freezes_at_the_first_turn_sample() {
        let start = Instant::now();
        let mut a = Adaptive::default();
        for tick in 0..=320 {
            let raw = 25;
            a.update(at(start, tick), raw, base());
        }
        let before = a.status;
        assert!(before.offset > 0.);
        for tick in 321..=2500 {
            let raw = (25 + (tick as i32 - 320) * 2).min(1800);
            let s = a.update(at(start, tick), raw, base());
            assert_eq!(s.offset, before.offset);
            assert_eq!(s.last_correction, before.last_correction);
        }
    }

    #[test]
    fn requires_a_full_stable_window_and_five_second_update() {
        let start = Instant::now();
        let mut a = Adaptive::default();
        for tick in 0..500 {
            let v = match tick {
                0..=150 => 1200,
                151 => 0,
                _ => 25,
            };
            let s = a.update(at(start, tick), v, base());
            assert_eq!(s.offset, 0.);
        }
        let s = a.update(at(start, 500), 25, base());
        assert!(s.offset > 0. && s.offset <= 0.0021);
        assert_eq!(s.last_correction, Some(at(start, 500)));
    }

    #[test]
    fn movement_on_update_tick_is_not_a_new_center() {
        let start = Instant::now();
        let mut a = Adaptive::default();
        for tick in 0..=250 {
            let raw = if tick == 250 { 120 } else { 20 };
            let s = a.update(at(start, tick), raw, base());
            assert_eq!(s.offset, 0.);
        }
    }

    #[test]
    fn gap_does_not_count_as_stable_time() {
        let start = Instant::now();
        let mut a = Adaptive::default();
        for tick in (0..100).chain(180..=250) {
            let s = a.update(at(start, tick), 20, base());
            assert!(s.noise.is_none());
            assert_eq!(s.offset, 0.);
        }
    }

    #[test]
    fn slow_movement_in_center_band_is_not_stability() {
        let start = Instant::now();
        let mut a = Adaptive::default();
        for tick in 0..=500 {
            let s = a.update(at(start, tick), (tick / 3) as i32, base());
            assert_eq!(s.offset, 0.);
        }
    }

    #[test]
    fn gradual_shift_stays_within_two_degrees_of_manual_center() {
        let start = Instant::now();
        for sign in [-1, 1] {
            let mut a = Adaptive::default();
            let mut previous = 0.;
            for tick in 0..=2000 {
                let raw = match tick {
                    0..=30 => 1500,
                    251..=280 => -1500,
                    _ => sign * 225,
                };
                let s = a.update(at(start, tick), raw, base());
                if tick < 500 {
                    assert_eq!(s.offset, 0.);
                }
                assert!((s.offset - previous).abs() <= 0.00201);
                assert!(s.offset.abs() <= 2.);
                previous = s.offset;
            }
            assert!(previous * (sign as f32) > 1.99);
        }
    }

    #[test]
    fn noise_updates_even_when_center_is_off_and_never_exceeds_filter_limit() {
        let start = Instant::now();
        let mut a = Adaptive::default();
        let reference = Reference {
            enabled: false,
            ..base()
        };
        for tick in 0..=750 {
            let spread = match tick {
                0..=250 => 8,
                251..=500 => 80,
                _ => 4,
            };
            let s = a.update(at(start, tick), 15 + (tick % 2) as i32 * spread, reference);
            assert_eq!(s.offset, 0.);
            let expected = match tick {
                0..=249 => 40,
                250..=499 => 10,
                500..=749 => 40,
                _ => 5,
            };
            assert_eq!(a.threshold(40), expected);
        }
        assert!((a.status.noise.unwrap() - 0.04).abs() < 0.001);
        assert_eq!(a.threshold(0), 0);
    }
}
