//! What the app does when WebView2's page process ends (docs/architecture.md,
//! Memory).
//!
//! A page process can hold several pages, and one crash can end several
//! page processes: WebView2 tells each web view whose page went, one after
//! another. The pages load again in new processes. If that keeps happening,
//! the app quits instead, so a dock that can't stay drawn never leaves the
//! user without a taskbar: quitting puts the Windows taskbar back.
//!
//! WebView2's report doesn't say which process ended, so the app holds a
//! handle on every page process and, on each report, looks which of them
//! exited and with what code ([`whose`]). The recycle ends the page process
//! on purpose: only the exact processes it ended, with its exit code, are
//! its own. Any other page process ending is a crash and counts, however
//! soon after a recycle.
//!
//! A crash is counted once, however many web views are told of it and
//! however many page processes it ends: Windows can mark a process ended
//! only after the first web view has been told, so the next report finds
//! it then. A page process that was already running when a crash was
//! counted ends as part of that crash ([`Crashes::crashed`]); a process
//! started after it (the pages loaded again) counts anew. No time window
//! decides this, only which processes were running.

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

/// What a web view whose page process ended does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Load its page again.
    LoadAgain,
    /// Quit, which puts the taskbar back.
    Quit,
    /// Nothing yet: the page is the recycle's blank, and the recycle loads
    /// it again itself.
    LeftToRecycle,
}

/// What to do for one report, whatever it was judged and whether or not it
/// counted: `answer`, the crash rule's answer if it was judged a crash;
/// `blank`, whether the page is the recycle's blank. Counting may pass a
/// crash over; loading the page again never does. Only a quit or the
/// recycle's own reload stands in for it.
#[must_use]
pub fn act(answer: Option<Answer>, blank: bool) -> Act {
    match answer {
        Some(Answer::Quit) => Act::Quit,
        _ if blank => Act::LeftToRecycle,
        _ => Act::LoadAgain,
    }
}

/// The crashes counted lately.
#[derive(Debug, Default)]
pub struct Crashes {
    at: VecDeque<Instant>,
    /// The page processes running when the last crash was counted, and
    /// what was done about it.
    last: Option<(Vec<u32>, Answer)>,
    /// Every crash counted since the start.
    total: u64,
}

impl Crashes {
    /// None counted yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            at: VecDeque::new(),
            last: None,
            total: 0,
        }
    }

    /// How many crashes are counted within [`CRASH_WINDOW`] of the last.
    #[must_use]
    pub fn counted(&self) -> usize {
        self.at.len()
    }

    /// Every crash counted since the start.
    #[must_use]
    pub const fn total(&self) -> u64 {
        self.total
    }

    /// A crash ([`Whose::Crash`]) at `now`: `exited`, the page processes
    /// found exited (none if the ending was told before Windows marked any
    /// process ended); `running`, every page process held just before, the
    /// exited ones included. If every exited process was already running
    /// when the last crash was counted, it is that crash, seen late: not
    /// counted again, and answered as then.
    pub fn crashed(&mut self, now: Instant, exited: &[u32], running: &[u32]) -> Answer {
        if let Some((alongside, answer)) = &self.last
            && !exited.is_empty()
            && exited.iter().all(|pid| alongside.contains(pid))
        {
            return *answer;
        }
        while self
            .at
            .front()
            .is_some_and(|&first| now.saturating_duration_since(first) >= CRASH_WINDOW)
        {
            self.at.pop_front();
        }
        self.at.push_back(now);
        self.total += 1;
        let answer = if self.at.len() > LOAD_AGAIN_AT_MOST {
            Answer::Quit
        } else {
            Answer::LoadAgain
        };
        let mut alongside = running.to_vec();
        alongside.extend(exited.iter().filter(|pid| !running.contains(pid)));
        self.last = Some((alongside, answer));
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Act, Answer, CRASH_WINDOW, Crashes, ENDED_CODE, LOAD_AGAIN_AT_MOST, Whose, act, whose,
    };
    use std::time::{Duration, Instant};

    /// Plays reports through the rule as the app does: a crash counts,
    /// with every process in `exited` taken as running just before.
    fn counted(
        crashes: &mut Crashes,
        at: Instant,
        exited: &[(u32, u32)],
        ended: &[u32],
    ) -> Option<Answer> {
        let pids: Vec<u32> = exited.iter().map(|(pid, _)| *pid).collect();
        (whose(exited, ended) == Whose::Crash).then(|| crashes.crashed(at, &pids, &pids))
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
        assert_eq!(
            crashes.crashed(start + CRASH_WINDOW / 2, &[], &[]),
            Answer::LoadAgain
        );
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
                crashes.crashed(start + Duration::from_secs(1) * n, &[n], &[n]),
                Answer::LoadAgain
            );
        }
        assert_eq!(
            crashes.crashed(start + CRASH_WINDOW + Duration::from_secs(5), &[99], &[99]),
            Answer::LoadAgain
        );
    }

    /// One crash ending three page processes (dock, Island, popup), each
    /// marked ended by Windows only by the next report: counted once.
    #[test]
    fn one_crash_seen_late_by_other_web_views_counts_once() {
        let mut crashes = Crashes::new();
        let at = Instant::now();
        let running = [10, 11, 12];
        // The first report: Windows hasn't marked any process ended yet.
        assert_eq!(crashes.crashed(at, &[], &running), Answer::LoadAgain);
        // The next reports find them ended, one by one.
        assert_eq!(crashes.crashed(at, &[10, 11], &running), Answer::LoadAgain);
        assert_eq!(crashes.crashed(at, &[12], &[12]), Answer::LoadAgain);
        assert_eq!(crashes.at.len(), 1);
    }

    /// The CI test: four crashes, each killing every page process, each
    /// told to three web views with stragglers. The app quits on the
    /// fourth, never before.
    #[test]
    fn four_crashes_told_to_three_web_views_quit_on_the_fourth() {
        let mut crashes = Crashes::new();
        let start = Instant::now();
        for round in 0..4u32 {
            let at = start + Duration::from_secs(5) * round;
            // The pages loaded again in new processes after each crash.
            let running = [
                100 * (round + 1),
                100 * (round + 1) + 1,
                100 * (round + 1) + 2,
            ];
            // The dock's report finds one process ended; the Island's finds
            // none (told as the dock's, by the caller); the popup's finds
            // the last one, marked ended late.
            let first = crashes.crashed(at, &running[..1], &running);
            let third = crashes.crashed(at, &running[2..], &running[2..]);
            let expected = if round < 3 {
                Answer::LoadAgain
            } else {
                Answer::Quit
            };
            assert_eq!((first, third), (expected, expected), "crash {}", round + 1);
        }
    }

    /// A page process started after a counted crash (the pages loaded
    /// again) crashing is a new crash.
    #[test]
    fn a_process_started_after_a_crash_crashing_counts() {
        let mut crashes = Crashes::new();
        let at = Instant::now();
        assert_eq!(crashes.crashed(at, &[10], &[10, 11]), Answer::LoadAgain);
        assert_eq!(crashes.crashed(at, &[20], &[11, 20]), Answer::LoadAgain);
        assert_eq!(crashes.at.len(), 2);
        // 11 was running at the first crash and alongside the second: it
        // ends as part of the second.
        assert_eq!(crashes.crashed(at, &[11], &[11]), Answer::LoadAgain);
        assert_eq!(crashes.at.len(), 2);
    }

    /// The owner's case: the popup's page process crashes; later the
    /// dock's original page process, running all along, ends on its own.
    /// Not counted, but its page loads again, and the app doesn't quit.
    #[test]
    fn a_process_from_before_a_crash_ending_later_loads_again_uncounted() {
        let (dock, popup) = (10, 11);
        // Hours later: loads again, and the count doesn't move.
        let mut crashes = Crashes::new();
        let start = Instant::now();
        let first = crashes.crashed(start, &[popup], &[dock, popup]);
        assert_eq!(act(Some(first), false), Act::LoadAgain);
        let then = crashes.crashed(start + Duration::from_hours(3), &[dock], &[dock, 20]);
        assert_eq!(act(Some(then), false), Act::LoadAgain);
        assert_eq!(crashes.total(), 1);

        // Five minutes later, inside the window: three more crashes of new
        // processes, and only the third of them quits. Had the late end
        // counted, the second would.
        let mut crashes = Crashes::new();
        let _ = crashes.crashed(start, &[popup], &[dock, popup]);
        let later = start + Duration::from_mins(5);
        let then = crashes.crashed(later, &[dock], &[dock, 20]);
        assert_eq!(act(Some(then), false), Act::LoadAgain);
        for (n, pid) in [30u32, 31, 32].into_iter().enumerate() {
            let at = later + Duration::from_secs(10) * (u32::try_from(n).unwrap_or(0) + 1);
            let answer = crashes.crashed(at, &[pid], &[pid]);
            let expected = if n < 2 {
                Answer::LoadAgain
            } else {
                Answer::Quit
            };
            assert_eq!(answer, expected, "crash {}", n + 2);
        }
    }

    /// Every way a report can go: the page loads again unless the app
    /// quits or the page is the recycle's blank.
    #[test]
    fn loading_again_is_never_skipped() {
        for answer in [None, Some(Answer::LoadAgain), Some(Answer::Quit)] {
            for blank in [false, true] {
                let expected = match (answer, blank) {
                    (Some(Answer::Quit), _) => Act::Quit,
                    (_, true) => Act::LeftToRecycle,
                    _ => Act::LoadAgain,
                };
                assert_eq!(act(answer, blank), expected, "{answer:?}, blank {blank}");
            }
        }
    }
}
