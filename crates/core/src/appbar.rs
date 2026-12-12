//! Geometry of the dock: the band it reserves (a Windows "AppBar") and the
//! window it draws in.
//!
//! With "Keep windows clear of the dock" on, the dock sits 8 px from the
//! screen edge and the band covers the dock and that gap, so maximised
//! windows end exactly at the dock's top and nothing of theirs is hidden.
//! With it off, the dock floats 20 px from the edge and reserves nothing.

use serde::{Deserialize, Serialize};

use crate::tokens::{
    DOCK_EDGE_GAP, DOCK_EDGE_GAP_RESERVED, DOCK_HEIGHT_L, DOCK_HEIGHT_M, DOCK_HEIGHT_S, DOCK_INSET,
};

/// Screen edge the dock sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Edge {
    Bottom,
    Top,
    Left,
    Right,
}

impl Edge {
    #[must_use]
    pub fn is_horizontal(self) -> bool {
        matches!(self, Self::Bottom | Self::Top)
    }
}

/// The dock sizes the user picks from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DockSize {
    S,
    #[default]
    M,
    L,
}

impl DockSize {
    /// Height of a horizontal dock (width of a vertical one), in DIPs.
    #[must_use]
    pub fn height(self) -> f64 {
        match self {
            Self::S => DOCK_HEIGHT_S,
            Self::M => DOCK_HEIGHT_M,
            Self::L => DOCK_HEIGHT_L,
        }
    }
}

/// A rectangle in physical pixels, edges exclusive on the right and bottom
/// (the Win32 `RECT` convention).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    #[must_use]
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    #[must_use]
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
    /// The smallest rectangle holding both.
    #[must_use]
    pub fn union(&self, other: &Rect) -> Rect {
        Rect {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
    /// `self` made `by` pixels deeper on the side away from `edge`: room
    /// for app icons to grow toward the screen while the pointer is on the
    /// dock.
    #[must_use]
    pub fn grown_inward(&self, edge: Edge, by: i32) -> Rect {
        let mut rect = *self;
        match edge {
            Edge::Bottom => rect.top -= by,
            Edge::Top => rect.bottom += by,
            Edge::Left => rect.right += by,
            Edge::Right => rect.left -= by,
        }
        rect
    }
    /// Distance from `self`'s side on `edge` to `inner`'s side on `edge`.
    #[must_use]
    pub fn outer_offset(&self, inner: &Rect, edge: Edge) -> i32 {
        match edge {
            Edge::Bottom => self.bottom - inner.bottom,
            Edge::Top => inner.top - self.top,
            Edge::Left => inner.left - self.left,
            Edge::Right => self.right - inner.right,
        }
    }
}

/// The dock's measurements on one monitor, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DockLayout {
    /// Depth of the glass bar.
    pub height: i32,
    /// Space between the bar and the screen edge: 8 DIP while reserving,
    /// 20 while floating.
    pub gap: i32,
    /// Space between the bar's ends and the screen sides.
    pub inset: i32,
    /// "Keep windows clear of the dock".
    pub reserve: bool,
}

impl DockLayout {
    #[must_use]
    pub fn new(size: DockSize, reserve: bool, scale: f64) -> Self {
        let gap = if reserve {
            DOCK_EDGE_GAP_RESERVED
        } else {
            DOCK_EDGE_GAP
        };
        Self {
            height: to_px(size.height(), scale),
            gap: to_px(gap, scale),
            inset: to_px(DOCK_INSET, scale),
            reserve,
        }
    }

    /// Depth of the band to reserve: the dock and its gap, or nothing.
    /// Summed from the rounded parts so the band's inner side is exactly
    /// the glass's inner side at every scale.
    #[must_use]
    pub fn reserved(&self) -> i32 {
        if self.reserve {
            self.height + self.gap
        } else {
            0
        }
    }

    /// The glass, measured from the outer side of the band Windows granted
    /// (which may sit above another AppBar).
    #[must_use]
    pub fn glass(&self, monitor: Rect, band: Rect, edge: Edge) -> Rect {
        self.span(monitor, band, edge, self.gap, self.gap + self.height)
    }

    /// The dock window: the glass, plus the gap while that gap is inside our
    /// own band. It never covers transparent space over another app's
    /// window, where it would swallow that app's clicks.
    #[must_use]
    pub fn window(&self, monitor: Rect, band: Rect, edge: Edge) -> Rect {
        let near = if self.reserve { 0 } else { self.gap };
        self.span(monitor, band, edge, near, self.gap + self.height)
    }

    /// A strip `near..far` px in from the band's outer side, inset along it.
    fn span(&self, monitor: Rect, band: Rect, edge: Edge, near: i32, far: i32) -> Rect {
        match edge {
            Edge::Bottom => Rect {
                left: monitor.left + self.inset,
                right: monitor.right - self.inset,
                top: band.bottom - far,
                bottom: band.bottom - near,
            },
            Edge::Top => Rect {
                left: monitor.left + self.inset,
                right: monitor.right - self.inset,
                top: band.top + near,
                bottom: band.top + far,
            },
            Edge::Left => Rect {
                left: band.left + near,
                right: band.left + far,
                top: monitor.top + self.inset,
                bottom: monitor.bottom - self.inset,
            },
            Edge::Right => Rect {
                left: band.right - far,
                right: band.right - near,
                top: monitor.top + self.inset,
                bottom: monitor.bottom - self.inset,
            },
        }
    }
}

/// Converts DIPs to physical pixels at a monitor scale (1.0 = 96 DPI).
/// Rounds up so the band never clips the dock at fractional scales.
#[must_use]
pub fn to_px(dip: f64, scale: f64) -> i32 {
    let px = (dip * scale).ceil();
    // The values are a few hundred pixels at most, far inside i32.
    #[allow(clippy::cast_possible_truncation)]
    let px = px as i32;
    px.max(0)
}

/// The band to ask Windows for: the full side of `monitor` on `edge`,
/// `thickness_px` deep.
#[must_use]
pub fn proposed_band(monitor: Rect, edge: Edge, thickness_px: i32) -> Rect {
    let mut band = monitor;
    match edge {
        Edge::Bottom => band.top = monitor.bottom - thickness_px,
        Edge::Top => band.bottom = monitor.top + thickness_px,
        Edge::Left => band.right = monitor.left + thickness_px,
        Edge::Right => band.left = monitor.right - thickness_px,
    }
    band
}

/// Windows may move the proposed band away from the edge (another AppBar is
/// there). It keeps the outer side it chose; this restores our thickness
/// from that side, as the AppBar protocol requires before `ABM_SETPOS`.
#[must_use]
pub fn fit_band(adjusted: Rect, edge: Edge, thickness_px: i32) -> Rect {
    let mut band = adjusted;
    match edge {
        Edge::Bottom => band.top = adjusted.bottom - thickness_px,
        Edge::Top => band.bottom = adjusted.top + thickness_px,
        Edge::Left => band.right = adjusted.left + thickness_px,
        Edge::Right => band.left = adjusted.right - thickness_px,
    }
    band
}

#[cfg(test)]
mod tests {
    #[test]
    fn hover_room_grows_away_from_the_screen_edge_only() {
        let window = Rect {
            left: 0,
            top: 1000,
            right: 1920,
            bottom: 1080,
        };
        let glass = Rect {
            top: 1010,
            bottom: 1072,
            ..window
        };
        for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            let grown = window.grown_inward(edge, 20);
            // The screen-edge side stays put, so the glass doesn't move.
            assert_eq!(
                grown.outer_offset(&glass, edge),
                window.outer_offset(&glass, edge)
            );
            assert_eq!(
                grown.width() * grown.height() - window.width() * window.height(),
                20 * if matches!(edge, Edge::Bottom | Edge::Top) {
                    1920
                } else {
                    80
                }
            );
        }
    }

    use super::*;

    const SCREEN: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };

    #[test]
    fn converts_dips_and_rounds_up() {
        assert_eq!(to_px(62.0, 1.0), 62);
        assert_eq!(to_px(62.0, 1.25), 78); // 77.5
        assert_eq!(to_px(62.0, 1.5), 93);
        assert_eq!(to_px(62.0, 1.75), 109); // 108.5
        assert_eq!(to_px(-1.0, 1.0), 0);
    }

    #[test]
    fn proposes_a_band_on_each_edge() {
        let bottom = proposed_band(SCREEN, Edge::Bottom, 70);
        assert_eq!(
            bottom,
            Rect {
                top: 1010,
                ..SCREEN
            }
        );
        let top = proposed_band(SCREEN, Edge::Top, 70);
        assert_eq!(
            top,
            Rect {
                bottom: 70,
                ..SCREEN
            }
        );
        let left = proposed_band(SCREEN, Edge::Left, 70);
        assert_eq!(
            left,
            Rect {
                right: 70,
                ..SCREEN
            }
        );
        let right = proposed_band(SCREEN, Edge::Right, 70);
        assert_eq!(
            right,
            Rect {
                left: 1850,
                ..SCREEN
            }
        );
    }

    #[test]
    fn works_on_a_secondary_monitor_left_of_the_primary() {
        let monitor = Rect {
            left: -2560,
            top: -200,
            right: 0,
            bottom: 1240,
        };
        let band = proposed_band(monitor, Edge::Bottom, 100);
        assert_eq!(band.height(), 100);
        assert_eq!(band.width(), 2560);
        assert_eq!(band.bottom, 1240);
    }

    #[test]
    fn refits_thickness_after_windows_moves_the_band() {
        // Windows moved our bottom band up 48 px to sit above another AppBar.
        let adjusted = Rect {
            top: 962,
            bottom: 1032,
            ..SCREEN
        };
        let band = fit_band(
            Rect {
                top: 1010 - 48,
                ..adjusted
            },
            Edge::Bottom,
            70,
        );
        assert_eq!(band.bottom, 1032);
        assert_eq!(band.height(), 70);
    }

    const SCALES: [f64; 4] = [1.0, 1.25, 1.5, 1.75];

    #[test]
    fn reserves_dock_and_gap_at_each_size_and_scale() {
        // (size, reserved px at 100, 125, 150, 175%): the numbers in the PR.
        let expected = [
            (DockSize::S, [56, 70, 84, 98]),
            (DockSize::M, [70, 88, 105, 123]),
            (DockSize::L, [84, 105, 126, 147]),
        ];
        for (size, px) in expected {
            for (scale, want) in SCALES.into_iter().zip(px) {
                assert_eq!(
                    DockLayout::new(size, true, scale).reserved(),
                    want,
                    "{size:?} @ {scale}"
                );
                assert_eq!(DockLayout::new(size, false, scale).reserved(), 0);
            }
        }
    }

    #[test]
    fn maximised_windows_end_exactly_at_the_glass() {
        let scales = [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 3.0, 3.5];
        for size in [DockSize::S, DockSize::M, DockSize::L] {
            for scale in scales {
                let layout = DockLayout::new(size, true, scale);
                for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
                    let band = proposed_band(SCREEN, edge, layout.reserved());
                    let glass = layout.glass(SCREEN, band, edge);
                    let window = layout.window(SCREEN, band, edge);
                    let ctx = format!("{size:?} @ {scale} on {edge:?}");
                    // The band's inner side is the glass's inner side.
                    match edge {
                        Edge::Bottom => assert_eq!(band.top, glass.top, "{ctx}"),
                        Edge::Top => assert_eq!(band.bottom, glass.bottom, "{ctx}"),
                        Edge::Left => assert_eq!(band.right, glass.right, "{ctx}"),
                        Edge::Right => assert_eq!(band.left, glass.left, "{ctx}"),
                    }
                    // The window is exactly the band's depth, glass inside.
                    assert_eq!(window.union(&glass), window, "{ctx}");
                    assert_eq!(window.outer_offset(&glass, edge), layout.gap, "{ctx}");
                }
            }
        }
    }

    #[test]
    fn floats_twenty_px_off_the_edge_when_not_reserving() {
        let layout = DockLayout::new(DockSize::M, false, 1.0);
        let band = proposed_band(SCREEN, Edge::Bottom, layout.reserved());
        assert_eq!(band.height(), 0);
        let window = layout.window(SCREEN, band, Edge::Bottom);
        assert_eq!(window, layout.glass(SCREEN, band, Edge::Bottom));
        assert_eq!(
            window,
            Rect {
                left: 32,
                top: 998,
                right: 1888,
                bottom: 1060
            }
        );
    }

    #[test]
    fn reserving_moves_the_dock_down_to_an_eight_px_gap() {
        let layout = DockLayout::new(DockSize::M, true, 1.0);
        let band = proposed_band(SCREEN, Edge::Bottom, layout.reserved());
        assert_eq!(band.top, 1010);
        let glass = layout.glass(SCREEN, band, Edge::Bottom);
        assert_eq!((glass.top, glass.bottom), (1010, 1072));
        let window = layout.window(SCREEN, band, Edge::Bottom);
        assert_eq!((window.top, window.bottom), (1010, 1080));
    }

    #[test]
    fn window_mirrors_on_every_edge() {
        let layout = DockLayout::new(DockSize::S, true, 1.0);
        for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            let band = proposed_band(SCREEN, edge, layout.reserved());
            let window = layout.window(SCREEN, band, edge);
            let (depth, length) = if edge.is_horizontal() {
                (window.height(), window.width())
            } else {
                (window.width(), window.height())
            };
            assert_eq!(depth, 56, "{edge:?}");
            let side = if edge.is_horizontal() { 1920 } else { 1080 };
            assert_eq!(length, side - 2 * 32, "{edge:?}");
        }
    }

    #[test]
    fn window_follows_a_band_windows_moved() {
        // Another AppBar holds the bottom 40 px; Windows granted our band above it.
        let layout = DockLayout::new(DockSize::M, true, 1.0);
        let granted = Rect {
            top: 970,
            bottom: 1040,
            ..SCREEN
        };
        let window = layout.window(SCREEN, granted, Edge::Bottom);
        assert_eq!((window.top, window.bottom), (970, 1040));
    }

    #[test]
    fn union_and_offsets() {
        let a = Rect {
            left: 0,
            top: 10,
            right: 5,
            bottom: 20,
        };
        let b = Rect {
            left: 2,
            top: 0,
            right: 9,
            bottom: 15,
        };
        assert_eq!(
            a.union(&b),
            Rect {
                left: 0,
                top: 0,
                right: 9,
                bottom: 20
            }
        );
        let outer = a.union(&b);
        assert_eq!(outer.outer_offset(&b, Edge::Bottom), 5);
        assert_eq!(outer.outer_offset(&a, Edge::Top), 10);
        assert_eq!(outer.outer_offset(&b, Edge::Left), 2);
        assert_eq!(outer.outer_offset(&a, Edge::Right), 4);
    }

    #[test]
    fn default_size_is_the_figma_dock() {
        assert!((DockSize::default().height() - 62.0).abs() < f64::EPSILON);
        assert!(Edge::Bottom.is_horizontal());
        assert!(!Edge::Left.is_horizontal());
    }
}
