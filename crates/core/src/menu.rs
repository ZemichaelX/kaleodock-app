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
//! actions always show.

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

/// The card's height in DIP for `parts` (empty parts are left out), and
/// how much of it is the scrolling area.
fn heights(parts: &[Part]) -> (f64, f64) {
    let parts: Vec<&Part> = parts.iter().filter(|part| part.rows > 0).collect();
    let mut height = 2.0 * PADDING_DIP;
    let mut scrolling = 0.0;
    for (at, part) in parts.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)] // A few dozen rows at most.
        let own = part.rows as f64 * ROW_DIP + if part.heading { HEADING_DIP } else { 0.0 };
        let joined = at > 0 && part.scrolls && parts[at - 1].scrolls;
        if at > 0 && !joined {
            height += DIVIDER_DIP;
        }
        height += own;
        if part.scrolls {
            scrolling += own;
        }
    }
    (height, scrolling)
}

/// The card's height in DIP for `parts` (empty parts are left out).
#[must_use]
pub fn height_dip(parts: &[Part]) -> f64 {
    heights(parts).0
}

/// The card's height in DIP for `parts` with `room_dip` to fit in: the
/// scrolling area gives up what doesn't fit, down to two rows.
#[must_use]
pub fn fitted_height_dip(parts: &[Part], room_dip: f64) -> f64 {
    let (height, scrolling) = heights(parts);
    if height <= room_dip || scrolling <= 0.0 {
        return height;
    }
    let fixed = height - scrolling;
    let least = fixed + scrolling.min(MIN_SCROLL_ROWS * ROW_DIP);
    room_dip.max(least)
}

/// The room a menu has, in DIP: from the dock's glass to the far edge of
/// the monitor (along it, for a dock on a side), less [`ROOM_MARGIN_DIP`].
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
        // Never below the tasks and actions and two rows of files.
        let fixed = whole - (5.0 * 32.0 + 2.0 * 26.0);
        assert!(near(fitted_height_dip(&chrome(), 10.0), fixed + 64.0));
        // A menu with nothing that scrolls keeps its height.
        let plain = [part(false, 2, false)];
        assert!(near(fitted_height_dip(&plain, 10.0), height_dip(&plain)));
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
    }
}
