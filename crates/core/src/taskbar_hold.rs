//! Where the dock can't show other apps' tray icons (no tray it can
//! mirror on this Windows), its tile
//! holds the Windows taskbar up: from the moment the pointer is on the
//! tile, for as long as it is on the tile or on the taskbar or a menu is
//! open there (a tray icon's), and a moment after, so a pointer that
//! crosses the gap between them keeps it. This decides when it goes; the
//! dock shows and hides it ([`crate::win::rehide::hold`]).

use std::time::{Duration, Instant};

/// How long the taskbar stays once the pointer is on neither the tile nor
/// the taskbar and no menu is open.
pub const GRACE: Duration = Duration::from_millis(700);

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
}

impl Hold {
    /// The pointer came onto the tile. Whether the taskbar must be shown
    /// now (it wasn't up).
    pub fn entered(&mut self) -> bool {
        let show = !self.up;
        self.up = true;
        self.on_tile = true;
        self.unkept_since = None;
        show
    }

    /// The pointer left the tile. Whether to start looking.
    pub fn left(&mut self, now: Instant) -> bool {
        if !self.up {
            return false;
        }
        self.on_tile = false;
        self.unkept_since = Some(now);
        true
    }

    /// A look: `kept` when the pointer is on the taskbar or a menu is open.
    pub fn look(&mut self, now: Instant, kept: bool) -> Look {
        if !self.up {
            return Look::Release;
        }
        if self.on_tile || kept {
            self.unkept_since = None;
            return Look::Keep;
        }
        let since = *self.unkept_since.get_or_insert(now);
        if now.duration_since(since) >= GRACE {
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
