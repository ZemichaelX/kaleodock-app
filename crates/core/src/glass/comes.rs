//! When a window that comes behind the dock while it shows is read
//! (KD-470): once it stands still and is drawn, so the dock changes its look
//! once and not on the way.
//!
//! Windows says at once that a window came (`win::behind`), but it is still
//! opening then, empty, or in the user's hand. The dock keeps its look until
//! the same window has been in the same place for [`STILL`]. Some apps draw
//! their first picture later than that, and Windows says nothing of it, so
//! there is one more read after [`DRAWN`]. Nothing runs after that.
//!
//! No window any more needs no read: that is the wallpaper, at once.

use std::time::Duration;

use super::Under;

/// How long a window has to stay as it is before it is read. Windows' own
/// opening and maximising take up to 250 ms.
pub const STILL: Duration = Duration::from_millis(300);
/// The second read comes this long after the first.
pub const DRAWN: Duration = Duration::from_millis(1200);

/// What to do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Nothing,
    /// No window is there: the dock is on the wallpaper again.
    Bare,
    /// Ask [`Comes::rang`] with this token after this long.
    Wait(u32, Duration),
    /// Read what is behind the dock, with this window there, then say so
    /// ([`Comes::read`]).
    Read(Under),
}

#[derive(Clone, Copy, Debug)]
struct Waiting {
    token: u32,
    under: Under,
    /// It was read before, and this is the look at whether it was drawn.
    again: bool,
}

/// The window the dock waits for, if there is one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Comes {
    token: u32,
    waiting: Option<Waiting>,
}

impl Comes {
    /// Windows says something changed. The dock's look is for `known`, and
    /// `now` is there.
    pub fn heard(&mut self, known: Option<Under>, now: Option<Under>) -> Next {
        let Some(now) = now else {
            self.waiting = None;
            return if known.is_some() {
                Next::Bare
            } else {
                Next::Nothing
            };
        };
        match self.waiting {
            Some(waiting) if waiting.under == now => Next::Nothing,
            _ if known == Some(now) => {
                // Another one only passed.
                self.waiting = None;
                Next::Nothing
            }
            _ => self.wait(now, false),
        }
    }

    /// The wait with `token` is over, and `now` is there. `free`: the dock
    /// is at rest and the user holds no window.
    pub fn rang(&mut self, token: u32, now: Option<Under>, free: bool) -> Next {
        let Some(waiting) = self.waiting.filter(|waiting| waiting.token == token) else {
            return Next::Nothing;
        };
        self.waiting = None;
        match now {
            None => Next::Bare,
            Some(now) if now != waiting.under => self.wait(now, false),
            Some(now) if !free => self.wait(now, waiting.again),
            Some(now) => {
                self.waiting = Some(waiting);
                Next::Read(now)
            }
        }
    }

    /// The read [`Next::Read`] asked for is done.
    pub fn read(&mut self) -> Next {
        match self.waiting.take() {
            Some(waiting) if !waiting.again => self.wait(waiting.under, true),
            _ => Next::Nothing,
        }
    }

    /// The dock goes: nothing is waited for any more.
    pub fn stop(&mut self) {
        self.waiting = None;
    }

    fn wait(&mut self, under: Under, again: bool) -> Next {
        self.token = self.token.wrapping_add(1);
        self.waiting = Some(Waiting {
            token: self.token,
            under,
            again,
        });
        Next::Wait(self.token, if again { DRAWN } else { STILL })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appbar::Rect;

    const fn window(handle: isize, left: i32) -> Under {
        let rect = Rect {
            left,
            top: 0,
            right: left + 1920,
            bottom: 1080,
        };
        (handle, rect)
    }

    fn token(next: Next) -> u32 {
        match next {
            Next::Wait(token, _) => token,
            _ => 0,
        }
    }

    /// A window opens: Windows tells of it several times, and it is read
    /// once, when it stands still, and once more for one that draws late.
    #[test]
    fn a_window_that_opens_is_read_once_it_stands_still() {
        let mut comes = Comes::default();
        let there = Some(window(1, 0));
        let first = comes.heard(None, there);
        assert_eq!(first, Next::Wait(1, STILL));
        assert_eq!(comes.heard(None, there), Next::Nothing, "it waits already");
        assert_eq!(comes.rang(1, there, true), Next::Read(window(1, 0)));
        assert_eq!(comes.read(), Next::Wait(2, DRAWN));
        assert_eq!(comes.heard(there, there), Next::Nothing);
        assert_eq!(comes.rang(1, there, true), Next::Nothing, "an old wait");
        assert_eq!(comes.rang(2, there, true), Next::Read(window(1, 0)));
        assert_eq!(comes.read(), Next::Nothing, "and nothing runs after it");
    }

    /// One the user drags behind the dock is one change, when it is let go,
    /// also where it was held still for long.
    #[test]
    fn a_window_in_the_hand_is_read_when_it_is_let_go() {
        let mut comes = Comes::default();
        let mut wait = token(comes.heard(None, Some(window(1, 900))));
        for left in [700, 500, 300] {
            let there = Some(window(1, left));
            let next = comes.rang(wait, there, false);
            assert_eq!(next, Next::Wait(token(next), STILL), "it moved");
            wait = token(next);
        }
        for _ in 0..4 {
            let next = comes.rang(wait, Some(window(1, 300)), false);
            assert_eq!(next, Next::Wait(token(next), STILL), "it is held");
            wait = token(next);
        }
        let last = comes.rang(wait, Some(window(1, 300)), true);
        assert_eq!(last, Next::Read(window(1, 300)));
    }

    /// It goes: the wallpaper at once. With another one under it, that one
    /// is read, as any that comes.
    #[test]
    fn a_window_that_goes_leaves_the_wallpaper_or_the_next_one() {
        let mut comes = Comes::default();
        let known = Some(window(1, 0));
        assert_eq!(comes.heard(known, None), Next::Bare);
        assert_eq!(comes.heard(None, None), Next::Nothing);
        let next = comes.heard(known, Some(window(2, 0)));
        assert_eq!(next, Next::Wait(token(next), STILL));
        assert_eq!(comes.rang(token(next), None, true), Next::Bare);
    }

    /// One that came and went before it was read changes nothing, and a
    /// dock that goes waits for nothing.
    #[test]
    fn a_window_that_only_passes_changes_nothing() {
        let mut comes = Comes::default();
        let known = Some(window(1, 0));
        let wait = token(comes.heard(known, Some(window(2, 0))));
        assert_eq!(comes.heard(known, known), Next::Nothing);
        assert_eq!(comes.rang(wait, known, true), Next::Nothing);
        let wait = token(comes.heard(known, Some(window(2, 0))));
        comes.stop();
        assert_eq!(comes.rang(wait, Some(window(2, 0)), true), Next::Nothing);
    }
}
