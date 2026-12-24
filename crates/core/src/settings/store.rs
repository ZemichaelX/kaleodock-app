//! settings.json on disk: read at the start, saved whole, and the copies
//! beside it.
//!
//! - `settings.last-good.json`: the file as it was at the last start or
//!   Quit that read all of it. Used when settings.json is damaged (KD-079).
//! - `settings.corrupt-<time>.json`: a damaged file, for support.
//! - `settings.v<version>.json`: a newer version's file.

use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;
use taskbar_guard::atomic;

use super::known::{self, Known};
use super::{LoadOutcome, SETTINGS_VERSION, Settings, SettingsError, brought_up, version_of};
use crate::patient::{self, patiently};
use crate::widgets::FAR_ABOVE;

/// Far more widgets than anyone adds between two damaged files: how far the
/// numbers go up with each ([`Settings::lost_widgets`]).
const WIDGETS_A_FILE: u32 = 10_000;

/// Names of what couldn't be read that go in the log, at most.
const NAMED: usize = 20;

#[derive(Debug, Clone)]
pub struct SettingsStore {
    pub(super) path: PathBuf,
    pub(super) shut: bool,
}

impl SettingsStore {
    #[must_use]
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            path: dir.join("settings.json"),
            shut: false,
        }
    }

    /// Changes through a writer of this store are refused: for a run that
    /// started without the user's settings ([`LoadOutcome::UnreadableKept`]).
    #[must_use]
    pub fn shut(self) -> Self {
        Self { shut: true, ..self }
    }

    pub(super) const fn is_shut(&self) -> bool {
        self.shut
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads settings. Never fails: every problem ends in usable settings
    /// and a [`LoadOutcome`] that says what happened.
    pub fn load(&self) -> (Settings, LoadOutcome) {
        let (known, outcome) = self.load_known();
        (known.value, outcome)
    }

    fn load_known(&self) -> (Known<Settings>, LoadOutcome) {
        let bytes = match patient::read_at_start(&self.path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                let settings = Settings::default();
                // A failed first write is retried on the next save.
                let _ = self.save(&settings);
                return (only(settings), LoadOutcome::CreatedDefaults);
            }
            Err(_) => return (only(Settings::default()), LoadOutcome::UnreadableKept),
        };
        match parse(&bytes) {
            Ok((known, from)) => self.loaded(&bytes, known, from),
            Err(SettingsError::FromNewerVersion(version)) => self.newer(&bytes, version),
            Err(_) => self.recover(),
        }
    }

    /// The file is settings: brought up to date and, if all of it was read,
    /// copied for a start that finds it damaged.
    fn loaded(
        &self,
        bytes: &[u8],
        mut known: Known<Settings>,
        from: u32,
    ) -> (Known<Settings>, LoadOutcome) {
        log_left_out(&known);
        self.mark_lost(&mut known);
        if from != SETTINGS_VERSION {
            let _ = self.save_known(&known);
        }
        if !known.given_up {
            self.keep_good(bytes);
        }
        let unread = known.unread.len();
        let unseen = known.unseen.unwrap_or_default();
        let outcome = if unread > 0 || unseen > 0 {
            LoadOutcome::Partly {
                from,
                unread,
                unseen,
            }
        } else if from == SETTINGS_VERSION {
            LoadOutcome::Loaded
        } else {
            LoadOutcome::Migrated { from }
        };
        (known, outcome)
    }

    /// The file as it is now, for a change to it. One that isn't settings
    /// goes the way it goes at the start.
    ///
    /// # Errors
    /// When it is there but can't be read now.
    pub(super) fn load_for_a_change(
        &self,
    ) -> Result<(Known<Settings>, LoadOutcome), SettingsError> {
        let read = match patiently(|| std::fs::read(&self.path)) {
            Ok(bytes) => parse(&bytes).ok(),
            Err(err) if err.kind() == io::ErrorKind::NotFound => None,
            Err(err) => return Err(err.into()),
        };
        Ok(match read {
            Some((mut known, _)) => {
                self.mark_lost(&mut known);
                (known, LoadOutcome::Loaded)
            }
            None => self.load_known(),
        })
    }

    /// The path of the copy kept of a file from settings `version`.
    #[must_use]
    pub fn newer_copy(&self, version: u32) -> PathBuf {
        self.path
            .with_file_name(format!("settings.v{version}.json"))
    }

    /// The path of the copy of the last file that was read whole.
    #[must_use]
    pub fn good_copy(&self) -> PathBuf {
        self.path.with_file_name("settings.last-good.json")
    }

    /// At a Quit, after the last change: copies the file, so that one
    /// damaged later costs nothing of this run. Only when all of it can be
    /// read, and never in a run that started without it ([`Self::shut`]).
    pub fn keep_good_at_quit(&self) {
        if self.is_shut() {
            return;
        }
        match patiently(|| std::fs::read(&self.path)) {
            Ok(bytes) if parse(&bytes).is_ok_and(|(known, _)| !known.given_up) => {
                self.keep_good(&bytes);
            }
            Ok(_) => tracing::info!("settings: not all of it is readable, so no copy at the Quit"),
            Err(err) => tracing::warn!(%err, "settings: no copy at the Quit"),
        }
    }

    fn keep_newer(&self, bytes: &[u8], version: u32) {
        let copy = self.newer_copy(version);
        if !copy.exists() && atomic::write(&copy, bytes).is_err() {
            tracing::warn!(version, "settings: could not keep a copy of the newer file");
        }
    }

    fn newer(&self, bytes: &[u8], version: u32) -> (Known<Settings>, LoadOutcome) {
        self.keep_newer(bytes, version);
        let known = document(bytes).ok().and_then(|mut doc| {
            doc.as_object_mut()?
                .insert("version".into(), Value::from(SETTINGS_VERSION));
            known::read::<Settings>(doc)
        });
        let left_out = known.as_ref().map_or(usize::MAX, |known| {
            known.missing.len() + known.unknown.len() + known.unread.len()
        });
        (
            known.unwrap_or_else(|| only(Settings::default())),
            LoadOutcome::NewerVersionKept { version, left_out },
        )
    }

    /// Keeps `bytes`, a settings file that was read whole. Written only when
    /// it changed since the last copy.
    fn keep_good(&self, bytes: &[u8]) {
        let copy = self.good_copy();
        let old = std::fs::read(&copy).unwrap_or_default();
        if old == bytes {
            return;
        }
        // A newer version's is never lost, not even as a copy.
        if let Ok(doc) = document(&old)
            && version_of(&doc) > SETTINGS_VERSION
        {
            self.keep_newer(&old, version_of(&doc));
        }
        if let Err(err) = patiently(|| atomic::write(&copy, bytes)) {
            tracing::warn!(%err, "settings: no copy kept of the file");
        }
    }

    /// Reads the file without changing anything on disk: no migration
    /// write, no recovery. For picking up edits while the app runs, where a
    /// half-written or broken file must just be ignored until it is fixed.
    ///
    /// # Errors
    /// When it can't be read, isn't settings or is from a newer version.
    pub fn read(&self) -> Result<Settings, SettingsError> {
        parse(&std::fs::read(&self.path)?).map(|(known, _)| known.value)
    }

    /// Saves `settings` and nothing else: what the file has besides goes.
    ///
    /// # Errors
    /// When it can't be written.
    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        self.write(serde_json::to_vec_pretty(settings))
    }

    /// Saves the settings with what the file they came from has besides.
    pub(super) fn save_known(&self, known: &Known<Settings>) -> Result<(), SettingsError> {
        if known.rest.is_empty() {
            return self.save(&known.value);
        }
        let doc = serde_json::to_value(&known.value).map(|mut doc| {
            known.rest.put_back(&mut doc);
            doc
        });
        self.write(doc.and_then(|doc| serde_json::to_vec_pretty(&doc)))
    }

    fn write(&self, bytes: serde_json::Result<Vec<u8>>) -> Result<(), SettingsError> {
        let mut bytes = bytes.map_err(|err| SettingsError::Invalid(err.to_string()))?;
        bytes.push(b'\n');
        patiently(|| atomic::write(&self.path, &bytes))?;
        Ok(())
    }

    /// The file is damaged: it is set aside and the last good one takes its
    /// place, or defaults without one.
    fn recover(&self) -> (Known<Settings>, LoadOutcome) {
        let good = match patient::read_at_start(&self.good_copy()) {
            Ok(bytes) => Some(bytes),
            Err(err) if err.kind() == io::ErrorKind::NotFound => None,
            // It is there, but another program holds it: the next start may
            // have it, so everything stays as it is.
            Err(_) => return (only(Settings::default()), LoadOutcome::UnreadableKept),
        };
        let backup = self.backup();
        let aside = patiently(|| std::fs::rename(&self.path, &backup)).is_ok();
        let read = good.as_deref().map(parse);
        if let (Some(bytes), Some(Err(SettingsError::FromNewerVersion(version)))) = (&good, &read) {
            if aside {
                let _ = patiently(|| atomic::write(&self.path, bytes));
            }
            return self.newer(bytes, *version);
        }
        let known = read.and_then(Result::ok).map(|(known, _)| known);
        let from_good = known.is_some();
        let mut known = known.unwrap_or_else(|| only(Settings::default()));
        // Widgets may have been added since the copy was made.
        known.lost = true;
        self.mark_lost(&mut known);
        if aside {
            let _ = self.save_known(&known);
        }
        (
            known,
            LoadOutcome::RecoveredFromCorrupt { backup, from_good },
        )
    }

    /// Where a file damaged now goes. None is ever written over.
    fn backup(&self) -> PathBuf {
        let named = |time: u64| self.path.with_extension(format!("corrupt-{time}.json"));
        let mut time = unix_seconds();
        while named(time).exists() {
            time += 1;
        }
        named(time)
    }

    /// With widgets lost, notes up to which number they may have been.
    fn mark_lost(&self, known: &mut Known<Settings>) {
        if known.lost {
            let settings = &mut known.value;
            settings.lost_widgets = self.above_the_lost(settings, known.unseen);
        }
    }

    /// Every damaged file so far leaves its widgets below the next ten
    /// thousand. The highest one known counts too, for files that were
    /// deleted since.
    fn above_the_lost(&self, settings: &Settings, unseen: Option<u32>) -> u32 {
        let backups = self
            .path
            .parent()
            .and_then(|dir| std::fs::read_dir(dir).ok())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|file| {
                let name = file.file_name();
                name.to_string_lossy().starts_with("settings.corrupt-")
            })
            .count();
        let known = serde_json::to_value(settings)
            .ok()
            .and_then(|doc| known::highest_widget(&doc))
            .max(unseen)
            .unwrap_or_default()
            .max(settings.lost_widgets);
        let files = u32::try_from(backups.max(1)).unwrap_or(u32::MAX);
        files
            .max(known / WIDGETS_A_FILE + 1)
            .saturating_mul(WIDGETS_A_FILE)
            .min(FAR_ABOVE - WIDGETS_A_FILE)
    }
}

/// Settings that didn't come from a file.
fn only(settings: Settings) -> Known<Settings> {
    Known {
        value: settings,
        rest: known::Rest::default(),
        missing: Vec::new(),
        unknown: Vec::new(),
        unread: Vec::new(),
        unseen: None,
        lost: false,
        given_up: false,
    }
}

/// The names of fields, never what is in them.
fn log_left_out(known: &Known<Settings>) {
    let names = |all: &[String]| {
        all.iter()
            .take(NAMED)
            .cloned()
            .collect::<Vec<_>>()
            .join(" ")
    };
    if !known.unread.is_empty() {
        let (count, fields) = (known.unread.len(), names(&known.unread));
        tracing::warn!(count, fields, "settings: not readable, so not used");
    }
    if !known.missing.is_empty() {
        let (count, fields) = (known.missing.len(), names(&known.missing));
        tracing::info!(count, fields, "settings: missing, so their default is used");
    }
    if !known.unknown.is_empty() {
        let (count, fields) = (known.unknown.len(), names(&known.unknown));
        tracing::info!(count, fields, "settings: unknown, kept in the file");
    }
}

/// The document in `bytes`: an object, whatever is in it. Some editors put
/// a byte order mark in front.
fn document(bytes: &[u8]) -> Result<Value, SettingsError> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    serde_json::from_slice::<Value>(bytes)
        .map_err(|err| SettingsError::Invalid(err.to_string()))
        .and_then(|doc| {
            if doc.is_object() {
                Ok(doc)
            } else {
                Err(SettingsError::Invalid("not an object".into()))
            }
        })
}

pub(super) fn parse(bytes: &[u8]) -> Result<(Known<Settings>, u32), SettingsError> {
    document(bytes).and_then(brought_up)
}

fn unix_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests;
