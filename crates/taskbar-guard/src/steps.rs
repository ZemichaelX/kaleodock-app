//! How long each step of a piece of work took, for one line in the log
//! (KD-444). Kept on the thread that does the work, until it is read out.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

thread_local! {
    /// In the order they began. A step done twice is in it once, with both
    /// times, so a thread that never reads them out keeps a handful.
    static STEPS: RefCell<Vec<(&'static str, Duration)>> = const { RefCell::new(Vec::new()) };
}

/// Runs one step and keeps how long it took. `name` says what was done,
/// never a file's name.
pub fn step<T>(name: &'static str, run: impl FnOnce() -> T) -> T {
    let began = Instant::now();
    let out = run();
    took(name, began.elapsed());
    out
}

/// Keeps a step that was timed elsewhere.
pub fn took(name: &'static str, time: Duration) {
    STEPS.with_borrow_mut(
        |steps| match steps.iter_mut().find(|(known, _)| *known == name) {
            Some((_, all)) => *all += time,
            None => steps.push((name, time)),
        },
    );
}

/// The steps since the last call, as `name=ms` words, and none kept after it.
#[must_use]
pub fn taken() -> String {
    let steps = STEPS.take();
    let mut words = String::new();
    for (name, time) in steps {
        let space = if words.is_empty() { "" } else { " " };
        let _ = write!(words, "{space}{name}={}", time.as_millis());
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_step_is_named_once_in_its_order_and_read_out_once() {
        let _ = taken();
        assert_eq!(step("quick", || 7), 7);
        took("set", Duration::from_millis(40));
        took("named", Duration::from_millis(300));
        took("set", Duration::from_millis(2));
        assert_eq!(taken(), "quick=0 set=42 named=300");
        assert_eq!(taken(), "");
    }
}
