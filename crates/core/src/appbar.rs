//! Geometry of the dock's reserved band (a Windows "AppBar").
//!
//! Windows keeps maximised windows out of an AppBar's band. The band is the
//! dock's thickness plus its gap to the screen edge; the dock window covers
//! the whole band so its shadow has room to draw.

use serde::{Deserialize, Serialize};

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

/// Dock measurements in device-independent pixels, from the design tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockMetrics {
    /// Height of a horizontal dock (width of a vertical one).
    pub thickness: f64,
    /// Space between the dock and the screen edge it sits on.
    pub edge_gap: f64,
}

impl DockMetrics {
    /// Thickness of the reserved band in DIPs.
    #[must_use]
    pub fn band(&self) -> f64 {
        self.thickness + self.edge_gap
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
    fn band_is_thickness_plus_gap() {
        let metrics = DockMetrics {
            thickness: 62.0,
            edge_gap: 8.0,
        };
        assert!((metrics.band() - 70.0).abs() < f64::EPSILON);
        assert!(Edge::Bottom.is_horizontal());
        assert!(!Edge::Left.is_horizontal());
    }
}
