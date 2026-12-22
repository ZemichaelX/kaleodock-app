//! What the app does when WebView2's page process ends (docs/architecture.md,
//! Memory).
//!
//! Every page shares one renderer process, so one crash takes every page
//! with it: WebView2 tells each web view, one after another. The pages load
//! again in a new process. If that keeps happening, the app quits instead,
//! so a dock that can't stay drawn never leaves the user without a taskbar:
//! quitting puts the Windows taskbar back.
//!
//! WebView2's report doesn't say which process ended, so the app holds a
//! handle on every page process and, on each report, looks which of them
//! exited and with what code ([`whose`]). The recycle ends the page process
//! on purpose: only the exact processes it ended, with its exit code, are
//! its own. Any other page process ending is a crash and counts, however
//! soon after a recycle.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The exit code the recycle ends the old page process with: Chromium's
/// "killed", so WebView2 reports it as ended, not crashed.
pub const ENDED_CODE: u32 = 1;
/// More crashes than [`LOAD_AGAIN_AT_MOST`] within this, and the app quits.
pub const CRASH_WINDOW: Duration = Duration::from_mins(10);
/// How many crashes in [`CRASH_WINDOW`] the pages load again after.
pub const LOAD_AGAIN_AT_MOST: usize = 3;

/// Whose a report of the page process ending is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// Every page process that exited is one the recycle ended, with its
    /// exit code. The recycle loads the pages again itself; never counted.
    Recycle,
    /// A page process exited that the recycle didn't end, or with another
    /// exit code: a crash. The pages load again and it counts.
    Crash,
    /// No page process exited since the last report: the same ending, told
    /// to another web view.
    Repeat,
}

/// Whose a report is: `exited`, the page processes found exited since the
/// last report (process id, exit code); `recycle_ended`, the ids of the
/// processes the recycle ended and hasn't seen exit yet.
#[must_use]
pub fn whose(exited: &[(u32, u32)], recycle_ended: &[u32]) -> Whose {
    if exited.is_empty() {
        Whose::Repeat
    } else if exited
        .iter()
        .all(|(pid, code)| *code == ENDED_CODE && recycle_ended.contains(pid))
    {
        Whose::Recycle
    } else {
        Whose::Crash
    }
}

/// What to do about one crash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Load the pages again (a new process starts for them).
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

    /// One crash ([`Whose::Crash`]) at `now`.
    pub fn crashed(&mut self, now: Instant) -> Answer {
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
    use super::{Answer, CRASH_WINDOW, Crashes, ENDED_CODE, LOAD_AGAIN_AT_MOST, Whose, whose};
    use std::time::{Duration, Instant};

    /// Plays reports through the rule as the app does: a crash counts.
    fn counted(
        crashes: &mut Crashes,
        at: Instant,
        exited: &[(u32, u32)],
        ended: &[u32],
    ) -> Option<Answer> {
        (whose(exited, ended) == Whose::Crash).then(|| crashes.crashed(at))
    }

    #[test]
    fn ten_recycles_in_a_row_never_count() {
        let mut crashes = Crashes::new();
        let start = Instant::now();
        for recycle in 0..10u32 {
            let pid = 1000 + recycle;
            let at = start + Duration::from_secs(20) * recycle;
            assert_eq!(whose(&[(pid, ENDED_CODE)], &[pid]), Whose::Recycle);
            assert_eq!(
                counted(&mut crashes, at, &[(pid, ENDED_CODE)], &[pid]),
                None
            );
            // The same ending, told to the other web views.
            assert_eq!(whose(&[], &[]), Whose::Repeat);
        }
        assert_eq!(crashes.crashed(start + CRASH_WINDOW / 2), Answer::LoadAgain);
    }

    #[test]
    fn a_crash_of_another_page_process_soon_after_a_recycle_counts() {
        let mut crashes = Crashes::new();
        let start = Instant::now();
        // The recycle ends 1000; its new page process 1001 crashes 5 s on.
        assert_eq!(
            counted(&mut crashes, start, &[(1000, ENDED_CODE)], &[1000]),
            None
        );
        let crash = [(1001, 0xC000_0005)];
        assert_eq!(whose(&crash, &[]), Whose::Crash);
        let five_on = start + Duration::from_secs(5);
        assert_eq!(
            counted(&mut crashes, five_on, &crash, &[]),
            Some(Answer::LoadAgain)
        );
        // It counted: three more within the window, and the app quits.
        let mut at = five_on;
        for pid in 1002..1004 {
            at += Duration::from_secs(5);
            assert_eq!(
                counted(&mut crashes, at, &[(pid, 0xC000_0005)], &[]),
                Some(Answer::LoadAgain)
            );
        }
        at += Duration::from_secs(5);
        assert_eq!(
            counted(&mut crashes, at, &[(1004, 0xC000_0005)], &[]),
            Some(Answer::Quit)
        );
    }

    #[test]
    fn a_process_the_recycle_ended_with_another_exit_code_is_a_crash() {
        assert_eq!(whose(&[(1000, 0xC000_0005)], &[1000]), Whose::Crash);
    }

    #[test]
    fn the_recycle_s_process_and_another_exiting_together_is_a_crash() {
        assert_eq!(
            whose(&[(1000, ENDED_CODE), (1001, ENDED_CODE)], &[1000]),
            Whose::Crash
        );
    }

    #[test]
    fn crashes_older_than_the_window_are_forgotten() {
        let mut crashes = Crashes::new();
        let start = Instant::now();
        for n in 0..u32::try_from(LOAD_AGAIN_AT_MOST).unwrap_or(0) {
            assert_eq!(
                crashes.crashed(start + Duration::from_secs(1) * n),
                Answer::LoadAgain
            );
        }
        assert_eq!(
            crashes.crashed(start + CRASH_WINDOW + Duration::from_secs(5)),
            Answer::LoadAgain
        );
    }
}
