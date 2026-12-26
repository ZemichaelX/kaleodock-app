//! Whether the dock still stands on top of the ordinary windows, and what
//! to do when it doesn't (KD-405).
//!
//! Windows keeps two groups of windows: the topmost ones, and under them
//! all the others. The dock belongs to the first. On the owner's PC it came
//! in under a maximised window because it had stepped back as for a game;
//! [`crate::cover::shell_says_fullscreen`] mends that. This is the net under
//! it: any program can take the dock's place away, and nothing read whether
//! it still had it. So after each ask the dock reads how it stands
//! ([`Standing`]) and asks again if it has to.
//!
//! Another topmost window over the dock (Task Manager with "Always on
//! top", a screen reader's panel) is that window's right: it is never a
//! reason to ask. And a program that keeps taking the dock's place away
//! isn't fought for ever: after [`OnTop::MAX`] times within
//! [`OnTop::WINDOW`] the dock leaves it for [`OnTop::REST`], and looks once
//! more when that is over. A reveal sets the place all the same, since the
//! user asked for the dock then.
//!
//! A hidden dock is only a strip at the screen's edge, and hears by it that
//! the user wants the dock: under an ordinary window the edge is dead, and
//! no reveal ever comes (KD-425). So it is never left there: while the dock
//! rests its strip still goes back on top, at most once in
//! [`OnTop::STRIP`].

use std::time::{Duration, Instant};

/// What kind of window lies above the dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Another topmost window, of any program: it may be there.
    Topmost,
    /// One of Kaleo's own that isn't topmost.
    Ours,
    /// An ordinary window of another program.
    Plain,
}

/// One window above the dock in Windows' order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Above {
    pub kind: Kind,
    /// On the screen: shown, not minimised, not on another desktop.
    pub shown: bool,
    /// Its place on the screen meets the dock's.
    pub over_dock: bool,
}

/// How the dock stands in Windows' order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    /// It is one of the topmost windows.
    pub topmost: bool,
    /// Plain windows of other programs that lie over it now.
    pub under: usize,
}

impl Standing {
    #[must_use]
    pub fn of(topmost: bool, above: impl IntoIterator<Item = Above>) -> Self {
        let under = above
            .into_iter()
            .filter(|window| window.kind == Kind::Plain && window.shown && window.over_dock)
            .count();
        Self { topmost, under }
    }

    /// The dock has its place. Not topmost is wrong even with nothing over
    /// it yet: the next window the user clicks would be.
    #[must_use]
    pub const fn holds(self) -> bool {
        self.topmost && self.under == 0
    }
}

/// Where the dock is as it looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dock {
    Shown,
    /// Away, or on its way out: only its strip at the edge is left.
    Hidden,
    /// It comes in now, as the user asked.
    Called,
}

/// What the dock does about how it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mend {
    /// It has its place: nothing to do.
    Nothing,
    /// It takes its place again.
    TakeBack,
    /// It rests, but it is hidden: its strip goes back on top.
    Strip,
    /// Its place was taken too often: it rests now. Said once. It looks
    /// again after this long.
    Rest(Duration),
    /// It rests: it looks again after this long.
    LookIn(Duration),
}

/// How often the dock has taken its place back lately.
#[derive(Debug, Clone, Copy, Default)]
pub struct OnTop {
    since: Option<Instant>,
    count: u32,
    resting_until: Option<Instant>,
    /// When it last did something about it.
    last: Option<Instant>,
}

impl OnTop {
    /// Taken back more often than this within [`Self::WINDOW`] is a fight.
    pub const MAX: u32 = 10;
    pub const WINDOW: Duration = Duration::from_secs(5);
    pub const REST: Duration = Duration::from_secs(30);
    /// The strip of a hidden dock that rests goes back on top this often at
    /// most.
    pub const STRIP: Duration = Duration::from_secs(1);

    pub fn look(&mut self, standing: Standing, dock: Dock, now: Instant) -> Mend {
        if standing.holds() {
            return Mend::Nothing;
        }
        if let Some(until) = self.resting_until.filter(|until| now < *until) {
            if dock == Dock::Called {
                return Mend::TakeBack;
            }
            let strip = self.last.map_or(now, |last| last + Self::STRIP);
            let due = if dock == Dock::Hidden {
                strip.min(until)
            } else {
                until
            };
            if now < due {
                return Mend::LookIn(due - now);
            }
            self.last = Some(now);
            return Mend::Strip;
        }
        self.resting_until = None;
        self.last = Some(now);
        if self
            .since
            .is_none_or(|since| now.duration_since(since) > Self::WINDOW)
        {
            self.since = Some(now);
            self.count = 0;
        }
        self.count += 1;
        if self.count > Self::MAX {
            *self = Self {
                resting_until: Some(now + Self::REST),
                last: Some(now),
                ..Self::default()
            };
            return Mend::Rest(if dock == Dock::Hidden {
                Self::STRIP
            } else {
                Self::REST
            });
        }
        Mend::TakeBack
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Above = Above {
        kind: Kind::Plain,
        shown: true,
        over_dock: true,
    };
    const LOST: Standing = Standing {
        topmost: false,
        under: 0,
    };
    const HELD: Standing = Standing {
        topmost: true,
        under: 0,
    };

    /// A dock whose place was taken until it rests, and when that was.
    fn resting(at: Dock) -> (OnTop, Instant) {
        let mut dock = OnTop::default();
        let now = Instant::now();
        for _ in 0..OnTop::MAX {
            assert_eq!(dock.look(LOST, at, now), Mend::TakeBack);
        }
        let again = if at == Dock::Hidden {
            OnTop::STRIP
        } else {
            OnTop::REST
        };
        assert_eq!(dock.look(LOST, at, now), Mend::Rest(again));
        (dock, now)
    }

    /// KD-425: a maximised window in front all the while, so nothing but the
    /// dock's own look brings its strip back.
    #[test]
    fn the_strip_of_a_hidden_dock_that_rests_is_back_within_a_second() {
        let (mut dock, start) = resting(Dock::Hidden);
        let taken = start + Duration::from_millis(400);
        let wait = Duration::from_millis(600);
        assert_eq!(dock.look(LOST, Dock::Hidden, taken), Mend::LookIn(wait));
        assert_eq!(dock.look(LOST, Dock::Hidden, taken + wait), Mend::Strip);
        assert_eq!(dock.look(HELD, Dock::Hidden, taken + wait), Mend::Nothing);
    }

    /// Asking again for a place that Windows thinks the dock has doesn't
    /// move it: a reveal takes it anew, whatever the rest says.
    #[test]
    fn a_reveal_takes_the_place_while_it_rests() {
        for at in [Dock::Hidden, Dock::Shown] {
            let (mut dock, start) = resting(at);
            let soon = start + Duration::from_millis(100);
            assert_eq!(dock.look(LOST, Dock::Called, soon), Mend::TakeBack);
            assert_eq!(dock.look(HELD, Dock::Called, soon), Mend::Nothing);
            // The rest from the fight goes on.
            let left = Duration::from_millis(29_900);
            assert_eq!(dock.look(LOST, Dock::Shown, soon), Mend::LookIn(left));
        }
    }

    #[test]
    fn it_goes_back_once_a_second_at_most() {
        let (mut dock, start) = resting(Dock::Hidden);
        let mut back = 0;
        let mut now = start;
        // Taken every 60 ms for as long as it rests.
        loop {
            now += Duration::from_millis(60);
            if now >= start + OnTop::REST {
                break;
            }
            let mend = dock.look(LOST, Dock::Hidden, now);
            if mend == Mend::Strip {
                back += 1;
            } else {
                let soon = matches!(mend, Mend::LookIn(wait) if wait <= OnTop::STRIP);
                assert!(soon, "{mend:?}");
            }
        }
        assert!((25..30).contains(&back), "{back}");
    }

    #[test]
    fn one_on_screen_rests_and_looks_once_when_that_is_over() {
        let (mut dock, start) = resting(Dock::Shown);
        let later = start + Duration::from_secs(12);
        let left = Duration::from_secs(18);
        assert_eq!(dock.look(LOST, Dock::Shown, later), Mend::LookIn(left));
        // It hides meanwhile: its strip isn't left under a window.
        assert_eq!(dock.clone().look(LOST, Dock::Hidden, later), Mend::Strip);
        assert_eq!(dock.look(LOST, Dock::Shown, later + left), Mend::TakeBack);
    }

    #[test]
    fn a_plain_window_over_the_dock_is_seen() {
        assert!(!Standing::of(false, [PLAIN]).holds());
        assert_eq!(Standing::of(true, [PLAIN]).under, 1);
        assert!(!Standing::of(true, [PLAIN]).holds());
    }

    #[test]
    fn a_dock_that_is_not_topmost_has_lost_its_place_before_anything_covers_it() {
        assert!(!Standing::of(false, []).holds());
        assert!(Standing::of(true, []).holds());
    }

    #[test]
    fn what_may_lie_over_the_dock_does_not_count() {
        for above in [
            // Another program's topmost window: no fight with it.
            Above {
                kind: Kind::Topmost,
                ..PLAIN
            },
            // A window of our own.
            Above {
                kind: Kind::Ours,
                ..PLAIN
            },
            // Hidden, minimised or on another desktop.
            Above {
                shown: false,
                ..PLAIN
            },
            // Elsewhere on the screen.
            Above {
                over_dock: false,
                ..PLAIN
            },
        ] {
            assert!(Standing::of(true, [above]).holds(), "{above:?}");
        }
    }

    #[test]
    fn a_lost_place_is_taken_back_and_a_held_one_left_alone() {
        let mut dock = OnTop::default();
        let now = Instant::now();
        assert_eq!(
            dock.look(Standing::of(true, []), Dock::Shown, now),
            Mend::Nothing
        );
        assert_eq!(dock.look(LOST, Dock::Shown, now), Mend::TakeBack);
        assert_eq!(
            dock.look(Standing::of(true, [PLAIN]), Dock::Shown, now),
            Mend::TakeBack
        );
    }

    #[test]
    fn a_program_that_keeps_taking_the_place_is_not_fought() {
        let mut dock = OnTop::default();
        let start = Instant::now();
        for turn in 0..OnTop::MAX {
            let now = start + Duration::from_millis(100 * u64::from(turn));
            assert_eq!(dock.look(LOST, Dock::Shown, now), Mend::TakeBack, "{turn}");
        }
        let full = start + Duration::from_secs(1);
        assert_eq!(dock.look(LOST, Dock::Shown, full), Mend::Rest(OnTop::REST));
        // Said once; then quiet until the rest is over.
        assert_eq!(
            dock.look(LOST, Dock::Shown, full),
            Mend::LookIn(OnTop::REST)
        );
        let almost = full + Duration::from_millis(29_999);
        let moment = Duration::from_millis(1);
        assert_eq!(dock.look(LOST, Dock::Shown, almost), Mend::LookIn(moment));
        assert_eq!(
            dock.look(LOST, Dock::Shown, full + OnTop::REST),
            Mend::TakeBack
        );
    }

    #[test]
    fn losses_far_apart_are_no_fight() {
        let mut dock = OnTop::default();
        let mut now = Instant::now();
        for _ in 0..OnTop::MAX * 3 {
            assert_eq!(dock.look(LOST, Dock::Shown, now), Mend::TakeBack);
            now += Duration::from_secs(1);
        }
    }
}
