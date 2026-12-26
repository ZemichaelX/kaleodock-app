//! The lists local widgets keep for the user, each in a file of its own on
//! this PC: Pinned files, Screen time, the games' times, Recently played,
//! Export progress' folders and the Reference image.
//!
//! One rule for all of them, the one settings.json has:
//! - A file that isn't there is an empty list.
//! - One another program holds is tried again for three seconds
//!   ([`found::look_at_start`]). Then the widget says that it can't read its list, and
//!   this run writes nothing over the file, not even once it is free: what
//!   the run knows isn't what the user has.
//! - A damaged one is kept as a copy beside it before a new one is written.
//! - One value this version doesn't know, a newer version's or a slip of the
//!   hand, costs only itself ([`list`], [`each`]).
//!
//! The three seconds are never spent on the dock's own thread.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use kaleo_core::found::{self, Found};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use tracing::{info, warn};

/// How long after a write that failed it is tried again, and how often.
const AGAIN: Duration = Duration::from_millis(50);
const TRIES: u32 = 5;

/// What is in one of the files.
pub trait Content: Default + Send + 'static {
    /// The file's name in the app's folder, ending in `.json`.
    const FILE: &'static str;

    /// None when it is damaged.
    fn read(bytes: &[u8]) -> Option<Self>;

    fn write(&self) -> serde_json::Result<Vec<u8>>;

    /// What this run goes on with when the file can't be read.
    fn unread() -> Self {
        Self::default()
    }
}

/// A file that is one list, without the values this version doesn't know. A
/// list with none that it knows is damaged: a copy of it is kept.
pub fn list<T: DeserializeOwned>(bytes: &[u8]) -> Option<Vec<T>> {
    let values: Vec<Value> = serde_json::from_slice(bytes).ok()?;
    let had = values.len();
    let known = known(values);
    (had == 0 || !known.is_empty()).then_some(known)
}

/// A list in a file, without the values this version doesn't know.
pub fn each<'de, D: Deserializer<'de>, T: DeserializeOwned>(from: D) -> Result<Vec<T>, D::Error> {
    Vec::deserialize(from).map(known)
}

/// As [`each`], for values with names.
pub fn each_named<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    from: D,
) -> Result<HashMap<String, T>, D::Error> {
    let values: HashMap<String, Value> = HashMap::deserialize(from)?;
    Ok(values
        .into_iter()
        .filter_map(|(name, value)| Some((name, serde_json::from_value(value).ok()?)))
        .collect())
}

fn known<T: DeserializeOwned>(values: Vec<Value>) -> Vec<T> {
    let had = values.len();
    let known: Vec<T> = values
        .into_iter()
        .filter_map(|value| serde_json::from_value(value).ok())
        .collect();
    if known.len() < had {
        // Never the value itself: it is the user's.
        info!(left_out = had - known.len(), "kept: values it doesn't know");
    }
    known
}

#[derive(Debug, Default)]
enum Now<T> {
    /// No widget wants it.
    #[default]
    Off,
    /// Another program holds the file: it is tried again.
    Trying,
    Have {
        list: T,
        /// The file couldn't be read, so it is left as it is.
        unread: bool,
    },
}

#[derive(Debug)]
struct State<T> {
    now: Now<T>,
    /// Goes up when it is wanted or not any more: what was begun before
    /// that is void.
    turn: u32,
    /// Nothing is left on the disk of a list nobody wants.
    gone: bool,
    /// Nobody wants it now, but its file stays for the next one who does.
    rests: bool,
    /// A write that failed is being tried again.
    again: bool,
}

/// One list and its file.
#[derive(Debug)]
pub struct Kept<T> {
    state: Mutex<State<T>>,
    settled: Condvar,
    /// Another folder than the app's, for a test.
    dir: Option<PathBuf>,
}

impl<T: Content> Kept<T> {
    pub const fn new() -> Self {
        Self {
            state: Mutex::new(State {
                now: Now::Off,
                turn: 0,
                gone: false,
                rests: false,
                again: false,
            }),
            settled: Condvar::new(),
            dir: None,
        }
    }

    fn state(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn file(&self) -> PathBuf {
        self.dir
            .clone()
            .unwrap_or_else(taskbar_guard::paths::data_dir)
            .join(T::FILE)
    }

    /// Whether a widget wants the list. The first time it is read, and
    /// without one it is forgotten: the file goes too. A file that is held
    /// is tried again on a thread of its own, which calls `then`. Returns
    /// whether it was wanted before.
    pub fn want(&'static self, yes: bool, then: impl FnOnce() + Send + 'static) -> bool {
        let mut state = self.state();
        let before = !matches!(state.now, Now::Off);
        if yes && !before {
            state.gone = false;
            state.rests = false;
            state.turn = state.turn.wrapping_add(1);
            match load(&self.file(), false) {
                Ok(list) => {
                    state.now = Now::Have {
                        list,
                        unread: false,
                    }
                }
                Err(err) => {
                    info!(file = T::FILE, %err, "kept: held, tried again");
                    state.now = Now::Trying;
                    let turn = state.turn;
                    drop(state);
                    self.try_again(turn, then);
                }
            }
        } else if !yes && (before || !state.gone) {
            state.now = Now::Off;
            state.rests = false;
            state.turn = state.turn.wrapping_add(1);
            state.gone = forget(&self.file());
            drop(state);
            self.settled.notify_all();
        }
        before
    }

    /// No widget wants the list now, but the user may have theirs again: it
    /// is let go and its file stays. Returns whether it was wanted before.
    pub fn rest(&self) -> bool {
        let mut state = self.state();
        state.rests = true;
        if matches!(state.now, Now::Off) {
            return false;
        }
        state.now = Now::Off;
        state.turn = state.turn.wrapping_add(1);
        drop(state);
        self.settled.notify_all();
        true
    }

    fn try_again(&'static self, turn: u32, then: impl FnOnce() + Send + 'static) {
        let thread = std::thread::Builder::new()
            .name("kept".into())
            .spawn(move || {
                self.settle(turn, load(&self.file(), true));
                then();
            });
        if let Err(err) = thread {
            self.settle(turn, Err(err));
        }
    }

    fn settle(&self, turn: u32, found: io::Result<T>) {
        let mut state = self.state();
        if state.turn != turn {
            // Nobody wants it any more: a copy may have been put aside since.
            if matches!(state.now, Now::Off) && !state.rests {
                state.gone = forget(&self.file());
            }
            return;
        }
        state.now = match found {
            Ok(list) => Now::Have {
                list,
                unread: false,
            },
            Err(err) => {
                warn!(file = T::FILE, %err, "kept: can't be read, left alone");
                Now::Have {
                    list: T::unread(),
                    unread: true,
                }
            }
        };
        drop(state);
        self.settled.notify_all();
    }

    /// Waits until the file was read or given up, over three seconds at
    /// most. Not on the dock's thread.
    fn wait(&self) -> MutexGuard<'_, State<T>> {
        self.settled
            .wait_while(self.state(), |state| matches!(state.now, Now::Trying))
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Looks at the list, or notes something in it without saving. None
    /// without a widget and while the file is held.
    pub fn with<R>(&self, work: impl FnOnce(&mut T) -> R) -> Option<R> {
        match &mut self.state().now {
            Now::Have { list, .. } => Some(work(list)),
            Now::Off | Now::Trying => None,
        }
    }

    /// As [`Self::with`], once the file was read or given up. It can take
    /// seconds: not on the dock's thread.
    pub fn read<R>(&self, work: impl FnOnce(&mut T) -> R) -> Option<R> {
        match &mut self.wait().now {
            Now::Have { list, .. } => Some(work(list)),
            Now::Off | Now::Trying => None,
        }
    }

    /// Whether the widget has to say that its list can't be read. It can
    /// take seconds: not on the dock's thread.
    pub fn unread(&self) -> bool {
        matches!(self.wait().now, Now::Have { unread: true, .. })
    }

    /// Notes something the app itself saw, and saves the list if `work`
    /// says so. In a run without the user's list it is noted and not saved.
    pub fn note(&'static self, work: impl FnOnce(&mut T) -> bool) {
        let mut state = self.state();
        if let Now::Have { list, .. } = &mut state.now
            && work(list)
        {
            self.save(&mut state);
        }
    }

    /// The user changes the list; saved if `work` says that it changed, and
    /// whether it did. Refused without their list: the change would be lost.
    pub fn change(&'static self, work: impl FnOnce(&mut T) -> bool) -> bool {
        let mut state = self.state();
        let Now::Have {
            list,
            unread: false,
        } = &mut state.now
        else {
            return false;
        };
        let changed = work(list);
        if changed {
            self.save(&mut state);
        }
        changed
    }

    fn put(&self, state: &State<T>) -> io::Result<()> {
        let Now::Have {
            list,
            unread: false,
        } = &state.now
        else {
            return Ok(());
        };
        taskbar_guard::atomic::write(&self.file(), &list.write()?)
    }

    /// One that can't be written is tried again beside the caller, with what
    /// the list is by then.
    fn save(&'static self, state: &mut State<T>) {
        let Err(err) = self.put(state) else { return };
        info!(file = T::FILE, %err, "kept: not written, tried again");
        if std::mem::replace(&mut state.again, true) {
            return;
        }
        let thread = std::thread::Builder::new()
            .name("kept".into())
            .spawn(move || {
                for left in (0..TRIES).rev() {
                    std::thread::sleep(AGAIN);
                    let mut state = self.state();
                    let done = self.put(&state);
                    if let Err(err) = &done
                        && left == 0
                    {
                        warn!(file = T::FILE, %err, "kept: not saved until the next change");
                    }
                    if done.is_ok() || left == 0 {
                        state.again = false;
                        return;
                    }
                }
            });
        if let Err(err) = thread {
            warn!(file = T::FILE, %err, "kept: not saved until the next change");
            state.again = false;
        }
    }
}

/// The list in `path`, empty without one. An error if another program holds
/// the file, `patiently` tried for three seconds. One that is damaged is
/// moved aside first; if it can't be, it is held as well.
fn load<T: Content>(path: &Path, patiently: bool) -> io::Result<T> {
    let found = if patiently {
        found::look_at_start(path, T::read)
    } else {
        found::look(path, T::read)
    };
    match found {
        Found::Whole(list) => Ok(list),
        Found::Missing => Ok(T::default()),
        Found::Held(err) => Err(err),
        Found::Damaged => {
            found::set_aside(path)?;
            warn!(file = T::FILE, "kept: damaged, put aside for a new one");
            Ok(T::default())
        }
    }
}

/// Deletes `path` and every copy of it. Whether nothing is left.
fn forget(path: &Path) -> bool {
    let removed = |path: &Path| match std::fs::remove_file(path) {
        Ok(()) => {
            info!(file = ?path.file_name(), "kept: forgotten");
            true
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => true,
        Err(err) => {
            warn!(file = ?path.file_name(), %err, "kept: not forgotten yet");
            false
        }
    };
    let copies = path
        .file_stem()
        .map(|stem| format!("{}.corrupt-", stem.to_string_lossy()));
    let copies: Vec<PathBuf> = path
        .parent()
        .and_then(|dir| std::fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            copies
                .as_ref()
                .is_some_and(|start| name.to_string_lossy().starts_with(start))
        })
        .map(|entry| entry.path())
        .collect();
    // What was on its way when the app or the PC went off; the last one is
    // an older version's.
    let parts = [path.with_extension("tmp"), path.with_extension("json.new")];
    [path.to_owned()]
        .iter()
        .chain(&parts)
        .chain(&copies)
        // Each is tried, whatever came of the others.
        .filter(|one| !removed(one))
        .count()
        == 0
}

/// For the tests of the lists: a file as another program leaves it.
#[cfg(test)]
#[allow(clippy::expect_used, reason = "a test")]
pub mod testing {
    use super::{Content, Kept, State};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    /// A folder with a list's file in it.
    pub struct Dir {
        pub dir: tempfile::TempDir,
    }

    impl Dir {
        pub fn new() -> Self {
            Self {
                dir: tempfile::tempdir().expect("a folder"),
            }
        }

        pub fn file<T: Content>(&self) -> PathBuf {
            self.dir.path().join(T::FILE)
        }

        /// The list, as in the app but in this folder.
        pub fn kept<T: Content>(&self) -> &'static Kept<T> {
            Box::leak(Box::new(Kept {
                dir: Some(self.dir.path().to_owned()),
                ..Kept::new()
            }))
        }

        /// The copies kept of a damaged file.
        pub fn aside<T: Content>(&self) -> Vec<Vec<u8>> {
            let stem = T::FILE.trim_end_matches("json");
            std::fs::read_dir(self.dir.path())
                .expect("the folder")
                .flatten()
                .filter(|one| {
                    let name = one.file_name().to_string_lossy().into_owned();
                    name.starts_with(&format!("{stem}corrupt-"))
                })
                .filter_map(|one| std::fs::read(one.path()).ok())
                .collect()
        }
    }

    /// Reads and writes of the file fail while this lives, as when another
    /// program holds it.
    #[cfg(windows)]
    pub struct Hold(#[allow(dead_code, reason = "held open")] std::fs::File);

    #[cfg(windows)]
    impl Hold {
        pub fn new(path: &Path) -> Self {
            use std::os::windows::fs::OpenOptionsExt;
            // Shared with nobody.
            let file = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(path);
            Self(file.expect("the file"))
        }
    }

    /// Nothing is locked here, so a link to itself stands in for the file: it
    /// can't be opened either. A folder in the way of the new one stops
    /// writes. The user's bytes come back in one step.
    #[cfg(not(windows))]
    pub struct Hold(PathBuf);

    #[cfg(not(windows))]
    impl Hold {
        pub fn new(path: &Path) -> Self {
            std::fs::create_dir(path.with_extension("tmp")).expect("in the way");
            std::fs::rename(path, path.with_extension("real")).expect("the file");
            std::os::unix::fs::symlink(path, path).expect("in its place");
            Self(path.to_owned())
        }
    }

    #[cfg(not(windows))]
    impl Drop for Hold {
        fn drop(&mut self) {
            std::fs::rename(self.0.with_extension("real"), &self.0).expect("back");
            std::fs::remove_dir(self.0.with_extension("tmp")).expect("empty");
        }
    }

    /// Both rules for one list. `bytes` are a file with something in it, and
    /// `change` is what the app or the user does with the list next.
    pub fn held_and_damaged<T: Content>(bytes: &[u8], change: impl Fn(&'static Kept<T>)) {
        // Held for longer than it is tried.
        let place = Dir::new();
        let file = place.file::<T>();
        std::fs::write(&file, bytes).expect("written");
        let kept = place.kept::<T>();
        let hold = Hold::new(&file);
        let asked = Instant::now();
        assert!(!kept.want(true, || {}));
        assert!(asked.elapsed() < Duration::from_secs(1), "never waits");
        assert!(kept.unread(), "the widget has to say so");
        assert!(asked.elapsed() > Duration::from_secs(2), "tried for 3 s");
        change(kept);
        drop(hold);
        // Free again, and still not this run's to write.
        change(kept);
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(std::fs::read(&file).expect("there"), bytes);
        assert_eq!(place.aside::<T>().len(), 0);

        // The next start has it all, and saves changes to it.
        let kept = place.kept::<T>();
        kept.want(true, || {});
        assert!(!kept.unread());
        change(kept);
        let saved = std::fs::read(&file).expect("there");
        assert_ne!(saved, bytes, "the change is saved");

        // Damaged: half of it.
        let half = &bytes[..bytes.len() / 2];
        std::fs::write(&file, half).expect("written");
        let kept = place.kept::<T>();
        kept.want(true, || {});
        assert!(!kept.unread());
        assert_eq!(place.aside::<T>(), [half.to_vec()], "kept as a copy");
        change(kept);
        assert!(T::read(&std::fs::read(&file).expect("a new one")).is_some());
        assert_eq!(place.aside::<T>(), [half.to_vec()]);

        // Without its widget nothing is left of it.
        kept.want(false, || {});
        let left = std::fs::read_dir(place.dir.path()).expect("the folder");
        assert_eq!(left.count(), 0);
    }

    impl<T: Content> Kept<T> {
        fn is_again(&self) -> bool {
            let State { again, .. } = &*self.state();
            *again
        }

        /// Until a write that failed was tried again.
        pub fn written(&self) {
            while self.is_again() {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, reason = "a test")]
mod tests {
    use super::testing::{Dir, Hold};
    use super::*;

    #[derive(Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    struct Words(Vec<String>);

    impl Content for Words {
        const FILE: &'static str = "words.json";

        fn read(bytes: &[u8]) -> Option<Self> {
            serde_json::from_slice(bytes).ok()
        }

        fn write(&self) -> serde_json::Result<Vec<u8>> {
            serde_json::to_vec(self)
        }
    }

    #[test]
    fn a_value_it_does_not_know_costs_only_itself() {
        let read = |text: &str| list::<String>(text.as_bytes());
        assert_eq!(
            read(r#"["a", 7, {"path": "b"}, null, "c"]"#),
            Some(vec!["a".to_owned(), "c".to_owned()])
        );
        assert_eq!(read("[]"), Some(Vec::new()));
        // Not one it knows, or no list at all: a copy is kept of it.
        assert_eq!(read(r#"[{"path": "b"}]"#), None);
        assert_eq!(read(r#"{"a": 1}"#), None);
        assert_eq!(read(r#"["a", "#), None);
    }

    fn add(kept: &'static Kept<Words>, word: &str) -> bool {
        kept.change(|words| {
            words.0.push(word.into());
            true
        })
    }

    fn words(kept: &Kept<Words>) -> Vec<String> {
        kept.read(|words| words.0.clone()).unwrap_or_default()
    }

    #[test]
    fn one_that_isnt_there_is_empty() {
        let place = Dir::new();
        let kept = place.kept::<Words>();
        assert!(kept.with(|_| ()).is_none(), "nothing before it is wanted");
        kept.want(true, || {});
        assert_eq!(words(kept), Vec::<String>::new());
        assert!(!kept.unread());
        assert!(!place.file::<Words>().exists(), "nothing to write yet");
        assert!(add(kept, "one"));
        assert_eq!(
            std::fs::read(place.file::<Words>()).expect("there"),
            br#"["one"]"#
        );
    }

    /// KD-417: its widget was taken out of the dock, and may be added again.
    #[test]
    fn one_that_rests_is_there_again() {
        let place = Dir::new();
        let kept = place.kept::<Words>();
        kept.want(true, || {});
        assert!(add(kept, "one"));
        assert!(kept.rest());
        assert!(kept.with(|_| ()).is_none(), "nobody has it meanwhile");
        assert!(place.file::<Words>().exists());
        assert!(!kept.rest(), "once is enough");
        kept.want(true, || {});
        assert_eq!(words(kept), ["one"]);
        // Its widget removed on the desktop, it is gone.
        kept.want(false, || {});
        assert!(!place.file::<Words>().exists());
    }

    #[test]
    fn one_held_for_a_moment_is_read_after_it() {
        let place = Dir::new();
        std::fs::write(place.file::<Words>(), br#"["old"]"#).expect("written");
        let kept = place.kept::<Words>();
        let hold = Hold::new(&place.file::<Words>());
        kept.want(true, || {});
        // Meanwhile nothing is taken for an empty list.
        assert!(kept.with(|_| ()).is_none());
        assert!(!add(kept, "lost"));
        drop(hold);
        assert_eq!(words(kept), ["old"]);
        assert!(add(kept, "new"));
        assert_eq!(words(kept), ["old", "new"]);
    }

    #[test]
    fn a_write_that_is_held_up_comes_a_moment_later() {
        let place = Dir::new();
        let kept = place.kept::<Words>();
        kept.want(true, || {});
        assert!(add(kept, "one"));
        let hold = Hold::new(&place.file::<Words>());
        assert!(add(kept, "two"));
        drop(hold);
        kept.written();
        assert_eq!(
            std::fs::read(place.file::<Words>()).expect("there"),
            br#"["one","two"]"#
        );
    }

    #[test]
    fn one_nobody_wants_goes_also_while_it_is_tried() {
        let place = Dir::new();
        let file = place.file::<Words>();
        std::fs::write(&file, br#"["old"#).expect("written");
        let kept = place.kept::<Words>();
        let hold = Hold::new(&file);
        kept.want(true, || {});
        kept.want(false, || {});
        assert!(!kept.unread(), "nobody waits for it");
        drop(hold);
        // It couldn't be deleted then, and is the next time it is asked.
        kept.want(false, || {});
        assert!(!file.exists());
    }
}
