//! Where the dock's right-click menus open: beside the dock, a small gap
//! away, never over it. Pure logic; `win::menu` shows them.

use crate::appbar::{Edge, Rect};

/// The gap between a menu and the dock, in DIP.
pub const GAP_DIP: f64 = 8.0;

/// Which corner of the menu sits at the anchor point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    /// Above a bottom dock: the menu's bottom-left corner.
    BottomLeft,
    /// Below a top dock, or right of a left dock: its top-left corner.
    TopLeft,
    /// Left of a right dock: its top-right corner.
    TopRight,
}

/// Where Windows is asked to put a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuPlace {
    pub x: i32,
    pub y: i32,
    pub corner: Corner,
    /// The menu moves along the dock, not across it, to fit on screen.
    pub slide_along_x: bool,
    /// The menu may not overlap this: the dock and the gap round it.
    pub exclude: Rect,
}

/// The menu's place for a dock whose glass is at `glass` (physical px), at
/// the pointer's position along the dock.
#[must_use]
pub fn place(edge: Edge, glass: Rect, pointer: (i32, i32), scale: f64) -> MenuPlace {
    let gap = gap_px(scale);
    let x = pointer.0.clamp(glass.left, glass.right.max(glass.left));
    let y = pointer.1.clamp(glass.top, glass.bottom.max(glass.top));
    let exclude = Rect {
        left: glass.left - gap,
        top: glass.top - gap,
        right: glass.right + gap,
        bottom: glass.bottom + gap,
    };
    let (x, y, corner) = match edge {
        Edge::Bottom => (x, exclude.top, Corner::BottomLeft),
        Edge::Top => (x, exclude.bottom, Corner::TopLeft),
        Edge::Left => (exclude.right, y, Corner::TopLeft),
        Edge::Right => (exclude.left, y, Corner::TopRight),
    };
    MenuPlace {
        x,
        y,
        corner,
        slide_along_x: edge.is_horizontal(),
        exclude,
    }
}

fn gap_px(scale: f64) -> i32 {
    let px = (GAP_DIP * scale).round();
    if px.is_finite() && (1.0..=64.0).contains(&px) {
        // Within 1..=64 after the check.
        #[allow(clippy::cast_possible_truncation)]
        let px = px as i32;
        px
    } else {
        8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GLASS: Rect = Rect {
        left: 600,
        top: 1100,
        right: 1300,
        bottom: 1178,
    };

    #[test]
    fn a_bottom_dock_menu_opens_above_it_with_the_gap() {
        // 125%: 8 DIP is 10 px.
        let at = place(Edge::Bottom, GLASS, (900, 1150), 1.25);
        assert_eq!((at.x, at.y, at.corner), (900, 1090, Corner::BottomLeft));
        assert!(at.slide_along_x);
        assert_eq!(
            at.exclude,
            Rect {
                left: 590,
                top: 1090,
                right: 1310,
                bottom: 1188
            }
        );
    }

    #[test]
    fn other_edges_open_on_the_screen_side_of_the_dock() {
        let top = place(Edge::Top, GLASS, (900, 1150), 1.0);
        assert_eq!((top.x, top.y, top.corner), (900, 1186, Corner::TopLeft));
        let left = place(Edge::Left, GLASS, (650, 1120), 1.0);
        assert_eq!((left.x, left.y, left.corner), (1308, 1120, Corner::TopLeft));
        assert!(!left.slide_along_x);
        let right = place(Edge::Right, GLASS, (650, 1120), 1.0);
        assert_eq!(
            (right.x, right.y, right.corner),
            (592, 1120, Corner::TopRight)
        );
    }

    #[test]
    fn a_pointer_off_the_dock_counts_as_its_nearest_end() {
        // A keyboard-opened menu: the pointer can be anywhere.
        let at = place(Edge::Bottom, GLASS, (40, 300), 1.0);
        assert_eq!((at.x, at.y), (600, 1092));
        assert_eq!(place(Edge::Bottom, GLASS, (900, 0), f64::NAN).y, 1092);
    }
}
