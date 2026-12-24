use crate::i18n::tr;
use crate::input::Axis;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Steering,
    Throttle,
    Brake,
    Clutch,
}

impl Role {
    pub const ALL: [Self; 4] = [Self::Steering, Self::Throttle, Self::Brake, Self::Clutch];

    pub fn label(self) -> &'static str {
        match self {
            Self::Steering => tr("Kierownica", "Steering"),
            Self::Throttle => tr("Gaz", "Throttle"),
            Self::Brake => tr("Hamulec", "Brake"),
            Self::Clutch => tr("Sprzęgło", "Clutch"),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Calibration {
    pub min: i32,
    pub center: i32,
    pub max: i32,
    pub inverted: bool,
}

impl Calibration {
    pub fn from_axis(axis: &Axis) -> Self {
        // Round half steps upward, including -0.5 for signed joystick axes.
        let center = (i64::from(axis.min) + i64::from(axis.max) + 1).div_euclid(2);
        Self {
            min: axis.min,
            center: center as i32,
            max: axis.max,
            inverted: false,
        }
    }

    pub fn validate(&self, role: Role, axis: &Axis) -> Result<(), &'static str> {
        if axis.min >= axis.max {
            return Err(tr(
                "Sterownik zgłasza nieprawidłowy zakres osi.",
                "The driver reports an invalid axis range.",
            ));
        }
        if self.min >= self.max {
            return Err(tr(
                "Minimum musi być mniejsze od maksimum.",
                "The minimum must be lower than the maximum.",
            ));
        }
        if self.min < axis.min || self.max > axis.max {
            return Err(tr(
                "Punkty kalibracji wykraczają poza zakres osi.",
                "Calibration points exceed the axis range.",
            ));
        }
        if role == Role::Steering && !(self.min < self.center && self.center < self.max) {
            return Err(tr(
                "Środek musi leżeć między skrajnymi położeniami kierownicy.",
                "The center must be between the steering endpoints.",
            ));
        }
        Ok(())
    }

    /// Validate the capture before use. Steering is signed, pedals are unipolar.
    pub fn normalize(&self, role: Role, raw: i32) -> f32 {
        let min = f64::from(self.min);
        let max = f64::from(self.max);
        let value = f64::from(raw);
        if role == Role::Steering {
            let center = f64::from(self.center);
            let span = if value < center {
                center - min
            } else {
                max - center
            };
            let offset = if self.inverted {
                center - value
            } else {
                value - center
            };
            (offset / span).clamp(-1.0, 1.0) as f32
        } else {
            let travel = if self.inverted {
                max - value
            } else {
                value - min
            };
            (travel / (max - min)).clamp(0.0, 1.0) as f32
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Response {
    pub dead_zone: f32,
    pub sensitivity: f32,
    pub exponent: f32,
}

impl Default for Response {
    fn default() -> Self {
        Self {
            dead_zone: 0.0,
            sensitivity: 1.0,
            exponent: 1.0,
        }
    }
}

impl Response {
    /// Use physical/software travel for steering and 1 for pedals.
    pub fn apply(&self, normalized: f32, range_scale: f32) -> f32 {
        let magnitude = (normalized.abs() * range_scale).min(1.0);
        if magnitude <= self.dead_zone {
            return 0.0;
        }
        let travel = (magnitude - self.dead_zone) / (1.0 - self.dead_zone);
        normalized.signum() * (travel.powf(self.exponent) * self.sensitivity).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use evdev::AbsoluteAxisCode;

    fn axis(min: i32, max: i32) -> Axis {
        Axis {
            code: AbsoluteAxisCode::ABS_X,
            min,
            max,
            value: min,
            filtered: None,
            adaptive: Default::default(),
            stages: Default::default(),
            smoothed: Default::default(),
        }
    }

    #[test]
    fn reported_ranges_have_a_neutral_step_and_reach_both_ends() {
        for (min, center, max) in [(0, 128, 255), (-32768, 0, 32767), (i32::MIN, 0, i32::MAX)] {
            let axis = axis(min, max);
            let calibration = Calibration::from_axis(&axis);
            assert_eq!(calibration.center, center);
            assert!(calibration.validate(Role::Steering, &axis).is_ok());
            for (raw, expected) in [(min, -1.0), (center, 0.0), (max, 1.0)] {
                assert_eq!(calibration.normalize(Role::Steering, raw), expected);
            }
        }
    }

    #[test]
    fn asymmetric_steering_uses_each_half_of_its_calibrated_range() {
        let mut calibration = Calibration {
            min: 10,
            center: 70,
            max: 250,
            inverted: false,
        };
        assert_eq!(calibration.normalize(Role::Steering, 40), -0.5);
        assert_eq!(calibration.normalize(Role::Steering, 160), 0.5);
        calibration.inverted = true;
        assert_eq!(calibration.normalize(Role::Steering, 40), 0.5);
        assert_eq!(calibration.normalize(Role::Steering, 160), -0.5);
        assert_eq!(calibration.normalize(Role::Steering, 0), 1.0);
        assert_eq!(calibration.normalize(Role::Steering, 255), -1.0);
    }

    #[test]
    fn pedals_ignore_center_and_support_reversed_travel() {
        let mut calibration = Calibration {
            min: 20,
            center: 0,
            max: 220,
            inverted: false,
        };
        for role in [Role::Throttle, Role::Brake, Role::Clutch] {
            assert!(calibration.validate(role, &axis(0, 255)).is_ok());
            calibration.inverted = false;
            assert_eq!(calibration.normalize(role, 70), 0.25);
            calibration.inverted = true;
            assert_eq!(calibration.normalize(role, 70), 0.75);
            assert_eq!(calibration.normalize(role, 255), 0.0);
            assert_eq!(calibration.normalize(role, 0), 1.0);
        }
    }

    #[test]
    fn reject_invalid_ranges_before_normalization() {
        let reported = axis(0, 255);
        let mut capture = Calibration::from_axis(&reported);
        for center in [-1, 0, 255, 256] {
            capture.center = center;
            assert!(capture.validate(Role::Steering, &reported).is_err());
        }
        for (min, max) in [(0, 0), (200, 150), (-1, 200), (0, 256)] {
            let capture = Calibration::from_axis(&axis(min, max));
            assert!(capture.validate(Role::Brake, &reported).is_err());
        }
        assert!(capture.validate(Role::Brake, &axis(0, 0)).is_err());
    }

    #[test]
    fn default_response_is_linear_and_reduced_travel_saturates() {
        let response = Response::default();
        for input in [-1.0, -0.25, 0.0, 0.25, 1.0] {
            assert_eq!(response.apply(input, 1.0), input);
        }
        assert_eq!(response.apply(-0.25, 2.0), -0.5);
        assert_eq!(response.apply(0.75, 2.0), 1.0);
    }

    #[test]
    fn dead_zone_is_rescaled_before_curve_and_gain() {
        let response = Response {
            dead_zone: 0.25,
            exponent: 2.0,
            sensitivity: 1.5,
        };
        assert_eq!(response.apply(-0.125, 2.0), 0.0);
        assert_eq!(response.apply(0.625, 1.0), 0.375);
        assert_eq!(response.apply(-0.625, 1.0), -0.375);
        assert_eq!(response.apply(1.0, 1.0), 1.0);
        let reduced = Response {
            sensitivity: 0.5,
            ..response
        };
        assert_eq!(reduced.apply(-1.0, 1.0), -0.5);
    }
}
