//! Files another program holds for a moment (a virus scanner, a backup):
//! tried again before giving up. One that still can't be read as the app
//! starts is left alone for that run: nothing is written to it, not even
//! once it is free, since what the run knows isn't what the user has.

use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_millis(50);
/// A quarter of a second, for a change.
const TRIES: u32 = 5;
/// Three seconds, when what is shown or rings depends on it.
const TRIES_AT_START: u32 = 60;

/// Reads `path` as the app starts, for up to three seconds. One that isn't
/// there ([`io::ErrorKind::NotFound`]) is said at once.
pub fn read_at_start(path: &Path) -> io::Result<Vec<u8>> {
    tried(TRIES_AT_START, || std::fs::read(path))
}

/// Does `work`, a read or a write while the app runs, for up to a quarter
/// of a second. A file that isn't there needs no patience.
pub fn patiently<T>(work: impl Fn() -> io::Result<T>) -> io::Result<T> {
    tried(TRIES, work)
}

/// Does `work` for up to `within`, when more hangs on it than a moment's
/// patience is worth. A file that isn't there needs none.
pub fn for_up_to<T>(within: Duration, work: impl Fn() -> io::Result<T>) -> io::Result<T> {
    let until = Instant::now() + within;
    loop {
        match work() {
            Err(err) if err.kind() != io::ErrorKind::NotFound && Instant::now() < until => {
                std::thread::sleep(EVERY);
            }
            done => return done,
        }
    }
}

fn tried<T>(tries: u32, work: impl Fn() -> io::Result<T>) -> io::Result<T> {
    for _ in 0..tries {
        match work() {
            Err(err) if err.kind() != io::ErrorKind::NotFound => std::thread::sleep(EVERY),
            done => return done,
        }
    }
    work()
}
