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

    /// The pointer left the tile. Whether to start looking.
    pub fn left(&mut self, now: Instant) -> bool {
        if !self.up {
            return false;
        }
        self.on_tile = false;
        self.unkept_since = Some(now);
        self.reached = false;
        true
    }

    /// A look: `kept` when the pointer is on the taskbar, a menu is open
    /// there or the taskbar has the keyboard.
    pub fn look(&mut self, now: Instant, kept: bool) -> Look {
        if !self.up {
            return Look::Release;
        }
        if self.on_tile || kept {
            self.unkept_since = None;
            self.reached |= kept;
            return Look::Keep;
        }
        let since = *self.unkept_since.get_or_insert(now);
        let wait = if self.reached { GRACE } else { REACH };
        if now.duration_since(since) >= wait {
            self.up = false;
            self.unkept_since = None;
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
        assert_eq!(hold.look(at + 200 * MS, true), Look::Keep);
        assert_eq!(hold.look(at + 5000 * MS, true), Look::Keep);
        // Off the taskbar: the grace counts from the first look that finds
        // nothing keeping it.
        let off = at + 5200 * MS;
        assert_eq!(hold.look(off, false), Look::Keep);
        assert_eq!(hold.look(off + GRACE / 2, false), Look::Keep);
        assert_eq!(hold.look(off + GRACE, false), Look::Release);
        assert!(!hold.is_up());
    }

    #[test]
    fn crossing_the_gap_to_the_taskbar_keeps_it() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        hold.left(at);
        assert_eq!(hold.look(at + 400 * MS, false), Look::Keep);
        assert_eq!(hold.look(at + 600 * MS, true), Look::Keep);
        assert_eq!(hold.look(at + 2000 * MS, false), Look::Keep);
        assert_eq!(hold.look(at + 2000 * MS + GRACE, false), Look::Release);
    }

    #[test]
    fn a_menu_open_keeps_it_with_the_pointer_anywhere() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        hold.left(at);
        for step in 1..50 {
            assert_eq!(hold.look(at + step * 200 * MS, true), Look::Keep);
        }
    }

    #[test]
    fn back_on_the_tile_it_stays_without_showing_again() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        hold.left(at);
        assert!(!hold.entered());
        assert_eq!(hold.look(at + 10 * GRACE, false), Look::Keep);
    }

    #[test]
    fn the_way_to_a_taskbar_on_another_edge_has_three_seconds() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        hold.left(at);
        // Well past the grace, still on the way: it waits.
        assert_eq!(hold.look(at + 2 * GRACE, false), Look::Keep);
        assert_eq!(
            hold.look(at + REACH.saturating_sub(100 * MS), false),
            Look::Keep
        );
        // There: from now on the grace counts, as before.
        assert_eq!(
            hold.look(at + REACH.saturating_sub(50 * MS), true),
            Look::Keep
        );
        let off = at + REACH + 1000 * MS;
        assert_eq!(hold.look(off, false), Look::Keep);
        assert_eq!(hold.look(off + GRACE, false), Look::Release);
    }

    #[test]
    fn never_reached_it_goes_after_three_seconds() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        hold.left(at);
        assert_eq!(hold.look(at + REACH.saturating_sub(MS), false), Look::Keep);
        assert_eq!(hold.look(at + REACH, false), Look::Release);
        assert!(!hold.is_up());
    }

    #[test]
    fn enter_or_a_tap_shows_it_with_the_pointer_anywhere() {
        let at = Instant::now();
        let mut hold = Hold::default();
        // Shown, and looked after: no pointer on the tile will let it go.
        assert_eq!(hold.opened(at), (true, true));
        assert!(hold.is_up());
        assert_eq!(hold.look(at + 2000 * MS, false), Look::Keep);
        // The keyboard is in the taskbar (or the pointer on it): it stays.
        assert_eq!(hold.look(at + 2500 * MS, true), Look::Keep);
        assert_eq!(hold.look(at + 60_000 * MS, true), Look::Keep);
        // Left: the grace.
        let off = at + 60_200 * MS;
        assert_eq!(hold.look(off, false), Look::Keep);
        assert_eq!(hold.look(off + GRACE, false), Look::Release);
    }

    #[test]
    fn enter_with_nothing_after_it_lets_go_in_three_seconds() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.opened(at);
        assert_eq!(hold.look(at + REACH.saturating_sub(MS), false), Look::Keep);
        assert_eq!(hold.look(at + REACH, false), Look::Release);
    }

    #[test]
    fn a_click_with_the_pointer_on_the_tile_changes_nothing() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.entered();
        // Already up, and the pointer on the tile keeps it: no look needed.
        assert_eq!(hold.opened(at), (false, false));
        assert_eq!(hold.look(at + 10 * REACH, false), Look::Keep);
        // A second Enter while it is up gives the three seconds again.
        hold.left(at);
        assert_eq!(hold.look(at + REACH.saturating_sub(MS), false), Look::Keep);
        assert_eq!(hold.opened(at + REACH.saturating_sub(MS)), (false, true));
        assert_eq!(hold.look(at + REACH + 1000 * MS, false), Look::Keep);
    }

    #[test]
    fn nothing_held_needs_no_look_and_lets_go_once() {
        let at = Instant::now();
        let mut hold = Hold::default();
        assert!(!hold.left(at));
        assert_eq!(hold.look(at, true), Look::Release);
        hold.entered();
        assert!(hold.drop_now());
        assert!(!hold.drop_now());
    }
}
