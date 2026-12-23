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
//! on purpose: the exact processes it ended, with its exit code, are its
//! own, and so is any page process exiting cleanly while it is under way (a
//! crash never exits cleanly). Any other page process ending is a crash and
//! counts, however soon after a recycle.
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
/// A page process's clean exit. The recycle sends every page to
/// `about:blank` before it ends the old process; Chromium can move the blank
/// pages to a new process and let the old one exit on its own, with this
/// code, and can start and close a page process of its own meanwhile (CI on
/// 5b3b640 and 503050a: a process the recycle never listed exited cleanly
/// as it ran). While a recycle is under way any clean exit is the
/// recycle's; with none under way it is a crash, whatever its code.
pub const CLEAN_CODE: u32 = 0;
/// More crashes than [`LOAD_AGAIN_AT_MOST`] within this, and the app quits.
pub const CRASH_WINDOW: Duration = Duration::from_mins(10);
/// How many crashes in [`CRASH_WINDOW`] the pages load again after.
pub const LOAD_AGAIN_AT_MOST: usize = 3;

/// Whose a report of the page process ending is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// Every page process that exited is one the recycle ended, with its
    /// exit code, or exited cleanly (code 0) while the recycle was under
    /// way. The recycle loads the pages again itself; never counted.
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
/// processes the recycle ended and hasn't seen exit yet (some: a recycle is
/// under way).
#[must_use]
pub fn whose(exited: &[(u32, u32)], recycle_ended: &[u32]) -> Whose {
    let under_way = !recycle_ended.is_empty();
    let recycles = |&(pid, code): &(u32, u32)| {
        (recycle_ended.contains(&pid) && [ENDED_CODE, CLEAN_CODE].contains(&code))
            || (under_way && code == CLEAN_CODE)
    };
    if exited.is_empty() {
        Whose::Repeat
    } else if exited.iter().all(recycles) {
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

/// What one report came to: whose it is, the crash rule's answer if it was
/// judged a crash, and whether it counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Judged {
    pub whose: Whose,
    pub answer: Option<Answer>,
    pub counted: bool,
}

/// Every report of a page process ending, judged in turn.
///
/// Each web view is told of one page process ending once: a second report
/// from a web view already told of the last ending is a new process ending,
/// even when Windows hasn't marked any process ended yet. Without this, a
/// new crash told before Windows marked its process would be taken for the
/// last one again and pass uncounted, crash after crash.
#[derive(Debug, Default)]
pub struct Reports {
    /// The last ending judged, and what was done about it.
    last: Option<(Whose, Option<Answer>)>,
    /// The web views told of the last ending.
    told: Vec<String>,
    crashes: Crashes,
}

impl Reports {
    /// None yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last: None,
            told: Vec::new(),
            crashes: Crashes::new(),
        }
    }

    /// How many crashes are counted within [`CRASH_WINDOW`] of the last.
    #[must_use]
    pub fn counted(&self) -> usize {
        self.crashes.counted()
    }

    /// One report, to the web view `label`, at `now`: `exited`, the page
    /// processes found exited since the last report (process id, exit
    /// code); `running`, every page process held just before, the exited
    /// ones included; `recycle_ended`, the processes the recycle ended and
    /// hasn't seen exit yet.
    pub fn judge(
        &mut self,
        label: &str,
        now: Instant,
        exited: &[(u32, u32)],
        running: &[u32],
        recycle_ended: &[u32],
    ) -> Judged {
        let told_before = self.told.iter().any(|one| one == label);
        let before = self.crashes.total();
        let pids: Vec<u32> = exited.iter().map(|(pid, _)| *pid).collect();
        let judged = match whose(exited, recycle_ended) {
            Whose::Recycle => (Whose::Recycle, None),
            // Told already: its own process ended again, a new crash.
            Whose::Crash if told_before => {
                (Whose::Crash, Some(self.crashes.crashed(now, &[], running)))
            }
            // Counted once, however late Windows marks its processes ended.
            Whose::Crash => (
                Whose::Crash,
                Some(self.crashes.crashed(now, &pids, running)),
            ),
            // The same ending told to another web view, or told before
            // Windows marked its process ended: as decided then. Unless
            // this web view was told of that one already (and no recycle
            // is under way, whose ending may be marked late): then it is a
            // new ending, and it counts. With nothing decided yet, it is
            // the recycle's if one is under way, else it counts.
            Whose::Repeat => match self.last {
                Some(last) if !(told_before && recycle_ended.is_empty()) => last,
                None if !recycle_ended.is_empty() => (Whose::Recycle, None),
                _ => (Whose::Crash, Some(self.crashes.crashed(now, &[], running))),
            },
        };
        let counted = self.crashes.total() != before;
        if counted || judged.0 == Whose::Recycle {
            self.told.clear();
        }
        if !self.told.iter().any(|one| one == label) {
            self.told.push(label.to_owned());
        }
        self.last = Some(judged);
        Judged {
            whose: judged.0,
            answer: judged.1,
            counted,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Act, Answer, CLEAN_CODE, CRASH_WINDOW, Crashes, ENDED_CODE, LOAD_AGAIN_AT_MOST, Reports,
        Whose, act, whose,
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

    /// The CI run on e38f461: the old process left empty by the blanking
    /// exited cleanly before the recycle ended it. Its own. The runs on
    /// 5b3b640 and 503050a: a page process the recycle never listed exited
    /// cleanly as it ran. Its own too; with no recycle under way, or with
    /// a crash code, it is a crash.
    #[test]
    fn a_clean_exit_while_the_recycle_runs_is_the_recycle_s() {
        assert_eq!(whose(&[(1000, CLEAN_CODE)], &[1000]), Whose::Recycle);
        assert_eq!(whose(&[(1001, CLEAN_CODE)], &[1000]), Whose::Recycle);
        assert_eq!(
            whose(&[(1000, ENDED_CODE), (1001, CLEAN_CODE)], &[1000]),
            Whose::Recycle
        );
        assert_eq!(whose(&[(1001, CLEAN_CODE)], &[]), Whose::Crash);
        assert_eq!(
            whose(&[(1001, CLEAN_CODE), (1002, 0xC000_0005)], &[1000]),
            Whose::Crash
        );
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

    const KILLED: u32 = 0xFFFF_FFFF;

    /// The CI run on e38f461 (the `TranslucentTB` job): four crashes, each
    /// killing every page process, told to the dock, the Island and the
    /// popup. Crash 3 reached every web view before Windows marked any
    /// process ended, and passed uncounted, so the fourth didn't quit.
    #[test]
    fn a_new_crash_told_before_windows_marks_it_counts() {
        let mut reports = Reports::new();
        let at = Instant::now();
        let none: &[u32] = &[];
        // Crash 1: nothing marked yet; the first report ever counts.
        let one = [10, 11, 12];
        assert!(reports.judge("dock", at, &[], &one, none).counted);
        assert!(!reports.judge("island", at, &[], &one, none).counted);
        // Crash 2: the dock's report finds crash 1's processes and one of
        // its own; the popup's finds the last one.
        let two = [20, 21, 22];
        let running: Vec<u32> = two.iter().copied().chain([12]).collect();
        let dock = reports.judge("dock", at, &[(20, KILLED), (12, 0)], &running, none);
        assert!(dock.counted);
        assert!(!reports.judge("island", at, &[], &two, none).counted);
        assert!(
            !reports
                .judge("popup", at, &[(22, KILLED)], &two, none)
                .counted
        );
        // Crash 3: no process marked ended by any report. The dock was told
        // of crash 2 already, so its report is a new ending.
        let three = [30, 31, 32];
        let dock = reports.judge("dock", at, &[], &three, none);
        assert!(dock.counted, "crash 3 must count");
        assert_eq!(dock.answer, Some(Answer::LoadAgain));
        assert!(!reports.judge("island", at, &[], &three, none).counted);
        assert!(!reports.judge("popup", at, &[], &three, none).counted);
        // Crash 4: the dock's report finds crash 3's process, marked late.
        let four = [40, 41, 42];
        let running: Vec<u32> = four.iter().copied().chain([30]).collect();
        let dock = reports.judge("dock", at, &[(30, KILLED)], &running, none);
        assert!(dock.counted, "crash 4 must count");
        assert_eq!(dock.answer, Some(Answer::Quit));
        assert_eq!(reports.counted(), 4);
    }

    /// The recycle's ending told before Windows marks it: a web view told
    /// of the last crash isn't counted again while the recycle is under way.
    #[test]
    fn a_recycle_told_early_never_counts() {
        let mut reports = Reports::new();
        let at = Instant::now();
        assert!(reports.judge("dock", at, &[], &[10], &[]).counted);
        let early = reports.judge("dock", at, &[], &[20], &[20]);
        assert!(!early.counted);
        let marked = reports.judge("dock", at, &[(20, ENDED_CODE)], &[20], &[20]);
        assert_eq!((marked.whose, marked.counted), (Whose::Recycle, false));
        // Its new process crashing later counts.
        assert!(reports.judge("dock", at, &[], &[30], &[]).counted);
        assert_eq!(reports.counted(), 2);
    }

    /// The owner's case through the reports: the popup's process crashes;
    /// later the dock's original process ends, uncounted; then three crashes
    /// of every process, the dock told first. The third of those quits, as
    /// the fourth counted.
    #[test]
    fn the_late_end_through_the_reports() {
        let mut reports = Reports::new();
        let start = Instant::now();
        let none: &[u32] = &[];
        assert!(
            reports
                .judge("popup", start, &[(11, KILLED)], &[10, 11], none)
                .counted
        );
        let later = start + Duration::from_mins(5);
        let late = reports.judge("dock", later, &[(10, KILLED)], &[10, 20], none);
        assert!(!late.counted);
        assert_eq!(act(late.answer, false), Act::LoadAgain);
        for (n, pids) in [[30u32, 31], [40, 41], [50, 51]].into_iter().enumerate() {
            let at = later + Duration::from_secs(10) * (u32::try_from(n).unwrap_or(0) + 1);
            let dock = reports.judge("dock", at, &[], &pids, none);
            assert!(dock.counted, "crash {}", n + 2);
            let popup = reports.judge("popup", at, &[], &pids, none);
            assert!(!popup.counted);
            let expected = if n < 2 {
                Answer::LoadAgain
            } else {
                Answer::Quit
            };
            assert_eq!(dock.answer, Some(expected), "crash {}", n + 2);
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

    /// A report: the web view told, the processes found exited (id, exit
    /// code), the page processes held just before, the recycle's.
    type Report = (
        &'static str,
        &'static [(u32, u32)],
        &'static [u32],
        &'static [u32],
    );

    /// One row of the rules table: the reports before, the report, and what
    /// it is judged: whose, and whether it counts.
    struct Row {
        n: u8,
        before: &'static [Report],
        report: Report,
        whose: Whose,
        counted: bool,
    }

    const CRASH: u32 = 0xC000_0005;
    /// A crash told to the dock: process 10 ended, 11 running.
    const FIRST: Report = ("dock", &[(10, CRASH)], &[10, 11], &[]);

    /// Rows 1 to 13, 16 and 17 of the rules table in docs/architecture.md
    /// ("Crash rules"), in order.
    const ROWS: [Row; 15] = [
        // 1: the recycle's process, with its exit code.
        Row {
            n: 1,
            before: &[],
            report: ("dock", &[(10, ENDED_CODE)], &[10], &[10]),
            whose: Whose::Recycle,
            counted: false,
        },
        // 2: the recycle's process, exiting cleanly.
        Row {
            n: 2,
            before: &[],
            report: ("dock", &[(10, CLEAN_CODE)], &[10], &[10]),
            whose: Whose::Recycle,
            counted: false,
        },
        // 3: the recycle's process, with another code.
        Row {
            n: 3,
            before: &[],
            report: ("dock", &[(10, CRASH)], &[10], &[10]),
            whose: Whose::Crash,
            counted: true,
        },
        // 4: the recycle's process and another together.
        Row {
            n: 4,
            before: &[],
            report: ("dock", &[(10, ENDED_CODE), (11, CRASH)], &[10, 11], &[10]),
            whose: Whose::Crash,
            counted: true,
        },
        // 5: another process, a recycle under way.
        Row {
            n: 5,
            before: &[],
            report: ("dock", &[(11, CRASH)], &[10, 11], &[10]),
            whose: Whose::Crash,
            counted: true,
        },
        // 6: a process started after the last counted crash.
        Row {
            n: 6,
            before: &[FIRST],
            report: ("popup", &[(20, CRASH)], &[11, 20], &[]),
            whose: Whose::Crash,
            counted: true,
        },
        // 7: only processes running at the last counted crash, to a web view not told of it.
        Row {
            n: 7,
            before: &[FIRST],
            report: ("popup", &[(11, CRASH)], &[11, 20], &[]),
            whose: Whose::Crash,
            counted: false,
        },
        // 8: nothing new, to a web view not told of the last ending.
        Row {
            n: 8,
            before: &[FIRST],
            report: ("island", &[], &[10, 11], &[]),
            whose: Whose::Crash,
            counted: false,
        },
        // 9: nothing new, to a web view told already, no recycle.
        Row {
            n: 9,
            before: &[FIRST],
            report: ("dock", &[], &[20], &[]),
            whose: Whose::Crash,
            counted: true,
        },
        // 10: nothing new, to a web view told already, a recycle under way.
        Row {
            n: 10,
            before: &[FIRST],
            report: ("dock", &[], &[20], &[20]),
            whose: Whose::Crash,
            counted: false,
        },
        // 11: nothing new, nothing decided yet, no recycle.
        Row {
            n: 11,
            before: &[],
            report: ("dock", &[], &[10], &[]),
            whose: Whose::Crash,
            counted: true,
        },
        // 12: nothing new, nothing decided yet, a recycle under way.
        Row {
            n: 12,
            before: &[],
            report: ("dock", &[], &[10], &[10]),
            whose: Whose::Recycle,
            counted: false,
        },
        // 13: a process, to a web view told already, though it ran at the last crash.
        Row {
            n: 13,
            before: &[FIRST],
            report: ("dock", &[(11, CRASH)], &[11, 20], &[]),
            whose: Whose::Crash,
            counted: true,
        },
        // 16: another process exiting cleanly, a recycle under way.
        Row {
            n: 16,
            before: &[],
            report: ("dock", &[(11, CLEAN_CODE)], &[10, 11], &[10]),
            whose: Whose::Recycle,
            counted: false,
        },
        // 17: a process exiting cleanly, no recycle.
        Row {
            n: 17,
            before: &[],
            report: ("dock", &[(11, CLEAN_CODE)], &[11], &[]),
            whose: Whose::Crash,
            counted: true,
        },
    ];

    /// One case per row of the rules table, played through the reports as
    /// the app does. In every row a page that isn't the recycle's blank
    /// loads again, and the recycle's blank is left to the recycle.
    #[test]
    fn every_row_of_the_rules_table() {
        let at = Instant::now();
        let later = at + Duration::from_hours(3);
        for row in &ROWS {
            let mut reports = Reports::new();
            for (label, exited, running, ended) in row.before {
                let _ = reports.judge(label, at, exited, running, ended);
            }
            let (label, exited, running, ended) = row.report;
            let judged = reports.judge(label, later, exited, running, ended);
            let n = row.n;
            assert_eq!(
                (judged.whose, judged.counted),
                (row.whose, row.counted),
                "row {n}"
            );
            assert_eq!(
                act(judged.answer, false),
                Act::LoadAgain,
                "row {n}, a page shown"
            );
            assert_eq!(
                act(judged.answer, true),
                Act::LeftToRecycle,
                "row {n}, the recycle's blank"
            );
        }
    }

    /// Rows 14 and 15: more than three counted crashes within the window
    /// quit (the app's exit puts the taskbar back); older ones are
    /// forgotten.
    #[test]
    fn rows_fourteen_and_fifteen_quit_within_the_window() {
        let at = Instant::now();
        let mut reports = Reports::new();
        for n in 0..3 {
            let judged = reports.judge("dock", at, &[(10 + n, 0xC000_0005)], &[10 + n], &[]);
            assert_eq!(act(judged.answer, false), Act::LoadAgain);
        }
        let fourth = reports.judge("dock", at, &[(20, 0xC000_0005)], &[20], &[]);
        assert_eq!(act(fourth.answer, false), Act::Quit);
        assert_eq!(act(fourth.answer, true), Act::Quit);
        let mut reports = Reports::new();
        for n in 0..3 {
            let _ = reports.judge("dock", at, &[(10 + n, 0xC000_0005)], &[10 + n], &[]);
        }
        let past = at + CRASH_WINDOW + Duration::from_secs(1);
        let fourth = reports.judge("dock", past, &[(20, 0xC000_0005)], &[20], &[]);
        assert_eq!(act(fourth.answer, false), Act::LoadAgain);
    }
}
