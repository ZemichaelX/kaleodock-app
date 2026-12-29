//! Work at the lowest priority until someone waits for it.
//!
//! As Kaleo starts, its apps and their icons are read while the dock's page
//! is still being made, with time nothing else wants. On a busy PC there
//! was none left even once the dock was on the screen, and its icons came
//! 0.6 to 1.2 s after its clock (KD-550). So the page says when it waits
//! for them, and the rest is done at the ordinary priority. That came too
//! late for the dock's own few icons, which are never read down here.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

/// That someone waits, from any thread.
#[derive(Debug, Default)]
pub struct Waited(AtomicBool);

impl Waited {
    #[must_use]
    pub const fn new() -> Self {
        Self(AtomicBool::new(false))
    }

    /// Someone waits from here on.
    pub fn wait(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Whether the working thread is in the background: Windows lets only the
/// thread itself change that, so it looks between two things it does.
#[derive(Debug, Default)]
pub struct Background(Cell<bool>);

impl Background {
    #[must_use]
    pub const fn new() -> Self {
        Self(Cell::new(false))
    }

    /// Goes there (`on`) or comes back by `set`, unless it is there.
    pub fn go(&self, on: bool, set: impl FnOnce(bool)) {
        if self.0.replace(on) != on {
            set(on);
        }
    }

    /// Whether it is there now.
    #[must_use]
    pub fn on(&self) -> bool {
        self.0.get()
    }

    /// Between two things: comes back by `set` once someone waits.
    pub fn look(&self, waited: &Waited, set: impl FnOnce(bool)) {
        if waited.0.load(Ordering::SeqCst) {
            self.go(false, set);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// The page asks while the second of four icons is read: the third is
    /// read at the ordinary priority, and that is set once.
    #[test]
    fn what_someone_waits_for_is_done_at_the_ordinary_priority() {
        let (waited, thread) = (Waited::new(), Background::new());
        let did = RefCell::new(Vec::new());
        let set = |on| did.borrow_mut().push(if on { "down" } else { "up" });
        thread.go(true, set);
        assert!(thread.on());
        for icon in ["1", "2", "3", "4"] {
            thread.look(&waited, set);
            did.borrow_mut().push(icon);
            if icon == "2" {
                waited.wait();
            }
        }
        assert!(!thread.on());
        thread.go(false, set);
        assert_eq!(did.into_inner(), ["down", "1", "2", "up", "3", "4"]);
    }

    /// Nobody waits: it stays there until it is done.
    #[test]
    fn work_nobody_waits_for_takes_nothing_from_the_start() {
        let (waited, thread) = (Waited::new(), Background::new());
        let did = RefCell::new(Vec::new());
        let set = |on| did.borrow_mut().push(on);
        thread.go(true, set);
        thread.look(&waited, set);
        thread.look(&waited, set);
        thread.go(false, set);
        assert_eq!(did.into_inner(), [true, false]);
    }
}
