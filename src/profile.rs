use crate::mapping::Role;
use crate::{i18n::tr, input::Axis, settings::Settings};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    #[serde(default)]
    pub game: String,
    #[serde(default)]
    pub process: String,
    #[serde(default)]
    pub app_id: Option<u32>,
    pub settings: Settings,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Bank {
    #[serde(skip)]
    pub test_device: bool,
    active: usize,
    entries: Vec<Profile>,
}

#[derive(Serialize, Deserialize)]
struct Transfer {
    swcc_version: u32,
    profile: Profile,
}

fn io_error(error: std::io::Error) -> String {
    error.to_string()
}

impl Profile {
    fn validate(&self, axes: Option<&[Axis]>) -> Result<(), String> {
        let s = &self.settings;
        let r = s.rotation;
        if !s.pad.valid()
            || s.precision.is_some_and(|p| !p.valid())
            || !s.stabilization.valid()
            || s.smoothing_ms.iter().any(|&ms| ms > 50)
            || !(1..=crate::settings::Rotation::MAX).contains(&r.physical)
            || !(1..=r.physical).contains(&r.mapped)
            || r.snap_tenths > 20
            || !(1..=100).contains(&s.filter.strength)
        {
            return Err(tr(
                "Nieprawidłowy zakres obrotu lub filtra.",
                "Invalid rotation or filter range.",
            )
            .into());
        }
        if s.buttons.iter().any(|(&code, &target)| {
            !crate::output::game_button(code) || target > crate::output::BUTTONS
        }) {
            return Err(tr(
                "Nieprawidłowe mapowanie przycisków.",
                "Invalid button mapping.",
            )
            .into());
        }
        for (&role, b) in &s.bindings {
            if let Some(axes) = axes {
                let axis = axes.iter().find(|a| a.code == b.code).ok_or_else(|| {
                    localized!(
                        "Brak osi {:?} na tym urządzeniu.",
                        "Axis {:?} is missing on this device.",
                        b.code
                    )
                })?;
                b.calibration.validate(role, axis)?;
            } else {
                let c = b.calibration;
                if c.min >= c.max
                    || (role == Role::Steering && (c.center <= c.min || c.center >= c.max))
                {
                    return Err(tr("Nieprawidłowa kalibracja", "Invalid calibration").into());
                }
            }
            let response = b.response;
            if !(0.0..=0.5).contains(&response.dead_zone)
                || !(0.25..=2.).contains(&response.sensitivity)
                || !(0.25..=3.).contains(&response.exponent)
            {
                return Err(tr(
                    "Nieprawidłowe parametry reakcji.",
                    "Invalid response parameters.",
                )
                .into());
            }
        }
        Ok(())
    }

    pub fn export(&self, path: &Path) -> Result<(), String> {
        let data = serde_json::to_vec_pretty(&Transfer {
            swcc_version: 1,
            profile: self.clone(),
        })
        .map_err(|e| e.to_string())?;
        // Never overwrite an existing profile or another user file.
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .map_err(io_error)?;
        let result = file.write_all(&data).and_then(|_| file.sync_all());
        if result.is_err() {
            let _ = fs::remove_file(path);
        }
        result.map_err(io_error)
    }
}

impl Bank {
    pub fn new(settings: Settings) -> Self {
        Self {
            active: 0,
            test_device: false,
            entries: vec![Profile {
                name: tr("Domyślny", "Default").into(),
                game: String::new(),
                process: String::new(),
                app_id: None,
                settings,
            }],
        }
    }

    pub fn current(&self) -> &Profile {
        &self.entries[self.active]
    }

    pub fn associate(&mut self, process: &str, app_id: Option<u32>) {
        let p = &mut self.entries[self.active];
        p.process = process.trim().into();
        p.app_id = app_id;
    }
    pub fn settings_mut(&mut self) -> &mut Settings {
        &mut self.entries[self.active].settings
    }

    pub fn entries(&self) -> &[Profile] {
        &self.entries
    }

    pub fn index(&self) -> usize {
        self.active
    }

    pub fn validate(&self, axes: &[Axis]) -> Result<(), String> {
        self.validate_profiles(Some(axes))
    }
    pub fn validate_profiles(&self, axes: Option<&[Axis]>) -> Result<(), String> {
        if self.active >= self.entries.len() {
            return Err(tr("Brak aktywnego profilu.", "Missing active profile.").into());
        }
        for (i, p) in self.entries.iter().enumerate() {
            self.check_name(&p.name, &p.game, Some(i))?;
            p.validate(axes)?;
        }
        Ok(())
    }

    fn check_name(&self, name: &str, game: &str, except: Option<usize>) -> Result<(), String> {
        if name.trim().is_empty()
            || name.chars().count() > 80
            || game.chars().count() > 80
            || name.chars().chain(game.chars()).any(char::is_control)
        {
            return Err(tr(
                "Podaj nazwę. Oba pola mogą mieć do 80 znaków.",
                "Enter a name. Each field can contain up to 80 characters.",
            )
            .into());
        }
        if self.entries.iter().enumerate().any(|(i, p)| {
            Some(i) != except && p.name.trim().to_lowercase() == name.trim().to_lowercase()
        }) {
            return Err(tr(
                "Profil o tej nazwie już istnieje.",
                "This profile name is already in use.",
            )
            .into());
        }
        Ok(())
    }

    fn select(&mut self, index: usize, previous_revision: u64) {
        self.active = index;
        // Don't carry the learned offset or hysteresis into another profile.
        self.settings_mut().revision = previous_revision.wrapping_add(1);
    }

    pub fn activate(&mut self, index: usize) {
        self.select(index, self.current().settings.revision);
    }

    pub fn create(&mut self, name: &str, game: &str) -> Result<(), String> {
        self.check_name(name, game, None)?;
        self.entries.push(Profile {
            name: name.trim().into(),
            game: game.trim().into(),
            process: String::new(),
            app_id: None,
            settings: Settings {
                precision: Some(Default::default()),
                stabilization: crate::stabilization::Config::preset(
                    crate::stabilization::Preset::Balanced,
                    self.test_device,
                ),
                ..self.current().settings.clone()
            },
        });
        self.activate(self.entries.len() - 1);
        Ok(())
    }

    pub fn rename(&mut self, name: &str, game: &str) -> Result<(), String> {
        self.check_name(name, game, Some(self.active))?;
        let p = &mut self.entries[self.active];
        p.name = name.trim().into();
        p.game = game.trim().into();
        Ok(())
    }

    pub fn delete(&mut self) {
        if self.entries.len() > 1 {
            let old = self.entries.remove(self.active);
            self.select(
                self.active.min(self.entries.len() - 1),
                old.settings.revision,
            );
        }
    }

    pub fn import(&mut self, path: &Path, axes: &[Axis]) -> Result<(), String> {
        const MAX_BYTES: u64 = 1_048_576;
        if !path.is_file() {
            return Err(tr(
                "Wybierz istniejący plik JSON.",
                "Choose an existing JSON file.",
            )
            .into());
        }
        let mut bytes = Vec::new();
        File::open(path)
            .map_err(io_error)?
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(io_error)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(tr("Plik przekracza 1 MiB.", "File exceeds 1 MiB.").into());
        }
        let transfer: Transfer = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if transfer.swcc_version != 1 {
            return Err(tr(
                "Nieobsługiwana wersja formatu.",
                "Unsupported profile format.",
            )
            .into());
        }
        let mut p = transfer.profile;
        p.validate(Some(axes))?;
        // An imported copy must never replace a profile with the same name.
        let original = p.name.trim().to_owned();
        if original.is_empty() || original.chars().count() > 80 {
            return Err(tr("Nieprawidłowa nazwa profilu.", "Invalid profile name.").into());
        }
        p.name = original.clone();
        let mut suffix = 2;
        while self
            .entries
            .iter()
            .any(|v| v.name.to_lowercase() == p.name.to_lowercase())
        {
            p.name = format!(
                "{} ({suffix})",
                original.chars().take(64).collect::<String>()
            );
            suffix += 1;
        }
        self.check_name(&p.name, &p.game, None)?;
        self.entries.push(p);
        self.activate(self.entries.len() - 1);
        Ok(())
    }
}
