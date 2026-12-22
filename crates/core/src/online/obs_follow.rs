//! Live timer's memory: the longest stream, also one that starts and ends
//! while nobody can see the widget. Streamers have a game or OBS itself
//! over the desktop, so that is how most streams go.
//!
//! While a Live timer is out, one thread keeps a connection to OBS open
//! and sleeps until OBS says a stream started or stopped. Nothing is asked
//! in between. Only while OBS is closed does it knock, once a minute: a
//! stream that is found going brings its own length, so none is cut short.

use std::net::{Shutdown, TcpStream};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::obs::{Link, Trouble, Turn};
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

#[derive(Default)]
struct Now {
    /// A Live timer is out.
    wanted: bool,
    /// The thread runs.
    running: bool,
    /// Moves on when it is worth looking again: OBS was set up, forgotten
    /// or found open.
    news: u32,
    /// The connection, to hang up from another thread.
    line: Option<TcpStream>,
}

impl Now {
    fn hang_up(&mut self) {
        if let Some(line) = self.line.take() {
            let _ = line.shutdown(Shutdown::Both);
        }
    }
}

/// What the thread is told. Never locked while OBS is asked, so the main
/// thread may.
pub(super) struct Follower {
    now: Mutex<Now>,
    wake: Condvar,
    /// How many starts and stops were dealt with.
    #[cfg(test)]
    pub(super) turns: std::sync::atomic::AtomicU32,
}

impl Follower {
    pub(super) const fn new() -> Self {
        Self {
            now: Mutex::new(Now {
                wanted: false,
                running: false,
                news: 0,
                line: None,
            }),
            wake: Condvar::new(),
            #[cfg(test)]
            turns: std::sync::atomic::AtomicU32::new(0),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// OBS was found open, or set up: no need to sit out the minute.
    pub(super) fn found(&self) {
        self.lock().news += 1;
        self.wake.notify_all();
    }

    /// OBS was forgotten, or has a new password.
    pub(super) fn drop_line(&self) {
        let mut now = self.lock();
        now.news += 1;
        now.hang_up();
        self.wake.notify_all();
    }

    /// The news so far, or `None` when the thread is to end.
    fn go_on(&self) -> Option<u32> {
        let mut now = self.lock();
        now.running = now.wanted;
        now.wanted.then_some(now.news)
    }

    /// Whether to listen on `link`: not if it was called off meanwhile.
    fn hold(&self, link: &Link) -> bool {
        let mut now = self.lock();
        now.line = link.line();
        now.wanted && now.line.is_some()
    }

    /// Sleeps until there is news, or for `long`.
    fn rest(&self, seen: u32, long: Option<Duration>) {
        let now = self.lock();
        let still = |now: &mut Now| now.wanted && now.news == seen;
        match long {
            Some(long) => drop(self.wake.wait_timeout_while(now, long, still)),
            None => drop(self.wake.wait_while(now, still)),
        }
    }
}

impl Obs {
    #[cfg(test)]
    pub(super) fn stopped(&self) -> bool {
        !self.follower.lock().running
    }

    /// Whether a Live timer is out: on the desktop, covered or not, in the
    /// dock, or waiting for room. Returns at once.
    pub fn follow(&'static self, wanted: bool) {
        let mut now = self.follower.lock();
        if now.wanted == wanted {
            return;
        }
        now.wanted = wanted;
        if !wanted {
            now.hang_up();
        }
        let start = wanted && !now.running;
        now.running |= start;
        drop(now);
        self.follower.wake.notify_all();
        if start {
            self.host.spawn(Box::new(|| {
                while let Some(seen) = self.follower.go_on() {
                    let long = self.listen();
                    self.follower.rest(seen, long);
                }
            }));
        }
    }

    /// Follows OBS until the connection ends. Returns how long to wait
    /// before the next try, `None` for until OBS is set up.
    fn listen(&self) -> Option<Duration> {
        let (port, password, turn) = self.server()?;
        match Link::follow(port, &password) {
            Ok(link) => {
                if self.follower.hold(&link) && self.is_turn(turn) {
                    self.hear(link);
                }
                self.follower.lock().line = None;
            }
            Err(Trouble::Password) => {
                self.refused(turn);
                return None;
            }
            Err(Trouble::NotReached) => {}
        }
        Some(AGAIN)
    }

    fn hear(&self, mut link: Link) {
        let mut started = link
            .streaming_for()
            .map(|length| self.clock.now_ms() - length);
        if let Some(from) = started {
            self.longest.going(self.clock.now_ms() - from);
        }
        loop {
            let turn = link.next_turn();
            let now = self.clock.now_ms();
            if turn == Ok(Turn::Started) {
                started = Some(now);
            } else if let Some(from) = started.take() {
                // Stopped, or OBS closed with it.
                self.longest.ended(now - from);
            }
            #[cfg(test)]
            self.follower
                .turns
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if turn.is_err() {
                return;
            }
        }
    }
}
