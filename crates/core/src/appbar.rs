//! Geometry of the dock: the band it reserves (a Windows "AppBar") and the
//! window it draws in.
//!
//! Windows keeps maximised windows out of an AppBar's band. The band is only
//! as deep as the dock itself, and only while "Keep windows clear of the
//! dock" is on. The gap between the dock and the screen edge is never
//! reserved, so maximised windows end at the band and the dock's far side
//! floats over their last few pixels.

use serde::{Deserialize, Serialize};

use crate::tokens::{DOCK_EDGE_GAP, DOCK_HEIGHT_L, DOCK_HEIGHT_M, DOCK_HEIGHT_S, DOCK_INSET};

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
}

/// The dock's measurements on one monitor, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DockLayout {
    /// Depth of the glass bar.
    pub height: i32,
    /// Space between the bar and the screen edge.
    pub gap: i32,
    /// Space between the bar's ends and the screen sides.
    pub inset: i32,
    /// Whether maximised windows are kept out of the dock's band.
    pub reserve: bool,
}

impl DockLayout {
    #[must_use]
    pub fn new(size: DockSize, reserve: bool, scale: f64) -> Self {
        Self {
            height: to_px(size.height(), scale),
            gap: to_px(DOCK_EDGE_GAP, scale),
            inset: to_px(DOCK_INSET, scale),
            reserve,
        }
    }

    /// Depth of the band to reserve: the dock's height, or nothing.
    #[must_use]
    pub fn reserved(&self) -> i32 {
        if self.reserve { self.height } else { 0 }
    }

    /// The dock window inside `monitor`, measured from the outer side of the
    /// band Windows granted (which may sit above another AppBar).
    ///
    /// The window covers the glass and, while reserving, the gap too (the
    /// gap is then inside our own band). It never covers transparent space
    /// over other apps' windows, where it would swallow their clicks.
    #[must_use]
    pub fn window(&self, monitor: Rect, band: Rect, edge: Edge) -> Rect {
        let tail = if self.reserve { 0 } else { self.gap };
        let near = self.gap + self.height;
        match edge {
            Edge::Bottom => Rect {
                left: monitor.left + self.inset,
                right: monitor.right - self.inset,
                top: band.bottom - near,
                bottom: band.bottom - tail,
            },
            Edge::Top => Rect {
                left: monitor.left + self.inset,
                right: monitor.right - self.inset,
                top: band.top + tail,
                bottom: band.top + near,
            },
            Edge::Left => Rect {
                left: band.left + tail,
                right: band.left + near,
                top: monitor.top + self.inset,
                bottom: monitor.bottom - self.inset,
            },
            Edge::Right => Rect {
                left: band.right - near,
                right: band.right - tail,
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

    #[test]
    fn reserves_the_dock_height_at_each_size_and_scale() {
        // (size, scale) -> reserved px; these are the numbers in the PR.
        let expected = [
            (DockSize::S, [48, 60, 72, 84]),
            (DockSize::M, [62, 78, 93, 109]),
            (DockSize::L, [76, 95, 114, 133]),
        ];
        for (size, px) in expected {
            for (scale, want) in [1.0, 1.25, 1.5, 1.75].into_iter().zip(px) {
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
    fn window_covers_glass_and_gap_while_reserving() {
        let layout = DockLayout::new(DockSize::M, true, 1.0);
        let band = proposed_band(SCREEN, Edge::Bottom, layout.reserved());
        assert_eq!(band.top, 1018);
        let window = layout.window(SCREEN, band, Edge::Bottom);
        assert_eq!(
            window,
            Rect {
                left: 32,
                top: 998,
                right: 1888,
                bottom: 1080
            }
        );
        // Maximised windows end at 1018: the glass overlaps their last 20 px.
        assert_eq!(band.top - window.top, 20);
    }

    #[test]
    fn window_is_only_the_glass_when_not_reserving() {
        let layout = DockLayout::new(DockSize::M, false, 1.0);
        let band = proposed_band(SCREEN, Edge::Bottom, layout.reserved());
        assert_eq!(band.height(), 0);
        let window = layout.window(SCREEN, band, Edge::Bottom);
        assert_eq!((window.top, window.bottom), (998, 1060));
        assert_eq!(window.height(), layout.height);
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
            assert_eq!(depth, 48 + 20, "{edge:?}");
            let side = if edge.is_horizontal() { 1920 } else { 1080 };
            assert_eq!(length, side - 2 * 32, "{edge:?}");
        }
        let top = layout.window(SCREEN, proposed_band(SCREEN, Edge::Top, 48), Edge::Top);
        assert_eq!((top.top, top.bottom), (0, 68));
        let right = layout.window(SCREEN, proposed_band(SCREEN, Edge::Right, 48), Edge::Right);
        assert_eq!((right.left, right.right), (1852, 1920));
    }

    #[test]
    fn window_follows_a_band_windows_moved() {
        // Another AppBar holds the bottom 40 px; Windows granted our band above it.
        let layout = DockLayout::new(DockSize::M, true, 1.0);
        let granted = Rect {
            top: 978,
            bottom: 1040,
            ..SCREEN
        };
        let window = layout.window(SCREEN, granted, Edge::Bottom);
        assert_eq!((window.top, window.bottom), (958, 1040));
    }

    #[test]
    fn default_size_is_the_figma_dock() {
        assert!((DockSize::default().height() - 62.0).abs() < f64::EPSILON);
        assert!(Edge::Bottom.is_horizontal());
        assert!(!Edge::Left.is_horizontal());
    }
}
