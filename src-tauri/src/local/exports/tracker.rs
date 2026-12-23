//! Which file is being written, and when it is done: the rules, without
//! Windows. `now` and all times are milliseconds since 1970.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

const SECOND: i64 = 1000;
/// Not grown for this long with its writer still there: paused.
const STILL: i64 = 10 * SECOND;
/// How often a paused one is looked at.
const SLOW: i64 = 3 * SECOND;
/// The speed is over the last seconds.
const SPAN: i64 = 5 * SECOND;
/// A done one is in the list for a day at most; the page shows today's.
const DAY: i64 = 24 * 60 * 60 * SECOND;
/// A file last changed this long before Windows named it was moved here.
const MOVED: i64 = 10 * SECOND;
/// The list ends here.
const MOST: usize = 30;

/// The ends browsers give a file while they fetch it. One renamed from
/// them never shows.
const PARTIAL: [&str; 5] = ["crdownload", "part", "partial", "opdownload", "download"];
/// Never a file that someone exports.
const NEVER: [&str; 6] = ["tmp", "temp", "lnk", "url", "ini", "lock"];
/// Apps that keep folders in step.
const SYNC: [&str; 3] = ["onedrive.exe", "dropbox.exe", "googledrivefs.exe"];

/// What Windows says of a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Added(PathBuf),
    Written(PathBuf),
    Gone(PathBuf),
    Renamed(PathBuf, PathBuf),
}

/// A file as it is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stat {
    pub bytes: u64,
    /// When it was last written.
    pub written: i64,
    /// Hidden, Windows' own or marked as temporary; or a folder.
    pub hidden: bool,
}

/// Who has a file open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    Free,
    /// The names of their programs, where Windows gives them.
    By(Vec<String>),
    /// Windows doesn't say, as on some drives and shares.
    Unknown,
}

pub trait Eyes {
    /// None when it isn't there.
    fn stat(&self, path: &Path) -> Option<Stat>;
    fn held(&self, path: &Path) -> Held;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Nothing to show yet.
    Seen,
    Writing,
    Paused,
    Done,
}

#[derive(Debug)]
struct File {
    id: u32,
    path: PathBuf,
    state: State,
    /// New here, or given its real name: it shows before it grows.
    fresh: bool,
    started: i64,
    ended: i64,
    bytes: u64,
    grown: i64,
    samples: VecDeque<(i64, u64)>,
    /// Someone other than a sync app had it open.
    writer: bool,
    dismissed: bool,
    due: Option<i64>,
    /// When it was looked at last.
    looked: Option<i64>,
}

/// A file with a passing name, until it gets its own.
#[derive(Debug, Clone, Copy)]
struct Temp {
    started: i64,
    synced: bool,
}

/// A file as the page shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub id: u32,
    pub path: PathBuf,
    pub state: State,
    pub bytes: u64,
    /// Bytes a second, once it can be told.
    pub speed: Option<u64>,
    pub started: i64,
    pub ended: i64,
    /// Done, and the user has seen it.
    pub dismissed: bool,
}

#[derive(Debug, Default)]
pub struct Tracker {
    files: Vec<File>,
    temps: HashMap<PathBuf, Temp>,
    /// Files to leave alone, for good or until then.
    skipped: HashMap<PathBuf, Option<i64>>,
    next: u32,
}

fn end_is_in(path: &Path, ends: &[&str]) -> bool {
    path.extension()
        .and_then(|end| end.to_str())
        .is_some_and(|end| ends.iter().any(|one| end.eq_ignore_ascii_case(one)))
}

fn is_partial(path: &Path) -> bool {
    end_is_in(path, &PARTIAL)
}

fn is_temp(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    end_is_in(path, &NEVER) || name.starts_with(['~', '.'])
}

/// Office keeps a small "~$" file beside a document that is open for
/// editing: that one is worked on, not exported.
fn is_edited(path: &Path, eyes: &impl Eyes) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let short: String = name.chars().skip(2).collect();
    [name.as_ref(), short.as_str()].iter().any(|end| {
        eyes.stat(&path.with_file_name(format!("~${end}")))
            .is_some()
    })
}

fn is_sync(program: &str) -> bool {
    SYNC.iter().any(|one| program.eq_ignore_ascii_case(one))
}

/// Nobody but sync apps has it open.
fn only_sync(held: &Held) -> bool {
    matches!(held, Held::By(names) if !names.is_empty() && names.iter().all(|name| is_sync(name)))
}

impl Tracker {
    pub fn heard(&mut self, change: Change, now: i64, eyes: &impl Eyes) {
        match change {
            Change::Added(path) => {
                self.skipped.remove(&path);
                self.touched(path, true, now, eyes);
            }
            Change::Written(path) => self.touched(path, false, now, eyes),
            Change::Gone(path) => self.forget(&path),
            Change::Renamed(from, to) => self.renamed(&from, to, now),
        }
    }

    fn touched(&mut self, path: PathBuf, fresh: bool, now: i64, eyes: &impl Eyes) {
        if is_partial(&path) {
            return;
        }
        if is_temp(&path) {
            let temp = self.temps.entry(path);
            temp.or_insert_with_key(|path| Temp {
                started: now,
                synced: only_sync(&eyes.held(path)),
            });
            return;
        }
        match self.skipped.get_mut(&path) {
            Some(None) => return,
            Some(Some(until)) if *until > now => {
                *until = now + STILL;
                return;
            }
            _ => {}
        }
        self.skipped.remove(&path);
        if let Some(file) = self.files.iter_mut().find(|file| file.path == path) {
            // At once, but never more than once a second.
            let soon = now.max(file.looked.map_or(now, |at| at + SECOND));
            file.due = Some(file.due.map_or(soon, |due| due.min(soon)));
        } else {
            self.start(path, fresh, now, now);
        }
    }

    fn start(&mut self, path: PathBuf, fresh: bool, started: i64, now: i64) {
        self.next = self.next.wrapping_add(1);
        self.files.push(File {
            id: self.next,
            path,
            state: State::Seen,
            fresh,
            started,
            ended: 0,
            bytes: 0,
            grown: now,
            samples: VecDeque::new(),
            writer: false,
            dismissed: false,
            due: Some(now),
            looked: None,
        });
    }

    fn renamed(&mut self, from: &Path, to: PathBuf, now: i64) {
        // What had the new name is no more.
        self.files
            .retain(|file| file.path != to || file.path == from);
        self.temps.remove(&to);
        let skipped = self.skipped.remove(from);
        self.skipped.remove(&to);
        if is_partial(from) {
            self.skipped.insert(to, None);
            return;
        }
        if let Some(until) = skipped {
            self.skipped.insert(to, until);
            return;
        }
        let place = self.files.iter().position(|file| file.path == from);
        if is_temp(from) {
            let temp = self.temps.remove(from);
            if is_temp(&to) {
                self.temps.extend(temp.map(|temp| (to, temp)));
            } else if temp.is_some_and(|temp| temp.synced) {
                self.skipped.insert(to, Some(now + STILL));
            } else if !is_partial(&to) {
                self.start(to, true, temp.map_or(now, |temp| temp.started), now);
            }
        } else if let Some(place) = place {
            if is_temp(&to) || is_partial(&to) {
                self.files.remove(place);
            } else if let Some(file) = self.files.get_mut(place) {
                file.path = to;
            }
        }
    }

    fn forget(&mut self, path: &Path) {
        self.files.retain(|file| file.path != path);
        self.temps.remove(path);
        self.skipped.remove(path);
    }

    /// The folder isn't watched any more, or isn't there.
    pub fn forget_folder(&mut self, folder: &Path) {
        let inside = |path: &Path| path.parent() == Some(folder);
        self.files
            .retain(|file| file.state == State::Done || !inside(&file.path));
        self.temps.retain(|path, _| !inside(path));
        self.skipped.retain(|path, _| !inside(path));
    }

    /// Looks at each file whose turn it is.
    pub fn look(&mut self, now: i64, eyes: &impl Eyes) {
        self.skipped
            .retain(|_, until| until.is_none_or(|until| until > now));
        let mut leave = Vec::new();
        for file in &mut self.files {
            if file.due.is_none_or(|due| due > now) {
                continue;
            }
            match file.look(now, eyes) {
                Look::On => {}
                Look::Drop => leave.push((file.id, false)),
                Look::Skip => leave.push((file.id, true)),
            }
        }
        for (id, skip) in leave {
            if let Some(place) = self.files.iter().position(|file| file.id == id) {
                let file = self.files.remove(place);
                if skip {
                    self.skipped.insert(file.path, Some(now + STILL));
                }
            }
        }
        self.files
            .retain(|file| file.state != State::Done || now - file.ended < DAY);
        while self.files.len() > MOST {
            let oldest = self
                .files
                .iter()
                .enumerate()
                .filter(|(_, file)| file.state == State::Done)
                .min_by_key(|(_, file)| file.ended)
                .map(|(place, _)| place);
            let Some(oldest) = oldest else { break };
            self.files.remove(oldest);
        }
    }

    /// When something has to be looked at again; none while nothing is
    /// being written.
    pub fn next_due(&self) -> Option<i64> {
        self.files.iter().filter_map(|file| file.due).min()
    }

    /// The ones being written first, the newest first.
    pub fn shown(&self) -> Vec<Shown> {
        let mut shown: Vec<Shown> = self
            .files
            .iter()
            .filter(|file| file.state != State::Seen)
            .map(|file| Shown {
                id: file.id,
                path: file.path.clone(),
                state: file.state,
                bytes: file.bytes,
                speed: file.speed(),
                started: file.started,
                ended: file.ended,
                dismissed: file.dismissed,
            })
            .collect();
        shown.sort_by_key(|file| {
            let done = file.state == State::Done;
            let at = if done { file.ended } else { file.started };
            (done, std::cmp::Reverse((at, file.id)))
        });
        shown
    }

    pub fn path(&self, id: u32) -> Option<PathBuf> {
        self.files
            .iter()
            .find(|file| file.id == id)
            .map(|file| file.path.clone())
    }

    /// A done one leaves the small sizes; it stays in today's list.
    pub fn dismiss(&mut self, id: u32) {
        for file in &mut self.files {
            if file.id == id && file.state == State::Done {
                file.dismissed = true;
            }
        }
    }
}

enum Look {
    On,
    Drop,
    /// Drop it, and leave it alone for a while.
    Skip,
}

impl File {
    fn look(&mut self, now: i64, eyes: &impl Eyes) -> Look {
        let first = self.looked.replace(now).is_none();
        let Some(stat) = eyes.stat(&self.path) else {
            return Look::Drop;
        };
        if stat.hidden {
            return Look::Drop;
        }
        if first {
            return self.meet(stat, now, eyes);
        }
        if stat.bytes != self.bytes {
            return self.grew(stat.bytes, now, eyes);
        }
        if self.state == State::Done {
            // Touched, not written.
            self.due = None;
            return Look::On;
        }
        let held = eyes.held(&self.path);
        // A sync app that has it open now only reads what was written.
        // Where Windows doesn't say, a file that stands still is done. Should
        // it grow again, it is being written again.
        let still = held == Held::Unknown && now - self.grown >= STILL;
        if held == Held::Free || still || only_sync(&held) {
            if self.bytes > 0 {
                self.state = State::Done;
                self.ended = now;
                self.dismissed = false;
                self.samples.clear();
                self.due = None;
                return Look::On;
            }
            // Empty: a name kept for later, or nothing at all.
            self.due = Some(now + SECOND);
            return if now - self.grown >= STILL {
                Look::Drop
            } else {
                Look::On
            };
        }
        self.writer = true;
        if self.state == State::Writing {
            self.sample(now);
        }
        if now - self.grown < STILL {
            self.due = Some(now + SECOND);
            return Look::On;
        }
        self.due = Some(now + SLOW);
        match self.state {
            State::Writing => {
                self.state = State::Paused;
                Look::On
            }
            // Open, but nobody writes to it.
            State::Seen if !self.fresh => Look::Drop,
            _ => Look::On,
        }
    }

    /// The first look: whether it is one to follow.
    fn meet(&mut self, stat: Stat, now: i64, eyes: &impl Eyes) -> Look {
        self.bytes = stat.bytes;
        self.due = Some(now + SECOND);
        if is_edited(&self.path, eyes) {
            return Look::Skip;
        }
        let held = eyes.held(&self.path);
        if only_sync(&held) {
            return Look::Skip;
        }
        if matches!(held, Held::Free | Held::Unknown)
            && stat.bytes > 0
            && now - stat.written > MOVED
        {
            // It came whole, from another folder.
            return Look::Drop;
        }
        if held == Held::Free {
            // It was copied by now.
            return Look::On;
        }
        self.writer = true;
        if self.fresh && stat.bytes > 0 {
            self.state = State::Writing;
        }
        self.sample(now);
        Look::On
    }

    fn grew(&mut self, bytes: u64, now: i64, eyes: &impl Eyes) -> Look {
        if !self.writer {
            // It was closed at the first look.
            let held = eyes.held(&self.path);
            if only_sync(&held) {
                return Look::Skip;
            }
            self.writer = held != Held::Free;
        }
        if bytes < self.bytes {
            // Begun again.
            self.samples.clear();
        }
        if self.state == State::Done {
            self.started = now;
        }
        self.bytes = bytes;
        self.grown = now;
        if bytes > 0 {
            self.state = State::Writing;
        }
        self.sample(now);
        self.due = Some(now + SECOND);
        Look::On
    }

    fn sample(&mut self, now: i64) {
        self.samples.push_back((now, self.bytes));
        while self.samples.len() > 2 && self.samples.get(1).is_some_and(|(at, _)| now - at >= SPAN)
        {
            self.samples.pop_front();
        }
    }

    fn speed(&self) -> Option<u64> {
        if self.state != State::Writing {
            return (self.state == State::Paused).then_some(0);
        }
        let (from, had) = self.samples.front()?;
        let (to, bytes) = self.samples.back()?;
        let span = u64::try_from(to - from).ok().filter(|span| *span > 0)?;
        Some(bytes.saturating_sub(*had) * 1000 / span)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// A folder that isn't there: files, and who has them open.
    #[derive(Default)]
    struct Fake(RefCell<HashMap<PathBuf, (Stat, Held)>>);

    impl Eyes for Fake {
        fn stat(&self, path: &Path) -> Option<Stat> {
            self.0.borrow().get(path).map(|(stat, _)| *stat)
        }
        fn held(&self, path: &Path) -> Held {
            let files = self.0.borrow();
            files.get(path).map_or(Held::Free, |(_, held)| held.clone())
        }
    }

    impl Fake {
        fn put(&self, name: &str, bytes: u64, by: &[&str], written: i64) {
            let held = if by.is_empty() {
                Held::Free
            } else {
                Held::By(by.iter().map(|one| (*one).to_owned()).collect())
            };
            let stat = Stat {
                bytes,
                written,
                hidden: false,
            };
            self.0.borrow_mut().insert(name.into(), (stat, held));
        }
        fn rename(&self, from: &str, to: &str) {
            let mut files = self.0.borrow_mut();
            let file = files.remove(Path::new(from)).unwrap();
            files.insert(to.into(), file);
        }
    }

    const APP: &[&str] = &["Resolve.exe"];

    fn seen(tracker: &Tracker) -> Vec<(String, State, u64)> {
        let shown = tracker.shown().into_iter();
        shown
            .map(|file| {
                (
                    file.path.to_string_lossy().into_owned(),
                    file.state,
                    file.bytes,
                )
            })
            .collect()
    }
    fn one(name: &str, state: State, bytes: u64) -> Vec<(String, State, u64)> {
        vec![(name.to_owned(), state, bytes)]
    }

    /// Looks whenever it is time, up to `until`; how often that was.
    fn pass(tracker: &mut Tracker, eyes: &Fake, until: i64) -> usize {
        let mut looks = 0;
        while let Some(due) = tracker.next_due().filter(|due| *due <= until) {
            tracker.look(due, eyes);
            looks += 1;
            assert!(looks < 1000, "it never sleeps");
        }
        looks
    }

    #[test]
    fn a_slow_writer_shows_its_size_and_speed_and_then_done() {
        let (mut tracker, eyes) = (Tracker::default(), Fake::default());
        eyes.put("a.mp4", 0, APP, 0);
        tracker.heard(Change::Added("a.mp4".into()), 0, &eyes);
        pass(&mut tracker, &eyes, 0);
        // Nothing in it yet.
        assert!(seen(&tracker).is_empty());
        for second in 1..=8_u64 {
            let now = i64::try_from(second).unwrap() * 1000;
            eyes.put("a.mp4", second * 18_000_000, APP, now);
            pass(&mut tracker, &eyes, now);
            assert_eq!(
                seen(&tracker),
                one("a.mp4", State::Writing, second * 18_000_000)
            );
        }
        assert_eq!(tracker.shown().first().unwrap().speed, Some(18_000_000));
        // Closed: done at the next look, and nothing runs any more.
        eyes.put("a.mp4", 150_000_000, &[], 8_500);
        pass(&mut tracker, &eyes, 60_000);
        assert_eq!(seen(&tracker), one("a.mp4", State::Done, 150_000_000));
        let done = tracker.shown().first().cloned().unwrap();
        assert_eq!((done.started, done.ended), (0, 10_000));
        assert_eq!(tracker.next_due(), None);
        tracker.dismiss(done.id);
        assert!(tracker.shown().first().unwrap().dismissed);
    }

    #[test]
    fn a_writer_that_stops_is_paused_after_ten_seconds() {
        let (mut tracker, eyes) = (Tracker::default(), Fake::default());
        eyes.put("a.mp4", 10, APP, 0);
        tracker.heard(Change::Added("a.mp4".into()), 0, &eyes);
        pass(&mut tracker, &eyes, 0);
        eyes.put("a.mp4", 20, APP, 1000);
        pass(&mut tracker, &eyes, 10_000);
        assert_eq!(seen(&tracker), one("a.mp4", State::Writing, 20));
        pass(&mut tracker, &eyes, 12_000);
        assert_eq!(seen(&tracker), one("a.mp4", State::Paused, 20));
        assert_eq!(tracker.shown().first().unwrap().speed, Some(0));
        // Every three seconds from now on.
        assert_eq!(pass(&mut tracker, &eyes, 42_000), 10);
        eyes.put("a.mp4", 30, APP, 43_000);
        pass(&mut tracker, &eyes, 45_000);
        assert_eq!(seen(&tracker), one("a.mp4", State::Writing, 30));
        eyes.put("a.mp4", 30, &[], 45_000);
        pass(&mut tracker, &eyes, 47_000);
        assert_eq!(seen(&tracker), one("a.mp4", State::Done, 30));
    }

    #[test]
    fn where_windows_does_not_say_a_file_that_stands_still_is_done() {
        let (mut tracker, eyes) = (Tracker::default(), Fake::default());
        let put = |bytes, written| {
            eyes.put("a.mp4", bytes, &[], written);
            eyes.0.borrow_mut().get_mut(Path::new("a.mp4")).unwrap().1 = Held::Unknown;
        };
        put(10, 0);
        tracker.heard(Change::Added("a.mp4".into()), 0, &eyes);
        pass(&mut tracker, &eyes, 0);
        put(20, 1000);
        pass(&mut tracker, &eyes, 10_000);
        assert_eq!(seen(&tracker), one("a.mp4", State::Writing, 20));
        pass(&mut tracker, &eyes, 60_000);
        assert_eq!(seen(&tracker), one("a.mp4", State::Done, 20));
        assert_eq!(tracker.next_due(), None);
        // It had only paused.
        put(30, 70_000);
        tracker.heard(Change::Written("a.mp4".into()), 70_000, &eyes);
        pass(&mut tracker, &eyes, 70_000);
        assert_eq!(seen(&tracker), one("a.mp4", State::Writing, 30));
        pass(&mut tracker, &eyes, 90_000);
        assert_eq!(seen(&tracker), one("a.mp4", State::Done, 30));
        // One that was only moved here never shows.
        tracker.heard(Change::Gone("a.mp4".into()), 200_000, &eyes);
        tracker.heard(Change::Added("a.mp4".into()), 200_000, &eyes);
        pass(&mut tracker, &eyes, 300_000);
        assert!(seen(&tracker).is_empty());
    }

    #[test]
    fn a_passing_name_never_shows_but_the_real_one_does() {
        let (mut tracker, eyes) = (Tracker::default(), Fake::default());
        eyes.put("~render.tmp", 10, APP, 0);
        tracker.heard(Change::Added("~render.tmp".into()), 0, &eyes);
        eyes.put("~render.tmp", 90, APP, 5_000);
        tracker.heard(Change::Written("~render.tmp".into()), 5_000, &eyes);
        pass(&mut tracker, &eyes, 5_000);
        assert!(seen(&tracker).is_empty() && tracker.next_due().is_none());
        eyes.rename("~render.tmp", "a.mov");
        eyes.put("a.mov", 90, &[], 5_000);
        let renamed = Change::Renamed("~render.tmp".into(), "a.mov".into());
        tracker.heard(renamed, 6_000, &eyes);
        pass(&mut tracker, &eyes, 10_000);
        assert_eq!(seen(&tracker), one("a.mov", State::Done, 90));
        // It was begun under its first name.
        assert_eq!(tracker.shown().first().unwrap().started, 0);
    }

    #[test]
    fn a_browsers_download_never_shows() {
        let (mut tracker, eyes) = (Tracker::default(), Fake::default());
        // Firefox keeps an empty file under the real name meanwhile.
        eyes.put("a.zip", 0, &[], 0);
        tracker.heard(Change::Added("a.zip".into()), 0, &eyes);
        for part in ["a.zip.crdownload", "x1.part", "a.partial"] {
            eyes.put(part, 50, &["chrome.exe"], 0);
            tracker.heard(Change::Added(part.into()), 0, &eyes);
            tracker.heard(Change::Written(part.into()), 0, &eyes);
            pass(&mut tracker, &eyes, 0);
            eyes.rename(part, "a.zip");
            tracker.heard(Change::Renamed(part.into(), "a.zip".into()), 1000, &eyes);
            // The mark that it came from the internet.
            tracker.heard(Change::Written("a.zip".into()), 1000, &eyes);
            pass(&mut tracker, &eyes, 100_000);
            assert!(seen(&tracker).is_empty(), "{part}");
        }
        // Renamed by the user it is still a download; a new one isn't.
        eyes.rename("a.zip", "b.zip");
        tracker.heard(
            Change::Renamed("a.zip".into(), "b.zip".into()),
            200_000,
            &eyes,
        );
        tracker.heard(Change::Written("b.zip".into()), 200_000, &eyes);
        tracker.heard(Change::Gone("b.zip".into()), 200_000, &eyes);
        assert!(tracker.next_due().is_none());
        eyes.put("b.zip", 5, APP, 200_000);
        tracker.heard(Change::Added("b.zip".into()), 200_000, &eyes);
        pass(&mut tracker, &eyes, 200_000);
        assert_eq!(seen(&tracker), one("b.zip", State::Writing, 5));
    }

    #[test]
    fn what_a_sync_app_writes_is_left_alone_but_not_what_it_reads() {
        let (mut tracker, eyes) = (Tracker::default(), Fake::default());
        eyes.put("a.mp4", 10, &["OneDrive.exe"], 0);
        tracker.heard(Change::Added("a.mp4".into()), 0, &eyes);
        pass(&mut tracker, &eyes, 0);
        for second in 1..30 {
            eyes.put("a.mp4", 10, &["OneDrive.exe"], second * 1000);
            tracker.heard(Change::Written("a.mp4".into()), second * 1000, &eyes);
            assert_eq!(pass(&mut tracker, &eyes, second * 1000), 0);
        }
        // Under a passing name first.
        eyes.put("~b.tmp", 10, &["Dropbox.exe"], 0);
        tracker.heard(Change::Added("~b.tmp".into()), 0, &eyes);
        eyes.rename("~b.tmp", "b.mp4");
        tracker.heard(Change::Renamed("~b.tmp".into(), "b.mp4".into()), 0, &eyes);
        pass(&mut tracker, &eyes, 60_000);
        assert!(seen(&tracker).is_empty());
        // An export, sent on by OneDrive as soon as it is there.
        eyes.put("c.mp4", 10, APP, 60_000);
        tracker.heard(Change::Added("c.mp4".into()), 60_000, &eyes);
        pass(&mut tracker, &eyes, 60_000);
        eyes.put("c.mp4", 20, &["onedrive.EXE"], 61_000);
        pass(&mut tracker, &eyes, 65_000);
        assert_eq!(seen(&tracker), one("c.mp4", State::Done, 20));
        // Nobody knows who wrote this one: it shows.
        eyes.put("d.mp4", 10, &[""], 70_000);
        tracker.heard(Change::Added("d.mp4".into()), 70_000, &eyes);
        pass(&mut tracker, &eyes, 70_000);
        assert_eq!(seen(&tracker).len(), 2);
    }

    #[test]
    fn two_at_once_are_the_newest_first() {
        let (mut tracker, eyes) = (Tracker::default(), Fake::default());
        for (name, at) in [("a.mp4", 0), ("b.png", 2_000)] {
            eyes.put(name, 10, APP, at);
            tracker.heard(Change::Added(name.into()), at, &eyes);
            tracker.look(at, &eyes);
        }
        let names = |tracker: &Tracker| {
            let seen = seen(tracker).into_iter();
            seen.map(|(name, state, _)| (name, state))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(&tracker),
            [
                ("b.png".to_owned(), State::Writing),
                ("a.mp4".to_owned(), State::Writing)
            ]
        );
        eyes.put("b.png", 10, &[], 2_500);
        pass(&mut tracker, &eyes, 4_000);
        assert_eq!(
            names(&tracker),
            [
                ("a.mp4".to_owned(), State::Writing),
                ("b.png".to_owned(), State::Done)
            ]
        );
        // Their folder is taken off the list: what is done stays.
        tracker.forget_folder(Path::new(""));
        assert_eq!(names(&tracker), [("b.png".to_owned(), State::Done)]);
        assert_eq!(tracker.next_due(), None);
    }

    #[test]
    fn a_file_that_is_only_open_or_only_moved_never_shows() {
        let (mut tracker, eyes) = (Tracker::default(), Fake::default());
        // A document in Word, which keeps it open for hours.
        eyes.put("report.docx", 10, &["WINWORD.EXE"], 0);
        eyes.put("~$port.docx", 1, &["WINWORD.EXE"], 0);
        tracker.heard(Change::Added("report.docx".into()), 0, &eyes);
        // A database that its app touched.
        eyes.put("a.db", 10, APP, 0);
        tracker.heard(Change::Written("a.db".into()), 0, &eyes);
        // Moved here from another folder.
        eyes.put("old.mp4", 10, &[], -60_000);
        tracker.heard(Change::Added("old.mp4".into()), 0, &eyes);
        // A name kept for later.
        eyes.put("empty.txt", 0, &[], 0);
        tracker.heard(Change::Added("empty.txt".into()), 0, &eyes);
        assert!(pass(&mut tracker, &eyes, 60_000) < 30);
        assert!(seen(&tracker).is_empty());
        assert_eq!(tracker.next_due(), None);
    }

    #[test]
    fn a_done_file_is_only_written_again_when_its_size_changes() {
        let (mut tracker, eyes) = (Tracker::default(), Fake::default());
        eyes.put("a.png", 10, &[], 0);
        tracker.heard(Change::Written("a.png".into()), 0, &eyes);
        pass(&mut tracker, &eyes, 5_000);
        assert_eq!(seen(&tracker), one("a.png", State::Done, 10));
        tracker.heard(Change::Written("a.png".into()), 8_000, &eyes);
        assert_eq!(pass(&mut tracker, &eyes, 60_000), 1);
        assert_eq!(seen(&tracker), one("a.png", State::Done, 10));
        // Exported once more over the old one.
        eyes.put("a.png", 4, APP, 70_000);
        tracker.heard(Change::Written("a.png".into()), 70_000, &eyes);
        tracker.look(70_000, &eyes);
        assert_eq!(seen(&tracker), one("a.png", State::Writing, 4));
        tracker.heard(Change::Gone("a.png".into()), 71_000, &eyes);
        assert!(seen(&tracker).is_empty());
    }

    #[test]
    fn many_files_make_no_endless_list() {
        let (mut tracker, eyes) = (Tracker::default(), Fake::default());
        for at in 0..60 {
            let name = format!("{at}.png");
            eyes.put(&name, 10, &[], at);
            tracker.heard(Change::Added(name.into()), at, &eyes);
        }
        pass(&mut tracker, &eyes, 60_000);
        assert_eq!(tracker.shown().len(), MOST);
        assert_eq!(tracker.next_due(), None);
    }
}
