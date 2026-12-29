//! The dock's menus (Figma "App menu" 464:27614): their size and where
//! they open. Pure logic; the app shell shows them in a web view card.
//!
//! A menu opens where every part above the dock does
//! ([`crate::flyout::place`]): centred over its icon, the flyout gap off
//! the dock, slid along it to stay on the screen.
//!
//! An app's menu (Figma "App menu - jump list" 826:35045) is wider, and
//! its file groups (Pinned, Recent and the app's own) scroll when the menu
//! would be taller than the room beside the dock less 24 px; its Tasks and
//! actions always show, unless they alone are taller than that. Then the
//! whole menu scrolls: no menu is ever taller than its room.

use crate::appbar::{Edge, Rect};

/// The card's width, padding, row height, heading height ("Recent": 8 px
/// above, a 14 px line, 4 px below) and divider (1 px with 4 px above and
/// below), in DIP.
pub const WIDTH_DIP: f64 = 256.0;
/// An app's menu, with its jump list (Figma 826:35045).
pub const APP_WIDTH_DIP: f64 = 280.0;
pub const PADDING_DIP: f64 = 8.0;
pub const ROW_DIP: f64 = 32.0;
pub const HEADING_DIP: f64 = 26.0;
pub const DIVIDER_DIP: f64 = 9.0;
/// The card's corner radius (Figma: 16), in DIP.
pub const RADIUS_DIP: f64 = 16.0;
/// What a menu leaves between it and the far side of the screen, with the
/// flyout gap on the dock's side (Figma 826:35045: the room less 24 px).
pub const ROOM_MARGIN_DIP: f64 = 24.0;
/// The scrolling part never shrinks below this many rows.
const MIN_SCROLL_ROWS: f64 = 2.0;

/// One part of a menu. Parts are split by dividers, except scrolling parts
/// that follow one another: they share one scrolling area, headed each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub heading: bool,
    pub rows: usize,
    pub scrolls: bool,
}

/// The card's height in DIP for `parts` (empty parts are left out).
#[must_use]
pub fn height_dip(parts: &[Part]) -> f64 {
    let parts: Vec<&Part> = parts.iter().filter(|part| part.rows > 0).collect();
    let mut height = 2.0 * PADDING_DIP;
    for (at, part) in parts.iter().enumerate() {
        let joined = at > 0 && part.scrolls && parts[at - 1].scrolls;
        if at > 0 && !joined {
            height += DIVIDER_DIP;
        }
        #[allow(clippy::cast_precision_loss)] // A few dozen rows at most.
        let rows = part.rows as f64;
        height += rows * ROW_DIP + if part.heading { HEADING_DIP } else { 0.0 };
    }
    height
}

/// The card's height in DIP for `parts` with `room_dip` to fit in. The
/// scrolling area gives up what doesn't fit, down to two rows; what is
/// still too tall scrolls as a whole (Menu.css). Never taller than the
/// room, short of a screen with no room for two rows.
#[must_use]
pub fn fitted_height_dip(parts: &[Part], room_dip: f64) -> f64 {
    let least = 2.0 * PADDING_DIP + MIN_SCROLL_ROWS * ROW_DIP;
    height_dip(parts).min(room_dip.max(least))
}

/// Where a menu may be, in physical pixels: the work area, so another
/// bar's room on the screen stays clear, but up to the monitor's edge on
/// the dock's own side, whose room the dock takes out of the work area.
#[must_use]
pub fn area(edge: Edge, monitor: Rect, work: Rect) -> Rect {
    let mut area = work;
    match edge {
        Edge::Bottom => area.bottom = monitor.bottom,
        Edge::Top => area.top = monitor.top,
        Edge::Left => area.left = monitor.left,
        Edge::Right => area.right = monitor.right,
    }
    area
}

/// The room a menu has, in DIP: from the dock's glass to the far edge of
/// `monitor`, or the part of it it may be on ([`area`]), along it for a
/// dock on a side, less [`ROOM_MARGIN_DIP`].
#[must_use]
pub fn room_dip(edge: Edge, glass: Rect, monitor: Rect, scale: f64) -> f64 {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let px = match edge {
        Edge::Bottom => glass.top - monitor.top,
        Edge::Top => monitor.bottom - glass.bottom,
        Edge::Left | Edge::Right => monitor.bottom - monitor.top,
    };
    f64::from(px.max(0)) / scale - ROOM_MARGIN_DIP
}

/// How far in from a widget's corner its menu opens from the keyboard, in
/// DIP.
const KEYBOARD_IN_DIP: f64 = 16.0;

/// Where a menu of something on the desktop opens, and how large: its corner
/// at `pointer`, as Windows' own menus do, or at the start of `owner` from
/// the keyboard (`None`). To the other side where there is no room, and
/// always whole within `area`. All in physical pixels, but `size_dip`.
#[must_use]
pub fn place_on_desk(
    owner: Rect,
    pointer: Option<(i32, i32)>,
    area: Rect,
    size_dip: (f64, f64),
    scale: f64,
) -> Rect {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let px = |dip: f64| crate::appbar::to_px(dip, scale);
    // A widget can have moved since the click.
    let (x, y) = pointer.map_or_else(
        || {
            (
                owner.left + px(KEYBOARD_IN_DIP),
                owner.top + px(KEYBOARD_IN_DIP),
            )
        },
        |(x, y)| {
            (
                x.clamp(owner.left, owner.right.max(owner.left)),
                y.clamp(owner.top, owner.bottom.max(owner.top)),
            )
        },
    );
    let side = |at: i32, size: i32, low: i32, high: i32| {
        let start = if at + size <= high { at } else { at - size };
        start.clamp(low, (high - size).max(low))
    };
    let (width, height) = (px(size_dip.0), px(size_dip.1));
    let left = side(x, width, area.left, area.right);
    let top = side(y, height, area.top, area.bottom);
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// A menu Kaleo closed by itself, with a Scene that went or an app that is
/// gone, while the user may have just clicked in it. The click goes through
/// the menu's page, so it can come after the menu is off the screen. It was
/// on a row they saw, so it still counts, once, until another menu opens.
#[derive(Debug)]
pub struct PutAway<T>(Option<(u32, T)>);

impl<T> PutAway<T> {
    #[must_use]
    pub const fn new() -> Self {
        Self(None)
    }

    /// Menu `seq` was closed; `chosen` is what its choice does.
    pub fn keep(&mut self, seq: u32, chosen: T) {
        self.0 = Some((seq, chosen));
    }

    /// The page answers for menu `seq`.
    pub fn answer(&mut self, seq: u32) -> Option<T> {
        self.0.take_if(|(of, _)| *of == seq).map(|(_, kept)| kept)
    }

    /// Another menu opens.
    pub fn forget(&mut self) {
        self.0 = None;
    }
}

impl<T> Default for PutAway<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// The rows of a menu that follows a list while it is open ("More apps"):
/// a row keeps its number as others come and go, so a click on its way
/// still means the row it was on.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RowIds(Vec<String>);

impl RowIds {
    #[must_use]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// The number of `key`'s row, a new one the first time.
    pub fn id(&mut self, key: &str) -> u32 {
        let at = self.0.iter().position(|known| known == key);
        let at = at.unwrap_or_else(|| {
            self.0.push(key.to_owned());
            self.0.len() - 1
        });
        u32::try_from(at).unwrap_or(u32::MAX)
    }

    /// What row `id` is for.
    #[must_use]
    pub fn key(&self, id: u32) -> Option<&str> {
        let at = usize::try_from(id).ok()?;
        self.0.get(at).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It opened at the dock, however far away the widget was.
    #[test]
    fn a_widgets_menu_opens_at_the_pointer_and_stays_on_the_screen() {
        // A screen left of the main one, with a dock at the bottom.
        let area = rect(-1920, 0, 0, 1000);
        let size = (WIDTH_DIP, 160.0);
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let px = |dip: f64| crate::appbar::to_px(dip, scale);
            for x in (-1904..=-16).step_by(118) {
                for y in (16..=984).step_by(44) {
                    let widget = rect(x - 16, y - 16, x + 164, y + 164);
                    let at = place_on_desk(widget, Some((x, y)), area, size, scale);
                    assert_eq!((at.width(), at.height()), (px(size.0), px(size.1)));
                    assert!(at.left >= area.left && at.right <= area.right, "{at:?}");
                    assert!(at.top >= area.top && at.bottom <= area.bottom, "{at:?}");
                    // One of its corners is under the pointer.
                    let near = [at.left, at.right].contains(&x) && [at.top, at.bottom].contains(&y);
                    let fits = (x + px(size.0) <= area.right || x - px(size.0) >= area.left)
                        && (y + px(size.1) <= area.bottom || y - px(size.1) >= area.top);
                    assert!(near || !fits, "{x},{y} {scale}: {at:?}");
                }
            }
        }
        // Down and to the right where there is room.
        let widget = rect(-1000, 200, -836, 364);
        let at = place_on_desk(widget, Some((-900, 300)), area, size, 1.0);
        assert_eq!((at.left, at.top), (-900, 300));
        // From the keyboard: on the widget, wherever the pointer is.
        let at = place_on_desk(widget, None, area, size, 1.5);
        assert_eq!((at.left, at.top), (-976, 224));
        // The pointer left the widget before the menu came.
        let at = place_on_desk(widget, Some((-100, 900)), area, size, 1.0);
        assert_eq!((at.left, at.top), (-836, 364));
    }

    /// KD-085: "More apps" follows the apps while it is open.
    #[test]
    fn a_row_keeps_its_number_while_others_come_and_go() {
        let mut ids = RowIds::new();
        let first = ["a", "b", "c"].map(|key| ids.id(key));
        assert_eq!(first, [0, 1, 2]);
        // "a" closed and "d" came: a click on "c" is still for "c".
        assert_eq!(["b", "c", "d"].map(|key| ids.id(key)), [1, 2, 3]);
        assert_eq!(ids.key(2), Some("c"));
        assert_eq!(ids.key(0), Some("a"));
        assert_eq!(ids.key(9), None);
    }

    #[test]
    fn a_choice_that_comes_after_its_menu_was_put_away_counts_once() {
        let mut away = PutAway::new();
        away.keep(7, "pin");
        assert_eq!(away.answer(6), None, "an older menu's");
        assert_eq!(away.answer(7), Some("pin"));
        assert_eq!(away.answer(7), None);
        away.keep(8, "pin");
        away.forget();
        assert_eq!(away.answer(8), None);
    }

    #[test]
    fn the_app_menu_is_as_tall_as_its_parts() {
        // Figma: Recent + 3 files, New window + Unpin, Close all: 252 px.
        let parts = [
            part(true, 3, false),
            part(false, 2, false),
            part(false, 1, false),
        ];
        assert!(near(height_dip(&parts), 252.0));
        // No recent files: that part and its divider go.
        let parts = [part(true, 0, false), part(false, 2, false)];
        assert!(near(height_dip(&parts), 80.0));
    }

    fn part(heading: bool, rows: usize, scrolls: bool) -> Part {
        Part {
            heading,
            rows,
            scrolls,
        }
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// Figma "Jump list - Chrome": Pinned 2, Recent 3, Tasks 1, New
    /// window + Unpin, End task + Close all.
    fn chrome() -> [Part; 5] {
        [
            part(true, 2, true),
            part(true, 3, true),
            part(true, 1, false),
            part(false, 2, false),
            part(false, 2, false),
        ]
    }

    #[test]
    fn file_groups_share_one_area_without_a_divider() {
        // 16 + 10 rows x 32 + 3 headings x 26 + 3 dividers x 9 (Figma: 441).
        assert!(near(height_dip(&chrome()), 441.0));
    }

    #[test]
    fn a_long_list_scrolls_its_files_only() {
        let whole = height_dip(&chrome());
        assert!(near(fitted_height_dip(&chrome(), 1000.0), whole));
        assert!(near(fitted_height_dip(&chrome(), 300.0), 300.0));
        // Too little for the tasks, the actions and two rows of files: the
        // whole menu scrolls (Menu.css), still no taller than its room.
        assert!(near(fitted_height_dip(&chrome(), 200.0), 200.0));
    }

    #[test]
    fn a_menu_with_no_files_is_capped_too() {
        // The dock's menu when it listed every widget: 3,312 px, on a
        // 1920 x 1200 screen at 125%.
        let long = [part(false, 103, false)];
        assert!(near(height_dip(&long), 3312.0));
        assert!(near(fitted_height_dip(&long, 872.0), 872.0));
        // One that fits keeps its height; no room at all leaves two rows.
        let short = [part(false, 7, false)];
        assert!(near(fitted_height_dip(&short, 872.0), height_dip(&short)));
        assert!(near(fitted_height_dip(&long, 10.0), 80.0));
    }

    #[test]
    fn a_menu_stays_in_the_work_area_on_every_side() {
        let monitor = Rect {
            left: 1920,
            top: 0,
            right: 3840,
            bottom: 1200,
        };
        // Another bar holds 60 px at the top, the dock its own side.
        let long = [part(false, 103, false)];
        for edge in [Edge::Bottom, Edge::Left, Edge::Right] {
            let (work, glass) = match edge {
                Edge::Left => (rect(2010, 60, 3840, 1200), rect(1930, 300, 2000, 900)),
                Edge::Right => (rect(1920, 60, 3750, 1200), rect(3760, 300, 3830, 900)),
                _ => (rect(1920, 60, 3840, 1110), rect(2400, 1120, 3360, 1190)),
            };
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
                let area = area(edge, monitor, work);
                let height = fitted_height_dip(&long, room_dip(edge, glass, area, scale));
                let at = crate::flyout::place(
                    edge,
                    glass,
                    area,
                    (glass.left + 20, glass.top + 20),
                    (WIDTH_DIP, height),
                    scale,
                );
                assert!(
                    at.top >= work.top && at.bottom <= monitor.bottom,
                    "{edge:?} at {scale}: {at:?}"
                );
                assert!(at.left >= monitor.left && at.right <= monitor.right);
            }
        }
    }

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn the_room_is_beside_the_dock_less_the_margin() {
        let monitor = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1200,
        };
        let glass = Rect {
            left: 400,
            top: 1120,
            right: 1500,
            bottom: 1188,
        };
        assert!(near(
            room_dip(Edge::Bottom, glass, monitor, 1.25),
            1120.0 / 1.25 - 24.0
        ));
        assert!(near(room_dip(Edge::Top, glass, monitor, 1.0), 12.0 - 24.0));
        assert!(near(
            room_dip(Edge::Left, glass, monitor, 2.0),
            600.0 - 24.0
        ));
        // On the right it is the same, and at the top a dock at the edge
        // leaves all that is under it.
        assert!(near(
            room_dip(Edge::Right, glass, monitor, 2.0),
            600.0 - 24.0
        ));
        let top = Rect {
            left: 400,
            top: 8,
            right: 1500,
            bottom: 70,
        };
        assert!(near(room_dip(Edge::Top, top, monitor, 1.0), 1130.0 - 24.0));
    }
}
