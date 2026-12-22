//! What the app does when WebView2's page process ends on its own
//! (docs/architecture.md, Memory).
//!
//! Every page shares one renderer process, so one crash takes every page
//! with it: WebView2 tells each web view, one after another. The pages load
//! again in a new process. If that keeps happening, the app quits instead,
//! so a dock that can't stay drawn never leaves the user without a taskbar:
//! quitting puts the Windows taskbar back.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Reports this close to the last counted crash are the same crash, told to
/// another web view.
pub const SAME_CRASH: Duration = Duration::from_secs(2);
/// More crashes than [`LOAD_AGAIN_AT_MOST`] within this, and the app quits.
pub const CRASH_WINDOW: Duration = Duration::from_mins(10);
/// How many crashes in [`CRASH_WINDOW`] the pages load again after.
pub const LOAD_AGAIN_AT_MOST: usize = 3;

/// What to do about one report of the page process ending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Load the page again (a new process starts for it).
    LoadAgain,
    /// It keeps crashing: quit, which puts the taskbar back.
    Quit,
}

/// The crashes counted lately.
#[derive(Debug, Default)]
pub struct Crashes {
    at: VecDeque<Instant>,
}

impl Crashes {
    /// None counted yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            at: VecDeque::new(),
        }
    }

    /// One web view was told its page process ended, at `now`.
    pub fn ended(&mut self, now: Instant) -> Answer {
        if let Some(&last) = self.at.back()
            && now.saturating_duration_since(last) < SAME_CRASH
        {
            return if self.at.len() > LOAD_AGAIN_AT_MOST {
                Answer::Quit
            } else {
                Answer::LoadAgain
            };
        }
        while self
            .at
            .front()
            .is_some_and(|&first| now.saturating_duration_since(first) >= CRASH_WINDOW)
        {
            self.at.pop_front();
        }
        self.at.push_back(now);
        if self.at.len() > LOAD_AGAIN_AT_MOST {
            Answer::Quit
        } else {
            Answer::LoadAgain
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Answer, CRASH_WINDOW, Crashes, LOAD_AGAIN_AT_MOST, SAME_CRASH};
    use std::time::{Duration, Instant};

    #[test]
    fn every_web_view_told_of_one_crash_counts_once() {
        let mut crashes = Crashes::default();
        let start = Instant::now();
        for crash in 0..u32::try_from(LOAD_AGAIN_AT_MOST).unwrap_or(0) {
            let at = start + Duration::from_mins(1) * crash;
            for view in 0..8 {
                let told = at + Duration::from_millis(100) * view;
                assert_eq!(crashes.ended(told), Answer::LoadAgain);
            }
        }
    }

    #[test]
    fn one_crash_too_many_within_the_window_quits_for_every_web_view() {
        let mut crashes = Crashes::default();
        let start = Instant::now();
        let mut at = start;
        for _ in 0..LOAD_AGAIN_AT_MOST {
            assert_eq!(crashes.ended(at), Answer::LoadAgain);
            at += SAME_CRASH * 2;
        }
        assert_eq!(crashes.ended(at), Answer::Quit);
        assert_eq!(crashes.ended(at + Duration::from_millis(300)), Answer::Quit);
    }

    #[test]
    fn crashes_older_than_the_window_are_forgotten() {
        let mut crashes = Crashes::default();
        let start = Instant::now();
        let mut at = start;
        for _ in 0..LOAD_AGAIN_AT_MOST {
            assert_eq!(crashes.ended(at), Answer::LoadAgain);
            at += SAME_CRASH * 2;
        }
        let later = start + CRASH_WINDOW + SAME_CRASH * 2;
        assert_eq!(crashes.ended(later), Answer::LoadAgain);
    }
}
