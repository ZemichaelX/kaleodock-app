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
//!
//! What a window draws inside itself, a page that is scrolled above all,
//! raises no event Windows tells of. So once the window is read the dock
//! looks every [`FOLLOW`] whether the user did anything since; only then
//! the colours behind its texts are read again ([`Next::Colours`], KD-479).
//! That moves the patches' colours and nothing else: the dock's tone and
//! its glass stay as they are while the user scrolls. After a minute
//! without input it looks every [`REST`].

use std::time::Duration;

use super::Under;
use crate::appbar::Rect;

/// How long a window has to stay as it is before it is read. Windows' own
/// opening and maximising take up to 250 ms.
pub const STILL: Duration = Duration::from_millis(300);
/// The second read comes this long after the first.
pub const DRAWN: Duration = Duration::from_millis(1200);

/// How often it looks whether the user did anything, with a window there.
pub const FOLLOW: Duration = Duration::from_secs(1);
/// The same once nobody has for [`AWAY`].
pub const REST: Duration = Duration::from_secs(5);
const AWAY: Duration = Duration::from_mins(1);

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
    /// The same window is still there. Ask [`Comes::looks`] with this token
    /// after this long.
    Follow(u32, Duration),
    /// Read only the colours behind the dock's texts, then ask
    /// [`Comes::looks`] as with [`Next::Follow`].
    Colours(u32, Duration),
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
    /// The window that is read, and the token it is looked at with.
    follows: Option<(u32, Under)>,
    /// Windows' own taskbar still lies behind the dock.
    taskbar: bool,
}

impl Comes {
    /// The dock comes in `over` Windows' taskbar, or that one has gone.
    /// Until then the taskbar is what the glass shows, and not the window
    /// the dock will be on: a dark dock turned light for half a second over
    /// a dark window (KD-549). What was read before the dock came holds.
    /// Whoever takes the taskbar away asks for a read ([`Comes::look_again`]).
    pub fn taskbar(&mut self, over: bool) {
        self.taskbar = over;
    }

    /// Windows says something changed. The dock's look is for `known`, and
    /// `now` is there.
    pub fn heard(&mut self, known: Option<Under>, now: Option<Under>) -> Next {
        let Some(now) = now else {
            self.stop();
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
                self.follow(now)
            }
            _ => self.wait(now, false),
        }
    }

    /// The dock itself is why the picture may be another one: it was shown,
    /// moved or sized, or something that hid it is gone (KD-478). The same
    /// window in the same place is read again too.
    pub fn look_again(&mut self, known: Option<Under>, now: Option<Under>) -> Next {
        match (now, self.waiting) {
            (None, _) => self.heard(known, now),
            (Some(now), Some(waiting)) if waiting.under == now && !waiting.again => Next::Nothing,
            (Some(now), _) => self.wait(now, false),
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
            None => {
                self.stop();
                Next::Bare
            }
            Some(now) if now != waiting.under => self.wait(now, false),
            Some(_) if self.taskbar => Next::Nothing,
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
            Some(waiting) => self.follow(waiting.under),
            None => Next::Nothing,
        }
    }

    /// The time of [`Next::Follow`] with `token` is over. `free` as for
    /// [`Comes::rang`]; `idle`: how long ago the user's last input was;
    /// `since`: how long ago the colours were read.
    pub fn looks(&mut self, token: u32, free: bool, idle: Duration, since: Duration) -> Next {
        if self.follows.is_none_or(|(mine, _)| mine != token) {
            return Next::Nothing;
        }
        let after = if idle < AWAY { FOLLOW } else { REST };
        if free && !self.taskbar && self.waiting.is_none() && idle < since {
            Next::Colours(token, after)
        } else {
            Next::Follow(token, after)
        }
    }

    /// The dock goes: nothing is waited for any more.
    pub fn stop(&mut self) {
        self.waiting = None;
        self.follows = None;
    }

    /// Looks at `under` from here on, if it doesn't already.
    fn follow(&mut self, under: Under) -> Next {
        if self.follows.is_some_and(|(_, known)| known == under) {
            return Next::Nothing;
        }
        self.token = self.token.wrapping_add(1);
        self.follows = Some((self.token, under));
        Next::Follow(self.token, FOLLOW)
    }

    fn wait(&mut self, under: Under, again: bool) -> Next {
        // The same window goes on being looked at while it is read again.
        if self.follows.is_some_and(|(_, known)| known != under) {
            self.follows = None;
        }
        self.token = self.token.wrapping_add(1);
        self.waiting = Some(Waiting {
            token: self.token,
            under,
            again,
        });
        Next::Wait(self.token, if again { DRAWN } else { STILL })
    }
}

/// Where to read what will be behind the dock's `glass` once `over` it is
/// gone from `monitor`. Kaleo starts over Windows' taskbar and takes it
/// away only when the dock has drawn, and a slow start has its card there
/// until then (KD-478): these are what the screen shows at the glass's
/// place, and a window in full size ends above the taskbar. The nearest
/// place beside them has the lines of the window that will be there. `None`
/// where there is no such place.
#[must_use]
pub fn beside_what_goes(glass: Rect, over: &[Rect], monitor: Rect) -> Option<Rect> {
    let free = |place: &Rect| over.iter().all(|it| it.intersection(place).is_none());
    let moves = over.iter().flat_map(|it| {
        [
            (0, it.top - glass.bottom),
            (0, it.bottom - glass.top),
            (it.left - glass.right, 0),
            (it.right - glass.left, 0),
        ]
    });
    std::iter::once((0, 0))
        .chain(moves)
        .map(|(across, down)| (across.abs() + down.abs(), glass.offset(across, down)))
        .filter(|(_, place)| free(place) && place.intersection(&monitor) == Some(*place))
        .min_by_key(|(far, _)| *far)
        .map(|(_, place)| place)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let next = comes.read();
        assert_eq!(next, Next::Follow(3, FOLLOW), "from now on only colours");
        assert_eq!(comes.heard(there, there), Next::Nothing);
    }

    /// The user scrolls what is behind the dock: Windows says nothing. The
    /// colours are read again after input, and only then (KD-479).
    #[test]
    fn a_window_that_scrolls_is_followed_only_while_the_user_does_something() {
        let mut comes = Comes::default();
        let there = Some(window(1, 0));
        let second = Duration::from_secs;
        assert_eq!(comes.heard(there, there), Next::Follow(1, FOLLOW));
        let read = Next::Colours(1, FOLLOW);
        let not = Next::Follow(1, FOLLOW);
        assert_eq!(comes.looks(1, true, second(0), second(1)), read);
        assert_eq!(comes.looks(1, true, second(3), second(1)), not);
        assert_eq!(comes.looks(1, false, second(0), second(2)), not, "held");
        let rest = Next::Follow(1, REST);
        assert_eq!(comes.looks(1, true, second(90), second(80)), rest);
        // Another window comes: nothing of the old one is read any more.
        let next = comes.heard(there, Some(window(2, 0)));
        assert_eq!(next, Next::Wait(2, STILL));
        assert_eq!(comes.looks(1, true, second(0), second(1)), Next::Nothing);
        // It only passed.
        assert_eq!(comes.heard(there, there), Next::Follow(3, FOLLOW));
        assert_eq!(comes.heard(there, None), Next::Bare);
        assert_eq!(comes.looks(3, true, second(0), second(1)), Next::Nothing);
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

    /// The taskbar goes from behind the dock, the dock gets another size, a
    /// game ends: the window is the one the dock knows, in the same place,
    /// and Windows tells of nothing. It is read all the same, once (KD-478).
    #[test]
    fn the_same_window_is_read_again_when_the_dock_changed() {
        let mut comes = Comes::default();
        let there = Some(window(1, 0));
        assert_eq!(comes.heard(there, there), Next::Follow(1, FOLLOW));
        let wait = comes.look_again(there, there);
        assert_eq!(wait, Next::Wait(token(wait), STILL));
        assert_eq!(
            comes.look_again(there, there),
            Next::Nothing,
            "it waits already"
        );
        assert_eq!(
            comes.rang(token(wait), there, true),
            Next::Read(window(1, 0))
        );
        let late = comes.read();
        assert_eq!(late, Next::Wait(token(late), DRAWN));
        // The dock moved before the second read: from the start.
        let anew = comes.look_again(there, there);
        assert_eq!(anew, Next::Wait(token(anew), STILL));
        assert_eq!(comes.rang(token(late), there, true), Next::Nothing);
        // With no window there it is the wallpaper, or stays that.
        assert_eq!(comes.look_again(there, None), Next::Bare);
        assert_eq!(comes.look_again(None, None), Next::Nothing);
    }

    const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    const SCREEN: Rect = rect(0, 0, 1920, 1200);

    /// At the start the taskbar is still there, right where the dock is.
    #[test]
    fn the_first_look_leaves_the_taskbar_out() {
        let read = |glass, bar| beside_what_goes(glass, &[bar], SCREEN);
        let glass = rect(300, 1114, 1620, 1192);
        assert_eq!(beside_what_goes(glass, &[], SCREEN), Some(glass));
        assert_eq!(
            read(glass, rect(0, 1140, 1920, 1200)),
            Some(rect(300, 1062, 1620, 1140)),
            "the last lines above it"
        );
        // One that hides by itself has 2 px on the screen, below the dock.
        assert_eq!(read(glass, rect(0, 1198, 1920, 1258)), Some(glass));
        // Windows 10 can have it at any edge.
        assert_eq!(
            read(rect(300, 8, 1620, 86), rect(0, 0, 1920, 60)),
            Some(rect(300, 60, 1620, 138))
        );
        assert_eq!(
            read(rect(8, 200, 86, 1000), rect(0, 0, 80, 1200)),
            Some(rect(80, 200, 158, 1000))
        );
        assert_eq!(
            read(rect(1834, 200, 1912, 1000), rect(1840, 0, 1920, 1200)),
            Some(rect(1762, 200, 1840, 1000))
        );
    }

    /// A slow start says so on a card, right above the taskbar: it is gone
    /// once the dock has drawn, and is not what the dock is read on.
    #[test]
    fn the_first_look_leaves_the_card_of_a_slow_start_out() {
        let bar = rect(0, 1140, 1920, 1200);
        let card = rect(760, 1070, 1160, 1130);
        let below = rect(300, 1114, 1620, 1192);
        assert_eq!(
            beside_what_goes(below, &[bar, card], SCREEN),
            Some(rect(300, 992, 1620, 1070)),
            "above both"
        );
        // A dock on its side, with the card beside it.
        let side = rect(8, 200, 86, 1000);
        assert_eq!(
            beside_what_goes(side, &[bar, rect(20, 550, 420, 610)], SCREEN),
            Some(rect(420, 200, 498, 1000))
        );
        // Nowhere to read: said, and not guessed.
        let small = rect(0, 0, 1920, 140);
        assert_eq!(
            beside_what_goes(rect(300, 60, 1620, 138), &[small], small),
            None
        );
    }

    /// A start where Explorer takes 300 ms and more for its taskbar: nothing
    /// is read through the dock until it has gone, and then at once (KD-549).
    #[test]
    fn nothing_is_read_while_windows_taskbar_is_behind_the_dock() {
        let mut comes = Comes::default();
        let there = Some(window(1, 0));
        comes.taskbar(true);
        let wait = token(comes.heard(None, there));
        assert_eq!(comes.rang(wait, there, true), Next::Nothing);
        // What was read from beside the taskbar is known by now.
        let follow = comes.heard(there, there);
        assert_eq!(follow, Next::Follow(2, FOLLOW));
        let looks = comes.looks(2, true, Duration::ZERO, FOLLOW);
        assert_eq!(looks, Next::Follow(2, FOLLOW), "nor its colours");
        // The window that goes is the wallpaper, taskbar or not.
        assert_eq!(comes.heard(there, None), Next::Bare);
        comes.taskbar(false);
        let wait = token(comes.look_again(there, there));
        assert_eq!(comes.rang(wait, there, true), Next::Read(window(1, 0)));
    }

    /// One that came and went before it was read changes nothing, and a
    /// dock that goes waits for nothing.
    #[test]
    fn a_window_that_only_passes_changes_nothing() {
        let mut comes = Comes::default();
        let known = Some(window(1, 0));
        let wait = token(comes.heard(known, Some(window(2, 0))));
        let next = comes.heard(known, known);
        assert!(
            matches!(next, Next::Follow(..)),
            "nothing is read: {next:?}"
        );
        assert_eq!(comes.rang(wait, known, true), Next::Nothing);
        let wait = token(comes.heard(known, Some(window(2, 0))));
        comes.stop();
        assert_eq!(comes.rang(wait, Some(window(2, 0)), true), Next::Nothing);
    }
}
