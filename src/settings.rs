use crate::{
    adaptive::Reference,
    anti_jitter::FilterConfig,
    input::Axis,
    mapping::{Calibration, Response, Role},
};
use evdev::AbsoluteAxisCode as Code;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub struct Rotation {
    pub physical: u16,
    pub snap_tenths: u8,
    pub auto_center: bool,
    pub mapped: u16,
}

impl Default for Rotation {
    fn default() -> Self {
        Self {
            physical: 900,
            snap_tenths: 0,
            auto_center: true,
            mapped: 900,
        }
    }
}

impl Rotation {
    pub fn set_physical(&mut self, degrees: u16) {
        let linked = self.physical == self.mapped;
        self.physical = degrees.max(1);
        if linked || self.mapped > self.physical {
            self.mapped = self.physical;
        }
    }

    // A continuous shift of the origin keeps both calibrated endpoints.
    pub fn adjust(self, input: f32, offset: f32) -> f32 {
        let half = f32::from(self.physical) * 0.5;
        let zero = if self.auto_center {
            (offset / half).clamp(-0.5, 0.5)
        } else {
            0.
        };
        let span = if input < zero { 1. + zero } else { 1. - zero };
        (input - zero) / span
    }
    fn centered(self, input: f32, offset: f32) -> f32 {
        let half = f32::from(self.physical) * 0.5;
        let value = self.adjust(input, offset);
        if value.abs() * half <= f32::from(self.snap_tenths) / 10. {
            0.
        } else {
            value
        }
    }

    pub fn scale(self, role: Role) -> f32 {
        if role == Role::Steering {
            f32::from(self.physical) / f32::from(self.mapped.max(1))
        } else {
            1.0
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub struct Binding {
    #[serde(with = "axis_code")]
    pub code: Code,
    pub calibration: Calibration,
    pub response: Response,
}

// Keep unknown vendor codes round-trippable as their evdev numbers.
mod axis_code {
    use super::Code;
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(code: &Code, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u16(code.0)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Code, D::Error> {
        u16::deserialize(d).map(Code)
    }
}

impl Binding {
    pub fn read(
        &self,
        role: Role,
        axis: &Axis,
        rotation: Rotation,
        filter: FilterConfig,
    ) -> Option<Reading> {
        if self.code != axis.code {
            return None;
        }
        self.calibration.validate(role, axis).ok()?;
        let stage = axis.stages[role as usize];
        let filtered = if stage.is_some_and(|p| p.snapped) && role == Role::Steering {
            self.calibration.center
        } else if filter.enabled && role == Role::Steering {
            axis.filtered.unwrap_or(axis.value)
        } else {
            axis.value
        };
        let input = self.calibration.normalize(role, filtered);
        let input = if let Some(stage) = stage {
            stage.input
        } else if role == Role::Steering {
            rotation.centered(input, axis.adaptive.offset)
        } else {
            input
        };
        Some(Reading {
            raw: axis.value,
            filtered,
            raw_input: self.calibration.normalize(role, axis.value),
            input,
            output: axis.smoothed[role as usize].unwrap_or_else(|| {
                Response {
                    dead_zone: if stage.is_some() {
                        0.
                    } else {
                        self.response.dead_zone
                    },
                    ..self.response
                }
                .apply(input, rotation.scale(role))
            }),
        })
    }
}

/// Shared signal path for live telemetry and virtual controller output.
pub struct Reading {
    pub raw: i32,
    pub filtered: i32,
    pub raw_input: f32,
    pub input: f32,
    pub output: f32,
}

// One set of bindings per evdev interface. A shared pedal axis can have two
// independent calibrations, each covering one side of its rest position.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
pub struct Settings {
    #[serde(default)]
    pub pad: crate::pad::Config,
    /// Optional button source followed by throttle, brake and clutch.
    #[serde(default)]
    pub sources: [Option<String>; 4],
    #[serde(default)]
    pub smoothing_ms: [u8; 4],
    #[serde(default = "crate::stabilization::Config::legacy")]
    pub stabilization: crate::stabilization::Config,
    pub bindings: HashMap<Role, Binding>,
    /// Physical evdev key number to virtual joystick button (0 disables).
    #[serde(default)]
    pub buttons: BTreeMap<u16, u8>,
    pub rotation: Rotation,
    pub filter: FilterConfig,
    pub manual_center: bool,
    #[serde(skip)]
    pub revision: u64,
}

impl Settings {
    pub fn new(axes: &[Axis]) -> Self {
        let mut settings = Self::default();
        for (role, candidates) in [
            (
                Role::Steering,
                &[Code::ABS_WHEEL, Code::ABS_X, Code::ABS_RUDDER][..],
            ),
            (Role::Throttle, &[Code::ABS_GAS][..]),
            (Role::Brake, &[Code::ABS_BRAKE][..]),
        ] {
            for code in candidates {
                if let Some(axis) = axes.iter().find(|a| a.code == *code)
                    && settings
                        .assign(role, axis, Calibration::from_axis(axis))
                        .is_ok()
                {
                    break;
                }
            }
        }
        settings.manual_center = false;
        settings
    }

    pub fn assign(
        &mut self,
        role: Role,
        axis: &Axis,
        calibration: Calibration,
    ) -> Result<(), &'static str> {
        calibration.validate(role, axis)?;
        if role == Role::Steering {
            self.manual_center = true;
            self.revision = self.revision.wrapping_add(1);
        }
        let response = self
            .bindings
            .get(&role)
            .filter(|b| b.code == axis.code)
            .map(|b| b.response)
            .unwrap_or_default();
        self.bindings.insert(
            role,
            Binding {
                code: axis.code,
                calibration,
                response,
            },
        );
        Ok(())
    }

    pub fn steering(&self) -> Option<(Code, Reference, FilterConfig)> {
        let binding = self.bindings.get(&Role::Steering)?;
        Some((
            binding.code,
            Reference {
                calibration: binding.calibration,
                physical: self.rotation.physical,
                enabled: self.manual_center && self.rotation.auto_center,
                revision: self.revision,
            },
            self.filter,
        ))
    }

    pub fn reading(&self, role: Role, axes: &[Axis]) -> Option<Reading> {
        let binding = self.bindings.get(&role)?;
        let axis = axes.iter().find(|a| a.code == binding.code)?;
        binding.read(role, axis, self.rotation, self.filter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axis(code: Code) -> Axis {
        Axis {
            code,
            min: 0,
            max: 255,
            value: 128,
            filtered: None,
            adaptive: Default::default(),
            stages: Default::default(),
            smoothed: Default::default(),
        }
    }

    #[test]
    fn prefer_wheel_and_do_not_guess_generic_pedals() {
        let axes = [axis(Code::ABS_X), axis(Code::ABS_WHEEL), axis(Code::ABS_Z)];
        let settings = Settings::new(&axes);
        assert_eq!(settings.bindings[&Role::Steering].code, Code::ABS_WHEEL);
        assert_eq!(settings.bindings.len(), 1);
    }

    #[test]
    fn rejected_measurement_preserves_binding_and_response() {
        let x = axis(Code::ABS_X);
        let mut settings = Settings::new(std::slice::from_ref(&x));
        let role = Role::Steering;
        settings.bindings.get_mut(&role).unwrap().response.exponent = 2.;
        let mut cal = Calibration::from_axis(&x);
        cal.center = 0;
        assert!(settings.assign(role, &x, cal).is_err());
        assert_eq!(settings.bindings[&role].calibration.center, 128);
        cal.center = 130;
        settings.assign(role, &x, cal).unwrap();
        assert_eq!(settings.bindings[&role].response.exponent, 2.);
        settings.assign(role, &axis(Code::ABS_RX), cal).unwrap();
        assert_eq!(settings.bindings[&role].response, Response::default());
        assert!(settings.reading(role, &[x]).is_none());
    }

    #[test]
    fn shared_pedals_have_independent_rest_and_direction() {
        let mut axis = axis(Code::ABS_Y);
        let mut settings = Settings::default();
        let base = Calibration::from_axis(&axis);
        settings
            .assign(Role::Throttle, &axis, Calibration { min: 128, ..base })
            .unwrap();
        settings
            .assign(
                Role::Brake,
                &axis,
                Calibration {
                    max: 128,
                    inverted: true,
                    ..base
                },
            )
            .unwrap();
        for (raw, gas, brake) in [(0, 0., 1.), (128, 0., 0.), (255, 1., 0.)] {
            axis.value = raw;
            let axes = std::slice::from_ref(&axis);
            assert_eq!(settings.reading(Role::Throttle, axes).unwrap().output, gas);
            assert_eq!(settings.reading(Role::Brake, axes).unwrap().output, brake);
        }
    }

    #[test]
    fn software_range_affects_only_steering_output() {
        let mut rotation = Rotation::default();
        rotation.set_physical(1080);
        assert_eq!(rotation.mapped, 1080);
        rotation.mapped = 450;
        rotation.set_physical(900);
        let mut x = axis(Code::ABS_X);
        x.value = 64;
        let binding = Binding {
            code: x.code,
            calibration: Calibration::from_axis(&x),
            response: Response::default(),
        };
        let reading = binding
            .read(Role::Steering, &x, rotation, FilterConfig::default())
            .unwrap();
        assert_eq!(reading.input, -0.5);
        assert_eq!(reading.output, -1.);
        assert_eq!(rotation.scale(Role::Brake), 1.);
        rotation.set_physical(270);
        assert_eq!(rotation.mapped, 270);
    }
}
