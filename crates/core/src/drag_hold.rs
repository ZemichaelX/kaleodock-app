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
    /// The file is over the dock's own window now. Only then does the
    /// page's word on which icon it is on count (KD-302).
    here: bool,
    /// One per arrival of the file over the dock's window. The page is
    /// told it with the file's place and says it back with its answer, so
    /// an answer about an earlier visit is known for what it is (KD-313).
    visit: u32,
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
            here: false,
            visit: 0,
        }
    }

    /// The file is over the dock's window. Coming over it from outside
    /// begins a new visit; moving about on it does not. Gives the visit
    /// that is on, for the page to say back.
    pub const fn arrived(&mut self) -> u32 {
        if !self.here {
            self.here = true;
            self.visit = self.visit.wrapping_add(1);
        }
        self.visit
    }

    /// The file left the dock's window, or was dropped on it: whatever it
    /// rested on, it rests there no more.
    pub fn left(&mut self, now: u64) {
        self.here = false;
        let _ = self.over(None, now);
    }

    /// Whether the file is over the dock's window now.
    #[must_use]
    pub const fn here(&self) -> bool {
        self.here
    }

    /// Whether a word of the page about `visit` is about the visit that
    /// is on: the file is over the dock, and has not left since.
    #[must_use]
    pub const fn hears(&self, visit: u32) -> bool {
        self.here && visit == self.visit
    }

    /// The dock's page says which app's icon the file is on (`None`: on
    /// none), for the visit it was told of. The page answers a moment
    /// after it is told where the file is, so its word can come late:
    /// - when the file has already left the dock, a quick pass across an
    ///   icon. Heard then, it would start a wait that nothing ends and
    ///   bring a window forward for a file long gone (KD-302);
    /// - when the file has left and is back within milliseconds, over
    ///   plain glass: the file is over the dock again, and the word is
    ///   still about where it was a visit ago (KD-313).
    ///
    /// So only a word about the visit that is on is heard.
    pub fn on_icon(&mut self, app: Option<String>, visit: u32, now: u64) -> Option<Wait> {
        if !self.hears(visit) {
            return None;
        }
        self.over(app.map(Target::App), now)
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

/// A place on a window's page where a dropped file is taken (the File
/// shelf's tile in the dock), in the window's own pixels as the page
/// counts them. The right and bottom edges are the first pixels outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Whether a file let go at `at` would be taken: whether one of the
/// window's `places` is there. A drag is answered Copy there and None
/// everywhere else, so the pointer never promises a copy where a drop
/// does nothing (KD-300). Windows only hands over a drop where the last
/// answer was not None, so this is also what lets a drop through.
#[must_use]
pub fn taken_at(places: &[Place], at: (i32, i32)) -> bool {
    places.iter().any(|place| {
        at.0 >= place.left && at.0 < place.right && at.1 >= place.top && at.1 < place.bottom
    })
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

    const TILE: Place = Place {
        left: 400,
        top: 20,
        right: 448,
        bottom: 68,
    };

    #[test]
    fn a_file_is_taken_on_the_shelf_s_tile_and_nowhere_else() {
        assert!(taken_at(&[TILE], (424, 44)));
        // An app's icon beside it, and the dock's bare glass.
        assert!(!taken_at(&[TILE], (315, 44)));
        assert!(!taken_at(&[TILE], (424, 80)));
        // A dock with no shelf on it takes a file nowhere.
        assert!(!taken_at(&[], (424, 44)));
    }

    #[test]
    fn a_place_ends_one_pixel_before_its_right_and_bottom_edges() {
        assert!(taken_at(&[TILE], (400, 20)));
        assert!(taken_at(&[TILE], (447, 67)));
        assert!(!taken_at(&[TILE], (448, 44)));
        assert!(!taken_at(&[TILE], (424, 68)));
        assert!(!taken_at(&[TILE], (399, 44)));
        assert!(!taken_at(&[TILE], (424, 19)));
    }

    #[test]
    fn any_of_a_window_s_places_takes_a_file_and_an_empty_one_takes_none() {
        let other = Place {
            left: 600,
            top: 100,
            right: 800,
            bottom: 300,
        };
        assert!(taken_at(&[TILE, other], (700, 200)));
        assert!(taken_at(&[TILE, other], (424, 44)));
        assert!(!taken_at(&[TILE, other], (500, 200)));
        // A place with no size, as a tile that is not laid out yet.
        let none = Place {
            left: 10,
            top: 10,
            right: 10,
            bottom: 10,
        };
        assert!(!taken_at(&[none], (10, 10)));
    }

    #[test]
    fn the_page_s_word_after_the_file_has_left_starts_no_wait() {
        let mut hold = Hold::new();
        let visit = hold.arrived();
        let wait = Wait {
            turn: 1,
            ms: HOLD_MS,
        };
        assert_eq!(hold.on_icon(Some("notepad".into()), visit, 0), Some(wait));
        // The file leaves the dock 30 ms later: a quick pass.
        hold.left(30);
        // The page's answer to the last place it was told comes after.
        assert_eq!(hold.on_icon(Some("notepad".into()), visit, 40), None);
        assert_eq!(hold.target(), None);
        // Nothing is due, however long anyone waits.
        assert_eq!(hold.due(wait.turn, 700), None);
        assert_eq!(hold.due(wait.turn + 1, 2_000), None);
    }

    #[test]
    fn twenty_quick_passes_over_an_icon_bring_nothing_forward() {
        let mut hold = Hold::new();
        let mut waits = Vec::new();
        for pass in 0..20_u64 {
            let at = pass * 100;
            let visit = hold.arrived();
            waits.extend(hold.on_icon(Some("notepad".into()), visit, at));
            hold.left(at + 20);
            // Each pass's late word, and one that comes twice.
            waits.extend(hold.on_icon(Some("notepad".into()), visit, at + 35));
            waits.extend(hold.on_icon(Some("notepad".into()), visit, at + 50));
        }
        assert_eq!(waits.len(), 20);
        for wait in waits {
            assert_eq!(hold.due(wait.turn, 10_000), None);
        }
    }

    #[test]
    fn a_file_that_comes_back_over_the_dock_is_heard_again() {
        let mut hold = Hold::new();
        let first = hold.arrived();
        hold.left(10);
        assert_eq!(hold.on_icon(Some("notepad".into()), first, 20), None);
        let second = hold.arrived();
        assert_ne!(first, second);
        let wait = hold.on_icon(Some("notepad".into()), second, 100);
        assert!(wait.is_some());
        let wait = wait.unwrap_or(Wait { turn: 0, ms: 0 });
        assert_eq!(
            hold.due(wait.turn, 100 + HOLD_MS),
            Some(Target::App("notepad".into()))
        );
    }

    #[test]
    fn a_preview_counts_though_the_file_is_off_the_dock_s_window() {
        // The previews are a window of their own: the file is over them,
        // not over the dock, and a rest on one still picks it.
        let mut hold = Hold::new();
        hold.arrived();
        hold.left(10);
        let wait = hold.over(Some(Target::Tile("w1".into())), 20);
        assert!(wait.is_some());
        let wait = wait.unwrap_or(Wait { turn: 0, ms: 0 });
        assert_eq!(
            hold.due(wait.turn, 20 + HOLD_MS),
            Some(Target::Tile("w1".into()))
        );
    }

    #[test]
    fn a_late_word_about_an_icon_is_not_heard_once_the_file_is_back_over_plain_glass() {
        // KD-313: the file crosses an icon, leaves the dock and is back
        // over plain glass within milliseconds. The file is over the dock
        // again when the page's word about the icon arrives.
        let mut hold = Hold::new();
        let first = hold.arrived();
        hold.left(8);
        let second = hold.arrived();
        // The word about the first visit's icon, 4 ms after the return.
        assert_eq!(hold.on_icon(Some("notepad".into()), first, 16), None);
        assert_eq!(hold.target(), None);
        // The page's "no icon" for the leave is as stale, and does no harm.
        assert_eq!(hold.on_icon(None, first, 17), None);
        // What the page says of this visit is heard: plain glass, nothing.
        assert_eq!(hold.on_icon(None, second, 18), None);
        assert_eq!(hold.target(), None);
        // And an icon of this visit counts as ever.
        let wait = hold.on_icon(Some("paint".into()), second, 40);
        assert!(wait.is_some());
        let wait = wait.unwrap_or(Wait { turn: 0, ms: 0 });
        assert_eq!(
            hold.due(wait.turn, 40 + HOLD_MS),
            Some(Target::App("paint".into()))
        );
    }

    #[test]
    fn moving_about_on_the_dock_is_one_visit() {
        let mut hold = Hold::new();
        let visit = hold.arrived();
        assert_eq!(hold.arrived(), visit);
        assert_eq!(hold.arrived(), visit);
        hold.left(5);
        assert_eq!(hold.arrived(), visit + 1);
    }
}
