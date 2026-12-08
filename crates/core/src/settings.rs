//! Settings: one versioned JSON file, migrated on load, written atomically.
//!
//! A crash mid-write can't corrupt it (see [`taskbar_guard::atomic`]). If the
//! file is damaged anyway (disk error, hand edit), it is moved aside for
//! support and the app starts with defaults instead of failing.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use taskbar_guard::{HideMode, atomic};

/// Current settings format. Bump it and add a step to [`migrate`] when the
/// shape changes.
pub const SETTINGS_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub version: u32,
    pub taskbar: TaskbarSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaskbarSettings {
    /// `full` hides the Windows taskbar; `autoHide` only turns on auto-hide.
    pub mode: HideMode,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            taskbar: TaskbarSettings {
                mode: HideMode::Full,
            },
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("could not read or write the settings file")]
    Io(#[from] io::Error),
    #[error("settings file is not valid: {0}")]
    Invalid(String),
    #[error("settings file is from a newer Kaleo Dock (version {0})")]
    FromNewerVersion(u32),
}

/// How the settings were obtained, so the app can log it and diagnostics
/// can show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadOutcome {
    Loaded,
    Migrated {
        from: u32,
    },
    CreatedDefaults,
    /// The file was unreadable; it was moved to `backup` and defaults used.
    RecoveredFromCorrupt {
        backup: PathBuf,
    },
    /// A newer app wrote the file. We use defaults in memory and never
    /// overwrite it, so going back to the newer version loses nothing.
    NewerVersionKept {
        version: u32,
    },
}

/// Brings any older settings document up to [`SETTINGS_VERSION`].
pub fn migrate(mut doc: Value) -> Result<(Settings, u32), SettingsError> {
    let from = doc
        .get("version")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| SettingsError::Invalid("missing version".into()))?;
    if from > SETTINGS_VERSION {
        return Err(SettingsError::FromNewerVersion(from));
    }
    // Each future step upgrades `doc` by one version, for example:
    // if version == 1 { doc = v1_to_v2(doc); }
    if let Some(obj) = doc.as_object_mut() {
        obj.insert("version".into(), Value::from(SETTINGS_VERSION));
    }
    let settings =
        serde_json::from_value(doc).map_err(|err| SettingsError::Invalid(err.to_string()))?;
    Ok((settings, from))
}

pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    #[must_use]
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            path: dir.join("settings.json"),
        }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads settings. Never fails: every problem ends in usable settings
    /// and a [`LoadOutcome`] that says what happened.
    pub fn load(&self) -> (Settings, LoadOutcome) {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                let settings = Settings::default();
                // A failed first write is retried on the next save.
                let _ = self.save(&settings);
                return (settings, LoadOutcome::CreatedDefaults);
            }
            Err(_) => return self.recover(),
        };
        let parsed = serde_json::from_slice::<Value>(&bytes)
            .map_err(|err| SettingsError::Invalid(err.to_string()))
            .and_then(migrate);
        match parsed {
            Ok((settings, from)) if from == SETTINGS_VERSION => (settings, LoadOutcome::Loaded),
            Ok((settings, from)) => {
                let _ = self.save(&settings);
                (settings, LoadOutcome::Migrated { from })
            }
            Err(SettingsError::FromNewerVersion(version)) => (
                Settings::default(),
                LoadOutcome::NewerVersionKept { version },
            ),
            Err(_) => self.recover(),
        }
    }

    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        let mut bytes = serde_json::to_vec_pretty(settings)
            .map_err(|err| SettingsError::Invalid(err.to_string()))?;
        bytes.push(b'\n');
        atomic::write(&self.path, &bytes)?;
        Ok(())
    }

    fn recover(&self) -> (Settings, LoadOutcome) {
        let backup = self
            .path
            .with_extension(format!("corrupt-{}.json", unix_seconds()));
        let settings = Settings::default();
        if std::fs::rename(&self.path, &backup).is_ok() {
            let _ = self.save(&settings);
        }
        (settings, LoadOutcome::RecoveredFromCorrupt { backup })
    }
}

fn unix_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn store() -> io::Result<(tempfile::TempDir, SettingsStore)> {
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::in_dir(dir.path());
        Ok((dir, store))
    }

    #[test]
    fn first_run_writes_defaults() -> TestResult {
        let (_dir, store) = store()?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::CreatedDefaults);
        assert_eq!(settings, Settings::default());
        assert!(store.path().exists());
        assert_eq!(store.load(), (Settings::default(), LoadOutcome::Loaded));
        Ok(())
    }

    #[test]
    fn saved_settings_round_trip() -> TestResult {
        let (_dir, store) = store()?;
        let mut settings = Settings::default();
        settings.taskbar.mode = HideMode::AutoHide;
        store.save(&settings)?;
        assert_eq!(store.load(), (settings, LoadOutcome::Loaded));
        let text = std::fs::read_to_string(store.path())?;
        assert!(text.contains(r#""mode": "autoHide""#));
        Ok(())
    }

    #[test]
    fn corrupt_file_is_kept_aside_and_defaults_used() -> TestResult {
        let (dir, store) = store()?;
        std::fs::write(store.path(), b"{\"version\": 1, \"taskbar\": ")?;
        let (settings, outcome) = store.load();
        assert_eq!(settings, Settings::default());
        let LoadOutcome::RecoveredFromCorrupt { backup } = outcome else {
            return Err(format!("unexpected outcome {outcome:?}").into());
        };
        assert!(backup.starts_with(dir.path()));
        assert_eq!(std::fs::read(&backup)?, b"{\"version\": 1, \"taskbar\": ");
        assert_eq!(store.load().1, LoadOutcome::Loaded);
        Ok(())
    }

    #[test]
    fn wrong_shape_counts_as_corrupt() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":1,"taskbar":{"mode":"sideways"}}"#,
        )?;
        assert!(matches!(
            store.load().1,
            LoadOutcome::RecoveredFromCorrupt { .. }
        ));
        Ok(())
    }

    #[test]
    fn newer_file_is_never_overwritten() -> TestResult {
        let (_dir, store) = store()?;
        let newer = br#"{"version":7,"taskbar":{"mode":"full"},"future":true}"#;
        std::fs::write(store.path(), newer)?;
        let (settings, outcome) = store.load();
        assert_eq!(settings, Settings::default());
        assert_eq!(outcome, LoadOutcome::NewerVersionKept { version: 7 });
        assert_eq!(std::fs::read(store.path())?, newer);
        Ok(())
    }

    #[test]
    fn migrate_rejects_documents_without_a_version() {
        assert!(migrate(serde_json::json!({"taskbar": {"mode": "full"}})).is_err());
    }
}
