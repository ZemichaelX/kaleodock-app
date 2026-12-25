//! Holding a dragged file over the dock (round 2E): rest it on a running
//! app's icon and the app's window comes forward, so the file can be
//! dropped in it, as on the Windows 11 taskbar. With several windows the
//! previews open, and a rest on one of them picks that window. Over an app
//! that isn't running nothing happens, and a drop on an icon does nothing.
//!
//! This is the rule only: what the drag is over, since when, and what a
//! rest that long does. It reads no clock and starts no timer; the app
//! shell (`drag_hold.rs`) hands it the time and waits.

/// How long the file rests on an icon or a preview before it counts: long
/// enough that passing over the dock on the way elsewhere does nothing.
pub const HOLD_MS: u64 = 600;

/// What a dragged file is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// An app's icon in the dock, by the app's key.
    App(String),
    /// A window's tile in the previews, by the window's id.
    Tile(String),
}

/// A wait that began: after `ms`, ask [`Hold::due`] with `turn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wait {
    pub turn: u64,
    pub ms: u64,
}

/// What a rest on an app's icon does, by how many windows it has then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnApp {
    /// Not running: nothing. Opening the file with it comes later.
    Nothing,
    /// One window: it comes forward.
    Front,
    /// Several: the previews open, and a rest on one picks it.
    Previews,
}

/// What a rest on the icon of an app with `windows` open windows does.
#[must_use]
pub const fn on_app(windows: usize) -> OnApp {
    match windows {
        0 => OnApp::Nothing,
        1 => OnApp::Front,
        _ => OnApp::Previews,
    }
}

/// One drag's rest: what it is over and whether that rest has counted.
#[derive(Debug, Default)]
pub struct Hold {
    over: Option<Target>,
    since: u64,
    /// The rest on `over` has counted: staying longer does nothing more.
    done: bool,
    /// One per change of `over`, so a wait begun for an earlier one knows
    /// that it is stale.
    turn: u64,
}

impl Hold {
    /// No drag yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            over: None,
            since: 0,
            done: false,
            turn: 0,
        }
    }

    /// The drag is over `target` at `now` (ms, any steady clock); `None`
    /// for anything that doesn't wait: the glass, a gap, another tile, or
    /// the drag has left or ended. A new target starts a new wait; the
    /// same one changes nothing, so moving about on one icon doesn't start
    /// over.
    pub fn over(&mut self, target: Option<Target>, now: u64) -> Option<Wait> {
        if self.over == target {
            return None;
        }
        self.turn += 1;
        self.done = false;
        self.since = now;
        self.over = target;
        self.over.as_ref().map(|_| Wait {
            turn: self.turn,
            ms: HOLD_MS,
        })
    }

    /// The wait `turn` is up at `now`: what the file rested on all that
    /// time, once. `None` when the drag moved on, left or ended meanwhile,
    /// or the wait is early.
    pub fn due(&mut self, turn: u64, now: u64) -> Option<Target> {
        if turn != self.turn || self.done || now.saturating_sub(self.since) < HOLD_MS {
            return None;
        }
        self.done = true;
        self.over.clone()
    }

    /// What the drag is over now.
    #[must_use]
    pub fn target(&self) -> Option<&Target> {
        self.over.as_ref()
    }
}

/// Where a point on the screen is inside a window whose first pixel is at
/// `origin` on the screen: the window's own pixels, as the page counts
/// them. Negative where the point is left of the window or above it, and
/// right on a screen that itself starts left of or above the main one.
#[must_use]
pub const fn in_window(origin: (i32, i32), at: (i32, i32)) -> (i32, i32) {
    (at.0.wrapping_sub(origin.0), at.1.wrapping_sub(origin.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(key: &str) -> Target {
        Target::App(key.to_owned())
    }

    fn tile(id: &str) -> Target {
        Target::Tile(id.to_owned())
    }

    #[test]
    fn a_rest_of_600_ms_on_an_icon_counts_once() {
        let mut hold = Hold::default();
        let wait = hold.over(Some(app("notepad")), 1_000);
        assert_eq!(wait, Some(Wait { turn: 1, ms: 600 }));
        // Moving about on the same icon starts nothing new.
        assert_eq!(hold.over(Some(app("notepad")), 1_300), None);
        // Early: not yet.
        assert_eq!(hold.due(1, 1_599), None);
        assert_eq!(hold.due(1, 1_600), Some(app("notepad")));
        // Staying on does nothing more, however long.
        assert_eq!(hold.due(1, 9_000), None);
        assert_eq!(hold.over(Some(app("notepad")), 9_000), None);
    }

    #[test]
    fn passing_over_icons_on_the_way_does_nothing() {
        let mut hold = Hold::default();
        let first = hold.over(Some(app("notepad")), 0).map(|wait| wait.turn);
        let second = hold.over(Some(app("paint")), 200).map(|wait| wait.turn);
        let third = hold.over(None, 400);
        assert_eq!(third, None);
        // Each earlier wait comes up and finds the drag has moved on.
        assert_eq!(hold.due(first.unwrap_or(0), 600), None);
        assert_eq!(hold.due(second.unwrap_or(0), 800), None);
    }

    #[test]
    fn leaving_the_dock_cancels_the_wait_and_coming_back_starts_over() {
        let mut hold = Hold::default();
        let wait = hold.over(Some(app("notepad")), 0);
        assert_eq!(hold.over(None, 500), None);
        assert_eq!(hold.due(wait.map_or(0, |wait| wait.turn), 600), None);
        // Back on the same icon: a whole new rest, not the rest of the old.
        let again = hold.over(Some(app("notepad")), 700);
        assert_eq!(again.map(|wait| wait.ms), Some(600));
        let turn = again.map_or(0, |wait| wait.turn);
        assert_eq!(hold.due(turn, 1_200), None);
        assert_eq!(hold.due(turn, 1_300), Some(app("notepad")));
    }

    #[test]
    fn a_rest_on_a_preview_picks_that_window() {
        let mut hold = Hold::default();
        let icon = hold
            .over(Some(app("explorer")), 0)
            .map_or(0, |wait| wait.turn);
        assert_eq!(hold.due(icon, 600), Some(app("explorer")));
        // On to the previews: over the card but on no tile, then on one.
        assert_eq!(hold.over(None, 900), None);
        let on_tile = hold
            .over(Some(tile("42")), 1_000)
            .map_or(0, |wait| wait.turn);
        // Across to another tile before the rest is up: that one counts.
        let other = hold
            .over(Some(tile("43")), 1_400)
            .map_or(0, |wait| wait.turn);
        assert_eq!(hold.due(on_tile, 1_600), None);
        assert_eq!(hold.due(other, 2_000), Some(tile("43")));
        assert_eq!(hold.target(), Some(tile("43")).as_ref());
    }

    #[test]
    fn what_a_rest_on_an_icon_does_goes_by_its_windows() {
        assert_eq!(on_app(0), OnApp::Nothing);
        assert_eq!(on_app(1), OnApp::Front);
        assert_eq!(on_app(2), OnApp::Previews);
        assert_eq!(on_app(9), OnApp::Previews);
    }

    #[test]
    fn a_place_on_the_screen_is_counted_from_the_window_s_first_pixel() {
        // The dock's window at the bottom of a 1024 x 768 screen.
        assert_eq!(in_window((32, 670), (315, 729)), (283, 59));
        // On its first pixel, and one to the left of and above it.
        assert_eq!(in_window((32, 670), (32, 670)), (0, 0));
        assert_eq!(in_window((32, 670), (31, 669)), (-1, -1));
    }

    #[test]
    fn a_window_on_a_screen_left_of_and_above_the_main_one_counts_the_same() {
        assert_eq!(in_window((-1920, -200), (-1900, -150)), (20, 50));
        assert_eq!(in_window((-1920, -200), (10, 10)), (1930, 210));
    }
}
