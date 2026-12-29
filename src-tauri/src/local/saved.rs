//! What the widgets keep in the page's storage (a note, the to-dos, a
//! city), kept once more in `widgets.json` in the app's folder.
//!
//! `WebView2` writes its storage later and says nothing when it can't: with a
//! full disk, a note typed then is gone after a restart, and nobody was
//! told (KD-163). This copy says whether it was written. What wasn't is
//! tried again until there is room, and the widget says that it isn't saved
//! yet.
//!
//! Each entry has the time it was made, and the newer one counts: the dock's
//! page puts the two together at each start (src/widgets/local/saved.ts).
//! So a file another program holds needs no giving up either. It is read
//! when it is free, and what this run has goes over it entry by entry.
//!
//! The thread waits without waking while there is nothing to write. No key
//! and no text goes to the log.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, Once, PoisonError};
use std::time::Duration;

use kaleo_core::found::{self, Found};
use kaleo_core::patient;
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

const FILE: &str = "widgets.json";
/// Typing comes a letter at a time: one write for what comes within this.
const SOON: Duration = Duration::from_millis(400);
/// How long after a write that failed it is tried again: twice as long each
/// time, up to the most.
const AGAIN: Duration = Duration::from_secs(2);
const AGAIN_AT_MOST: Duration = Duration::from_secs(30);

/// What a page saved, in its own words, and when, in milliseconds since 1970.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub at: i64,
    /// None for one that was taken away. It isn't in the file.
    pub value: Option<String>,
}

/// What a widget has to say about it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unsaved {
    pub keys: Vec<String>,
    /// The disk is full, not something else.
    pub full: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trouble {
    /// The file can't be read yet, so it isn't written either. The page's own
    /// storage has it all the same: nothing to tell.
    Held,
    Full,
    Other,
}

#[derive(Debug, Default)]
struct State {
    entries: BTreeMap<String, Entry>,
    /// The file was read, or isn't there.
    read: bool,
    /// Changed since the last write that went well.
    unsaved: BTreeSet<String>,
    trouble: Option<Trouble>,
    /// Changed since the last try.
    fresh: bool,
}

impl State {
    /// Takes `entry` if it is newer than what is there.
    fn take(&mut self, key: String, entry: Entry) -> bool {
        if self.entries.get(&key).is_some_and(|had| had.at >= entry.at) {
            return false;
        }
        self.entries.insert(key, entry);
        true
    }

    fn told(&self) -> Unsaved {
        match self.trouble {
            Some(trouble @ (Trouble::Full | Trouble::Other)) => Unsaved {
                keys: self.unsaved.iter().cloned().collect(),
                full: trouble == Trouble::Full,
            },
            Some(Trouble::Held) | None => Unsaved::default(),
        }
    }
}

struct Book {
    state: Mutex<State>,
    changed: Condvar,
    /// One write at a time: the thread's, or the one as the app ends.
    writing: Mutex<()>,
}

static BOOK: Book = Book::new();

impl Book {
    const fn new() -> Self {
        Self {
            state: Mutex::new(State {
                entries: BTreeMap::new(),
                read: false,
                unsaved: BTreeSet::new(),
                trouble: None,
                fresh: false,
            }),
            changed: Condvar::new(),
            writing: Mutex::new(()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn put(&self, key: String, entry: Entry) {
        let mut state = self.state();
        if state.take(key.clone(), entry) {
            state.unsaved.insert(key);
            state.fresh = true;
            self.changed.notify_all();
        }
    }

    /// Reads the file once, `patient` for three seconds. Whether it is known now.
    fn read(&self, file: &Path, patient: bool) -> bool {
        if self.state().read {
            return true;
        }
        let found = if patient {
            found::look_at_start(file, understand)
        } else {
            found::look(file, understand)
        };
        let entries = match found {
            Found::Whole(entries) => entries,
            Found::Missing => HashMap::new(),
            Found::Held(err) => {
                info!(kind = ?err.kind(), "saved: the file is held by another program");
                return false;
            }
            Found::Damaged => match found::set_aside(file) {
                Ok(_) => {
                    warn!("saved: the file was damaged and is kept as a copy");
                    HashMap::new()
                }
                Err(err) => {
                    warn!(kind = ?err.kind(), "saved: a damaged file could not be set aside");
                    return false;
                }
            },
        };
        let mut state = self.state();
        for (key, entry) in entries {
            state.take(key, entry);
        }
        state.read = true;
        true
    }

    /// Writes what there is to write with `write`. Whether it is all on the disk.
    fn write(&self, file: &Path, write: impl Fn(&Path, &[u8]) -> io::Result<()>) -> bool {
        let _one = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        if self.state().unsaved.is_empty() {
            return true;
        }
        if !self.read(file, false) {
            self.state().trouble = Some(Trouble::Held);
            return false;
        }
        let (bytes, tried) = {
            let state = self.state();
            let kept: BTreeMap<_, _> = state
                .entries
                .iter()
                .filter(|(_, entry)| entry.value.is_some())
                .collect();
            let tried: Vec<(String, Option<i64>)> = state
                .unsaved
                .iter()
                .map(|key| (key.clone(), state.entries.get(key).map(|entry| entry.at)))
                .collect();
            (serde_json::to_vec(&kept), tried)
        };
        let done = bytes
            .map_err(io::Error::from)
            .and_then(|bytes| patient::patiently(|| write(file, &bytes)));
        let mut state = self.state();
        match done {
            Ok(()) => {
                for (key, at) in tried {
                    // One that changed meanwhile has its turn next.
                    if state.entries.get(&key).map(|entry| entry.at) == at {
                        state.unsaved.remove(&key);
                    }
                }
                if state.trouble.take().is_some() {
                    info!("saved: written after all");
                }
                state.unsaved.is_empty()
            }
            Err(err) => {
                let full = matches!(
                    err.kind(),
                    io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
                );
                let trouble = if full { Trouble::Full } else { Trouble::Other };
                if state.trouble.replace(trouble) != Some(trouble) {
                    warn!(kind = ?err.kind(), entries = state.unsaved.len(), "saved: could not be written");
                }
                false
            }
        }
    }

    /// Waits until there is something to write, and after a write that failed
    /// for `again` or a change. How long to wait after the next failure.
    fn wait(&self, again: Duration) -> Duration {
        let state = self
            .changed
            .wait_while(self.state(), |state| state.unsaved.is_empty())
            .unwrap_or_else(PoisonError::into_inner);
        let mut next = AGAIN;
        let mut state = state;
        if state.trouble.is_some() {
            let (after, waited) = self
                .changed
                .wait_timeout_while(state, again, |state| !state.fresh)
                .unwrap_or_else(PoisonError::into_inner);
            state = after;
            if waited.timed_out() {
                next = (again * 2).min(AGAIN_AT_MOST);
            }
        }
        state.fresh = false;
        next
    }
}

/// The entries in the file that this version can read. None when it is damaged.
fn understand(bytes: &[u8]) -> Option<HashMap<String, Entry>> {
    super::kept::each_named(&mut serde_json::Deserializer::from_slice(bytes)).ok()
}

fn file() -> PathBuf {
    taskbar_guard::paths::data_dir().join(FILE)
}

/// Whether `key` is one the widgets save under. A page can't fill the file with anything else.
fn known(key: &str) -> bool {
    key.len() <= 64 && (key.starts_with("kd.") || key.starts_with("kaleo."))
}

/// Keeps what a page saved. `tell` hears what isn't on the disk, each time that changes.
pub fn put(key: String, value: Option<String>, at: i64, tell: impl Fn(Unsaved) + Send + 'static) {
    static THREAD: Once = Once::new();
    if !known(&key) {
        return;
    }
    BOOK.put(key, Entry { at, value });
    THREAD.call_once(|| {
        let spawned = std::thread::Builder::new()
            .name("saved".into())
            .spawn(move || {
                let mut again = AGAIN;
                let mut told = Unsaved::default();
                loop {
                    again = BOOK.wait(again);
                    std::thread::sleep(SOON);
                    BOOK.write(&file(), taskbar_guard::atomic::write);
                    let now = BOOK.state().told();
                    if now != told {
                        told = now.clone();
                        tell(now);
                    }
                }
            });
        if let Err(err) = spawned {
            warn!(%err, "saved: no thread, so no copy");
        }
    });
}

/// All that is kept, for the start. Waits up to three seconds for a file
/// another program holds: not on the dock's thread.
pub fn all() -> Vec<(String, Entry)> {
    BOOK.read(&file(), true);
    let state = BOOK.state();
    state
        .entries
        .iter()
        .map(|(key, entry)| (key.clone(), entry.clone()))
        .collect()
}

pub fn unsaved() -> Unsaved {
    BOOK.state().told()
}

/// The app ends: what was changed a moment ago is written now.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn settle() {
    BOOK.write(&file(), taskbar_guard::atomic::write);
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const NOTE: &str = "kd.notes.0";

    fn entry(at: i64, value: &str) -> Entry {
        Entry {
            at,
            value: Some(value.into()),
        }
    }

    fn full(_: &Path, _: &[u8]) -> io::Result<()> {
        Err(io::ErrorKind::StorageFull.into())
    }

    /// What a new start finds.
    fn restarted(file: &Path) -> BTreeMap<String, Entry> {
        let book = Book::new();
        assert!(book.read(file, false));
        let state = book.state();
        state.entries.clone()
    }

    #[test]
    fn a_full_disk_is_told_and_what_was_typed_is_written_once_there_is_room() -> TestResult {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join(FILE);
        let book = Book::new();
        book.put(NOTE.into(), entry(1, "milk"));
        assert_eq!(book.state().told(), Unsaved::default(), "not tried yet");

        assert!(!book.write(&file, full));
        let told = Unsaved {
            keys: vec![NOTE.into()],
            full: true,
        };
        assert_eq!(book.state().told(), told);
        // Typed on while there is no room.
        book.put(NOTE.into(), entry(2, "milk and bread"));
        assert!(!book.write(&file, full));
        assert_eq!(book.state().told(), told);

        assert!(book.write(&file, taskbar_guard::atomic::write));
        assert_eq!(book.state().told(), Unsaved::default());
        assert_eq!(
            restarted(&file).get(NOTE),
            Some(&entry(2, "milk and bread"))
        );
        Ok(())
    }

    #[test]
    fn another_fault_is_told_too_but_not_as_a_full_disk() -> TestResult {
        let dir = tempfile::tempdir()?;
        let book = Book::new();
        book.put(NOTE.into(), entry(1, "milk"));
        book.write(&dir.path().join(FILE), |_, _| {
            Err(io::ErrorKind::PermissionDenied.into())
        });
        let told = book.state().told();
        assert_eq!(told.keys, [NOTE]);
        assert!(!told.full);
        Ok(())
    }

    #[test]
    fn a_change_during_a_write_is_still_to_be_written() -> TestResult {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join(FILE);
        let book = Book::new();
        book.put(NOTE.into(), entry(1, "mil"));
        assert!(!book.write(&file, |path, bytes| {
            book.put(NOTE.into(), entry(2, "milk"));
            taskbar_guard::atomic::write(path, bytes)
        }));
        assert!(book.write(&file, taskbar_guard::atomic::write));
        assert_eq!(restarted(&file).get(NOTE), Some(&entry(2, "milk")));
        Ok(())
    }

    #[test]
    fn the_newer_one_counts_and_what_was_taken_away_stays_away() -> TestResult {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join(FILE);
        let before = Book::new();
        before.put(NOTE.into(), entry(5, "old"));
        before.put("kd.sticky.2".into(), entry(5, "gone soon"));
        before.put("kd.todos.0".into(), entry(5, "stays"));
        assert!(before.write(&file, taskbar_guard::atomic::write));

        // A run that changed things before it could read the file.
        let book = Book::new();
        book.put(NOTE.into(), entry(9, "new"));
        book.put(NOTE.into(), entry(8, "late from another page"));
        book.put("kd.sticky.2".into(), Entry { at: 9, value: None });
        assert!(book.write(&file, taskbar_guard::atomic::write));
        let kept = restarted(&file);
        assert_eq!(kept.get(NOTE), Some(&entry(9, "new")));
        assert_eq!(kept.get("kd.todos.0"), Some(&entry(5, "stays")));
        assert_eq!(kept.len(), 2);
        Ok(())
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_written_over_and_nothing_is_told() -> TestResult {
        let dir = tempfile::tempdir()?;
        // A folder in its place can't be read.
        let file = dir.path().join(FILE);
        std::fs::create_dir(&file)?;
        let book = Book::new();
        book.put(NOTE.into(), entry(1, "milk"));
        let written = std::cell::Cell::new(false);
        assert!(!book.write(&file, |_, _| {
            written.set(true);
            Ok(())
        }));
        assert!(!written.get(), "written over");
        assert_eq!(book.state().told(), Unsaved::default());
        // Free again: what it had and what is new are both there.
        std::fs::remove_dir(&file)?;
        std::fs::write(&file, r#"{"kd.todos.0":{"at":1,"value":"[]"},"kd.x.1":7}"#)?;
        assert!(book.write(&file, taskbar_guard::atomic::write));
        assert_eq!(restarted(&file).len(), 2);
        Ok(())
    }

    #[test]
    fn a_damaged_file_is_kept_as_a_copy() -> TestResult {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join(FILE);
        std::fs::write(&file, r#"{"kd.notes.0":{"at":1,"val"#)?;
        let book = Book::new();
        book.put(NOTE.into(), entry(2, "milk"));
        assert!(book.write(&file, taskbar_guard::atomic::write));
        assert_eq!(std::fs::read_dir(dir.path())?.count(), 2);
        assert_eq!(restarted(&file).len(), 1);
        Ok(())
    }

    #[test]
    fn after_a_failure_it_waits_longer_each_time_and_a_change_ends_the_wait() {
        let book = Book::new();
        let short = Duration::from_millis(5);
        book.put(NOTE.into(), entry(1, "milk"));
        assert_eq!(book.wait(short), AGAIN);
        book.state().trouble = Some(Trouble::Full);
        assert_eq!(book.wait(short), short * 2);
        assert_eq!(book.wait(short).max(AGAIN_AT_MOST), AGAIN_AT_MOST);
        book.put(NOTE.into(), entry(2, "bread"));
        assert_eq!(book.wait(Duration::from_mins(10)), AGAIN);
    }

    #[test]
    fn only_the_widgets_own_keys_are_kept() {
        assert!(known("kd.notes.0"));
        assert!(known("kaleo.focus.12"));
        assert!(!known("other"));
        assert!(!known(&format!("kd.{}", "x".repeat(80))));
    }
}
