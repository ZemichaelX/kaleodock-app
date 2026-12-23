//! When to look for a window over the dock's place, for "Hide the dock: when
//! a window is in the way" (`win::in_the_way` asks Windows, `autohide` acts
//! on the answer). Pure logic, so its pace is tested without windows.

use std::time::{Duration, Instant};

/// While windows move, there is one look in this long.
pub const LOOK_EVERY: Duration = Duration::from_millis(50);
/// After the last change there is one more look, once Windows' own open,
/// maximise and restore animations have ended.
pub const SETTLE: Duration = Duration::from_millis(500);

/// What the watch does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Next {
    /// Look now.
    pub look: bool,
    /// Call [`Pace::rang`] after this long, instead of any earlier wait.
    /// `None` leaves the wait as it is: with none, nothing wakes.
    pub wait: Option<Duration>,
}

const NOTHING: Next = Next {
    look: false,
    wait: None,
};
const LOOK: Next = Next {
    look: true,
    wait: Some(LOOK_EVERY),
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum State {
    /// Nothing changes, nothing waits.
    #[default]
    Still,
    /// Looked at `at`; `again`: something changed since.
    Looked { at: Instant, again: bool },
    /// Nothing changed after the last look; one more to come.
    Settling,
}

/// Paces the looks: the first change is seen at once, a stream of them
/// every [`LOOK_EVERY`], and the last one always.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pace(State);

impl Pace {
    /// Windows says something changed.
    pub fn changed(&mut self, now: Instant) -> Next {
        // A stream of changes can hold a timer back, so the clock counts.
        if let State::Looked { at, again } = &mut self.0
            && now.duration_since(*at) < LOOK_EVERY
        {
            *again = true;
            return NOTHING;
        }
        self.look(now)
    }

    /// The wait is over.
    pub fn rang(&mut self, now: Instant) -> Next {
        match self.0 {
            State::Still => NOTHING,
            State::Looked { again: true, .. } => self.look(now),
            State::Looked { again: false, .. } => {
                self.0 = State::Settling;
                Next {
                    look: false,
                    wait: Some(SETTLE),
                }
            }
            State::Settling => {
                self.0 = State::Still;
                Next {
                    look: true,
                    wait: None,
                }
            }
        }
    }

    fn look(&mut self, at: Instant) -> Next {
        self.0 = State::Looked { at, again: false };
        LOOK
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTLES: Next = Next {
        look: false,
        wait: Some(SETTLE),
    };
    const LAST: Next = Next {
        look: true,
        wait: None,
    };

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn one_change_is_seen_at_once_and_once_more_when_settled() {
        let start = Instant::now();
        let mut pace = Pace::default();
        assert_eq!(pace.changed(start), LOOK);
        assert_eq!(pace.rang(start + ms(50)), SETTLES);
        assert_eq!(pace.rang(start + ms(550)), LAST);
        // Nothing waits any more.
        assert_eq!(pace, Pace::default());
        assert_eq!(pace.rang(start + ms(600)), NOTHING);
    }

    /// Two seconds of a dragged window, a change every 5 ms.
    #[test]
    fn a_moving_window_is_looked_at_every_50_ms_and_at_its_end() {
        let start = Instant::now();
        let mut pace = Pace::default();
        let mut looks = Vec::new();
        for at in (0..=2000).step_by(5) {
            if pace.changed(start + ms(at)).look {
                looks.push(at);
            }
        }
        assert_eq!(looks.len(), 41);
        assert!(looks.windows(2).all(|two| two[1] - two[0] >= 50));
        // The last change after a look is not missed.
        assert_eq!(pace.changed(start + ms(2010)), NOTHING);
        assert_eq!(pace.rang(start + ms(2050)), LOOK);
        assert_eq!(pace.rang(start + ms(2100)), SETTLES);
        assert_eq!(pace.rang(start + ms(2600)), LAST);
    }

    #[test]
    fn a_change_while_it_settles_is_seen_at_once() {
        let start = Instant::now();
        let mut pace = Pace::default();
        pace.changed(start);
        pace.rang(start + ms(50));
        assert_eq!(pace.changed(start + ms(60)), LOOK);
        assert_eq!(pace.rang(start + ms(110)), SETTLES);
    }
}
