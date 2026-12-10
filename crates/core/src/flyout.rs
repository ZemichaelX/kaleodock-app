//! Everything that opens beside the dock (menus, the tooltip, and later
//! toasts and the calendar) sits the same way: the flyout gap
//! (`dock/flyout-gap`, 12 px) off the glass on the side away from the
//! screen edge, centred on its icon, and slid along the dock just enough to
//! stay 8 px inside the screen. It never covers the dock. Pure logic.

use crate::appbar::{Edge, Rect, to_px};
use crate::tokens::DOCK_FLYOUT_GAP;

/// The least gap between a part and the screen's sides, in DIP.
pub const SIDE_DIP: f64 = 8.0;
/// The tooltip's corner radius (Figma "Dock tooltip" 682:56978), in DIP.
pub const TOOLTIP_RADIUS_DIP: f64 = 10.0;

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
}
