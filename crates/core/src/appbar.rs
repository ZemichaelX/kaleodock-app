//! Geometry of the dock: the band it reserves (a Windows "AppBar") and the
//! window it draws in.
//!
//! With "Keep windows clear of the dock" on, the dock sits 8 px from the
//! screen edge and the band covers the dock and that gap, so maximised
//! windows end exactly at the dock's top and nothing of theirs is hidden.
//! With it off, the dock floats 20 px from the edge and reserves nothing.

use std::time::{Duration, Instant};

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
    /// The part `self` and `other` share, if any.
    #[must_use]
    pub fn intersection(&self, other: &Rect) -> Option<Rect> {
        let rect = Rect {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (rect.left < rect.right && rect.top < rect.bottom).then_some(rect)
    }
    /// `self` moved by `dx`, `dy`.
    #[must_use]
    pub fn offset(&self, dx: i32, dy: i32) -> Rect {
        Rect {
            left: self.left + dx,
            top: self.top + dy,
            right: self.right + dx,
            bottom: self.bottom + dy,
        }
    }
    #[must_use]
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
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

    /// The window of a dock that hides itself: the glass and all of its gap
    /// to the band's outer side, so the window touches the screen edge and
    /// can keep a strip there to catch the pointer while the glass is away.
    /// Shown, the gap counts as the dock: the pointer can go down to the
    /// edge without leaving it.
    #[must_use]
    pub fn window_to_edge(&self, monitor: Rect, band: Rect, edge: Edge) -> Rect {
        self.span(monitor, band, edge, 0, self.gap + self.height)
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

/// What is left of `monitor` beside a dock whose band on `edge` is
/// `thickness_px` deep: the work area once the dock has its band and the
/// taskbar takes no room.
#[must_use]
pub fn area_beside(monitor: Rect, edge: Edge, thickness_px: i32) -> Rect {
    let mut area = monitor;
    match edge {
        Edge::Bottom => area.bottom -= thickness_px,
        Edge::Top => area.top += thickness_px,
        Edge::Left => area.left += thickness_px,
        Edge::Right => area.right -= thickness_px,
    }
    area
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

/// Whether windows keep clear of the dock: Windows' work area `area` has none
/// of the dock's `band` in it. Room that others took (another program's bar,
/// a taskbar deeper than the dock) doesn't matter here.
#[must_use]
pub fn keeps_clear(area: Rect, band: Rect) -> bool {
    area.intersection(&band).is_none()
}

/// `read`, below Windows 11 only: there Explorer pushes the dock's window out
/// of its band on a new scale (KD-638). On Windows 11 it doesn't, so nothing
/// is read there, and nothing follows.
pub fn below_eleven<T>(eleven: bool, read: impl FnOnce() -> T) -> Option<T> {
    (!eleven).then(read)
}

/// Whether somebody else moved the dock's window: `stands`, read from Windows,
/// isn't where it `belongs`. A window that can't be read is left alone.
#[must_use]
pub fn moved_away(stands: Option<Rect>, belongs: Rect) -> bool {
    stands.is_some_and(|stands| stands != belongs)
}

/// What to send Explorer for a band, by the one it was sent last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandSend {
    /// It has this band. Every band sent makes the shell tell all bars that
    /// their place changed, so sending it again would answer our own echo
    /// forever.
    Nothing,
    /// A new band.
    Band,
    /// The same band, whose room Windows gave away: first a pixel deeper,
    /// then the band. The same one alone may be no change to Explorer, and
    /// with none in between every maximised window would grow down first.
    DeeperThenBand,
}

impl BandSend {
    /// `same`: the band is the one sent last. `lost`: windows don't keep
    /// clear of it any more ([`keeps_clear`]).
    #[must_use]
    pub const fn of(same: bool, lost: bool) -> Self {
        match (same, lost) {
            (true, true) => Self::DeeperThenBand,
            (true, false) => Self::Nothing,
            (false, _) => Self::Band,
        }
    }
}

/// What a look at the work area asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomStep {
    /// Windows keep clear of the dock.
    Clear,
    /// They don't: ask Explorer for the band again.
    Ask,
    /// Asking didn't help, or something takes the room away over and over.
    /// Said once.
    GiveUp,
    /// Still so, and said before.
    Rest,
}

/// The room Windows gives away while the dock runs, as seen in pictures of
/// Windows 10's kind of shell (KD-633). The dock asks for it again, a few times at
/// most, and never keeps up a fight over the edge with another program.
#[derive(Debug, Clone, Copy, Default)]
pub struct RoomWatch {
    /// Asked since windows were last clear of the dock.
    asked: u8,
    /// Asked in the minute that began then.
    minute: Option<(Instant, u8)>,
    said: bool,
}

impl RoomWatch {
    /// This often in a row, if asking doesn't help.
    pub const IN_A_ROW: u8 = 3;
    /// This often in a minute, if it does and the room goes again.
    pub const IN_A_MINUTE: u8 = 10;
    const MINUTE: Duration = Duration::from_mins(1);

    pub fn look(&mut self, clear: bool, now: Instant) -> RoomStep {
        if clear {
            self.asked = 0;
            return RoomStep::Clear;
        }
        let (began, count) = match self.minute {
            Some((began, count)) if now.duration_since(began) < Self::MINUTE => (began, count),
            _ => {
                self.asked = 0;
                self.said = false;
                (now, 0)
            }
        };
        if self.asked < Self::IN_A_ROW && count < Self::IN_A_MINUTE {
            self.asked += 1;
            self.minute = Some((began, count + 1));
            return RoomStep::Ask;
        }
        if std::mem::replace(&mut self.said, true) {
            RoomStep::Rest
        } else {
            RoomStep::GiveUp
        }
    }
}

/// The parts of the dock window that show and take the pointer, in the
/// window's own pixels: the glass's `band`, and each box the page draws
/// beyond it (`raised`: magnified icons, already in the window's pixels),
/// cut to the window. Everywhere else, the room for magnified icons
/// included, the pointer and its clicks go to the window behind.
#[must_use]
pub fn hit_parts(window: Rect, band: Rect, raised: &[Rect]) -> Vec<Rect> {
    let whole = Rect {
        left: 0,
        top: 0,
        right: window.width(),
        bottom: window.height(),
    };
    let band = band.offset(-window.left, -window.top);
    std::iter::once(band)
        .chain(raised.iter().copied())
        .filter_map(|part| part.intersection(&whole))
        .collect()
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
    fn the_area_beside_the_band_is_all_of_the_screen_but_the_band() {
        for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            let area = area_beside(SCREEN, edge, 70);
            let band = proposed_band(SCREEN, edge, 70);
            assert_eq!(area.union(&band), SCREEN, "{edge:?}");
            let sizes = area.width() * area.height() + band.width() * band.height();
            assert_eq!(sizes, SCREEN.width() * SCREEN.height(), "{edge:?}");
            // Nothing reserved: windows and widgets have the whole screen.
            assert_eq!(area_beside(SCREEN, edge, 0), SCREEN, "{edge:?}");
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
    fn a_dock_that_hides_reaches_the_screen_edge_on_every_side() {
        let layout = DockLayout::new(DockSize::M, false, 1.0);
        for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            let band = proposed_band(SCREEN, edge, layout.reserved());
            let glass = layout.glass(SCREEN, band, edge);
            let window = layout.window_to_edge(SCREEN, band, edge);
            assert_eq!(SCREEN.outer_offset(&window, edge), 0, "{edge:?}");
            assert_eq!(window.outer_offset(&glass, edge), 20, "{edge:?}");
            assert_eq!(window.union(&glass), window, "{edge:?}");
        }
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

    #[test]
    fn hit_parts_are_the_band_and_the_raised_boxes_in_the_window() {
        // A 960 x 86 window whose bottom 70 px are the band, 16 px of room
        // above it.
        let window = Rect {
            left: 32,
            top: 994,
            right: 992,
            bottom: 1080,
        };
        let band = Rect {
            left: 32,
            top: 1010,
            right: 992,
            bottom: 1080,
        };
        assert_eq!(
            hit_parts(window, band, &[]),
            vec![Rect {
                left: 0,
                top: 16,
                right: 960,
                bottom: 86
            }]
        );
        // One magnified icon reaching 7 px into the room, one past the
        // window's top (cut to it), one empty (dropped).
        let icon = Rect {
            left: 100,
            top: 9,
            right: 162,
            bottom: 70,
        };
        let tall = Rect {
            left: 200,
            top: -5,
            right: 262,
            bottom: 70,
        };
        let empty = Rect {
            left: 300,
            top: 40,
            right: 300,
            bottom: 70,
        };
        assert_eq!(
            hit_parts(window, band, &[icon, tall, empty]),
            vec![
                Rect {
                    left: 0,
                    top: 16,
                    right: 960,
                    bottom: 86
                },
                icon,
                Rect {
                    left: 200,
                    top: 0,
                    right: 262,
                    bottom: 70
                },
            ]
        );
    }

    #[test]
    fn rects_meet_move_and_hold_points() {
        let a = Rect {
            left: 0,
            top: 0,
            right: 10,
            bottom: 10,
        };
        let b = Rect {
            left: 5,
            top: 5,
            right: 20,
            bottom: 20,
        };
        assert_eq!(
            a.intersection(&b),
            Some(Rect {
                left: 5,
                top: 5,
                right: 10,
                bottom: 10
            })
        );
        assert_eq!(
            a.intersection(&Rect {
                left: 10,
                top: 0,
                right: 20,
                bottom: 10
            }),
            None
        );
        assert_eq!(
            a.offset(3, -2),
            Rect {
                left: 3,
                top: -2,
                right: 13,
                bottom: 8
            }
        );
        assert!(a.contains(0, 9));
        assert!(!a.contains(10, 5));
    }

    #[test]
    fn a_window_under_the_dock_is_a_lost_room() {
        // Windows 10's taskbar's 40 px, not the dock's 70 (KD-633).
        for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            let band = proposed_band(SCREEN, edge, 70);
            assert!(keeps_clear(area_beside(SCREEN, edge, 70), band));
            assert!(!keeps_clear(area_beside(SCREEN, edge, 40), band));
            assert!(!keeps_clear(SCREEN, band));
            // More room than the dock's own hides nothing.
            assert!(keeps_clear(area_beside(SCREEN, edge, 90), band));
        }
    }

    #[test]
    fn the_same_band_is_sent_again_only_where_its_room_was_lost() {
        assert_eq!(BandSend::of(true, false), BandSend::Nothing);
        assert_eq!(BandSend::of(true, true), BandSend::DeeperThenBand);
        assert_eq!(BandSend::of(false, false), BandSend::Band);
        assert_eq!(BandSend::of(false, true), BandSend::Band);
    }

    #[test]
    fn a_lost_room_is_asked_for_a_few_times_at_most() {
        let began = Instant::now();
        let at = |ms| began + Duration::from_millis(ms);
        let mut room = RoomWatch::default();
        assert_eq!(room.look(true, at(0)), RoomStep::Clear);
        for ms in [500, 1000, 1500] {
            assert_eq!(room.look(false, at(ms)), RoomStep::Ask);
        }
        // It didn't help: said once, then nothing for the rest of the minute.
        assert_eq!(room.look(false, at(2000)), RoomStep::GiveUp);
        assert_eq!(room.look(false, at(2500)), RoomStep::Rest);
        // The next one that comes after it is asked about again.
        assert_eq!(room.look(false, at(61_000)), RoomStep::Ask);
    }

    /// The places of run 52226113409, Windows 10's kind of shell (KD-638).
    #[test]
    fn a_dock_moved_out_of_its_band_goes_back() {
        let at = |left, top, bottom| Rect {
            left,
            top,
            right: left + 1840,
            bottom,
        };
        let belongs = at(40, 992, 1080);
        assert!(moved_away(Some(at(0, 877, 965)), belongs));
        assert!(!moved_away(Some(belongs), belongs));
        // Only sideways, or only another size.
        assert!(moved_away(Some(at(0, 992, 1080)), belongs));
        assert!(moved_away(Some(at(40, 992, 1062)), belongs));
        assert!(!moved_away(None, belongs));
    }

    #[test]
    fn the_window_is_read_below_build_22000_only() {
        use crate::feedback::is_eleven;
        for build in [22_000, 22_631, 26_100, 26_200] {
            let mut read = false;
            assert_eq!(below_eleven(is_eleven(build), || read = true), None);
            assert!(!read, "read on build {build}");
        }
        for build in [19_041, 19_045, 20_348, 21_999] {
            assert_eq!(below_eleven(is_eleven(build), || build), Some(build));
        }
    }

    #[test]
    fn every_new_wallpaper_is_mended_but_no_fight_is_kept_up() {
        let began = Instant::now();
        let mut room = RoomWatch::default();
        // Scene after Scene, each asked about once and given back.
        for n in 0..u64::from(RoomWatch::IN_A_MINUTE) {
            let now = began + Duration::from_secs(n * 4);
            assert_eq!(room.look(false, now), RoomStep::Ask);
            assert_eq!(room.look(true, now), RoomStep::Clear);
        }
        // Another program that takes the edge again and again gets it.
        let now = began + Duration::from_secs(41);
        assert_eq!(room.look(false, now), RoomStep::GiveUp);
        assert_eq!(room.look(true, now), RoomStep::Clear);
        assert_eq!(room.look(false, now), RoomStep::Rest);
        // A slideshow that changes once a minute never runs out.
        for n in 2..200 {
            let now = began + Duration::from_mins(n);
            assert_eq!(room.look(false, now), RoomStep::Ask);
            assert_eq!(room.look(true, now), RoomStep::Clear);
        }
    }
}
