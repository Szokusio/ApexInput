use crate::{
    anti_jitter::FilterConfig,
    i18n::{self, Language, tr},
    input::Axis,
    profile::Bank,
    settings::Settings,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

// Preserve fields owned by future profile editors when changing just the filter.
#[derive(Default, Deserialize, Serialize)]
struct Document {
    #[serde(default)]
    preferences: crate::customize::Preferences,
    #[serde(default)]
    language: Language,
    #[serde(default)]
    background: crate::desktop::Options,
    devices: BTreeMap<String, DeviceProfile>,
    #[serde(flatten)]
    other: Map<String, Value>,
}

#[derive(Default, Deserialize, Serialize)]
struct DeviceProfile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profiles: Option<Bank>,
    #[serde(skip_serializing_if = "Option::is_none")]
    anti_jitter: Option<SavedFilter>,
    #[serde(flatten)]
    other: Map<String, Value>,
}

#[derive(Default, Deserialize, Serialize)]
struct SavedFilter {
    #[serde(flatten)]
    config: FilterConfig,
    #[serde(flatten)]
    other: Map<String, Value>,
}

pub struct Profiles {
    path: Option<PathBuf>,
    data: Document,
    error: Option<String>,
    blocked: BTreeMap<String, String>,
}

impl Profiles {
    #[cfg(test)]
    pub(crate) fn isolated() -> Self {
        Self {
            path: None,
            data: Document::default(),
            error: None,
            blocked: BTreeMap::new(),
        }
    }

    pub fn load() -> Self {
        let absolute = |name| {
            env::var_os(name)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        match absolute("XDG_CONFIG_HOME").or_else(|| absolute("HOME").map(|p| p.join(".config"))) {
            Some(root) => Self::open(root.join("szokusio-wheel-control-center/profiles.json")),
            None => Self::session_only(
                tr(
                    "Brak katalogu konfiguracji użytkownika.",
                    "No user configuration directory.",
                )
                .into(),
            ),
        }
    }

    fn session_only(reason: String) -> Self {
        Self {
            path: None,
            data: Document::default(),
            error: Some(reason),
            blocked: BTreeMap::new(),
        }
    }

    fn open(path: PathBuf) -> Self {
        match read_document(&path) {
            Ok(data) => Self {
                path: Some(path),
                data,
                error: None,
                blocked: BTreeMap::new(),
            },
            Err(e) => Self::session_only(format!("{} — {e}", path.display())),
        }
    }

    pub fn options(&self) -> crate::desktop::Options {
        self.data.background.clone()
    }
    pub fn preferences(&self) -> crate::customize::Preferences {
        self.data.preferences.clone()
    }
    pub fn save_preferences(&mut self, v: &crate::customize::Preferences) {
        if self.data.preferences != *v {
            self.commit(|d| d.preferences = v.clone())
        }
    }
    pub fn save_options(&mut self, o: crate::desktop::Options) {
        self.commit(|d| d.background = o);
    }
    pub fn language(&self) -> Language {
        self.data.language
    }

    pub fn set_language(&mut self, lang: Language) {
        i18n::set(lang);
        self.data.language = lang;
        self.commit(|d| d.language = lang);
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn restore_device(&mut self, d: &crate::input::Controller) -> Bank {
        let fresh = !self.data.devices.contains_key(&d.identity);
        let mut bank = self.restore(&d.identity, &d.axes);
        let rotation = &mut bank.settings_mut().rotation;
        if fresh && d.info.kind == crate::devices::Kind::Wheel {
            rotation.auto_range = true;
        }
        rotation.use_detected(d.info.rotation_range);
        bank
    }

    pub fn restore(&mut self, id: &str, axes: &[Axis]) -> Bank {
        let test_device = crate::stabilization::test_device(id);
        let saved = self.data.devices.get(id);
        if let Some(bank) = saved.and_then(|d| d.profiles.as_ref()) {
            match bank.validate(axes) {
                Ok(()) => {
                    let mut bank = bank.clone();
                    bank.test_device = test_device;
                    return bank;
                }
                Err(error) => {
                    self.blocked.insert(id.to_owned(), error);
                }
            }
        }
        let mut settings = Settings::new(axes);
        if let Some(old) = saved.and_then(|d| d.anti_jitter.as_ref()) {
            settings.filter = old.config;
            settings.stabilization = crate::stabilization::Config::legacy();
        } else {
            settings.precision = Some(Default::default());
            settings.stabilization = crate::stabilization::Config::preset(
                crate::stabilization::Preset::Balanced,
                test_device,
            );
        }
        let mut bank = Bank::new(settings);
        bank.test_device = test_device;
        bank
    }

    pub fn transfer(&self, file: &Path, import: bool) -> io::Result<()> {
        let local = self.path.as_ref().ok_or_else(|| {
            io::Error::other(self.error.as_deref().unwrap_or("profiles.json").to_owned())
        })?;
        let data = if import {
            let metadata = fs::metadata(file)?;
            if !metadata.is_file() || metadata.len() > 16 * 1024 * 1024 {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            parse_document(&fs::read(file)?)?
        } else {
            read_document(local)?
        };
        for device in data.devices.values() {
            if let Some(bank) = &device.profiles {
                bank.validate_profiles(None)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            }
        }
        if import {
            return save_document(local, &data);
        }
        let bytes = serde_json::to_vec_pretty(&data)?;
        let mut dest = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(file)?;
        let result = dest.write_all(&bytes).and_then(|_| dest.sync_all());
        if result.is_err() {
            let _ = fs::remove_file(file);
        }
        result
    }

    pub fn save(&mut self, id: &str, bank: &Bank) {
        if self.blocked.contains_key(id) {
            return;
        }
        self.commit(|data| {
            let device = data.devices.entry(id.to_owned()).or_default();
            device.anti_jitter.get_or_insert_default().config = bank.current().settings.filter;
            device.profiles = Some(bank.clone());
        });
    }

    fn commit(&mut self, update: impl FnOnce(&mut Document)) {
        let Some(path) = &self.path else { return };
        // Merge with the latest document and refuse to replace a damaged file.
        let result = read_document(path).and_then(|mut data| {
            update(&mut data);
            save_document(path, &data)?;
            self.data = data;
            Ok(())
        });
        self.error = result.err().map(|e| format!("{} — {e}", path.display()));
    }

    pub fn error(&self, id: &str) -> Option<&str> {
        self.blocked
            .get(id)
            .map(String::as_str)
            .or(self.error.as_deref())
    }
}

fn read_document(path: &Path) -> io::Result<Document> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Document::default()),
        Err(e) => return Err(e),
    };
    parse_document(&bytes)
}

fn parse_document(bytes: &[u8]) -> io::Result<Document> {
    let data: Document = serde_json::from_slice(bytes)?;
    if !data.preferences.appearance.valid() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    for filter in data.devices.values().filter_map(|p| p.anti_jitter.as_ref()) {
        if !(1..=100).contains(&filter.config.strength) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                tr(
                    "Siła filtra poza zakresem 1–100.",
                    "Filter strength must be between 1 and 100.",
                ),
            ));
        }
    }
    Ok(data)
}

fn save_document(path: &Path, data: &Document) -> io::Result<()> {
    fs::create_dir_all(path.parent().expect("profile directory"))?;
    let bytes = serde_json::to_vec_pretty(data)?;
    // Keep a recoverable, byte-exact previous version, only after validation.
    match fs::read(path) {
        Ok(previous) => {
            if previous == bytes {
                return Ok(());
            }
            atomic_write(&path.with_extension("json.bak"), &previous)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    atomic_write(path, &bytes)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temp)?;
    let result = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn with_file(test: impl FnOnce(PathBuf)) {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = env::temp_dir().join(format!(
            "swcc-profiles-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        test(dir.join("profiles.json"));
        fs::remove_dir_all(dir).unwrap();
    }

    fn axes() -> [Axis; 1] {
        [Axis {
            code: evdev::AbsoluteAxisCode::ABS_X,
            min: 0,
            max: 255,
            value: 128,
            filtered: None,
            adaptive: Default::default(),
            stages: Default::default(),
            smoothed: Default::default(),
        }]
    }

    #[test]
    fn legacy_filter_and_unrelated_fields_survive_migration() {
        with_file(|path| {
            fs::write(&path, r#"{"version":1,"devices":{"wheel":{"range":900,"anti_jitter":{"enabled":true,"strength":61,"extra":2}}}}"#).unwrap();
            let mut profiles = Profiles::open(path.clone());
            let mut bank = profiles.restore("wheel", &axes());
            assert_eq!(bank.current().settings.filter.strength, 61);
            bank.settings_mut().filter.strength = 25;
            profiles.save("wheel", &bank);
            let saved: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            assert_eq!(saved["version"], 1);
            let wheel = &saved["devices"]["wheel"];
            assert_eq!(wheel["range"], 900);
            assert_eq!(wheel["anti_jitter"]["extra"], 2);
            assert_eq!(wheel["anti_jitter"]["strength"], 25);
        });
    }

    #[test]
    fn corrupt_profiles_are_never_overwritten() {
        with_file(|path| {
            let mut active = Profiles::open(path.clone());
            for invalid in [
                "{",
                r#"{"devices":{"wheel":{"anti_jitter":{"enabled":true,"strength":101}}}}"#,
            ] {
                fs::write(&path, invalid).unwrap();
                let mut profiles = Profiles::open(path.clone());
                assert!(profiles.error("wheel").is_some());
                let bank = profiles.restore("wheel", &axes());
                profiles.save("wheel", &bank);
                active.save("wheel", &bank);
                assert!(active.error("wheel").is_some());
                assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
            }
        });
    }

    #[test]
    fn automatic_range_roundtrips_and_legacy_angles_stay_manual() {
        with_file(|path| {
            let mut d = crate::ui_tests::gamepad_fixture();
            d.info.kind = crate::devices::Kind::Wheel;
            d.info.rotation_range = Some(1080);
            let mut storage = Profiles::open(path.clone());
            let mut bank = storage.restore_device(&d);
            assert_eq!(bank.current().settings.rotation.mapped, 1080);
            bank.settings_mut().rotation.mapped = 432;
            storage.save(&d.identity, &bank);
            d.info.rotation_range = None;
            let stored = Profiles::open(path.clone())
                .restore_device(&d)
                .current()
                .settings
                .rotation;
            assert!(stored.auto_range);
            assert_eq!((stored.physical, stored.mapped), (1080, 432));
            d.info.rotation_range = Some(720);
            let updated = Profiles::open(path.clone())
                .restore_device(&d)
                .current()
                .settings
                .rotation;
            assert_eq!((updated.physical, updated.mapped), (720, 432));

            let mut doc: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            let rotation =
                &mut doc["devices"][&d.identity]["profiles"]["entries"][0]["settings"]["rotation"];
            rotation.as_object_mut().unwrap().remove("auto_range");
            fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
            let old = Profiles::open(path)
                .restore_device(&d)
                .current()
                .settings
                .rotation;
            assert!(!old.auto_range);
            assert_eq!((old.physical, old.mapped), (1080, 432));
        });
    }

    #[test]
    fn full_settings_and_active_game_survive_restart_per_interface() {
        use crate::mapping::{Calibration, Role};
        with_file(|path| {
            let mut storage = Profiles::open(path.clone());
            let mut bank = storage.restore("wheel", &axes());
            assert!(!path.exists());
            let role = Role::Steering;
            bank.create("Ciężarówka", "ETS2").unwrap();
            let s = bank.settings_mut();
            s.rotation.mapped = 450;
            s.rotation.snap_tenths = 7;
            s.filter.automatic = false;
            s.filter.strength = 72;
            s.buttons.insert(evdev::KeyCode::BTN_SOUTH.0, 12);
            let cal = Calibration {
                min: 5,
                center: 109,
                max: 251,
                inverted: true,
            };
            s.assign(role, &axes()[0], cal).unwrap();
            s.bindings.get_mut(&role).unwrap().response.dead_zone = 0.08;
            storage.save("wheel", &bank);
            storage.set_language(Language::En);
            assert!(storage.error("wheel").is_none());
            let mut restarted = Profiles::open(path);
            assert!(restarted.language() == Language::En);
            i18n::set(Language::Pl);
            let mut loaded = restarted.restore("wheel", &axes());
            assert_eq!(loaded.current().game, "ETS2");
            let s = &loaded.current().settings;
            assert_eq!(s.bindings[&role].calibration, cal);
            assert_eq!(s.bindings[&role].response.dead_zone, 0.08);
            assert!(s.manual_center);
            assert_eq!(s.revision, 0);
            assert!(!s.filter.automatic);
            assert_eq!(s.filter.strength, 72);
            assert_eq!(s.buttons[&evdev::KeyCode::BTN_SOUTH.0], 12);
            assert_eq!(s.rotation.mapped, 450);
            assert_eq!(s.rotation.snap_tenths, 7);
            loaded.activate(0);
            assert_eq!(loaded.current().settings.rotation.mapped, 900);
            assert_eq!(restarted.restore("second", &axes()).entries().len(), 1);
        });
    }

    #[test]
    fn older_profiles_use_default_buttons_and_invalid_maps_are_rejected() {
        with_file(|path| {
            let mut bank = Bank::new(Settings::new(&axes()));
            bank.current().export(&path).unwrap();
            let mut data: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            data["profile"].as_object_mut().unwrap().remove("process");
            data["profile"].as_object_mut().unwrap().remove("app_id");
            let settings = &mut data["profile"]["settings"];
            settings.as_object_mut().unwrap().remove("buttons");
            settings.as_object_mut().unwrap().remove("stabilization");
            settings.as_object_mut().unwrap().remove("precision");
            fs::write(&path, serde_json::to_vec(&data).unwrap()).unwrap();
            bank.import(&path, &axes()).unwrap();
            assert!(bank.current().settings.buttons.is_empty());
            assert!(!bank.current().settings.stabilization.idle);
            assert!(bank.current().settings.precision.is_none());
            assert_eq!(
                bank.current().settings.stabilization.preset,
                crate::stabilization::Preset::Off
            );
            assert!(bank.current().process.is_empty());
            assert_eq!(bank.current().app_id, None);
            for (key, target) in [(evdev::KeyCode::KEY_A, 1), (evdev::KeyCode::BTN_SOUTH, 33)] {
                data["profile"]["settings"]["buttons"] =
                    serde_json::json!({(key.0.to_string()): target});
                fs::write(&path, serde_json::to_vec(&data).unwrap()).unwrap();
                assert!(bank.import(&path, &axes()).is_err());
            }
            assert_eq!(bank.entries().len(), 2);
        });
    }

    #[test]
    fn import_validates_axes_and_ranges_and_never_replaces_files() {
        with_file(|path| {
            let mut bank = Bank::new(Settings::new(&axes()));
            bank.create("Track", "Rally").unwrap();
            bank.current().export(&path).unwrap();
            assert!(bank.current().export(&path).is_err());
            assert!(bank.import(&path, &[]).is_err());
            bank.import(&path, &axes()).unwrap();
            assert_eq!(bank.current().name, "Track (2)");
            assert!(bank.rename("track", "").is_err());
            bank.rename("New", "Game").unwrap();
            bank.delete();
            assert_eq!(bank.entries().len(), 2);
            let mut data: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            data["profile"]["settings"]["rotation"]["mapped"] = 0.into();
            fs::write(&path, serde_json::to_vec(&data).unwrap()).unwrap();
            assert!(bank.import(&path, &axes()).is_err());
            assert_eq!(bank.entries().len(), 2);
            bank.delete();
            bank.delete();
            assert_eq!(bank.entries().len(), 1);
        });
    }

    #[test]
    fn game_rules_and_startup_preserve_each_other() {
        with_file(|path| {
            let mut profiles = Profiles::open(path.clone());
            let mut bank = Bank::new(Settings::new(&axes()));
            bank.associate("racing.exe", Some(12345));
            profiles.save("wheel", &bank);
            let options = crate::desktop::Options {
                automatic: true,
                auto_exclusive: ["wheel".to_string()].into(),
                hidden: true,
                wheel: Some("wheel".into()),
            };
            profiles.save_options(options.clone());
            let mut reopened = Profiles::open(path);
            assert!(reopened.options() == options);
            let restored = reopened.restore("wheel", &axes());
            assert_eq!(restored.current().process, "racing.exe");
            assert_eq!(restored.current().app_id, Some(12345));
        });
    }

    #[test]
    fn saved_center_and_preset_are_per_mode_and_device() {
        use crate::stabilization::{Preset, set_center};
        with_file(|path| {
            let mut storage = Profiles::open(path.clone());
            let mut a = axes();
            for (id, center) in [
                ("11ff:0511:mode-a", 133),
                ("11ff:0511:mode-b", 135),
                ("1234:0001:other", 122),
            ] {
                let mut bank = storage.restore(id, &a);
                a[0].value = center;
                let s = bank.settings_mut();
                if id.starts_with("11ff:") {
                    assert_eq!((s.stabilization.enter, s.stabilization.exit), (4., 5.));
                }
                set_center(s, &a).unwrap();
                s.stabilization.preset = Preset::Custom;
                s.stabilization.pedal[1].rest = 2.;
                storage.save(id, &bank);
            }
            let mut reopened = Profiles::open(path);
            for (id, center) in [
                ("11ff:0511:mode-a", 133),
                ("11ff:0511:mode-b", 135),
                ("1234:0001:other", 122),
            ] {
                let mut bank = reopened.restore(id, &a);
                let s = &bank.current().settings;
                assert_eq!(
                    s.bindings[&crate::mapping::Role::Steering]
                        .calibration
                        .center,
                    center
                );
                assert_eq!(s.stabilization.pedal[1].rest, 2.);
                bank.create("Second", "").unwrap();
                assert_eq!(
                    bank.current().settings.stabilization.preset,
                    Preset::Balanced
                );
            }
        });
    }

    #[test]
    fn keep_last_valid_document_as_backup() {
        with_file(|path| {
            let mut storage = Profiles::open(path.clone());
            storage.set_language(Language::En);
            let original = fs::read(&path).unwrap();
            storage.set_language(Language::Pl);
            assert_eq!(fs::read(path.with_extension("json.bak")).unwrap(), original);
            fs::write(&path, "{").unwrap();
            storage.set_language(Language::En);
            assert_eq!(fs::read(path.with_extension("json.bak")).unwrap(), original);
            assert_eq!(fs::read_to_string(path).unwrap(), "{");
        });
    }

    #[test]
    fn transfer_rejects_bad_filter_and_preserves_backup() {
        with_file(|path| {
            let mut profiles = Profiles::open(path.clone());
            let bank = profiles.restore("test", &axes());
            profiles.save("test", &bank);
            let backup = path.with_extension("export");
            profiles.transfer(&backup, false).unwrap();
            assert!(profiles.transfer(&backup, false).is_err());
            let original = fs::read(&path).unwrap();
            let mut bad: Value = serde_json::from_slice(&original).unwrap();
            bad["devices"]["test"]["profiles"]["entries"][0]["settings"]["smoothing_ms"] =
                serde_json::json!([51, 0, 0, 0]);
            let invalid = path.with_extension("bad");
            fs::write(&invalid, bad.to_string()).unwrap();
            assert!(profiles.transfer(&invalid, true).is_err());
            assert_eq!(fs::read(&path).unwrap(), original);
            fs::write(&path, r#"{"devices":{}}"#).unwrap();
            profiles.transfer(&backup, true).unwrap();
            assert_eq!(fs::read(&path).unwrap(), original);
            assert_eq!(
                fs::read_to_string(path.with_extension("json.bak")).unwrap(),
                r#"{"devices":{}}"#
            );
        });
    }

    #[test]
    fn v100_migration_isolated_from_customization() {
        with_file(|path| {
            let mut profiles = Profiles::open(path.clone());
            let mut bank = profiles.restore("wheel", &axes());
            bank.settings_mut().smoothing_ms = [17, 0, 6, 0];
            bank.settings_mut().rotation.mapped = 540;
            let expected = serde_json::to_value(&bank.current().settings).unwrap();
            profiles.save("wheel", &bank);
            let mut old: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            old.as_object_mut().unwrap().remove("preferences");
            old["devices"]["wheel"]["profiles"]["entries"][0]["settings"]
                .as_object_mut()
                .unwrap()
                .remove("pad");
            fs::write(&path, old.to_string()).unwrap();
            let mut storage = Profiles::open(path.clone());
            assert_eq!(
                serde_json::to_value(&storage.restore("wheel", &axes()).current().settings)
                    .unwrap(),
                expected
            );
            let mut prefs = storage.preferences();
            assert!(prefs.appearance == crate::customize::Appearance::default());
            prefs.names.insert("wheel".into(), "GT900".into());
            prefs.appearance.scale = 145;
            prefs.last = "wheel".into();
            storage.save_preferences(&prefs);
            let mut reopened = Profiles::open(path);
            assert!(reopened.preferences() == prefs);
            assert_eq!(
                serde_json::to_value(&reopened.restore("wheel", &axes()).current().settings)
                    .unwrap(),
                expected
            );
        });
    }
}
