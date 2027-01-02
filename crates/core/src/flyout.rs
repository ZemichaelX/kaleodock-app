//! Everything that opens beside the dock (menus, the tooltip, and later
//! toasts and the calendar) sits the same way: the flyout gap
//! (`dock/flyout-gap`, 12 px) off the glass on the side away from the
//! screen edge, centred on its icon, and slid along the dock just enough to
//! stay 8 px inside the screen. It never covers the dock. Pure logic.

use std::time::Duration;

use crate::appbar::{Edge, Rect, to_px};
use crate::tokens::DOCK_FLYOUT_GAP;

/// The least gap between a part and the screen's sides, in DIP.
pub const SIDE_DIP: f64 = 8.0;
/// The tooltip's corner radius (Figma "Dock tooltip" 682:56978), in DIP.
pub const TOOLTIP_RADIUS_DIP: f64 = 10.0;
/// An app dragged off the dock (Figma "Lifted outside" 682:56984): its
/// 48 px glass tile follows the pointer, held 30 px in from the tile's top
/// left, with the "Let go to cancel" label under it. The window is the tile
/// and the label, centred, with room at the sides and bottom for the
/// label's drop shadow (Flyout.css). In DIP.
pub const GHOST_TILE_DIP: f64 = 48.0;
pub const GHOST_HOLD_DIP: f64 = 30.0;

/// Where a part of `size_dip` goes, in physical pixels, for a dock on
/// `edge` whose glass is at `glass`, on `monitor`, for the icon centred at
/// `center`: the flyout gap off the glass on the screen side, centred on
/// the icon, slid along the dock to stay [`SIDE_DIP`] inside the screen.
#[must_use]
pub fn place(
    edge: Edge,
    glass: Rect,
    monitor: Rect,
    center: (i32, i32),
    size_dip: (f64, f64),
    scale: f64,
) -> Rect {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let gap = to_px(DOCK_FLYOUT_GAP, scale);
    let side = to_px(SIDE_DIP, scale);
    let width = to_px(size_dip.0, scale);
    let height = to_px(size_dip.1, scale);
    // Along the dock: centred on the icon, kept on the screen.
    let along = |centre: i32, size: i32, low: i32, high: i32| {
        let start = centre - size / 2;
        start.clamp(low + side, (high - side - size).max(low + side))
    };
    let (left, top) = match edge {
        Edge::Bottom => (
            along(center.0, width, monitor.left, monitor.right),
            glass.top - gap - height,
        ),
        Edge::Top => (
            along(center.0, width, monitor.left, monitor.right),
            glass.bottom + gap,
        ),
        Edge::Left => (
            glass.right + gap,
            along(center.1, height, monitor.top, monitor.bottom),
        ),
        Edge::Right => (
            glass.left - gap - width,
            along(center.1, height, monitor.top, monitor.bottom),
        ),
    };
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// The centre to give [`place`] so a part of `size_dip` starts where
/// `anchor` starts along the dock (its left on a top or bottom dock, its
/// top on a side dock), as Start search lines up with the Start button
/// (Figma 689:64611), instead of centring on it.
#[must_use]
pub fn start_aligned(anchor: Rect, size_dip: (f64, f64), scale: f64) -> (i32, i32) {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    (
        anchor.left + to_px(size_dip.0, scale) / 2,
        anchor.top + to_px(size_dip.1, scale) / 2,
    )
}

/// How tall a part beside the dock can be, in DIP: from the flyout gap
/// off the glass to [`SIDE_DIP`] inside the screen's far edge, or the
/// screen less both sides for a side dock.
#[must_use]
pub fn room(edge: Edge, glass: Rect, monitor: Rect, scale: f64) -> f64 {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let gap = to_px(DOCK_FLYOUT_GAP, scale);
    let side = to_px(SIDE_DIP, scale);
    let px = match edge {
        Edge::Bottom => glass.top - gap - monitor.top - side,
        Edge::Top => monitor.bottom - side - glass.bottom - gap,
        Edge::Left | Edge::Right => monitor.height() - 2 * side,
    };
    f64::from(px.max(0)) / scale
}

/// How wide a part beside the dock can be, in DIP: the screen less
/// [`SIDE_DIP`] on both sides, or for a side dock from the flyout gap off
/// the glass to the far side. A portrait screen at 175% has 617 DIP.
#[must_use]
pub fn across(edge: Edge, glass: Rect, monitor: Rect, scale: f64) -> f64 {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let gap = to_px(DOCK_FLYOUT_GAP, scale);
    let side = to_px(SIDE_DIP, scale);
    let px = match edge {
        Edge::Bottom | Edge::Top => monitor.width() - 2 * side,
        Edge::Left => monitor.right - side - glass.right - gap,
        Edge::Right => glass.left - gap - monitor.left - side,
    };
    f64::from(px.max(0)) / scale
}

/// An open panel's window and its card in it. The window takes all the room
/// beside the dock when the panel opens and stays put until it has closed;
/// only the card in it changes size. Resizing the window instead moved its
/// top left, and what was drawn moved with it before the page could draw
/// anew: the old card stood at the top of the new place for a frame
/// (KD-416). In physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelFrame {
    /// The window on the screen.
    pub window: Rect,
    /// From the card's bottom edge to the window's, less where the card
    /// needs that room itself. As much as the window is tall holds the card
    /// at the top.
    pub foot: i32,
}

impl PanelFrame {
    /// For a panel that opens at `placed` ([`place`]) in `window`, with the
    /// dock on `edge`: its edge at the dock stays where it is, and beside a
    /// side dock its bottom edge does.
    #[must_use]
    pub fn new(edge: Edge, window: Rect, placed: Rect) -> Self {
        let foot = match edge {
            Edge::Bottom => 0,
            Edge::Top => window.height(),
            Edge::Left | Edge::Right => (window.bottom - placed.bottom).max(0),
        };
        Self { window, foot }
    }

    /// Where a card of `size` is on the screen: never past the window.
    #[must_use]
    pub fn card(&self, (width, height): (i32, i32)) -> Rect {
        let Self { window, foot } = *self;
        let width = width.min(window.width());
        let height = height.min(window.height());
        let bottom = window.bottom - foot.min(window.height() - height);
        Rect {
            left: window.left,
            top: bottom - height,
            right: window.left + width,
            bottom,
        }
    }

    /// `card` in the window's own pixels.
    #[must_use]
    pub fn inside(&self, card: Rect) -> Rect {
        let (x, y) = (self.window.left, self.window.top);
        Rect {
            left: card.left - x,
            top: card.top - y,
            right: card.right - x,
            bottom: card.bottom - y,
        }
    }
}

/// The smallest rectangle around both.
#[must_use]
pub fn around(a: Rect, b: Rect) -> Rect {
    Rect {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}

/// A card gliding from one size to another, `part` (0 to 1) of its time in:
/// the page's own curve (`--kd-ease-standard`), so its glass and shadow
/// keep step with what the page draws.
#[must_use]
pub fn glide(from: Rect, to: Rect, part: f64) -> Rect {
    let along = ease_standard(part);
    let at = |from: i32, to: i32| {
        let at = f64::from(from) + f64::from(to - from) * along;
        // Between two pixels on the screen.
        #[allow(clippy::cast_possible_truncation)]
        let at = at.round() as i32;
        at
    };
    Rect {
        left: at(from.left, to.left),
        top: at(from.top, to.top),
        right: at(from.right, to.right),
        bottom: at(from.bottom, to.bottom),
    }
}

/// CSS `cubic-bezier(0.2, 0.8, 0.2, 1)`.
fn ease_standard(part: f64) -> f64 {
    const X: (f64, f64) = (0.2, 0.2);
    const Y: (f64, f64) = (0.8, 1.0);
    if !part.is_finite() || part >= 1.0 {
        return 1.0;
    }
    if part <= 0.0 {
        return 0.0;
    }
    let curve = |(a, b): (f64, f64), t: f64| {
        let left = 1.0 - t;
        3.0 * left * left * t * a + 3.0 * left * t * t * b + t * t * t
    };
    // The curve's x only grows: halving finds where it is `part`.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let middle = f64::midpoint(low, high);
        if curve(X, middle) < part {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve(Y, f64::midpoint(low, high))
}

/// Where the dragged tile and its label go, a window of `size` physical
/// pixels with the pointer at `pointer`: the tile is centred at the top of
/// the window (the room for the label's shadow is the same on both sides)
/// and the pointer holds it [`GHOST_HOLD_DIP`] in.
#[must_use]
pub fn ghost_at(pointer: (i32, i32), size: (i32, i32), scale: f64) -> Rect {
    let tile = to_px(GHOST_TILE_DIP, scale);
    let hold = to_px(GHOST_HOLD_DIP, scale);
    let left = pointer.0 - (size.0 - tile) / 2 - hold;
    let top = pointer.1 - hold;
    Rect {
        left,
        top,
        right: left + size.0,
        bottom: top + size.1,
    }
}

/// How long a click made before its panel could open is kept at most.
/// The popups' window comes about a second after the dock, a little later
/// on a slow start; past this, a panel that opened would come out of
/// nowhere.
pub const EARLY_CLICK_KEPT: Duration = Duration::from_secs(10);

/// A click on a tile while no panel can open yet: the last one is kept.
/// A second click on the same tile takes the first back, as it would have
/// closed the panel the first had opened. `kept` is what was kept so far.
#[must_use]
pub fn early_click<T: PartialEq>(kept: Option<T>, clicked: T) -> Option<T> {
    match kept {
        Some(kept) if kept == clicked => None,
        _ => Some(clicked),
    }
}

/// Whether a kept click still opens its panel now that it can: only while
/// whoever clicked is still at the dock (`still_there`: the pointer is on
/// the dock, or the dock has the keyboard for a click made with Enter),
/// and not long after.
#[must_use]
pub fn early_click_stands(age: Duration, still_there: bool) -> bool {
    still_there && age <= EARLY_CLICK_KEPT
}

/// Whether what is open in `window` stays, with `front` in front: that is
/// `window` itself, or `also` (the dock, for Edit dock's panel). `top` gives
/// the top-level window that a window lies in. A program that reads the
/// screen and presses or focuses something in the page brings the page's own
/// child window to the front for a few milliseconds, and Windows says then
/// that ours isn't the active one any more (KD-628).
#[must_use]
pub fn stays_open<W: PartialEq>(
    front: W,
    top: impl FnOnce(W) -> W,
    window: &W,
    also: Option<&W>,
) -> bool {
    let front = top(front);
    front == *window || Some(&front) == also
}

/// What is in front while a menu or a panel of ours shows without having got
/// the keyboard (KD-659, KD-675).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InFront<W> {
    /// The top-level window; `None` while Windows has none in front.
    pub window: Option<W>,
    /// It is Windows' own Start or search.
    pub start: bool,
}

/// What to do about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unheld {
    /// Nothing changed.
    Wait,
    /// What kept the keyboard is gone: ask for it once more.
    Again,
    /// The user went on elsewhere, or it lies under Start: it closes.
    Close,
}

/// The longest ours may lie under a Start that was told to close.
pub const UNDER_START: Duration = Duration::from_millis(900);

/// A popup of ours shows and something else has the keyboard, so losing it
/// can't close the popup. `then` was in front as Windows refused, `now` is;
/// `pressed`: a mouse button went down outside the popup and the dock;
/// `since`: how long it has been like this.
#[must_use]
pub fn unheld<W: PartialEq>(
    then: &InFront<W>,
    now: &InFront<W>,
    pressed: bool,
    since: Duration,
) -> Unheld {
    if pressed {
        return Unheld::Close;
    }
    if now.window.is_none() {
        // Between two windows Windows has none in front for a moment.
        return Unheld::Wait;
    }
    if now.start {
        // Two on top of each other is what the user must never be left with.
        return if then.start && since < UNDER_START {
            Unheld::Wait
        } else {
            Unheld::Close
        };
    }
    if then.start {
        return Unheld::Again;
    }
    if now.window == then.window {
        Unheld::Wait
    } else {
        Unheld::Close
    }
}

/// What a panel that is drawn but still hidden waits for: the screen behind
/// it is read while its page draws it in a guessed look, and it shows once
/// both are done and the page has drawn it in the look that was read
/// (KD-428). Times are from the panel's opening.
#[derive(Debug, Clone, Copy)]
pub struct Unseen<L> {
    look: L,
    read: Option<Duration>,
    drawn: Option<(Duration, L)>,
    relooked: bool,
}

impl<L: Copy + PartialEq> Unseen<L> {
    /// In the look `guess` until what is behind it has been read.
    pub fn guessed(guess: L) -> Self {
        Self {
            look: guess,
            read: None,
            drawn: None,
            relooked: false,
        }
    }

    /// In `look`, whatever is behind it.
    pub fn known(look: L) -> Self {
        Self {
            read: Some(Duration::ZERO),
            ..Self::guessed(look)
        }
    }

    pub fn look(&self) -> L {
        self.look
    }

    /// Nothing behind it has been read yet: its look is a guess.
    pub fn is_guess(&self) -> bool {
        self.read.is_none()
    }

    /// It takes `look` for another reason. `true`: the page has to hear it.
    pub fn take(&mut self, look: L) -> bool {
        let other = self.look != look;
        self.look = look;
        other
    }

    /// The screen behind it was read, `after` its opening, and asks for
    /// `look`. `true`: not the guess, so the page has to hear it. Only the
    /// first reading counts.
    pub fn was_read(&mut self, after: Duration, look: L) -> bool {
        if !self.is_guess() {
            return false;
        }
        self.read = Some(after);
        self.relooked = self.take(look);
        self.relooked
    }

    /// The page has drawn it in `look`, `after` its opening.
    pub fn was_drawn(&mut self, after: Duration, look: L) {
        let first = self.drawn.map_or(after, |(first, _)| first);
        self.drawn = Some((first, look));
    }

    /// It may show: nothing of it can be seen in another look than its own.
    pub fn may_show(&self) -> bool {
        !self.is_guess() && self.drawn.is_some_and(|(_, look)| look == self.look)
    }

    /// When the reading and the first drawing were done, and whether the
    /// guess was wrong: for the log.
    pub fn parts(&self) -> (Option<Duration>, Option<Duration>, bool) {
        (self.read, self.drawn.map(|(first, _)| first), self.relooked)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_popup_without_the_keyboard_closes_when_the_user_goes_on() {
        use super::{InFront, UNDER_START, Unheld, unheld};
        let ms = Duration::from_millis;
        let app = |id: u32| InFront {
            window: Some(id),
            start: false,
        };
        let start = InFront {
            window: Some(9),
            start: true,
        };
        let none = InFront {
            window: None,
            start: false,
        };
        // KD-659: another program kept the keyboard.
        assert_eq!(unheld(&app(1), &app(1), false, ms(5_000)), Unheld::Wait);
        assert_eq!(unheld(&app(1), &none, false, ms(5_000)), Unheld::Wait);
        assert_eq!(unheld(&app(1), &app(1), true, ms(50)), Unheld::Close);
        assert_eq!(unheld(&app(1), &app(2), false, ms(50)), Unheld::Close);
        // The Windows key while it shows: never both.
        assert_eq!(unheld(&app(1), &start, false, ms(50)), Unheld::Close);
        // KD-675: Start was open and has been told to close.
        assert_eq!(unheld(&start, &start, false, ms(50)), Unheld::Wait);
        assert_eq!(unheld(&start, &app(1), false, ms(50)), Unheld::Again);
        assert_eq!(unheld(&start, &start, false, UNDER_START), Unheld::Close);
        assert_eq!(unheld(&start, &none, false, ms(50)), Unheld::Wait);
    }

    #[test]
    fn a_panel_shows_once_it_is_read_and_drawn_in_that_look() {
        let ms = Duration::from_millis;
        // The guess holds: whichever comes last shows it.
        let mut panel = Unseen::guessed("light");
        assert!(!panel.was_read(ms(40), "light"));
        assert!(!panel.may_show());
        panel.was_drawn(ms(50), "light");
        assert!(panel.may_show());
        let mut panel = Unseen::guessed("light");
        panel.was_drawn(ms(50), "light");
        assert!(!panel.may_show(), "still a guess");
        assert!(!panel.was_read(ms(60), "light"));
        assert!(panel.may_show());
        assert_eq!(panel.parts(), (Some(ms(60)), Some(ms(50)), false));
    }

    #[test]
    fn a_wrong_guess_is_never_shown() {
        let ms = Duration::from_millis;
        for drawn_first in [false, true] {
            let mut panel = Unseen::guessed("light");
            if drawn_first {
                panel.was_drawn(ms(30), "light");
            }
            assert!(panel.was_read(ms(40), "dark"), "the page has to hear it");
            assert!(!panel.may_show());
            // The page's word from before it heard.
            panel.was_drawn(ms(41), "light");
            assert!(!panel.may_show());
            panel.was_drawn(ms(45), "dark");
            assert!(panel.may_show());
            assert_eq!(panel.look(), "dark");
            // A second reading, too late, changes nothing.
            assert!(!panel.was_read(ms(90), "light"));
            assert!(panel.may_show());
        }
    }

    #[test]
    fn a_panel_with_nothing_to_read_waits_for_its_page_alone() {
        let mut panel = Unseen::known("solid");
        assert!(!panel.is_guess() && !panel.may_show());
        panel.was_drawn(Duration::from_millis(30), "solid");
        assert!(panel.may_show());
        // It turned solid, or back, while it was drawn.
        assert!(panel.take("glass"));
        assert!(!panel.may_show());
    }

    use super::*;

    const MONITOR: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1200,
    };
    const GLASS: Rect = Rect {
        left: 600,
        top: 1100,
        right: 1300,
        bottom: 1178,
    };

    fn sized(edge: Edge, center: (i32, i32), height: f64) -> Rect {
        place(edge, GLASS, MONITOR, center, (380.0, height), 1.0)
    }

    /// The window of a panel that opened `height` tall, and its frame.
    fn opened(edge: Edge, center: (i32, i32), height: f64) -> PanelFrame {
        let window = sized(edge, center, room(edge, GLASS, MONITOR, 1.0));
        PanelFrame::new(edge, window, sized(edge, center, height))
    }

    #[test]
    fn a_panel_opens_where_it_always_did_in_a_window_that_takes_the_room() {
        for edge in [Edge::Bottom, Edge::Left, Edge::Right] {
            for center in [(700, 60), (900, 640), (1900, 1190)] {
                for height in [120.0, 480.0, 900.0] {
                    let frame = opened(edge, center, height);
                    let placed = sized(edge, center, height);
                    let card = frame.card((placed.width(), placed.height()));
                    assert_eq!(card, placed, "{edge:?} {center:?} {height}");
                    assert_eq!(around(frame.window, card), frame.window);
                }
            }
        }
    }

    #[test]
    fn a_panel_that_changes_size_keeps_its_edge_at_the_dock() {
        let up = opened(Edge::Bottom, (900, 1139), 200.0);
        let (short, tall) = (up.card((380, 200)), up.card((380, 700)));
        assert_eq!(short.bottom, GLASS.top - 12);
        assert_eq!((tall.bottom, tall.left), (short.bottom, short.left));
        assert_eq!(tall.top, short.top - 500);

        let top = Rect {
            left: 600,
            top: 22,
            right: 1300,
            bottom: 100,
        };
        let window = Rect {
            left: 760,
            top: 112,
            right: 1140,
            bottom: 1192,
        };
        let down = PanelFrame::new(
            Edge::Top,
            window,
            place(Edge::Top, top, MONITOR, (950, 60), (380.0, 200.0), 1.0),
        );
        assert_eq!(down.card((380, 200)).top, 112);
        assert_eq!(down.card((380, 700)).top, 112);
        assert_eq!(down.card((380, 700)).bottom, 812);
    }

    #[test]
    fn beside_a_side_dock_the_bottom_edge_stays_while_there_is_room_above() {
        let side = opened(Edge::Left, (30, 600), 200.0);
        assert_eq!(side.card((380, 200)).bottom, 700);
        assert_eq!(side.card((380, 500)).bottom, 700);
        // 8 px from the top is as far as it goes: then it grows down.
        assert_eq!(side.card((380, 900)).top, 8);
        assert_eq!(side.card((380, 900)).bottom, 908);
        assert_eq!(side.card((380, 200)).bottom, 700);
    }

    #[test]
    fn a_card_never_leaves_its_window() {
        let frame = opened(Edge::Bottom, (900, 1139), 200.0);
        assert_eq!(frame.card((9000, 9000)), frame.window);
        let inside = frame.inside(frame.card((380, 200)));
        assert_eq!(inside.bottom, frame.window.height());
        assert_eq!((inside.left, inside.height()), (0, 200));
    }

    #[test]
    fn a_glide_goes_one_way_with_its_bottom_still() {
        let frame = opened(Edge::Bottom, (900, 1139), 200.0);
        let (from, to) = (frame.card((380, 200)), frame.card((380, 700)));
        assert_eq!(glide(from, to, 0.0), from);
        assert_eq!(glide(from, to, 1.0), to);
        assert_eq!(glide(from, to, f64::NAN), to);
        let mut top = from.top;
        for step in 1..=100 {
            let at = glide(from, to, f64::from(step) / 100.0);
            assert!(at.top <= top && at.top >= to.top, "{step}");
            assert_eq!(
                (at.bottom, at.left, at.right),
                (from.bottom, from.left, from.right)
            );
            top = at.top;
        }
        // Past the middle of its way well before the middle of its time,
        // as the page's curve is: 0.95 of the way at half time.
        assert!((ease_standard(0.5) - 0.95).abs() < 0.02);
    }

    #[test]
    fn the_glide_is_the_pages_own_curve() {
        let tokens = include_str!("../../../src/styles/tokens.css");
        assert!(tokens.contains("--kd-ease-standard: cubic-bezier(0.2, 0.8, 0.2, 1);"));
    }

    #[test]
    fn start_search_lines_up_with_the_start_button() {
        let start = Rect {
            left: 610,
            top: 1109,
            right: 665,
            bottom: 1164,
        };
        // 680 x 560 DIP at 125% is 850 x 700 px.
        let center = start_aligned(start, (680.0, 560.0), 1.25);
        let at = place(Edge::Bottom, GLASS, MONITOR, center, (680.0, 560.0), 1.25);
        assert_eq!(at.left, 610);
        assert_eq!(at.width(), 850);
        assert_eq!(at.bottom, GLASS.top - 15);
        let side = place(Edge::Left, GLASS, MONITOR, center, (680.0, 560.0), 1.25);
        assert_eq!(side.top, 1200 - 10 - 700);
    }

    #[test]
    fn room_is_what_lies_between_the_gap_and_the_far_edge() {
        // 1100 - 15 - 10 = 1075 px at 125%: 860 DIP.
        assert!((room(Edge::Bottom, GLASS, MONITOR, 1.25) - 860.0).abs() < 1e-9);
        let top = Rect {
            left: 600,
            top: 0,
            right: 1300,
            bottom: 78,
        };
        assert!((room(Edge::Top, top, MONITOR, 1.0) - (1200.0 - 8.0 - 78.0 - 12.0)).abs() < 1e-9);
        assert!((room(Edge::Left, GLASS, MONITOR, 1.0) - 1184.0).abs() < 1e-9);
    }

    #[test]
    fn a_bottom_dock_part_is_centred_over_its_icon_above_the_gap() {
        // 125%: 256 x 100 DIP is 320 x 125 px, the gap 12 x 1.25 = 15 px.
        let at = place(
            Edge::Bottom,
            GLASS,
            MONITOR,
            (900, 1139),
            (256.0, 100.0),
            1.25,
        );
        assert_eq!(
            at,
            Rect {
                left: 740,
                top: 960,
                right: 1060,
                bottom: 1085
            }
        );
    }

    #[test]
    fn a_part_near_the_screen_edge_slides_along_the_dock_to_stay_on_it() {
        let left = place(
            Edge::Bottom,
            GLASS,
            MONITOR,
            (20, 1139),
            (256.0, 100.0),
            1.0,
        );
        assert_eq!(left.left, 8);
        let right = place(
            Edge::Bottom,
            GLASS,
            MONITOR,
            (1910, 1139),
            (256.0, 100.0),
            1.0,
        );
        assert_eq!(right.right, 1912);
    }

    #[test]
    fn other_edges_open_on_the_screen_side_of_the_dock() {
        let top = place(Edge::Top, GLASS, MONITOR, (900, 1139), (256.0, 100.0), 1.0);
        assert_eq!((top.left, top.top), (772, 1190));
        let side = Rect {
            left: 8,
            top: 300,
            right: 70,
            bottom: 900,
        };
        let left = place(Edge::Left, side, MONITOR, (39, 500), (256.0, 100.0), 1.0);
        assert_eq!((left.left, left.top), (82, 450));
        let right = place(Edge::Right, side, MONITOR, (39, 1190), (256.0, 100.0), 1.0);
        assert_eq!((right.right, right.bottom), (-4, 1192));
    }

    /// The dock's glass at 125% on each edge of [`MONITOR`]: 78 px deep,
    /// 10 px in, its whole length less that gap.
    const DOCKS: [(Edge, Rect); 4] = [
        (
            Edge::Bottom,
            Rect {
                left: 40,
                top: 1112,
                right: 1880,
                bottom: 1190,
            },
        ),
        (
            Edge::Top,
            Rect {
                left: 40,
                top: 10,
                right: 1880,
                bottom: 88,
            },
        ),
        (
            Edge::Left,
            Rect {
                left: 10,
                top: 10,
                right: 88,
                bottom: 1190,
            },
        ),
        (
            Edge::Right,
            Rect {
                left: 1832,
                top: 10,
                right: 1910,
                bottom: 1190,
            },
        ),
    ];

    #[test]
    fn on_every_edge_a_part_opens_toward_the_screen_and_stays_on_it() {
        let margin = to_px(SIDE_DIP, 1.25);
        let gap = to_px(DOCK_FLYOUT_GAP, 1.25);
        // A menu, the Control Center, search at its full height, a tooltip.
        for size in [
            (256.0_f64, 252.0_f64),
            (360.0, 420.0),
            (680.0, 560.0),
            (79.0, 32.0),
        ] {
            for (edge, glass) in DOCKS {
                let size = (size.0, size.1.min(room(edge, glass, MONITOR, 1.25)));
                // Its icon at either end of the dock, and in the middle.
                for along in [glass.left + 30, 960, glass.right - 30] {
                    for down in [glass.top + 30, 600, glass.bottom - 30] {
                        let at = place(edge, glass, MONITOR, (along, down), size, 1.25);
                        let off = match edge {
                            Edge::Bottom => glass.top - at.bottom,
                            Edge::Top => at.top - glass.bottom,
                            Edge::Left => at.left - glass.right,
                            Edge::Right => glass.left - at.right,
                        };
                        assert_eq!(off, gap, "{edge:?} {size:?}");
                        assert!(
                            at.left >= margin
                                && at.top >= margin
                                && at.right <= MONITOR.right - margin
                                && at.bottom <= MONITOR.bottom - margin,
                            "{edge:?} {size:?} {at:?}"
                        );
                    }
                }
            }
        }
    }

    /// KD-116: 680 DIP is more than a portrait screen has at 175%, and at
    /// 150% beside a dock on its side.
    #[test]
    fn search_stays_on_a_portrait_screen() {
        for monitor in [
            Rect {
                left: 0,
                top: 0,
                right: 1080,
                bottom: 1920,
            },
            // Left of the main screen.
            Rect {
                left: -1080,
                top: -300,
                right: 0,
                bottom: 1620,
            },
        ] {
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
                let (gap, deep) = (to_px(8.0, scale), to_px(76.0, scale));
                let (left, right) = (monitor.left + gap, monitor.right - gap);
                let (top, bottom) = (monitor.top + gap, monitor.bottom - gap);
                let all = Rect {
                    left,
                    top,
                    right,
                    bottom,
                };
                let docks = [
                    (
                        Edge::Bottom,
                        Rect {
                            top: bottom - deep,
                            ..all
                        },
                    ),
                    (
                        Edge::Top,
                        Rect {
                            bottom: top + deep,
                            ..all
                        },
                    ),
                    (
                        Edge::Left,
                        Rect {
                            right: left + deep,
                            ..all
                        },
                    ),
                    (
                        Edge::Right,
                        Rect {
                            left: right - deep,
                            ..all
                        },
                    ),
                ];
                for (edge, glass) in docks {
                    let size = (
                        across(edge, glass, monitor, scale).min(680.0),
                        room(edge, glass, monitor, scale).min(560.0),
                    );
                    let at = place(edge, glass, monitor, (glass.left, glass.top), size, scale);
                    let margin = to_px(SIDE_DIP, scale);
                    assert!(
                        at.left >= monitor.left + margin
                            && at.right <= monitor.right - margin
                            && at.top >= monitor.top + margin
                            && at.bottom <= monitor.bottom - margin,
                        "{edge:?} at {scale}: {at:?}"
                    );
                    let covers = at.left < glass.right
                        && at.right > glass.left
                        && at.top < glass.bottom
                        && at.bottom > glass.top;
                    assert!(!covers, "{edge:?} at {scale}: over the dock");
                }
            }
        }
    }

    #[test]
    fn on_a_side_dock_a_part_is_centred_on_its_icon_or_starts_with_it() {
        for (edge, glass) in [DOCKS[2], DOCKS[3]] {
            let middle = place(edge, glass, MONITOR, (49, 600), (256.0, 200.0), 1.25);
            assert_eq!((middle.top, middle.bottom), (475, 725), "{edge:?}");
            // Start search starts level with the Start button.
            let start = Rect {
                left: glass.left + 12,
                top: 23,
                right: glass.left + 67,
                bottom: 78,
            };
            let center = start_aligned(start, (680.0, 560.0), 1.25);
            let search = place(edge, glass, MONITOR, center, (680.0, 560.0), 1.25);
            assert_eq!(search.top, start.top, "{edge:?}");
        }
    }

    #[test]
    fn a_tooltip_sits_the_flyout_gap_above_the_glass_centred_on_its_icon() {
        // Figma 683:57237: "Notepad" is 79 x 32 at 100%: 12 px above the
        // glass, centred on the 44 px slot.
        let at = place(Edge::Bottom, GLASS, MONITOR, (900, 1139), (79.0, 32.0), 1.0);
        assert_eq!(
            at,
            Rect {
                left: 861,
                top: 1056,
                right: 940,
                bottom: 1088
            }
        );
        // 125%: 99 x 40 px, 15 px above the glass.
        let at = place(
            Edge::Bottom,
            GLASS,
            MONITOR,
            (900, 1139),
            (79.0, 32.0),
            1.25,
        );
        assert_eq!((at.top, at.bottom, at.width()), (1045, 1085, 99));
    }

    #[test]
    fn a_tooltip_by_the_screen_edge_slides_to_stay_8_px_inside() {
        let at = place(Edge::Bottom, GLASS, MONITOR, (4, 1139), (120.0, 32.0), 1.0);
        assert_eq!(at.left, 8);
        let at = place(
            Edge::Bottom,
            GLASS,
            MONITOR,
            (1916, 1139),
            (120.0, 32.0),
            1.5,
        );
        assert_eq!(at.right, 1908);
    }

    #[test]
    fn a_tile_dragged_off_the_dock_is_held_where_figma_draws_the_pointer() {
        // Figma 683:58167: tile 48 x 48, "Let go to cancel" 112 x 32 at
        // 58; with 32 px for the label's shadow either side and 44 under
        // it the window is 176 x 134 and the tile starts 64 px in.
        let at = ghost_at((500, 400), (176, 134), 1.0);
        assert_eq!(
            at,
            Rect {
                left: 406,
                top: 370,
                right: 582,
                bottom: 504
            }
        );
        // 125%: 220 x 168 px, the tile 60 px, held 38 px in.
        let at = ghost_at((500, 400), (220, 168), 1.25);
        assert_eq!((at.left, at.top), (500 - 80 - 38, 362));
    }

    #[test]
    fn the_last_click_before_a_panel_can_open_is_kept() {
        // Nothing kept yet: the click is.
        assert_eq!(early_click(None, "wifi"), Some("wifi"));
        // Another tile after it: the later one is what the user wants.
        assert_eq!(early_click(Some("wifi"), "clock"), Some("clock"));
        // The same tile twice: open and closed again, so nothing opens.
        assert_eq!(early_click(Some("wifi"), "wifi"), None);
        // And a third click on it opens it after all.
        assert_eq!(
            early_click(early_click(Some("wifi"), "wifi"), "wifi"),
            Some("wifi")
        );
    }

    #[test]
    fn a_kept_click_opens_only_while_the_user_is_still_at_the_dock() {
        let soon = Duration::from_millis(900);
        assert!(early_click_stands(soon, true));
        // The pointer left the dock meanwhile: nothing opens behind it.
        assert!(!early_click_stands(soon, false));
        // Still there, but so long after that it would come out of nowhere.
        assert!(early_click_stands(EARLY_CLICK_KEPT, true));
        assert!(!early_click_stands(
            EARLY_CLICK_KEPT + Duration::from_millis(1),
            true
        ));
    }

    /// KD-628: Edit dock closed for "another app" when a screen reader had
    /// pressed something in it. Another app still closes what is open, and
    /// so does any other window of our own.
    #[test]
    fn what_is_open_stays_while_its_own_page_is_in_front() {
        const POPUPS: u32 = 1;
        const DOCK: u32 = 2;
        const SETTINGS: u32 = 3;
        const NOTEPAD: u32 = 4;
        // A page's own window lies in the window that shows it.
        let top = |window: u32| window % 10;
        let edit = |front| stays_open(front, top, &POPUPS, Some(&DOCK));
        let other = |front| stays_open(front, top, &POPUPS, None);
        for page in [POPUPS, 11] {
            assert!(edit(page) && other(page), "{page}: its own");
        }
        // The dock is what Edit dock edits. It closes every other panel, and
        // a menu.
        for dock in [DOCK, 22] {
            assert!(edit(dock) && !other(dock), "{dock}: the dock");
        }
        for elsewhere in [SETTINGS, 33, NOTEPAD, 44, 0] {
            assert!(!edit(elsewhere) && !other(elsewhere), "{elsewhere}");
        }
    }
}
