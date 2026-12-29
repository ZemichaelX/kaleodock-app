//! Keep awake (the widget, Figma 101:1220): stops the PC, and the screen if
//! asked, from sleeping for a set time. Windows does the work with a power
//! request the dock holds; it ends with the dock's process, so nothing
//! outlives the app. This module decides what to hold and when it ends.

use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

/// The quick durations the widget offers, in minutes; `None` is "Until I
/// stop".
pub const DURATIONS: [Option<u32>; 3] = [Some(60), Some(120), None];

/// The widget's options, kept in settings.json.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeepAwakeOptions {
    /// The duration the next start uses: one of [`DURATIONS`].
    pub minutes: Option<u32>,
    /// The screen stays on too, not just the PC.
    pub screen_on: bool,
    /// Hold only while the PC is plugged in: on battery it can sleep.
    pub plugged_only: bool,
    /// Locking the PC ends it.
    pub stop_on_lock: bool,
}

impl Default for KeepAwakeOptions {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl KeepAwakeOptions {
    /// An hour, the screen on too, and locking the PC ends it (Figma
    /// 101:825).
    pub const DEFAULT: Self = Self {
        minutes: Some(60),
        screen_on: true,
        plugged_only: false,
        stop_on_lock: true,
    };

    /// `minutes` if it is one of [`DURATIONS`], else the default's.
    #[must_use]
    pub fn duration(minutes: Option<u32>) -> Option<u32> {
        if DURATIONS.contains(&minutes) {
            minutes
        } else {
            Self::default().minutes
        }
    }
}

/// What the power request asks Windows for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Hold {
    /// The PC doesn't sleep.
    pub system: bool,
    /// The screen doesn't turn off.
    pub display: bool,
}

/// A run of Keep awake: when it started and, unless it runs until the user
/// stops it, when it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session {
    pub started: SystemTime,
    pub until: Option<SystemTime>,
}

impl Session {
    #[must_use]
    pub fn start(now: SystemTime, minutes: Option<u32>) -> Self {
        Self {
            started: now,
            until: minutes.map(|m| now + Duration::from_mins(u64::from(m))),
        }
    }

    /// Whether it has run its time at `now`.
    #[must_use]
    pub fn over(&self, now: SystemTime) -> bool {
        self.until.is_some_and(|until| now >= until)
    }

    /// How long until it ends, if it has an end.
    #[must_use]
    pub fn left(&self, now: SystemTime) -> Option<Duration> {
        self.until
            .map(|until| until.duration_since(now).unwrap_or(Duration::ZERO))
    }
}

/// What to hold: nothing while off, nothing on battery when it is only for
/// while plugged in, else the PC and, if asked, the screen.
#[must_use]
pub fn hold(session: Option<&Session>, options: KeepAwakeOptions, on_battery: bool) -> Hold {
    if session.is_none() || (options.plugged_only && on_battery) {
        return Hold::default();
    }
    Hold {
        system: true,
        display: options.screen_on,
    }
}

/// A screen that was off at least this long and is on again counts as the
/// PC waking up: on laptops with Modern Standby Windows may never send the
/// resume message (KD-224). Shorter is a screen that dimmed and came back.
pub const SCREEN_OFF_WAKE: std::time::Duration = std::time::Duration::from_mins(1);

/// Whether the screen coming on after `off_for` counts as waking up.
#[must_use]
pub fn screen_on_is_a_wake(off_for: std::time::Duration) -> bool {
    off_for >= SCREEN_OFF_WAKE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + secs)
    }

    #[test]
    fn a_session_ends_after_its_minutes() {
        let session = Session::start(at(0), Some(60));
        assert!(!session.over(at(3599)));
        assert!(session.over(at(3600)));
        assert_eq!(session.left(at(600)), Some(Duration::from_mins(50)));
        assert_eq!(session.left(at(4000)), Some(Duration::ZERO));
    }

    #[test]
    fn until_i_stop_never_ends() {
        let session = Session::start(at(0), None);
        assert!(!session.over(at(1_000_000)));
        assert_eq!(session.left(at(10)), None);
    }

    #[test]
    fn nothing_is_held_while_off() {
        assert_eq!(
            hold(None, KeepAwakeOptions::default(), false),
            Hold::default()
        );
    }

    #[test]
    fn the_screen_is_held_only_when_asked() {
        let session = Session::start(at(0), Some(60));
        let screen = KeepAwakeOptions::default();
        assert_eq!(
            hold(Some(&session), screen, false),
            Hold {
                system: true,
                display: true
            }
        );
        let pc_only = KeepAwakeOptions {
            screen_on: false,
            ..screen
        };
        assert_eq!(
            hold(Some(&session), pc_only, false),
            Hold {
                system: true,
                display: false
            }
        );
    }

    #[test]
    fn plugged_only_lets_go_on_battery() {
        let session = Session::start(at(0), None);
        let plugged = KeepAwakeOptions {
            plugged_only: true,
            ..KeepAwakeOptions::default()
        };
        assert_eq!(hold(Some(&session), plugged, true), Hold::default());
        assert_eq!(
            hold(Some(&session), plugged, false),
            Hold {
                system: true,
                display: true
            }
        );
        // Without the option, battery changes nothing.
        assert!(hold(Some(&session), KeepAwakeOptions::default(), true).system);
    }

    #[test]
    fn only_offered_durations_are_kept() {
        assert_eq!(KeepAwakeOptions::duration(Some(120)), Some(120));
        assert_eq!(KeepAwakeOptions::duration(None), None);
        assert_eq!(KeepAwakeOptions::duration(Some(7)), Some(60));
    }

    #[test]
    fn the_screen_on_after_a_while_off_counts_as_waking_up() {
        use std::time::Duration;
        assert!(!screen_on_is_a_wake(Duration::from_secs(5)));
        assert!(!screen_on_is_a_wake(Duration::from_secs(59)));
        assert!(screen_on_is_a_wake(Duration::from_mins(1)));
        assert!(screen_on_is_a_wake(Duration::from_mins(30)));
    }
}
