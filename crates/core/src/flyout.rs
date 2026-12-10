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
/// An app dragged off the dock (Figma "Lifted outside" 682:56984): its
/// 48 px glass tile with 14 px corners follows the pointer, held 30 px in
/// from the tile's top left, and the "Let go to cancel" label sits 10 px
/// under it. In DIP.
pub const GHOST_TILE_DIP: f64 = 48.0;
pub const GHOST_TILE_RADIUS_DIP: f64 = 14.0;
pub const GHOST_LABEL_TOP_DIP: f64 = 58.0;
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

/// Where the dragged tile and its label go, a window of `size` physical
/// pixels with the pointer at `pointer`: the tile is centred at the top of
/// the window and the pointer holds it [`GHOST_HOLD_DIP`] in.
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

/// The two shapes of that window, in its own pixels, with their corner
/// radii: the tile centred at the top, the label across the bottom.
#[must_use]
pub fn ghost_parts(size: (i32, i32), scale: f64) -> [(Rect, i32); 2] {
    let tile = to_px(GHOST_TILE_DIP, scale);
    let left = (size.0 - tile) / 2;
    let label = to_px(GHOST_LABEL_TOP_DIP, scale);
    [
        (
            Rect {
                left,
                top: 0,
                right: left + tile,
                bottom: tile,
            },
            to_px(GHOST_TILE_RADIUS_DIP, scale),
        ),
        (
            Rect {
                left: 0,
                top: label,
                right: size.0,
                bottom: size.1,
            },
            to_px(TOOLTIP_RADIUS_DIP, scale),
        ),
    ]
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

    #[test]
    fn a_tile_dragged_off_the_dock_is_held_where_figma_draws_the_pointer() {
        // Figma 683:58167: tile 48 x 48, "Let go to cancel" 112 x 32 at
        // 58, so the window is 112 x 90 and the tile starts 32 px in.
        let at = ghost_at((500, 400), (112, 90), 1.0);
        assert_eq!(
            at,
            Rect {
                left: 438,
                top: 370,
                right: 550,
                bottom: 460
            }
        );
        // 125%: 140 x 113 px, the tile 60 px, held 38 px in.
        let at = ghost_at((500, 400), (140, 113), 1.25);
        assert_eq!((at.left, at.top), (500 - 40 - 38, 362));
    }

    #[test]
    fn the_dragged_tile_and_its_label_are_its_only_shapes() {
        let [(tile, tile_radius), (label, label_radius)] = ghost_parts((112, 90), 1.0);
        assert_eq!(
            tile,
            Rect {
                left: 32,
                top: 0,
                right: 80,
                bottom: 48
            }
        );
        assert_eq!(
            label,
            Rect {
                left: 0,
                top: 58,
                right: 112,
                bottom: 90
            }
        );
        assert_eq!((tile_radius, label_radius), (14, 10));
    }
}
