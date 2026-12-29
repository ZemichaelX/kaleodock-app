//! Where the dock can't show other apps' tray icons (no tray it can
//! mirror on this Windows), its tile
//! holds the Windows taskbar up: from the moment the pointer is on the
//! tile, for as long as it is on the tile or on the taskbar or a menu is
//! open there (a tray icon's), and a moment after. Enter or a tap on the
//! tile brings it up as well (KD-177). Until the pointer has reached the
//! taskbar it waits three seconds for it: the taskbar can be on another
//! edge than the dock, a longer way than the moment after. This decides
//! when it goes; the dock shows and hides it
//! ([`crate::win::rehide::hold`]).

use std::time::{Duration, Instant};

/// How long the taskbar stays once the pointer has been on it and is now
/// on neither the tile nor the taskbar, with no menu open.
pub const GRACE: Duration = Duration::from_millis(700);

/// How long the taskbar waits for the pointer to reach it, after the
/// pointer left the tile or after Enter or a tap on it. The taskbar can
/// be on another edge of the screen than the dock (KD-177).
pub const REACH: Duration = Duration::from_secs(3);

/// How often the dock looks while the pointer is away from the tile. Only
/// while the taskbar is held up: nothing runs otherwise.
pub const LOOK_EVERY: Duration = Duration::from_millis(200);

/// What keeps the taskbar up at a look.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Kept {
    /// The pointer is on the taskbar or on its hidden icons.
    pub pointer: bool,
    /// The taskbar or its hidden icons have the keyboard, or a menu from
    /// it is open (a tray icon's).
    pub keyboard: bool,
}

/// What to do after a look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// It stays up; look again.
    Keep,
    /// It goes: hide the taskbar, stop looking.
    Release,
}

/// The hold, from the tile's pointer and the dock's looks.
#[derive(Debug, Clone, Copy, Default)]
pub struct Hold {
    /// Held up, and since when nothing has kept it (`None`: something does
    /// now, or the pointer is on the tile).
    up: bool,
    unkept_since: Option<Instant>,
    on_tile: bool,
    /// Something has kept it since it came up or the pointer left the
    /// tile (the pointer on the taskbar, a menu, the keyboard there):
    /// from then on it goes after [`GRACE`], before that after [`REACH`].
    reached: bool,
    /// Enter on the tile handed the taskbar the keyboard: from then on only
    /// the keyboard keeps it, whatever the pointer does. A mouse resting
    /// on the tile would otherwise hold the taskbar, and Esc with it,
    /// after the person moved on by keyboard (KD-177, tester round 1Y).
    whose: Whose,
}

/// Whose a hold is: what keeps it up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Whose {
    #[default]
    Pointer,
    Keyboard,
}

impl Hold {
    /// The pointer came onto the tile. Whether the taskbar must be shown
    /// now (it wasn't up).
    pub fn entered(&mut self) -> bool {
        let show = !self.up;
        self.up = true;
        self.on_tile = true;
        self.unkept_since = None;
        self.reached = false;
        show
    }

    /// Enter or a tap on the tile. Whether the taskbar must be shown now
    /// (it wasn't up), and whether to start looking (the pointer is not on
    /// the tile, so nothing else would let it go again).
    pub fn opened(&mut self, now: Instant) -> (bool, bool) {
        let show = !self.up;
        self.up = true;
        self.reached = false;
        if !self.on_tile {
            self.unkept_since = Some(now);
        }
        (show, !self.on_tile)
    }

    /// The taskbar took the keyboard after Enter on the tile: it is the
    /// keyboard's from now on, until it goes. Always looked after: the
    /// pointer on the tile no longer keeps it.
    pub fn keyboard_took_it(&mut self, now: Instant) {
        if self.up {
            self.whose = Whose::Keyboard;
            self.unkept_since = Some(now);
        }
    }

    /// Whether it is the keyboard's ([`Self::keyboard_took_it`]).
    #[must_use]
    pub fn by_keyboard(&self) -> bool {
        self.whose == Whose::Keyboard
    }

    /// The pointer left the tile. Whether to start looking.
    pub fn left(&mut self, now: Instant) -> bool {
        if !self.up {
            return false;
        }
        self.on_tile = false;
        if self.by_keyboard() {
            // The keyboard's: the pointer changes nothing.
            return true;
        }
        self.unkept_since = Some(now);
        self.reached = false;
        true
    }

    /// A look, with what keeps it now. While it is the pointer's, the
    /// pointer on the tile or the taskbar keeps it, and so does the
    /// keyboard there. While it is the keyboard's, only the keyboard does.
    pub fn look(&mut self, now: Instant, kept: Kept) -> Look {
        if !self.up {
            return Look::Release;
        }
        let keyboards = self.by_keyboard();
        let there = kept.keyboard || (!keyboards && kept.pointer);
        if there || (!keyboards && self.on_tile) {
            self.unkept_since = None;
            self.reached |= there;
            return Look::Keep;
        }
        let since = *self.unkept_since.get_or_insert(now);
        let wait = if self.reached { GRACE } else { REACH };
        if now.duration_since(since) >= wait {
            self.up = false;
            self.unkept_since = None;
            // The next hold starts as the pointer's again.
            self.whose = Whose::Pointer;
            self.reached = false;
            Look::Release
        } else {
            Look::Keep
        }
    }

    /// Whether the taskbar is held up.
    #[must_use]
    pub const fn is_up(&self) -> bool {
        self.up
    }

    /// Let go at once (the dock ends, or hides the taskbar for good).
    pub fn drop_now(&mut self) -> bool {
        let was = self.up;
        *self = Self::default();
        was
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);
    /// The pointer is on the taskbar; nothing is.
    const ON: Kept = Kept {
        pointer: true,
        keyboard: false,
    };
    const OFF: Kept = Kept {
        pointer: false,
        keyboard: false,
    };
    /// The taskbar has the keyboard, the pointer elsewhere, or on it too.
    const KEYS: Kept = Kept {
        pointer: false,
        keyboard: true,
    };

    #[test]
    fn the_pointer_on_the_tile_shows_the_taskbar_once() {
        let mut hold = Hold::default();
        assert!(hold.entered());
        assert!(!hold.entered());
        assert!(hold.is_up());
    }

    #[test]
    fn it_stays_while_the_pointer_is_on_the_taskbar_and_goes_after_the_grace() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        assert!(hold.left(at));
        assert_eq!(hold.look(at + 200 * MS, ON), Look::Keep);
        assert_eq!(hold.look(at + 5000 * MS, ON), Look::Keep);
        // Off the taskbar: the grace counts from the first look that finds
        // nothing keeping it.
        let off = at + 5200 * MS;
        assert_eq!(hold.look(off, OFF), Look::Keep);
        assert_eq!(hold.look(off + GRACE / 2, OFF), Look::Keep);
        assert_eq!(hold.look(off + GRACE, OFF), Look::Release);
        assert!(!hold.is_up());
    }

    #[test]
    fn crossing_the_gap_to_the_taskbar_keeps_it() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        hold.left(at);
        assert_eq!(hold.look(at + 400 * MS, OFF), Look::Keep);
        assert_eq!(hold.look(at + 600 * MS, ON), Look::Keep);
        assert_eq!(hold.look(at + 2000 * MS, OFF), Look::Keep);
        assert_eq!(hold.look(at + 2000 * MS + GRACE, OFF), Look::Release);
    }

    #[test]
    fn a_menu_open_keeps_it_with_the_pointer_anywhere() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        hold.left(at);
        for step in 1..50 {
            assert_eq!(hold.look(at + step * 200 * MS, ON), Look::Keep);
        }
    }

    #[test]
    fn back_on_the_tile_it_stays_without_showing_again() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        hold.left(at);
        assert!(!hold.entered());
        assert_eq!(hold.look(at + 10 * GRACE, OFF), Look::Keep);
    }

    #[test]
    fn the_way_to_a_taskbar_on_another_edge_has_three_seconds() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        hold.left(at);
        // Well past the grace, still on the way: it waits.
        assert_eq!(hold.look(at + 2 * GRACE, OFF), Look::Keep);
        assert_eq!(
            hold.look(at + REACH.saturating_sub(100 * MS), OFF),
            Look::Keep
        );
        // There: from now on the grace counts, as before.
        assert_eq!(
            hold.look(at + REACH.saturating_sub(50 * MS), ON),
            Look::Keep
        );
        let off = at + REACH + 1000 * MS;
        assert_eq!(hold.look(off, OFF), Look::Keep);
        assert_eq!(hold.look(off + GRACE, OFF), Look::Release);
    }

    #[test]
    fn never_reached_it_goes_after_three_seconds() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        hold.left(at);
        assert_eq!(hold.look(at + REACH.saturating_sub(MS), OFF), Look::Keep);
        assert_eq!(hold.look(at + REACH, OFF), Look::Release);
        assert!(!hold.is_up());
    }

    #[test]
    fn enter_or_a_tap_shows_it_with_the_pointer_anywhere() {
        let at = Instant::now();
        let mut hold = Hold::default();
        // Shown, and looked after: no pointer on the tile will let it go.
        assert_eq!(hold.opened(at), (true, true));
        assert!(hold.is_up());
        assert_eq!(hold.look(at + 2000 * MS, OFF), Look::Keep);
        // The keyboard is in the taskbar (or the pointer on it): it stays.
        assert_eq!(hold.look(at + 2500 * MS, ON), Look::Keep);
        assert_eq!(hold.look(at + 60_000 * MS, ON), Look::Keep);
        // Left: the grace.
        let off = at + 60_200 * MS;
        assert_eq!(hold.look(off, OFF), Look::Keep);
        assert_eq!(hold.look(off + GRACE, OFF), Look::Release);
    }

    #[test]
    fn enter_with_nothing_after_it_lets_go_in_three_seconds() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.opened(at);
        assert_eq!(hold.look(at + REACH.saturating_sub(MS), OFF), Look::Keep);
        assert_eq!(hold.look(at + REACH, OFF), Look::Release);
    }

    #[test]
    fn a_click_with_the_pointer_on_the_tile_changes_nothing() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        // Already up, and the pointer on the tile keeps it: no look needed.
        assert_eq!(hold.opened(at), (false, false));
        assert_eq!(hold.look(at + 10 * REACH, OFF), Look::Keep);
        // A second Enter while it is up gives the three seconds again.
        hold.left(at);
        assert_eq!(hold.look(at + REACH.saturating_sub(MS), OFF), Look::Keep);
        assert_eq!(hold.opened(at + REACH.saturating_sub(MS)), (false, true));
        assert_eq!(hold.look(at + REACH + 1000 * MS, OFF), Look::Keep);
    }

    /// Tester round 1Y: the mouse rests on the tile (and with the taskbar
    /// on the dock's edge, on the taskbar too) while Enter holds it up.
    #[test]
    fn the_keyboards_hold_goes_when_the_keyboard_leaves_whatever_the_mouse_does() {
        let at = Instant::now();
        let mut hold = Hold::default();
        // The mouse came onto the tile, then Enter, and the taskbar took
        // the keyboard.
        hold.entered();
        assert_eq!(hold.opened(at), (false, false));
        hold.keyboard_took_it(at);
        assert!(hold.by_keyboard());
        let both = Kept {
            pointer: true,
            keyboard: true,
        };
        assert_eq!(hold.look(at + 5000 * MS, both), Look::Keep);
        // The keyboard moves on. The mouse still rests on the tile and on
        // the taskbar: it goes all the same, after the grace.
        let off = at + 6000 * MS;
        assert_eq!(hold.look(off, ON), Look::Keep);
        assert_eq!(hold.look(off + GRACE, ON), Look::Release);
        assert!(!hold.is_up());
        assert!(!hold.by_keyboard());
    }

    #[test]
    fn the_pointer_leaving_the_tile_changes_nothing_for_the_keyboards_hold() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        hold.opened(at);
        hold.keyboard_took_it(at);
        assert_eq!(hold.look(at + 1000 * MS, KEYS), Look::Keep);
        // Off the tile long after: no three seconds start again.
        assert!(hold.left(at + 20_000 * MS));
        assert_eq!(hold.look(at + 30_000 * MS, KEYS), Look::Keep);
        // A menu from the taskbar counts as the keyboard there.
        assert_eq!(hold.look(at + 31_000 * MS, KEYS), Look::Keep);
        let off = at + 32_000 * MS;
        assert_eq!(hold.look(off, OFF), Look::Keep);
        assert_eq!(hold.look(off + GRACE, OFF), Look::Release);
    }

    #[test]
    fn the_keyboard_never_arriving_lets_go_after_three_seconds() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.opened(at);
        hold.keyboard_took_it(at);
        assert_eq!(hold.look(at + REACH.saturating_sub(MS), ON), Look::Keep);
        assert_eq!(hold.look(at + REACH, ON), Look::Release);
        // Nothing held: nothing to take.
        hold.keyboard_took_it(at);
        assert!(!hold.by_keyboard());
    }

    #[test]
    fn nothing_held_needs_no_look_and_lets_go_once() {
        let at = Instant::now();
        let mut hold = Hold::default();
        assert!(!hold.left(at));
        assert_eq!(hold.look(at, ON), Look::Release);
        hold.entered();
        assert!(hold.drop_now());
        assert!(!hold.drop_now());
    }
}
