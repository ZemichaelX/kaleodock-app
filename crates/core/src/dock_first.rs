//! The dock comes first (KD-513). Until it is on screen for the first time
//! and Explorer has hidden the taskbar, the other web view windows a start
//! makes (the Island, the widgets on the desktop, a toast) wait here, then
//! come one after another.
//!
//! Making a web view holds the UI thread until the page process has made it
//! (a fifth of a second on a quick PC, far longer on a slow one), and the
//! dock can't show while that runs. A start used to make the Island's and
//! the widgets' windows between the dock's own and its first show, and a
//! work-area change right after the start made the Island's in the middle of
//! it: 738 ms with nothing answering, the dock on screen after 2133 ms.
//!
//! A dock that never shows (its page refused, a start under a full-screen
//! game) doesn't keep the rest back for good: [`WAY_OUT`] after the first
//! window waits, they come anyway.

use std::time::Duration;

/// How long the other windows wait for Explorer to hide the taskbar after
/// the dock's first show, at most: a slow Explorer doesn't keep the Island
/// back long.
pub const AFTER_SHOW: Duration = Duration::from_secs(1);

/// How long the other windows wait for the dock at most, from the first that
/// waits. Longer than a slow first start of Windows' web view (4 s on the
/// measurement build's `start-slow`).
pub const WAY_OUT: Duration = Duration::from_secs(6);

/// What [`Gate::hold`] did with what it was given.
#[derive(Debug, PartialEq, Eq)]
pub enum Hold<T> {
    /// The dock has shown (or the way out has passed): go now.
    Go(T),
    /// Kept until the gate opens. `first` is the first one kept, which
    /// starts the way out.
    Kept { first: bool },
}

/// Windows that wait for the dock's first show, in the order they asked.
#[derive(Debug)]
pub struct Gate<T> {
    open: bool,
    kept: Vec<T>,
    way_out_started: bool,
}

impl<T> Gate<T> {
    /// A closed gate, nothing kept.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            open: false,
            kept: Vec::new(),
            way_out_started: false,
        }
    }

    /// Whether the dock has shown (or the way out has passed).
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// Lets `item` go at once once the gate is open; keeps it before.
    pub fn hold(&mut self, item: T) -> Hold<T> {
        if self.open {
            return Hold::Go(item);
        }
        self.kept.push(item);
        let first = !self.way_out_started;
        self.way_out_started = true;
        Hold::Kept { first }
    }

    /// Opens the gate and hands out what it kept, in order. Only the first
    /// opening hands anything out: the dock's show and the way out can both
    /// come.
    pub fn open(&mut self) -> Vec<T> {
        if self.open {
            return Vec::new();
        }
        self.open = true;
        std::mem::take(&mut self.kept)
    }
}

impl<T> Default for Gate<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn before_the_dock_shows_windows_wait_and_come_in_order() {
        let mut gate = Gate::new();
        assert_eq!(gate.hold("island"), Hold::Kept { first: true });
        assert_eq!(gate.hold("widgets"), Hold::Kept { first: false });
        assert!(!gate.is_open());
        assert_eq!(gate.open(), vec!["island", "widgets"]);
        assert!(gate.is_open());
    }

    #[test]
    fn after_the_dock_shows_a_window_goes_at_once() {
        let mut gate = Gate::new();
        assert!(gate.open().is_empty());
        assert_eq!(gate.hold("toast"), Hold::Go("toast"));
        assert!(gate.open().is_empty());
    }

    #[test]
    fn the_show_and_the_way_out_hand_out_once() {
        let mut gate = Gate::new();
        assert_eq!(gate.hold(1), Hold::Kept { first: true });
        assert_eq!(gate.open(), vec![1]);
        // The way out comes after the show: nothing twice.
        assert!(gate.open().is_empty());
        assert_eq!(gate.hold(2), Hold::Go(2));
    }

    #[test]
    fn the_way_out_starts_once() {
        let mut gate = Gate::new();
        let firsts = (0..5)
            .map(|n| gate.hold(n))
            .filter(|held| *held == Hold::Kept { first: true })
            .count();
        assert_eq!(firsts, 1);
    }

    #[test]
    fn the_way_out_is_longer_than_a_slow_web_view_start() {
        assert!(WAY_OUT > Duration::from_secs(4));
    }

    #[test]
    fn explorer_is_waited_for_less_than_the_dock() {
        assert!(AFTER_SHOW < WAY_OUT);
        // Explorer hides the taskbar in about 150 ms after the dock has
        // drawn (KD-384); a second is far past that.
        assert!(AFTER_SHOW >= Duration::from_millis(500));
    }
}
