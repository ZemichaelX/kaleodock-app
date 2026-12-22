//! What the app does when WebView2's page process ends on its own
//! (docs/architecture.md, Memory).
//!
//! Every page shares one renderer process, so one crash takes every page
//! with it: WebView2 tells each web view, one after another. The pages load
//! again in a new process. If that keeps happening, the app quits instead,
//! so a dock that can't stay drawn never leaves the user without a taskbar:
//! quitting puts the Windows taskbar back.
//!
//! The recycle ends the page process on purpose. Its reports never count
//! ([`whose`]): ten recycles in a row must never quit the app.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Reports this close to the last counted crash are the same crash, told to
/// another web view.
pub const SAME_CRASH: Duration = Duration::from_secs(2);
/// More crashes than [`LOAD_AGAIN_AT_MOST`] within this, and the app quits.
pub const CRASH_WINDOW: Duration = Duration::from_mins(10);
/// How many crashes in [`CRASH_WINDOW`] the pages load again after.
pub const LOAD_AGAIN_AT_MOST: usize = 3;

/// The exit code the recycle ends the old page process with: Chromium's
/// "killed", so WebView2 reports it as ended, not crashed.
pub const ENDED_CODE: i32 = 1;
/// How long after the recycle ended the page process a report of it ending
/// is still taken for the recycle's own.
pub const OURS_WITHIN: Duration = Duration::from_mins(1);

/// Whose a report of the page process ending is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// The recycle's: it loads the pages again itself. Never counted.
    Recycle,
    /// Soon after a recycle that already sent the pages back, with another
    /// exit code: perhaps a crash of the new process. The page loads again,
    /// not counted.
    AfterRecycle,
    /// A crash: the page loads again and it counts ([`Crashes`]).
    Crash,
}

/// Whose a report is: `ended_ago`, how long since the recycle last ended
/// the page process (if it ever did); `reloaded`, whether that recycle has
/// sent the pages back since; `exit_code`, what WebView2 says the process
/// ended with.
#[must_use]
pub fn whose(ended_ago: Option<Duration>, reloaded: bool, exit_code: i32) -> Whose {
    match ended_ago {
        Some(ago) if ago < OURS_WITHIN => {
            if !reloaded || exit_code == ENDED_CODE {
                Whose::Recycle
            } else {
                Whose::AfterRecycle
            }
        }
        _ => Whose::Crash,
    }
}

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
    use super::{
        Answer, CRASH_WINDOW, Crashes, ENDED_CODE, LOAD_AGAIN_AT_MOST, OURS_WITHIN, SAME_CRASH,
        Whose, whose,
    };
    use std::time::{Duration, Instant};

    #[test]
    fn ten_recycles_in_a_row_never_count() {
        let mut crashes = Crashes::new();
        let start = Instant::now();
        for recycle in 0..10u32 {
            let ended = start + Duration::from_secs(20) * recycle;
            for (view, after_ms) in [0u64, 40, 300, 900, 4000].into_iter().enumerate() {
                let reloaded = view >= 2;
                let told = Duration::from_millis(after_ms);
                let mine = whose(Some(told), reloaded, ENDED_CODE);
                assert_eq!(mine, Whose::Recycle);
                if mine == Whose::Crash {
                    let _ = crashes.ended(ended + told);
                }
            }
        }
        assert_eq!(crashes.ended(start + CRASH_WINDOW / 2), Answer::LoadAgain);
    }

    #[test]
    fn before_the_pages_go_back_any_report_is_the_recycle_s() {
        assert_eq!(
            whose(Some(Duration::from_millis(50)), false, -1),
            Whose::Recycle
        );
    }

    #[test]
    fn another_exit_code_after_the_pages_went_back_loads_again_uncounted() {
        assert_eq!(
            whose(Some(Duration::from_secs(5)), true, -1),
            Whose::AfterRecycle
        );
    }

    #[test]
    fn long_after_a_recycle_or_with_none_it_is_a_crash() {
        assert_eq!(whose(None, false, ENDED_CODE), Whose::Crash);
        assert_eq!(whose(Some(OURS_WITHIN), true, ENDED_CODE), Whose::Crash);
    }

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
