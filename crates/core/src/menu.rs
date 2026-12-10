//! The dock's menus (Figma "App menu" 464:27614): their size and where
//! they open. Pure logic; the app shell shows them in a web view card.
//!
//! A menu opens centred over the icon it belongs to, a small gap off the
//! dock on the screen side, and slides along the dock just enough to stay
//! on the screen. It never covers the dock.

use crate::appbar::{Edge, Rect, to_px};
use crate::tokens::DOCK_FLYOUT_GAP;

/// The least gap between a menu and the screen's sides, in DIP. From the
/// dock it is the flyout gap every part above the dock shares.
pub const SIDE_DIP: f64 = 8.0;
/// The card's width, padding, row height, heading height ("Recent": 8 px
/// above, a 14 px line, 4 px below) and divider (1 px with 4 px above and
/// below), in DIP.
pub const WIDTH_DIP: f64 = 256.0;
pub const PADDING_DIP: f64 = 8.0;
pub const ROW_DIP: f64 = 32.0;
pub const HEADING_DIP: f64 = 26.0;
pub const DIVIDER_DIP: f64 = 9.0;
/// The card's corner radius (Figma: 16), in DIP.
pub const RADIUS_DIP: f64 = 16.0;

/// One part of a menu, between dividers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub heading: bool,
    pub rows: usize,
}

/// The card's height in DIP for `parts` (empty parts are left out).
#[must_use]
pub fn height_dip(parts: &[Part]) -> f64 {
    let parts: Vec<&Part> = parts.iter().filter(|part| part.rows > 0).collect();
    let rows: usize = parts.iter().map(|part| part.rows).sum();
    let headings = parts.iter().filter(|part| part.heading).count();
    let dividers = parts.len().saturating_sub(1);
    #[allow(clippy::cast_precision_loss)] // A few dozen at most.
    let height = 2.0 * PADDING_DIP
        + rows as f64 * ROW_DIP
        + headings as f64 * HEADING_DIP
        + dividers as f64 * DIVIDER_DIP;
    height
}

/// Where the card goes, in physical pixels, for a dock on `edge` whose
/// glass is at `glass`, on `monitor`, for the icon centred at `center`.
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

#[cfg(test)]
mod tests {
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

    #[test]
    fn the_app_menu_is_as_tall_as_its_parts() {
        // Figma: Recent + 3 files, New window + Unpin, Close all: 252 px.
        let parts = [
            Part {
                heading: true,
                rows: 3,
            },
            Part {
                heading: false,
                rows: 2,
            },
            Part {
                heading: false,
                rows: 1,
            },
        ];
        assert!((height_dip(&parts) - 252.0).abs() < f64::EPSILON);
        // No recent files: that part and its divider go.
        let parts = [
            Part {
                heading: true,
                rows: 0,
            },
            Part {
                heading: false,
                rows: 2,
            },
        ];
        assert!((height_dip(&parts) - 80.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_bottom_dock_menu_is_centred_over_its_icon_above_the_gap() {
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
    fn a_menu_near_the_screen_edge_slides_along_the_dock_to_stay_on_it() {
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
}
