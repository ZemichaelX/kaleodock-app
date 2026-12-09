//! The restore journal: the taskbar state from before Kaleo Dock changed it.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic;

/// Current journal format version.
pub const JOURNAL_VERSION: u32 = 1;

/// What the taskbar looked like before we touched it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    /// Format version, for future migrations.
    pub version: u32,
    /// Whether the user had taskbar auto-hide on before Kaleo Dock started.
    pub original_autohide: bool,
    /// The taskbar was given back, but Windows hasn't yet been seen to keep
    /// the auto-hide setting. The journal stays until it has, so the next
    /// start still knows the user's real setting.
    #[serde(default)]
    pub restored: bool,
}

impl Journal {
    /// The journal for a hide.
    #[must_use]
    pub fn new(original_autohide: bool) -> Self {
        Self {
            version: JOURNAL_VERSION,
            original_autohide,
            restored: false,
        }
    }

    /// The same original, marked as given back and waiting to be verified.
    #[must_use]
    pub fn restored(original_autohide: bool) -> Self {
        Self {
            restored: true,
            ..Self::new(original_autohide)
        }
    }
}

/// Result of reading the journal. A corrupt journal is a real state, not an
/// error: it still means "the taskbar was changed and must be restored".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalRead {
    Missing,
    Valid(Journal),
    Corrupt,
}

/// The journal file on disk.
#[derive(Debug, Clone)]
pub struct JournalStore {
    path: PathBuf,
}

impl JournalStore {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// The standard location: `<data dir>\taskbar-journal.json`.
    #[must_use]
    pub fn in_dir(data_dir: &Path) -> Self {
        Self::new(data_dir.join("taskbar-journal.json"))
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub fn read(&self) -> JournalRead {
        match std::fs::read(&self.path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => JournalRead::Missing,
            Err(_) => JournalRead::Corrupt,
            Ok(bytes) => match serde_json::from_slice::<Journal>(&bytes) {
                Ok(journal) if journal.version == JOURNAL_VERSION => JournalRead::Valid(journal),
                _ => JournalRead::Corrupt,
            },
        }
    }

    pub fn write(&self, journal: &Journal) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(journal).map_err(io::Error::other)?;
        atomic::write(&self.path, &bytes)
    }

    /// Deletes the journal. Deleting a missing journal is fine.
    pub fn remove(&self) -> io::Result<()> {
        match std::fs::remove_file(&self.path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> io::Result<(tempfile::TempDir, JournalStore)> {
        let dir = tempfile::tempdir()?;
        let store = JournalStore::in_dir(dir.path());
        Ok((dir, store))
    }

    #[test]
    fn round_trips() -> io::Result<()> {
        let (_dir, store) = store()?;
        assert_eq!(store.read(), JournalRead::Missing);
        store.write(&Journal::new(true))?;
        assert_eq!(store.read(), JournalRead::Valid(Journal::new(true)));
        store.remove()?;
        assert_eq!(store.read(), JournalRead::Missing);
        store.remove()?;
        Ok(())
    }

    #[test]
    fn garbage_and_unknown_versions_read_as_corrupt() -> io::Result<()> {
        let (_dir, store) = store()?;
        std::fs::write(store.path(), b"{not json")?;
        assert_eq!(store.read(), JournalRead::Corrupt);
        std::fs::write(store.path(), br#"{"version":99,"original_autohide":true}"#)?;
        assert_eq!(store.read(), JournalRead::Corrupt);
        std::fs::write(store.path(), b"")?;
        assert_eq!(store.read(), JournalRead::Corrupt);
        // A journal from before `restored` existed is a hide in progress.
        std::fs::write(store.path(), br#"{"version":1,"original_autohide":true}"#)?;
        assert_eq!(store.read(), JournalRead::Valid(Journal::new(true)));
        Ok(())
    }
}
