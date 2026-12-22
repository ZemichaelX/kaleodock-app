//! Live timer's memory: the longest stream, also one that starts and ends
//! while nobody can see the widget. Streamers have a game or OBS itself
//! over the desktop, so that is how most streams go.
//!
//! While a Live timer is out, one thread keeps a connection to OBS open
//! and sleeps until OBS says a stream started or stopped. Nothing is asked
//! in between. Only while OBS is closed does it knock, once a minute: a
//! stream that is found going brings its own length, so none is cut short.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::obs::{Line, Link, Trouble, Turn};
use super::obs_service::Obs;

/// How long after OBS wasn't there it is tried again.
const AGAIN: Duration = Duration::from_mins(1);
const MINUTE: i64 = 60_000;

/// Where the longest stream is kept: a file in the app's folder.
pub trait Shelf: Send + Sync {
    fn read(&self) -> Option<String>;
    fn write(&self, text: &str);
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Kept {
    longest_ms: i64,
}

/// The longest stream so far.
pub(super) struct Longest {
    shelf: &'static dyn Shelf,
    ms: Mutex<Option<i64>>,
}

impl Longest {
    pub(super) const fn new(shelf: &'static dyn Shelf) -> Self {
        Self {
            shelf,
            ms: Mutex::new(None),
        }
    }

    fn with<T>(&self, work: impl FnOnce(&mut i64) -> T) -> T {
        let mut ms = self.ms.lock().unwrap_or_else(PoisonError::into_inner);
        work(ms.get_or_insert_with(|| {
            self.shelf
                .read()
                .and_then(|text| serde_json::from_str::<Kept>(&text).ok())
                .map_or(0, |kept| kept.longest_ms.max(0))
        }))
    }

    pub(super) fn ms(&self) -> i64 {
        self.with(|ms| *ms)
    }

    /// A stream that goes on, seen at `length`: kept once a minute.
    pub(super) fn going(&self, length: i64) {
        self.keep_if(length, |was| length / MINUTE > was / MINUTE);
    }

    /// A stream that ended.
    fn ended(&self, length: i64) {
        self.keep_if(length, |was| length > was);
    }

    fn keep_if(&self, length: i64, longer: impl FnOnce(i64) -> bool) {
        self.with(|ms| {
            if longer(*ms) {
                *ms = length;
                if let Ok(text) = serde_json::to_string(&Kept { longest_ms: length }) {
                    self.shelf.write(&text);
                }
            }
        });
    }
}

struct Now {
    /// A Live timer is out.
    wanted: bool,
    /// The thread that follows OBS; an older one has nothing more to say.
    thread: u32,
    /// Moves on when OBS was found open: worth looking again.
    news: u32,
    /// The thread's connection, to hang up without it.
    line: Option<Line>,
    /// When the stream that is going started.
    since: Option<i64>,
}

/// What the threads are told. Never locked while OBS is asked, so the main
/// thread may.
///
/// A thread that listens can only be woken by OBS: on Windows, a shutdown
/// doesn't end a read that waits. So OBS is told goodbye and closes, which
/// ends the thread, and nothing waits for that: what it saw is kept without
/// it, and another may already follow.
pub(super) struct Follower {
    now: Mutex<Now>,
    wake: Condvar,
    /// How many starts and stops were dealt with.
    #[cfg(test)]
    pub(super) turns: std::sync::atomic::AtomicU32,
    /// How many threads ended.
    #[cfg(test)]
    pub(super) ended: std::sync::atomic::AtomicU32,
}

impl Follower {
    pub(super) const fn new() -> Self {
        Self {
            now: Mutex::new(Now {
                wanted: false,
                thread: 0,
                news: 0,
                line: None,
                since: None,
            }),
            wake: Condvar::new(),
            #[cfg(test)]
            turns: std::sync::atomic::AtomicU32::new(0),
            #[cfg(test)]
            ended: std::sync::atomic::AtomicU32::new(0),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What `thread` has to say, or `None` when it was hung up on.
    fn from<T>(&self, thread: u32, say: impl FnOnce(&mut Now) -> T) -> Option<T> {
        let mut now = self.lock();
        (now.wanted && now.thread == thread).then(|| say(&mut now))
    }

    /// OBS was found open: no need to sit out the minute.
    pub(super) fn found(&self) {
        self.lock().news += 1;
        self.wake.notify_all();
    }

    /// Sleeps until there is news, or for `long`.
    fn rest(&self, thread: u32, seen: u32, long: Option<Duration>) {
        let now = self.lock();
        let still = |now: &mut Now| now.wanted && now.thread == thread && now.news == seen;
        match long {
            Some(long) => drop(self.wake.wait_timeout_while(now, long, still)),
            None => drop(self.wake.wait_while(now, still)),
        }
    }
}

impl Obs {
    /// Whether a Live timer is out: on the desktop, covered or not, in the
    /// dock, or waiting for room. Returns at once.
    pub fn follow(&'static self, wanted: bool) {
        let mut now = self.follower.lock();
        if now.wanted != wanted {
            now.wanted = wanted;
            self.start_over(now);
        }
    }

    /// OBS was set up or forgotten.
    pub(super) fn follow_anew(&'static self) {
        self.start_over(self.follower.lock());
    }

    /// Hangs up, keeps what was seen, and follows again if that is wanted.
    fn start_over(&'static self, mut now: MutexGuard<'_, Now>) {
        now.thread += 1;
        let (wanted, thread) = (now.wanted, now.thread);
        if let Some(line) = now.line.take() {
            line.hang_up();
        }
        let since = now.since.take();
        drop(now);
        self.follower.wake.notify_all();
        if let Some(since) = since {
            let length = self.clock.now_ms() - since;
            // Not here: it writes a file.
            self.host
                .spawn(Box::new(move || self.longest.ended(length)));
        }
        if wanted {
            self.host.spawn(Box::new(move || {
                while let Some(seen) = self.follower.from(thread, |now| now.news) {
                    let long = self.listen(thread);
                    self.follower.rest(thread, seen, long);
                }
                #[cfg(test)]
                self.follower
                    .ended
                    .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }));
        }
    }

    /// Follows OBS until the connection ends. Returns how long to wait
    /// before the next try, `None` for until OBS is set up.
    fn listen(&self, thread: u32) -> Option<Duration> {
        let (port, password, turn) = self.server()?;
        match Link::follow(port, &password) {
            Ok(link) => {
                let mine = link.line();
                let held = mine.is_some() && self.is_turn(turn);
                if held && self.follower.from(thread, |now| now.line = mine).is_some() {
                    self.hear(thread, link);
                }
            }
            Err(Trouble::Password) => {
                self.refused(turn);
                return None;
            }
            Err(Trouble::NotReached) => {}
        }
        Some(AGAIN)
    }

    fn hear(&self, thread: u32, mut link: Link) {
        if let Some(length) = link.streaming_for() {
            let since = self.clock.now_ms() - length;
            self.follower.from(thread, |now| now.since = Some(since));
            self.longest.going(length);
        }
        loop {
            let turn = link.next_turn();
            let at = self.clock.now_ms();
            let was = self.follower.from(thread, |now| match turn {
                Ok(Turn::Started) => now.since.replace(at),
                Ok(Turn::Stopped) => now.since.take(),
                Err(_) => {
                    now.line = None;
                    now.since.take()
                }
            });
            // Stopped, or OBS closed with it.
            if let (Some(Some(since)), Ok(Turn::Stopped) | Err(_)) = (was, turn) {
                self.longest.ended(at - since);
            }
            #[cfg(test)]
            self.follower
                .turns
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if turn.is_err() || was.is_none() {
                return;
            }
        }
    }
}
