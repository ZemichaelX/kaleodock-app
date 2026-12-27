//! The one record of the windows the dock shows, and what a click on an
//! app does. Pure logic, unit-tested on any OS; `win::apps` feeds it
//! Windows' events and reads Windows again when a click lands.
//!
//! The rules are the Windows 11 taskbar's (`docs/dock-behaviour.md`):
//!
//! - Each event changes the record the moment it arrives: a window shown,
//!   hidden, cloaked, destroyed, minimised, restored, retitled, brought to
//!   the front or flashing.
//! - A click never trusts the record alone. The caller reads Windows again
//!   (the window in front, which windows are minimised) and [`Tracker::live`]
//!   merges that with what the dock has just asked Windows to do and the
//!   app has not done yet, so quick clicks each see the last one's effect.

use std::time::{Duration, Instant};

use crate::apps::Identity;

/// How long a minimise or restore the dock asked for counts as done before
/// Windows confirms it. Apps answer in milliseconds; one that doesn't is
/// hung, and after this the dock believes Windows again.
pub const EXPECT_FOR: Duration = Duration::from_secs(1);

/// A window as Windows describes it now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub id: u64,
    pub identity: Identity,
    pub title: String,
    pub minimized: bool,
}

/// A window the dock shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tracked {
    pub id: u64,
    pub identity: Identity,
    pub title: String,
    pub minimized: bool,
    /// It flashed while not in front, and hasn't been in front since.
    pub attention: bool,
    /// When it was last in front (a counter; 0 = never seen in front).
    pub used: u64,
}

/// What has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Front {
    /// Nothing (the desktop being switched, a locked screen).
    Nothing,
    /// Another program's window, taken to its root owner. It may not be one
    /// the dock shows (the desktop, a tool window).
    Window(u64),
    /// One of the dock's own windows (its shortcut, an open menu).
    Dock,
}

/// Whether `window` is in front, as a person would say it: it has the
/// keyboard (a dialog of its own counts as it) and it is not minimised.
///
/// Windows saying yes to the ask is not that. For the window of a program
/// that runs as administrator it says yes and does nothing: a click on
/// Task Manager's icon was logged as "brought to the front" while the
/// window stayed where it was (KD-337).
#[must_use]
pub fn came_forward(front: Front, window: u64, minimised: bool) -> bool {
    front == Front::Window(window) && !minimised
}

/// Whether the keyboard, on its way back to `window`, stays where it is now:
/// another program's window came forward meanwhile, or Settings or the
/// license window did (`work_window`), and `window` would cover it.
#[must_use]
pub fn gives_way(front: Front, window: u64, work_window: bool) -> bool {
    match front {
        Front::Window(other) => other != window,
        Front::Dock => work_window,
        Front::Nothing => false,
    }
}

/// What the dock asked Windows to do to a window, not confirmed yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Expect {
    window: u64,
    minimized: bool,
    front: bool,
    until: Instant,
}

/// A window's state read from Windows at click time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Probe {
    pub id: u64,
    /// `None`: the window is gone.
    pub minimized: Option<bool>,
}

/// The state a click decides from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Live {
    /// The app's windows that still exist, oldest first, and whether each
    /// is minimised.
    pub windows: Vec<(u64, bool)>,
    /// The window in front, if it is one of these and not minimised.
    pub front: Option<u64>,
    /// Of these, the one most recently in front.
    pub last_used: Option<u64>,
}

/// Where the record and Windows disagreed at click time (logged; Windows
/// wins).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drift {
    Front {
        tracked: Front,
        live: Front,
    },
    Minimized {
        window: u64,
        tracked: bool,
        live: bool,
    },
    Gone(u64),
}

/// How many windows without a button on the taskbar are remembered as used.
const OTHERS: usize = 16;

#[derive(Debug, Default)]
pub struct Tracker {
    /// Oldest first.
    windows: Vec<Tracked>,
    /// Those that were in front and have no button on the taskbar, and when,
    /// as [`Tracked::used`]: the switcher lists some of them (KD-458).
    others: Vec<(u64, u64)>,
    front: Option<Front>,
    /// The last window of another program that had the keyboard: where the
    /// keyboard goes back to from the dock.
    last_window: Option<u64>,
    /// Settings or the license window, while it is the last window that had
    /// the keyboard: a person works in them as in an app's, so the keyboard
    /// goes back there and not to the app behind it.
    own_window: Option<u64>,
    clock: u64,
    expected: Vec<Expect>,
}

impl Tracker {
    #[must_use]
    pub fn windows(&self) -> &[Tracked] {
        &self.windows
    }

    #[must_use]
    pub fn front(&self) -> Front {
        self.front.unwrap_or(Front::Nothing)
    }

    fn find(&self, id: u64) -> Option<&Tracked> {
        self.windows.iter().find(|window| window.id == id)
    }

    fn find_mut(&mut self, id: u64) -> Option<&mut Tracked> {
        self.windows.iter_mut().find(|window| window.id == id)
    }

    /// The window the dock shows as in front: the one with the keyboard, or
    /// while the dock has it, the one it goes back to. Never a minimised one.
    #[must_use]
    pub fn shown_front(&self) -> Option<u64> {
        let id = match self.front() {
            Front::Window(id) => id,
            Front::Dock => self.last_window?,
            Front::Nothing => return None,
        };
        self.find(id)
            .filter(|window| !window.minimized)
            .map(|window| window.id)
    }

    /// Where the keyboard goes when the dock gives it back. `there` says
    /// whether a window can take it: one of ours that was closed or
    /// minimised can't, and the app's window gets it.
    #[must_use]
    pub fn returns_to(&self, there: impl Fn(u64) -> bool) -> Option<u64> {
        [self.own_window, self.last_window]
            .into_iter()
            .flatten()
            .find(|window| there(*window))
    }

    /// Settings or the license window has the keyboard now. The rest of the
    /// record sees the dock ([`Front::Dock`]), as before.
    pub fn own_window_in_front(&mut self, id: u64) {
        self.own_window = Some(id);
    }

    /// A window was shown or changed. Returns whether anything changed.
    pub fn upsert(&mut self, seen: Seen) -> bool {
        if let Some(known) = self.find_mut(seen.id) {
            let changed = known.identity != seen.identity
                || known.title != seen.title
                || known.minimized != seen.minimized;
            known.identity = seen.identity;
            known.title = seen.title;
            known.minimized = seen.minimized;
            return changed;
        }
        self.others.retain(|(other, _)| *other != seen.id);
        let used = if self.front == Some(Front::Window(seen.id)) {
            self.tick()
        } else {
            0
        };
        self.windows.push(Tracked {
            id: seen.id,
            identity: seen.identity,
            title: seen.title,
            minimized: seen.minimized,
            attention: false,
            used,
        });
        true
    }

    /// A window went away (destroyed, hidden, cloaked, or no longer one the
    /// taskbar shows).
    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.windows.len();
        self.windows.retain(|window| window.id != id);
        self.expected.retain(|expect| expect.window != id);
        self.windows.len() != before
    }

    /// The whole list, read from Windows (at start, after Explorer restarts,
    /// after sleep). Known windows keep their place; new ones go last in the
    /// order given.
    pub fn reconcile(&mut self, found: Vec<Seen>) -> bool {
        let before = self.windows.clone();
        self.windows
            .retain(|known| found.iter().any(|seen| seen.id == known.id));
        for seen in found {
            self.upsert(seen);
        }
        self.windows != before
    }

    /// Minimise started (`true`) or restore started (`false`).
    pub fn set_minimized(&mut self, id: u64, minimized: bool) -> bool {
        let Some(window) = self.find_mut(id) else {
            return false;
        };
        let changed = window.minimized != minimized;
        window.minimized = minimized;
        changed
    }

    /// Something else has the keyboard now. Returns whether anything the
    /// dock shows may have changed.
    pub fn set_front(&mut self, front: Front) -> bool {
        let mut changed = self.front != Some(front);
        self.front = Some(front);
        if let Front::Window(id) = front {
            self.last_window = Some(id);
            self.own_window = None;
            let used = self.tick();
            self.others.retain(|(other, _)| *other != id);
            if let Some(window) = self.find_mut(id) {
                window.used = used;
                changed |= std::mem::take(&mut window.attention);
            } else {
                if self.others.len() == OTHERS {
                    self.others.remove(0);
                }
                self.others.push((id, used));
            }
        }
        changed
    }

    /// A window flashed. It wants attention unless it has the keyboard.
    pub fn flash(&mut self, id: u64) -> bool {
        if self.front == Some(Front::Window(id)) {
            return false;
        }
        match self.find_mut(id) {
            Some(window) if !window.attention => {
                window.attention = true;
                true
            }
            _ => false,
        }
    }

    /// What has the keyboard, read again a moment after a flash: a flash
    /// that came while the keyboard was moving can be read against the
    /// window it left. The window in front never wants attention.
    pub fn settle_attention(&mut self, front: Front) -> bool {
        let Front::Window(id) = front else {
            return false;
        };
        self.find_mut(id)
            .is_some_and(|window| std::mem::take(&mut window.attention))
    }

    /// How often a window came to the front so far: [`Self::last_used`] is
    /// as it was while this stays the same.
    #[must_use]
    pub fn uses(&self) -> u64 {
        self.clock
    }

    /// The windows that have been in front since the dock started, the one
    /// used last first, with those that have no button on the taskbar.
    #[must_use]
    pub fn last_used(&self) -> Vec<u64> {
        let tracked = self.windows.iter().map(|window| (window.id, window.used));
        let mut used: Vec<(u64, u64)> = tracked
            .chain(self.others.iter().copied())
            .filter(|(_, used)| *used > 0)
            .collect();
        used.sort_by_key(|(_, used)| std::cmp::Reverse(*used));
        used.into_iter().map(|(id, _)| id).collect()
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// The dock asked Windows to minimise `window`, or to bring it to the
    /// front (restoring it). Until Windows confirms it or [`EXPECT_FOR`]
    /// passes, clicks treat it as done.
    pub fn expect(&mut self, window: u64, minimized: bool, now: Instant) {
        self.expected.retain(|expect| expect.window != window);
        self.expected.push(Expect {
            window,
            minimized,
            front: !minimized,
            until: now + EXPECT_FOR,
        });
    }

    /// Whether `window` is waiting on something the dock asked for.
    #[must_use]
    pub fn is_expected(&self, window: u64, now: Instant) -> bool {
        self.expected
            .iter()
            .any(|expect| expect.window == window && expect.until > now)
    }

    /// Merges Windows' state at click time (`front`, `probes`: the app's
    /// windows, oldest first) with what the dock is still waiting for.
    /// Corrects the record where it was wrong and says where.
    pub fn live(&mut self, front: Front, probes: &[Probe], now: Instant) -> (Live, Vec<Drift>) {
        let mut drift = Vec::new();
        if self.front() != front {
            drift.push(Drift::Front {
                tracked: self.front(),
                live: front,
            });
            self.set_front(front);
        }
        self.expected.retain(|expect| expect.until > now);
        let mut front_id = match front {
            Front::Window(id) => Some(id),
            Front::Dock | Front::Nothing => None,
        };
        let mut windows = Vec::new();
        for probe in probes {
            let Some(minimized) = probe.minimized else {
                drift.push(Drift::Gone(probe.id));
                self.remove(probe.id);
                continue;
            };
            if let Some(tracked) = self.find(probe.id).map(|window| window.minimized)
                && tracked != minimized
            {
                drift.push(Drift::Minimized {
                    window: probe.id,
                    tracked,
                    live: minimized,
                });
                self.set_minimized(probe.id, minimized);
            }
            let mut minimized = minimized;
            if let Some(at) = self
                .expected
                .iter()
                .position(|expect| expect.window == probe.id)
            {
                let expect = self.expected[at];
                let is_front = front_id == Some(probe.id);
                if expect.minimized == minimized && expect.front == is_front {
                    // Windows has caught up.
                    self.expected.remove(at);
                } else {
                    minimized = expect.minimized;
                    if expect.front {
                        front_id = Some(probe.id);
                    } else if is_front {
                        front_id = None;
                    }
                }
            }
            windows.push((probe.id, minimized));
        }
        let front = front_id.filter(|id| {
            windows
                .iter()
                .any(|&(window, minimized)| window == *id && !minimized)
        });
        let last_used = windows
            .iter()
            .filter_map(|&(id, _)| self.find(id).map(|window| (window.used, id)))
            .max()
            .map(|(_, id)| id)
            .or_else(|| windows.last().map(|&(id, _)| id));
        (
            Live {
                windows,
                front,
                last_used,
            },
            drift,
        )
    }
}

/// The keys held during a click, and what the dock showed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Independent keys.
pub struct ClickInput {
    pub ctrl: bool,
    pub shift: bool,
    /// The middle button.
    pub middle: bool,
    /// The app showed open windows when it was clicked.
    pub seen_running: bool,
}

/// What a click on an app does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Start the app: `another` copy beside the open ones (Shift+click,
    /// middle click), `elevated` as administrator (Ctrl+Shift+click).
    Launch { another: bool, elevated: bool },
    /// Bring this window to the front, restoring it if minimised.
    Focus(u64),
    /// Its only window is in front: minimise it.
    Minimize(u64),
    /// Several windows: show the window previews.
    Previews,
    /// Nothing to do, and why.
    Nothing(&'static str),
}

/// Decides what a click does, from the live state (see `Tracker::live`).
#[must_use]
pub fn decide(live: &Live, input: ClickInput) -> Decision {
    if input.shift || input.middle {
        return Decision::Launch {
            another: !live.windows.is_empty(),
            elevated: input.shift && input.ctrl,
        };
    }
    let Some(&(first, _)) = live.windows.first() else {
        return if input.seen_running {
            Decision::Nothing("its windows closed before the click landed")
        } else {
            Decision::Launch {
                another: false,
                elevated: false,
            }
        };
    };
    if live.windows.len() == 1 {
        return if live.front == Some(first) {
            Decision::Minimize(first)
        } else {
            Decision::Focus(first)
        };
    }
    if !input.ctrl {
        return Decision::Previews;
    }
    // Ctrl+click steps through the windows: the next after the one in
    // front, else the one used last.
    match live.front {
        Some(front) => {
            let at = live
                .windows
                .iter()
                .position(|&(id, _)| id == front)
                .unwrap_or_default();
            let next = live.windows.get(at + 1).map_or(first, |&(id, _)| id);
            Decision::Focus(next)
        }
        None => Decision::Focus(live.last_used.unwrap_or(first)),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_window_came_forward_only_when_it_has_the_keyboard_and_is_not_minimised() {
        use super::{Front, came_forward};
        assert!(came_forward(Front::Window(7), 7, false));
        // Windows said yes and left it minimised (KD-337).
        assert!(!came_forward(Front::Window(7), 7, true));
        // Another window, the dock itself or nothing has the keyboard.
        assert!(!came_forward(Front::Window(8), 7, false));
        assert!(!came_forward(Front::Dock, 7, false));
        assert!(!came_forward(Front::Nothing, 7, false));
    }

    use super::*;

    #[test]
    fn the_keyboard_on_its_way_back_covers_no_window_that_came_forward() {
        assert!(gives_way(Front::Window(8), 7, false));
        assert!(gives_way(Front::Dock, 7, true), "Settings came forward");
        // The dock still has it, as over an administrator's window: go on.
        assert!(!gives_way(Front::Dock, 7, false));
        assert!(!gives_way(Front::Nothing, 7, false));
        assert!(!gives_way(Front::Window(7), 7, false));
    }

    fn seen(id: u64) -> Seen {
        Seen {
            id,
            identity: Identity::default(),
            title: format!("window {id}"),
            minimized: false,
        }
    }

    fn probes(windows: &[(u64, bool)]) -> Vec<Probe> {
        windows
            .iter()
            .map(|&(id, minimized)| Probe {
                id,
                minimized: Some(minimized),
            })
            .collect()
    }

    fn plain() -> ClickInput {
        ClickInput {
            seen_running: true,
            ..ClickInput::default()
        }
    }

    #[test]
    fn one_window_toggles_between_front_and_minimised() {
        let mut tracker = Tracker::default();
        tracker.upsert(seen(1));
        let now = Instant::now();
        let (live, _) = tracker.live(Front::Window(1), &probes(&[(1, false)]), now);
        assert_eq!(decide(&live, plain()), Decision::Minimize(1));
        let (live, _) = tracker.live(Front::Window(9), &probes(&[(1, false)]), now);
        assert_eq!(decide(&live, plain()), Decision::Focus(1));
        // Minimised but still the foreground window: not in front.
        let (live, _) = tracker.live(Front::Window(1), &probes(&[(1, true)]), now);
        assert_eq!(decide(&live, plain()), Decision::Focus(1));
    }

    #[test]
    fn quick_clicks_each_see_the_last_ones_effect() {
        let mut tracker = Tracker::default();
        tracker.upsert(seen(1));
        let now = Instant::now();
        // Click 1: in front, so minimise; the app hasn't done it yet.
        let (live, _) = tracker.live(Front::Window(1), &probes(&[(1, false)]), now);
        assert_eq!(decide(&live, plain()), Decision::Minimize(1));
        tracker.expect(1, true, now);
        // Click 2, 80 ms later: Windows still says in front, not minimised.
        let later = now + Duration::from_millis(80);
        let (live, _) = tracker.live(Front::Window(1), &probes(&[(1, false)]), later);
        assert_eq!(decide(&live, plain()), Decision::Focus(1));
        tracker.expect(1, false, later);
        // Click 3: Windows minimised it meanwhile, the restore is pending.
        let third = later + Duration::from_millis(80);
        let (live, _) = tracker.live(Front::Window(2), &probes(&[(1, true)]), third);
        assert_eq!(decide(&live, plain()), Decision::Minimize(1));
    }

    #[test]
    fn windows_win_once_they_catch_up_or_the_wait_runs_out() {
        let mut tracker = Tracker::default();
        tracker.upsert(seen(1));
        let now = Instant::now();
        tracker.expect(1, true, now);
        // Confirmed: the expectation goes, and Windows decides from here.
        let (live, _) = tracker.live(Front::Window(2), &probes(&[(1, true)]), now);
        assert_eq!(live.windows, [(1, true)]);
        assert!(!tracker.is_expected(1, now));
        // A hung app: after the wait, what Windows says counts again.
        tracker.expect(1, false, now);
        let late = now + EXPECT_FOR + Duration::from_millis(1);
        let (live, _) = tracker.live(Front::Window(2), &probes(&[(1, true)]), late);
        assert_eq!(decide(&live, plain()), Decision::Focus(1));
    }

    #[test]
    fn the_next_app_brought_forward_is_minimised_by_its_first_click() {
        // Paint (1) minimised from the dock; Windows brings Calculator (2)
        // forward. The dock never had the keyboard, so Calculator is in
        // front and the first click minimises it.
        let mut tracker = Tracker::default();
        tracker.upsert(seen(1));
        tracker.upsert(seen(2));
        tracker.set_front(Front::Window(1));
        let now = Instant::now();
        tracker.expect(1, true, now);
        tracker.set_minimized(1, true);
        tracker.set_front(Front::Window(2));
        let (live, drift) = tracker.live(Front::Window(2), &probes(&[(2, false)]), now);
        assert!(drift.is_empty());
        assert_eq!(decide(&live, plain()), Decision::Minimize(2));
        // Even if the foreground event is still on its way, the click reads
        // Windows and gets it right, and the record is corrected.
        let mut stale = Tracker::default();
        stale.upsert(seen(2));
        stale.set_front(Front::Window(1));
        let (live, drift) = stale.live(Front::Window(2), &probes(&[(2, false)]), now);
        assert_eq!(decide(&live, plain()), Decision::Minimize(2));
        assert_eq!(
            drift,
            [Drift::Front {
                tracked: Front::Window(1),
                live: Front::Window(2)
            }]
        );
        assert_eq!(stale.front(), Front::Window(2));
    }

    #[test]
    fn several_windows_show_previews_and_ctrl_steps_through_them() {
        let mut tracker = Tracker::default();
        for id in [5, 6, 7] {
            tracker.upsert(seen(id));
        }
        tracker.set_front(Front::Window(6));
        tracker.set_front(Front::Window(9));
        let now = Instant::now();
        let all = probes(&[(5, false), (6, false), (7, false)]);
        let (live, _) = tracker.live(Front::Window(9), &all, now);
        assert_eq!(decide(&live, plain()), Decision::Previews);
        let ctrl = ClickInput {
            ctrl: true,
            ..plain()
        };
        // In the background: the one used last.
        assert_eq!(decide(&live, ctrl), Decision::Focus(6));
        // In front: the next one, then round again.
        let (live, _) = tracker.live(Front::Window(6), &all, now);
        assert_eq!(decide(&live, ctrl), Decision::Focus(7));
        let (live, _) = tracker.live(Front::Window(7), &all, now);
        assert_eq!(decide(&live, ctrl), Decision::Focus(5));
    }

    #[test]
    fn shift_and_middle_start_another_copy_and_ctrl_shift_elevates() {
        let live = Live {
            windows: vec![(1, false)],
            front: Some(1),
            last_used: Some(1),
        };
        let shift = ClickInput {
            shift: true,
            ..plain()
        };
        assert_eq!(
            decide(&live, shift),
            Decision::Launch {
                another: true,
                elevated: false
            }
        );
        let middle = ClickInput {
            middle: true,
            ..plain()
        };
        assert_eq!(
            decide(&live, middle),
            Decision::Launch {
                another: true,
                elevated: false
            }
        );
        let admin = ClickInput {
            ctrl: true,
            shift: true,
            ..plain()
        };
        let none = Live {
            windows: Vec::new(),
            front: None,
            last_used: None,
        };
        assert_eq!(
            decide(&none, admin),
            Decision::Launch {
                another: false,
                elevated: true
            }
        );
    }

    #[test]
    fn a_window_that_closed_as_the_click_landed_starts_nothing() {
        let mut tracker = Tracker::default();
        tracker.upsert(seen(1));
        let gone = [Probe {
            id: 1,
            minimized: None,
        }];
        let (live, drift) = tracker.live(Front::Nothing, &gone, Instant::now());
        assert_eq!(drift, [Drift::Gone(1)]);
        assert!(matches!(decide(&live, plain()), Decision::Nothing(_)));
        assert!(tracker.windows().is_empty());
        // Not running when clicked: start it.
        let fresh = ClickInput::default();
        assert_eq!(
            decide(&live, fresh),
            Decision::Launch {
                another: false,
                elevated: false
            }
        );
    }

    #[test]
    fn while_the_dock_has_the_keyboard_the_last_app_stays_shown_in_front() {
        let mut tracker = Tracker::default();
        tracker.upsert(seen(1));
        tracker.set_front(Front::Window(1));
        tracker.set_front(Front::Dock);
        assert_eq!(tracker.shown_front(), Some(1));
        assert_eq!(tracker.returns_to(|_| true), Some(1));
        // But a click decides from the live front, the dock: Enter on it
        // brings it back instead of minimising it.
        let (live, _) = tracker.live(Front::Dock, &probes(&[(1, false)]), Instant::now());
        assert_eq!(decide(&live, plain()), Decision::Focus(1));
        // Minimised meanwhile: no longer shown in front.
        tracker.set_minimized(1, true);
        assert_eq!(tracker.shown_front(), None);
    }

    /// Settings over a browser, the dock's menu opened and closed with Esc:
    /// the keyboard went to the browser, which then covered Settings.
    #[test]
    fn the_keyboard_goes_back_to_settings_where_it_came_from_there() {
        let mut tracker = Tracker::default();
        tracker.set_front(Front::Window(1));
        tracker.set_front(Front::Dock);
        tracker.own_window_in_front(7);
        // The menu takes the keyboard.
        tracker.set_front(Front::Dock);
        assert_eq!(tracker.returns_to(|_| true), Some(7));
        // The dock itself shows the app in front as it did.
        assert_eq!(tracker.front(), Front::Dock);
        // Closed or minimised meanwhile: to the app.
        assert_eq!(tracker.returns_to(|id| id != 7), Some(1));
        // The person went to an app since: that one.
        tracker.set_front(Front::Window(2));
        tracker.set_front(Front::Dock);
        assert_eq!(tracker.returns_to(|_| true), Some(2));
        assert_eq!(tracker.returns_to(|_| false), None);
    }

    #[test]
    fn a_window_brought_forward_before_it_shows_is_in_front_once_it_does() {
        let mut tracker = Tracker::default();
        tracker.set_front(Front::Window(3));
        assert_eq!(tracker.shown_front(), None);
        tracker.upsert(seen(3));
        assert_eq!(tracker.shown_front(), Some(3));
        assert!(tracker.windows()[0].used > 0);
    }

    #[test]
    fn the_window_used_last_is_first() {
        let mut tracker = Tracker::default();
        for id in 1..=4 {
            tracker.upsert(seen(id));
        }
        assert!(tracker.last_used().is_empty());
        for id in [1, 2, 3, 1] {
            tracker.set_front(Front::Window(id));
        }
        // The dock having the keyboard is no use of a window.
        let uses = tracker.uses();
        tracker.set_front(Front::Dock);
        assert_eq!(tracker.uses(), uses);
        // Never in front: 4 isn't in it.
        assert_eq!(tracker.last_used(), [1, 3, 2]);
        tracker.remove(3);
        assert_eq!(tracker.last_used(), [1, 2]);
    }

    #[test]
    fn a_window_without_a_button_keeps_its_place_by_last_use() {
        // A dialog with a hidden owner (9) between two apps (KD-458).
        let mut tracker = Tracker::default();
        tracker.upsert(seen(1));
        tracker.upsert(seen(2));
        for id in [1, 9, 2] {
            tracker.set_front(Front::Window(id));
        }
        assert_eq!(tracker.last_used(), [2, 9, 1]);
        tracker.set_front(Front::Window(9));
        assert_eq!(tracker.last_used(), [9, 2, 1]);
        // With a button after all, it is in it once.
        tracker.upsert(seen(9));
        assert_eq!(tracker.last_used(), [9, 2, 1]);
        // Not for ever: the last ones only.
        for id in 100..200 {
            tracker.set_front(Front::Window(id));
        }
        assert_eq!(tracker.last_used().len(), 3 + OTHERS);
    }

    #[test]
    fn flashing_wants_attention_until_the_window_comes_forward() {
        let mut tracker = Tracker::default();
        tracker.upsert(seen(1));
        tracker.upsert(seen(2));
        tracker.set_front(Front::Window(2));
        assert!(
            !tracker.flash(2),
            "the window in front never wants attention"
        );
        assert!(tracker.flash(1));
        assert!(!tracker.flash(1), "already wanted");
        assert!(tracker.windows()[0].attention);
        tracker.set_front(Front::Window(1));
        assert!(!tracker.windows()[0].attention);
    }

    #[test]
    fn a_flash_read_while_the_keyboard_moved_is_settled_by_the_next_look() {
        let mut tracker = Tracker::default();
        tracker.upsert(seen(1));
        tracker.upsert(seen(2));
        // The click brought 1 forward, but the flash was read while the
        // keyboard was still between windows.
        tracker.set_front(Front::Nothing);
        assert!(tracker.flash(1));
        assert!(
            !tracker.settle_attention(Front::Window(2)),
            "another window in front leaves it wanting attention"
        );
        assert!(tracker.windows()[0].attention);
        assert!(!tracker.settle_attention(Front::Nothing));
        assert!(tracker.settle_attention(Front::Window(1)));
        assert!(!tracker.windows()[0].attention);
        assert!(
            !tracker.settle_attention(Front::Window(1)),
            "already settled"
        );
    }

    #[test]
    fn reconciling_keeps_known_windows_in_place() {
        let mut tracker = Tracker::default();
        tracker.upsert(seen(1));
        tracker.upsert(seen(2));
        assert!(tracker.reconcile(vec![seen(3), seen(2)]));
        let ids: Vec<u64> = tracker.windows().iter().map(|window| window.id).collect();
        assert_eq!(ids, [2, 3]);
        assert!(!tracker.reconcile(vec![seen(2), seen(3)]));
    }
}
