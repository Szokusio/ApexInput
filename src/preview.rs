use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(default)]
pub struct Calibration {
    pub low: f64,
    pub high: f64,
    pub center: f64,
    pub dead: f64,
    pub invert: bool,
    pub pedal: bool,
}
impl Default for Calibration {
    fn default() -> Self {
        Self {
            low: 0.,
            high: 1.,
            center: 0.5,
            dead: 0.,
            invert: false,
            pedal: false,
        }
    }
}
impl Calibration {
    pub fn apply(self, x: f64) -> Option<f64> {
        if !x.is_finite()
            || !(0.0..1.0).contains(&self.dead)
            || self.high - self.low < 0.0001
            || !self.low.is_finite()
            || !self.high.is_finite()
        {
            return None;
        }
        let v = if self.pedal {
            let t = ((x - self.low) / (self.high - self.low)).clamp(0., 1.);
            if self.invert { 1. - t } else { t }
        } else {
            if !(self.low < self.center && self.center < self.high) {
                return None;
            }
            let t = (x - self.center)
                / if x > self.center {
                    self.high - self.center
                } else {
                    self.center - self.low
                };
            if self.invert { -t } else { t }
        };
        Some(v.signum() * ((v.abs() - self.dead) / (1. - self.dead)).clamp(0., 1.))
    }
}
#[test]
fn asymmetric_center_and_saturation() {
    let c = Calibration {
        center: 0.6,
        dead: 0.05,
        ..Default::default()
    };
    assert_eq!(c.apply(0.61), Some(0.));
    assert_eq!(c.apply(0.), Some(-1.));
    assert_eq!(c.apply(1.1), Some(1.));
    assert_eq!(Calibration { low: 0.6, ..c }.apply(0.6), None);
}
#[test]
fn reversed_pedal_and_invalid_samples() {
    let c = Calibration {
        pedal: true,
        invert: true,
        dead: 0.1,
        ..Default::default()
    };
    assert_eq!(c.apply(0.95), Some(0.));
    assert_eq!(c.apply(0.), Some(1.));
    assert_eq!(c.apply(f64::NAN), None);
    assert_eq!(Calibration { high: 0., ..c }.apply(0.), None);
}
