//! When to recycle WebView2's page process (docs/architecture.md, Memory).
//!
//! Every page (the dock, previews, menus, panels) shares one renderer
//! process. Its committed memory grows on its own over hours, inside
//! WebView2, and no memory target gives it back. So while nobody can see
//! the dock and it has grown [`RECYCLE_ABOVE`] past where it settled, every
//! page leaves for a blank page, the app ends the old process (a blank page
//! stays in the process it left, so leaving alone never ends it), and the
//! pages load again in a new one.
//!
//! Nobody can see the dock in two ways ([`Sight`]):
//!
//! - the screen is dark: the session is locked or the display is off. The
//!   recycle may start once that has lasted [`HIDDEN_FOR`];
//! - the dock is covered: a full-screen app is in front of it on its
//!   monitor, or the app hid it (auto-hide, a later step, feeds this). That
//!   is for PCs that never lock or turn the screen off, and the user may
//!   come back to the dock at any moment, so it waits much longer: covered
//!   for [`QUIET_FOR`] and no input to Windows for [`QUIET_FOR`].

use std::time::Duration;

/// How far the page process's committed memory must grow past its settled
/// value before it is recycled.
pub const RECYCLE_ABOVE: u64 = 20 * MB;
/// The page process counts as settled this long after start, or after the
/// last recycle: its committed memory then is what later growth is measured
/// against.
pub const SETTLE_AFTER: Duration = Duration::from_mins(10);
/// The screen must stay dark this long before a recycle starts: the user
/// may unlock right away.
pub const HIDDEN_FOR: Duration = Duration::from_secs(5);
/// The dock must stay covered, and Windows hear no input at all, this long
/// before a recycle starts on a screen that is on. Half an hour of nobody
/// touching the PC while a full-screen app (a film, a slideshow, a kiosk
/// page) is in front: long enough that a pause in a game or a call never
/// counts, short enough that a PC that never locks still recycles a few
/// times a day if it sits like that. The growth is about 20 MB a day, so
/// nothing is lost by waiting.
pub const QUIET_FOR: Duration = Duration::from_mins(30);
/// While the dock stays covered, the shortest wait before looking again
/// (input came in just before a look): the look is never a timer that fires
/// more than once a minute.
pub const LOOK_AGAIN_AFTER: Duration = Duration::from_mins(1);
/// While the dock stays out of sight after a look that started a recycle or
/// found it under the threshold, the wait before the next look.
pub const RETRY_AFTER: Duration = QUIET_FOR;
/// How long the old page process has to exit once every page has left it.
pub const GONE_WITHIN: Duration = Duration::from_secs(5);
/// Once the dock is back in sight during a recycle, how much longer the
/// recycle may wait for the old process before the pages load again anyway.
/// Usually it has exited by then: the recycle finishes, and the dock page
/// draws before anything else of the dock shows.
pub const SEEN_GRACE: Duration = Duration::from_secs(1);

const MB: u64 = 1024 * 1024;

/// What keeps the dock out of anyone's sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)] // Independent states, read once.
pub struct Sight {
    /// The session is locked (the lock screen covers the desktop).
    pub locked: bool,
    /// The display is off (dimmed still counts as on).
    pub display_off: bool,
    /// A full-screen app is in front of the dock on its monitor
    /// (`ABN_FULLSCREENAPP`).
    pub fullscreen: bool,
    /// The app hid the dock window (auto-hide feeds this once it lands).
    pub dock_hidden: bool,
}

/// One thing Windows or the app said about [`Sight`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Locked(bool),
    /// The display went on (`true`, dimmed included) or off.
    Display(bool),
    Fullscreen(bool),
    DockHidden(bool),
}

impl Sight {
    /// Nothing on the screen can be seen: locked or display off.
    pub fn dark(self) -> bool {
        self.locked || self.display_off
    }

    /// The screen is on but the dock isn't on it: covered or hidden.
    pub fn covered(self) -> bool {
        self.fullscreen || self.dock_hidden
    }

    /// Nobody can see the dock now.
    pub fn unseen(self) -> bool {
        self.dark() || self.covered()
    }

    /// The sight after `change`.
    #[must_use]
    pub fn with(mut self, change: Change) -> Self {
        match change {
            Change::Locked(on) => self.locked = on,
            Change::Display(on) => self.display_off = !on,
            Change::Fullscreen(on) => self.fullscreen = on,
            Change::DockHidden(on) => self.dock_hidden = on,
        }
        self
    }

    /// Why nobody can see the dock, for the log.
    pub fn why(self) -> &'static str {
        if self.dark() {
            "the screen is dark"
        } else if self.covered() {
            "the dock is covered"
        } else {
            "in sight"
        }
    }
}

/// Windows' console display state (`GUID_CONSOLE_DISPLAY_STATE`): 0 off,
/// 1 on, 2 dimmed. Whether it means the display is off.
pub fn display_off(state: u32) -> bool {
    state == 0
}

/// How long each state has lasted when asked. Zero for one that isn't on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Lasted {
    /// Locked or display off, without a break.
    pub dark: Duration,
    /// Covered or hidden, without a break.
    pub covered: Duration,
    /// Since Windows last heard any input (keyboard, mouse, touch, pen), in
    /// any app, the dock and its popups included.
    pub idle: Duration,
}

/// How long until the dock has been out of sight long enough for a
/// recycle: zero if it has, `None` while it is in sight.
pub fn due_in(sight: Sight, lasted: Lasted) -> Option<Duration> {
    let dark = sight.dark().then(|| HIDDEN_FOR.saturating_sub(lasted.dark));
    let covered = sight.covered().then(|| {
        QUIET_FOR
            .saturating_sub(lasted.covered)
            .max(QUIET_FOR.saturating_sub(lasted.idle))
    });
    match (dark, covered) {
        (Some(dark), Some(covered)) => Some(dark.min(covered)),
        (dark, covered) => dark.or(covered),
    }
}

/// The wait before looking again while the dock stays out of sight and
/// isn't due for `due` yet: never under [`LOOK_AGAIN_AFTER`].
pub fn look_again_in(due: Duration) -> Duration {
    due.max(LOOK_AGAIN_AFTER)
}

/// How long since Windows last heard input, from `GetTickCount` now and
/// `GetLastInputInfo`'s tick. Both are 32-bit milliseconds that wrap every
/// 49.7 days, so the difference is taken modulo 2^32.
pub fn idle_for(now_tick: u32, last_input_tick: u32) -> Duration {
    Duration::from_millis(u64::from(now_tick.wrapping_sub(last_input_tick)))
}

/// What the dock has open: any of it holds a recycle off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)] // Independent states, read once.
pub struct Held {
    pub menu: bool,
    pub panel: bool,
    pub previews: bool,
    pub drag: bool,
    /// The dock has the keyboard (its shortcut).
    pub keyboard: bool,
}

impl Held {
    /// Why a recycle must wait, if it must.
    pub fn reason(self) -> Option<&'static str> {
        [
            (self.menu, "a menu is open"),
            (self.panel, "a panel is open"),
            (self.previews, "previews are open"),
            (self.drag, "a drag is on"),
            (self.keyboard, "the dock has the keyboard"),
        ]
        .into_iter()
        .find_map(|(on, reason)| on.then_some(reason))
    }
}

/// The measurement build's overrides. The shipped build uses the default:
/// none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Overrides {
    /// Whatever the memory (`recycle-now`): never the sight or what is open.
    pub any_memory: bool,
    /// Whatever the sight (`recycle-at-threshold`): never what is open.
    pub any_sight: bool,
    /// The threshold in place of [`RECYCLE_ABOVE`].
    pub above: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Recycle,
    /// Not now, and why (for the log).
    Skip(&'static str),
}

/// Whether to recycle now. `settled`: the page process's committed bytes
/// once it settled, if it has; `now`: its committed bytes now.
pub fn decide(
    sight: Sight,
    lasted: Lasted,
    held: Held,
    settled: Option<u64>,
    now: u64,
    overrides: Overrides,
) -> Decision {
    if !overrides.any_sight {
        match due_in(sight, lasted) {
            None => return Decision::Skip("the dock is in sight"),
            Some(due) if !due.is_zero() && sight.dark() => {
                return Decision::Skip("the screen was not dark long enough");
            }
            Some(due) if !due.is_zero() => {
                return Decision::Skip("not covered and idle long enough");
            }
            Some(_) => {}
        }
    }
    if let Some(reason) = held.reason() {
        return Decision::Skip(reason);
    }
    if overrides.any_memory {
        return Decision::Recycle;
    }
    let Some(settled) = settled else {
        return Decision::Skip("not settled yet");
    };
    if now.saturating_sub(settled) < overrides.above.unwrap_or(RECYCLE_ABOVE) {
        return Decision::Skip("under the threshold");
    }
    Decision::Recycle
}

/// `bytes` in MB with one decimal, for the log.
pub fn mb(bytes: u64) -> String {
    let tenths = (bytes * 10 + MB / 2) / MB;
    format!("{}.{}", tenths / 10, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCKED: Sight = Sight {
        locked: true,
        display_off: false,
        fullscreen: false,
        dock_hidden: false,
    };
    const COVERED: Sight = Sight {
        locked: false,
        display_off: false,
        fullscreen: true,
        dock_hidden: false,
    };
    /// Dark or covered long enough, and idle long enough.
    const LONG: Lasted = Lasted {
        dark: HIDDEN_FOR,
        covered: QUIET_FOR,
        idle: QUIET_FOR,
    };

    fn go(sight: Sight, settled: Option<u64>, now: u64) -> Decision {
        decide(
            sight,
            LONG,
            Held::default(),
            settled,
            now,
            Overrides::default(),
        )
    }

    #[test]
    fn dark_when_locked_or_display_off_covered_when_full_screen_or_hidden() {
        assert!(!Sight::default().unseen());
        assert!(LOCKED.dark() && LOCKED.unseen() && !LOCKED.covered());
        assert!(Sight::default().with(Change::Display(false)).dark());
        assert!(!Sight::default().with(Change::Display(true)).dark());
        assert!(COVERED.covered() && COVERED.unseen() && !COVERED.dark());
        let hidden = Sight::default().with(Change::DockHidden(true));
        assert!(hidden.covered());
        assert!(!hidden.with(Change::DockHidden(false)).unseen());
        assert_eq!(LOCKED.with(Change::Locked(false)), Sight::default());
        assert_eq!(LOCKED.why(), "the screen is dark");
        assert_eq!(COVERED.why(), "the dock is covered");
        assert!(display_off(0));
        assert!(!display_off(1));
        assert!(!display_off(2));
    }

    #[test]
    fn dark_is_due_after_five_seconds() {
        let lasted = Lasted {
            dark: Duration::from_secs(2),
            ..Lasted::default()
        };
        assert_eq!(due_in(LOCKED, lasted), Some(Duration::from_secs(3)));
        assert_eq!(due_in(LOCKED, LONG), Some(Duration::ZERO));
        assert_eq!(due_in(Sight::default(), LONG), None);
    }

    #[test]
    fn covered_is_due_after_half_an_hour_covered_and_idle() {
        let ten = Duration::from_mins(10);
        let twenty = Duration::from_mins(20);
        // Covered for 10 minutes, idle for 20: due when covered for 30.
        let lasted = Lasted {
            covered: ten,
            idle: twenty,
            ..Lasted::default()
        };
        assert_eq!(due_in(COVERED, lasted), Some(twenty));
        // Covered for 40 minutes, the last input 10 minutes ago: 20 more.
        let lasted = Lasted {
            covered: Duration::from_mins(40),
            idle: ten,
            ..Lasted::default()
        };
        assert_eq!(due_in(COVERED, lasted), Some(twenty));
        assert_eq!(due_in(COVERED, LONG), Some(Duration::ZERO));
        // Locked while covered: the sooner rule wins.
        let both = COVERED.with(Change::Locked(true));
        let lasted = Lasted {
            dark: Duration::from_secs(1),
            covered: QUIET_FOR,
            idle: QUIET_FOR,
        };
        assert_eq!(due_in(both, lasted), Some(Duration::ZERO));
        let lasted = Lasted {
            dark: Duration::from_secs(1),
            ..Lasted::default()
        };
        assert_eq!(due_in(both, lasted), Some(Duration::from_secs(4)));
    }

    #[test]
    fn looks_again_at_most_once_a_minute() {
        assert_eq!(look_again_in(Duration::from_millis(1)), LOOK_AGAIN_AFTER);
        assert_eq!(look_again_in(Duration::ZERO), LOOK_AGAIN_AFTER);
        assert_eq!(look_again_in(QUIET_FOR), QUIET_FOR);
        assert!(RETRY_AFTER >= LOOK_AGAIN_AFTER);
    }

    #[test]
    fn idle_survives_the_tick_count_wrapping() {
        assert_eq!(idle_for(5_000, 2_000), Duration::from_secs(3));
        assert_eq!(idle_for(1_000, u32::MAX - 999), Duration::from_secs(2));
        assert_eq!(idle_for(7, 7), Duration::ZERO);
    }

    #[test]
    fn recycles_only_past_the_threshold() {
        let settled = Some(30 * MB);
        assert_eq!(
            go(LOCKED, settled, 49 * MB),
            Decision::Skip("under the threshold")
        );
        assert_eq!(go(LOCKED, settled, 50 * MB), Decision::Recycle);
        assert_eq!(go(COVERED, settled, 50 * MB), Decision::Recycle);
        assert_eq!(go(LOCKED, None, 90 * MB), Decision::Skip("not settled yet"));
        // Less than it settled at: never wraps into a huge growth.
        assert_eq!(
            go(LOCKED, settled, MB),
            Decision::Skip("under the threshold")
        );
    }

    #[test]
    fn never_while_seen_held_or_not_out_of_sight_long_enough() {
        let settled = Some(30 * MB);
        let forced = Overrides {
            any_memory: true,
            ..Overrides::default()
        };
        assert_eq!(
            decide(
                Sight::default(),
                LONG,
                Held::default(),
                settled,
                90 * MB,
                forced
            ),
            Decision::Skip("the dock is in sight")
        );
        let held = Held {
            previews: true,
            drag: true,
            ..Held::default()
        };
        assert_eq!(
            decide(LOCKED, LONG, held, settled, 90 * MB, forced),
            Decision::Skip("previews are open")
        );
        assert_eq!(
            Held {
                keyboard: true,
                ..Held::default()
            }
            .reason(),
            Some("the dock has the keyboard")
        );
        let brief = Lasted {
            dark: Duration::from_secs(1),
            ..LONG
        };
        assert_eq!(
            decide(LOCKED, brief, Held::default(), settled, 90 * MB, forced),
            Decision::Skip("the screen was not dark long enough")
        );
        // Covered long enough, but someone typed a minute ago.
        let typed = Lasted {
            idle: Duration::from_mins(1),
            ..LONG
        };
        assert_eq!(
            decide(COVERED, typed, Held::default(), settled, 90 * MB, forced),
            Decision::Skip("not covered and idle long enough")
        );
    }

    #[test]
    fn overrides_bend_one_rule_each() {
        let forced = Overrides {
            any_memory: true,
            ..Overrides::default()
        };
        assert_eq!(
            decide(LOCKED, LONG, Held::default(), None, 0, forced),
            Decision::Recycle
        );
        let at_threshold = Overrides {
            any_sight: true,
            above: Some(MB),
            ..Overrides::default()
        };
        let seen = Sight::default();
        let now = Lasted::default();
        assert_eq!(
            decide(
                seen,
                now,
                Held::default(),
                Some(30 * MB),
                31 * MB,
                at_threshold
            ),
            Decision::Recycle
        );
        assert_eq!(
            decide(
                seen,
                now,
                Held::default(),
                Some(30 * MB),
                30 * MB,
                at_threshold
            ),
            Decision::Skip("under the threshold")
        );
        let menu = Held {
            menu: true,
            ..Held::default()
        };
        assert_eq!(
            decide(seen, now, menu, Some(30 * MB), 90 * MB, at_threshold),
            Decision::Skip("a menu is open")
        );
    }

    #[test]
    fn megabytes_for_the_log() {
        assert_eq!(mb(0), "0.0");
        assert_eq!(mb(33 * MB + MB / 10), "33.1");
        assert_eq!(mb(55 * MB), "55.0");
    }
}
