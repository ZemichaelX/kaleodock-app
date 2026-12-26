//! "Corners" in Settings, Dock (KD-464): how round the bar's corners are.
//!
//! One number, in physical pixels ([`DockCorners::radius_px`]), for all that
//! has the bar's shape: the page cuts the glass by it (its rim and Frost's
//! picture with it), the native shadow is drawn round it, and the window
//! takes no pointer outside it ([`crate::appbar::hit_parts`]).

use serde::{Deserialize, Serialize};

use crate::appbar::{DockSize, Rect, to_px};
use crate::tokens::DOCK_RADIUS;

/// How round the bar's corners are, the same on every screen edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DockCorners {
    /// Nearly square, and the tiles in the bar with it.
    Slight,
    /// As the dock is drawn in Figma. What a settings file without a choice
    /// means.
    #[default]
    Rounded,
    /// Half the bar's depth: its ends are half circles.
    Pill,
}

impl DockCorners {
    /// Every choice, in the order Settings lists them.
    pub const ALL: [Self; 3] = [Self::Slight, Self::Rounded, Self::Pill];

    /// The corners' radius in DIP, for a dock of `size`.
    #[must_use]
    pub const fn radius_dip(self, size: DockSize) -> f64 {
        match (self, size) {
            (Self::Slight, DockSize::S) => 10.0,
            (Self::Slight, DockSize::M) => 12.0,
            (Self::Slight, DockSize::L) => 14.0,
            (Self::Rounded, DockSize::S) => 18.0,
            (Self::Rounded, DockSize::M) => DOCK_RADIUS,
            (Self::Rounded, DockSize::L) => 30.0,
            (Self::Pill, DockSize::S) => 24.0,
            (Self::Pill, DockSize::M) => 31.0,
            (Self::Pill, DockSize::L) => 38.0,
        }
    }

    /// The same in physical pixels on a screen of `scale`, never more than
    /// half the bar's depth.
    #[must_use]
    pub fn radius_px(self, size: DockSize, scale: f64) -> i32 {
        to_px(self.radius_dip(size), scale).min(to_px(size.height(), scale) / 2)
    }
}

/// How many pixels a clip may reach past the round, so that a corner takes
/// a few rectangles in place of one for each row. Nothing is drawn there,
/// and nobody aims that finely.
const SLACK: i32 = 2;

/// `band` in rectangles, from its top down, with its corners cut to a round
/// of `radius` where `glass` has its corner there too. Every pixel the round
/// touches is in them, so a clip never eats into the smooth edge. Where the
/// band goes on past the glass (the gap to the screen edge) it stays
/// square: the pointer thrown at the screen edge still finds the dock.
#[must_use]
pub fn rounded(band: Rect, glass: Rect, radius: i32) -> Vec<Rect> {
    let radius = radius.min(band.width() / 2).min(band.height() / 2).max(0);
    let inset = |row: i32, side_is_glass: bool| -> i32 {
        let top = band.top == glass.top && row < radius;
        let bottom = band.bottom == glass.bottom && row >= band.height() - radius;
        let from_side = if top {
            row
        } else if bottom {
            band.height() - 1 - row
        } else {
            return 0;
        };
        if side_is_glass {
            cut(radius, from_side)
        } else {
            0
        }
    };
    let (left, right) = (band.left == glass.left, band.right == glass.right);
    let mut parts: Vec<Rect> = Vec::new();
    // The insets the current rectangle has rows of: least and most.
    let mut run: Option<(i32, i32)> = None;
    for row in 0..band.height() {
        let (cut_left, cut_right) = (inset(row, left), inset(row, right));
        let now = cut_left.max(cut_right);
        let y = band.top + row;
        let grown = run.map(|(least, most)| (least.min(now), most.max(now)));
        match (grown, parts.last_mut()) {
            (Some((least, most)), Some(part)) if most - least <= SLACK => {
                part.bottom = y + 1;
                part.left = part.left.min(band.left + cut_left);
                part.right = part.right.max(band.right - cut_right);
                run = Some((least, most));
            }
            _ => {
                parts.push(Rect {
                    left: band.left + cut_left,
                    top: y,
                    right: band.right - cut_right,
                    bottom: y + 1,
                });
                run = Some((now, now));
            }
        }
    }
    parts
}

/// How many pixels of the row `row` from a corner lie wholly outside a round
/// of `radius`. A pixel counts as inside as soon as the round touches it.
fn cut(radius: i32, row: i32) -> i32 {
    let down = radius - row - 1;
    (0..radius)
        .find(|x| {
            let across = radius - x - 1;
            across * across + down * down < radius * radius
        })
        .unwrap_or(radius)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [DockSize; 3] = [DockSize::S, DockSize::M, DockSize::L];

    #[test]
    fn the_three_choices_have_the_radius_the_design_gives_them() {
        let table = DockCorners::ALL.map(|corners| SIZES.map(|size| corners.radius_px(size, 1.0)));
        assert_eq!(table, [[10, 12, 14], [18, 24, 30], [24, 31, 38]]);
        // Rounded at M is the dock as it was before there was a choice.
        assert_eq!(DockCorners::default(), DockCorners::Rounded);
        assert_eq!(DockCorners::default().radius_px(DockSize::M, 1.25), 30);
        assert_eq!(DockCorners::default().radius_px(DockSize::M, 1.5), 36);
    }

    #[test]
    fn a_pill_is_never_rounder_than_half_the_bar_at_any_scale() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
            for size in SIZES {
                let deep = to_px(size.height(), scale);
                let radius = DockCorners::Pill.radius_px(size, scale);
                assert_eq!(radius, deep / 2, "{size:?} at {scale}");
            }
        }
    }

    const GLASS: Rect = Rect {
        left: 32,
        top: 1010,
        right: 992,
        bottom: 1072,
    };

    fn takes(parts: &[Rect], x: i32, y: i32) -> bool {
        parts.iter().any(|part| part.contains(x, y))
    }

    /// Every pixel the round touches is in, and none more than the slack
    /// past it: at every corner of a floating dock.
    #[test]
    fn the_parts_follow_the_round_at_every_corner() {
        for radius in [0, 4, 10, 12, 24, 30, 31] {
            let parts = rounded(GLASS, GLASS, radius);
            for row in 0..GLASS.height() {
                let from_end = row.min(GLASS.height() - 1 - row);
                let out = if from_end < radius {
                    cut(radius, from_end)
                } else {
                    0
                };
                let y = GLASS.top + row;
                assert!(takes(&parts, GLASS.left + out, y), "r{radius} row {row}");
                assert!(
                    takes(&parts, GLASS.right - 1 - out, y),
                    "r{radius} row {row}"
                );
                let past = out - SLACK - 1;
                if past >= 0 {
                    assert!(!takes(&parts, GLASS.left + past, y), "r{radius} row {row}");
                    assert!(
                        !takes(&parts, GLASS.right - 1 - past, y),
                        "r{radius} row {row}"
                    );
                }
            }
            // One after the other, without a hole or an overlap.
            assert!(parts.windows(2).all(|two| two[0].bottom == two[1].top));
            assert!(parts.len() <= 40, "r{radius}: {} parts", parts.len());
        }
        assert_eq!(rounded(GLASS, GLASS, 0), [GLASS]);
        // The corner itself is the window's behind the dock.
        let pill = rounded(GLASS, GLASS, 31);
        assert!(!takes(&pill, GLASS.left, GLASS.top));
        assert!(!takes(&pill, GLASS.left + 5, GLASS.bottom - 5));
    }

    /// With space kept, the band goes on to the screen edge: there the dock
    /// takes the pointer right into its corners, on each edge.
    #[test]
    fn the_gap_to_the_screen_edge_stays_the_docks() {
        let gap = 8;
        for (band, inner, outer) in [
            (
                Rect {
                    bottom: GLASS.bottom + gap,
                    ..GLASS
                },
                (GLASS.left, GLASS.top),
                (GLASS.left, GLASS.bottom + gap - 1),
            ),
            (
                Rect {
                    top: GLASS.top - gap,
                    ..GLASS
                },
                (GLASS.right - 1, GLASS.bottom - 1),
                (GLASS.right - 1, GLASS.top - gap),
            ),
            (
                Rect {
                    left: GLASS.left - gap,
                    ..GLASS
                },
                (GLASS.right - 1, GLASS.top),
                (GLASS.left - gap, GLASS.top),
            ),
            (
                Rect {
                    right: GLASS.right + gap,
                    ..GLASS
                },
                (GLASS.left, GLASS.bottom - 1),
                (GLASS.right + gap - 1, GLASS.bottom - 1),
            ),
        ] {
            let parts = rounded(band, GLASS, 24);
            assert!(!takes(&parts, inner.0, inner.1), "{band:?}");
            assert!(takes(&parts, outer.0, outer.1), "{band:?}");
        }
    }
}
