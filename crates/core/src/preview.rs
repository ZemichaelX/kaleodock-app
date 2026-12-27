//! Where window previews go: one glass card beside the dock, over the
//! hovered app, with a tile per window (its title above a live thumbnail).
//! With more windows than fit, the tiles shrink to a smallest size, then
//! the card shows as many whole tiles as fit and scrolls by whole tiles,
//! with a sliver of the next tile at each side that has more.
//!
//! Pure geometry in physical pixels, so it is tested on any OS. The Windows
//! side draws the thumbnails with DWM at the rectangles worked out here.

use crate::appbar::{Edge, Rect, to_px};
use crate::tokens::DOCK_FLYOUT_GAP;

// Sizes from the Figma "Window previews" card (464:27495), in DIPs.
/// The largest thumbnail box.
const THUMB_W: f64 = 200.0;
const THUMB_H: f64 = 124.0;
/// The title row above each thumbnail (icon, title and close button), and
/// the space between it and the thumbnail.
const TITLE_H: f64 = 20.0;
const TITLE_GAP: f64 = 8.0;
/// Inside each tile (its hover well), inside the card, and between tiles.
const TILE_PAD: f64 = 8.0;
const CARD_PAD: f64 = 16.0;
const GAP: f64 = 12.0;
/// Between the card and the sides of the work area.
const SIDE_MARGIN: f64 = 12.0;
/// With many windows the thumbnails shrink to fit, to this at the smallest
/// (120 x 74 DIP); past that the card scrolls.
const MIN_SHRINK: f64 = 0.6;
/// How much of a scrolled-off tile shows at a side of the card (beyond the
/// card's padding), faded out.
const PEEK: f64 = 24.0;

/// One window's tile, relative to the card's top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    /// The whole tile: its padding, title row and thumbnail box.
    pub frame: Rect,
    /// Where the thumbnail is drawn: the window fitted into the box,
    /// centred. For a minimised window (no thumbnail) it is the whole box.
    pub thumb: Rect,
    /// Wholly in view. Tiles scrolled off (or peeking in at a side) are
    /// not: their thumbnails are not drawn.
    pub shown: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewLayout {
    /// The card on screen.
    pub card: Rect,
    pub tiles: Vec<Tile>,
    /// The first tile in view, and how many are.
    pub first: usize,
    pub visible: usize,
}

/// Lays out the previews of `sources`, each a window's size in pixels
/// (`None` when minimised), for the app whose slot is `anchor` on a dock
/// whose glass is `glass` on `edge`, within the work area `area`, scrolled
/// to show tile `first` first (kept in range). All in physical pixels.
#[must_use]
pub fn layout(
    sources: &[Option<(i32, i32)>],
    anchor: Rect,
    glass: Rect,
    area: Rect,
    edge: Edge,
    scale: f64,
    first: usize,
) -> Option<PreviewLayout> {
    let count = i32::try_from(sources.len())
        .ok()
        .filter(|count| *count > 0)?;
    let px = |dip: f64| to_px(dip, scale);
    let (pad, gap, margin) = (px(CARD_PAD), px(GAP), px(DOCK_FLYOUT_GAP));
    let side_margin = px(SIDE_MARGIN);
    let tile_pad = px(TILE_PAD);
    // A tile's height above, below and beside its thumbnail.
    let head = tile_pad + px(TITLE_H) + px(TITLE_GAP);
    let chrome_w = 2 * tile_pad;
    let chrome_h = head + tile_pad;
    let row = edge.is_horizontal();

    // Shrink the thumbnails until the card fits along the dock.
    let room = if row { area.width() } else { area.height() } - 2 * side_margin;
    let (chrome_along, each) = if row {
        (chrome_w, px(THUMB_W))
    } else {
        (chrome_h, px(THUMB_H))
    };
    let natural = 2 * pad + count * (chrome_along + each) + (count - 1) * gap;
    // In whole pixels, rounded down, so shrunk tiles always fit.
    let along_box = if natural <= room {
        each
    } else {
        let fixed = 2 * pad + (count - 1) * gap + count * chrome_along;
        let smallest = to_px(if row { THUMB_W } else { THUMB_H } * MIN_SHRINK, scale);
        ((room - fixed) / count).clamp(smallest, each)
    };
    let shrink = f64::from(along_box) / f64::from(each.max(1));
    let (box_w, box_h) = if row {
        (along_box, px(THUMB_H * shrink))
    } else {
        (px(THUMB_W * shrink), along_box)
    };
    let tile_w = chrome_w + box_w;
    let tile_h = chrome_h + box_h;
    let tile_len = if row { tile_w } else { tile_h };

    // Still too long: as many whole tiles as fit, with room at each end
    // for the sliver of a tile scrolled off.
    let (visible, peek) = if 2 * pad + count * tile_len + (count - 1) * gap <= room {
        (count, 0)
    } else {
        let peek = px(PEEK);
        let fit = (room - 2 * pad - 2 * peek + gap) / (tile_len + gap);
        (fit.clamp(1, count), peek)
    };
    let first = i32::try_from(first)
        .unwrap_or(i32::MAX)
        .min(count - visible);
    let along = 2 * pad + 2 * peek + visible * tile_len + (visible - 1) * gap;

    let tiles: Vec<Tile> = sources
        .iter()
        .zip(0..)
        .map(|(source, at)| {
            let offset = pad + peek + (at - first) * (tile_len + gap);
            let (left, top) = if row { (offset, pad) } else { (pad, offset) };
            let frame = Rect {
                left,
                top,
                right: left + tile_w,
                bottom: top + tile_h,
            };
            let space = Rect {
                left: left + tile_pad,
                top: top + head,
                right: left + tile_pad + box_w,
                bottom: top + head + box_h,
            };
            Tile {
                frame,
                thumb: source.map_or(space, |size| fit(size, space)),
                shown: (first..first + visible).contains(&at),
            }
        })
        .collect();

    let size = if row {
        (along, 2 * pad + tile_h)
    } else {
        (2 * pad + tile_w, along)
    };
    Some(PreviewLayout {
        card: place(size, anchor, glass, area, edge, (margin, side_margin)),
        tiles,
        first: usize::try_from(first).unwrap_or(0),
        visible: usize::try_from(visible).unwrap_or(1),
    })
}

/// A card of `size` beside the dock, centred on the app's slot, `margin`
/// from the glass and `side_margin` inside the work area's sides.
fn place(
    (width, height): (i32, i32),
    anchor: Rect,
    glass: Rect,
    area: Rect,
    edge: Edge,
    (margin, side_margin): (i32, i32),
) -> Rect {
    let centre_x = i32::midpoint(anchor.left, anchor.right);
    let centre_y = i32::midpoint(anchor.top, anchor.bottom);
    let along = |centre: i32, length: i32, low: i32, high: i32| {
        let start = centre - length / 2;
        // The far side first, so a card that somehow doesn't fit starts at
        // the near side.
        start
            .min(high - side_margin - length)
            .max(low + side_margin)
    };
    let (left, top) = match edge {
        Edge::Bottom => (
            along(centre_x, width, area.left, area.right),
            glass.top - margin - height,
        ),
        Edge::Top => (
            along(centre_x, width, area.left, area.right),
            glass.bottom + margin,
        ),
        Edge::Left => (
            glass.right + margin,
            along(centre_y, height, area.top, area.bottom),
        ),
        Edge::Right => (
            glass.left - margin - width,
            along(centre_y, height, area.top, area.bottom),
        ),
    };
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// A window of `size` fitted into `space` (never enlarged), centred. For
/// Kaleo's Alt+Tab too.
#[must_use]
pub fn fit((width, height): (i32, i32), space: Rect) -> Rect {
    if width <= 0 || height <= 0 {
        return space;
    }
    let ratio = (f64::from(space.width()) / f64::from(width))
        .min(f64::from(space.height()) / f64::from(height))
        .min(1.0);
    // Both are at most the box's size, a few hundred pixels.
    #[allow(clippy::cast_possible_truncation)]
    let (w, h) = (
        (f64::from(width) * ratio).round() as i32,
        (f64::from(height) * ratio).round() as i32,
    );
    let left = space.left + (space.width() - w) / 2;
    let top = space.top + (space.height() - h) / 2;
    Rect {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
}

/// Whether what Windows has of a minimised window, `source` pixels large, is
/// the window's picture: at least half of its restored size, `own`, each
/// way. Less is what stands for it, as wide and high as a title bar.
#[must_use]
pub fn is_whole(source: (i32, i32), own: (i32, i32)) -> bool {
    let most = |source: i32, own: i32| own > 0 && i64::from(source) * 2 >= i64::from(own);
    most(source.0, own.0) && most(source.1, own.1)
}

/// One notch of a mouse wheel, in Windows' units (`WHEEL_DELTA`).
pub const NOTCH: i32 = 120;

/// A wheel turn to whole tiles: down or right moves on, up or left moves
/// back. A touchpad sends a notch in small parts, so what is short of a
/// notch carries over to the next turn. Returns the tiles to move and the
/// carry.
pub fn wheel_tiles(carry: i32, delta: i32, horizontal: bool) -> (i32, i32) {
    // Positive deltas turn away from the user (back) or to the right (on).
    let turn = carry.saturating_add(if horizontal { delta } else { -delta });
    let tiles = turn / NOTCH;
    (tiles, turn - tiles * NOTCH)
}

/// The first tile in view after moving `by` tiles, with `visible` of
/// `count` in view at once.
pub fn scrolled(first: usize, by: i32, count: usize, visible: usize) -> usize {
    let last = count.saturating_sub(visible);
    let by_abs = usize::try_from(by.unsigned_abs()).unwrap_or(usize::MAX);
    let to = if by < 0 {
        first.saturating_sub(by_abs)
    } else {
        first.saturating_add(by_abs)
    };
    to.min(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    /// A bottom dock's glass, 62 px deep, 8 px off the screen's bottom.
    const DOCK: Rect = Rect {
        left: 32,
        top: 1010,
        right: 1888,
        bottom: 1072,
    };

    fn slot(left: i32) -> Rect {
        Rect {
            left,
            top: 1010,
            right: left + 44,
            bottom: 1054,
        }
    }

    /// KD-440: a minimised window shows its picture, if Windows has one.
    #[test]
    fn a_title_bar_is_no_picture_of_a_window() {
        let own = (1200, 800);
        assert!(is_whole((1200, 800), own));
        // Without the invisible borders, or maximised before.
        assert!(is_whole((1186, 793), own));
        assert!(is_whole((1920, 1040), own));
        assert!(!is_whole((160, 28), own));
        assert!(!is_whole((1200, 31), own));
        assert!(!is_whole((0, 0), own));
        assert!(!is_whole((160, 28), (0, 0)));
    }

    #[test]
    fn one_window_sits_over_its_app_above_the_dock() -> Result<(), &'static str> {
        let preview = layout(
            &[Some((1600, 900))],
            slot(938),
            DOCK,
            MONITOR,
            Edge::Bottom,
            1.0,
            0,
        )
        .ok_or("no layout")?;
        // A 216 x 168 tile (8 + 20 + 8 + 124 + 8 tall) in 16 of padding:
        // 248 x 200, centred on the slot.
        assert_eq!(
            preview.card,
            Rect {
                left: 836,
                top: 798,
                right: 1084,
                bottom: 998
            }
        );
        let tile = preview.tiles[0];
        assert_eq!(
            tile.frame,
            Rect {
                left: 16,
                top: 16,
                right: 232,
                bottom: 184
            }
        );
        // 16:9 into 200 x 124: 200 x 113, centred below the title row.
        assert_eq!(
            tile.thumb,
            Rect {
                left: 24,
                top: 57,
                right: 224,
                bottom: 170
            }
        );
        Ok(())
    }
    #[test]
    fn stays_on_screen_at_the_sides() -> Result<(), &'static str> {
        let sources = [Some((800, 600)), Some((800, 600))];
        let left =
            layout(&sources, slot(40), DOCK, MONITOR, Edge::Bottom, 1.0, 0).ok_or("no layout")?;
        assert_eq!(left.card.left, 12);
        let right =
            layout(&sources, slot(1840), DOCK, MONITOR, Edge::Bottom, 1.0, 0).ok_or("no layout")?;
        assert_eq!(right.card.right, 1908);
        Ok(())
    }
    #[test]
    fn a_few_more_windows_shrink_to_fit_the_screen() -> Result<(), &'static str> {
        // Eight fit at full size on 1920 px; nine shrink a little.
        let sources = vec![Some((1600, 900)); 9];
        let preview =
            layout(&sources, slot(938), DOCK, MONITOR, Edge::Bottom, 1.0, 0).ok_or("no layout")?;
        assert!(
            preview.card.left >= 12 && preview.card.right <= 1908,
            "{:?}",
            preview.card
        );
        assert_eq!((preview.first, preview.visible), (0, 9));
        assert!(preview.tiles.iter().all(|tile| tile.shown));
        let width = preview.tiles[0].thumb.width();
        assert!((120..200).contains(&width), "{width}");
        // Tiles don't overlap.
        assert!(preview.tiles[0].frame.right < preview.tiles[1].frame.left);
        Ok(())
    }

    /// 1920 x 1200 at 125%, the taskbar on auto-hide: the work area is the
    /// whole screen above a reserved dock.
    const WIDE: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1090,
    };

    #[test]
    fn many_windows_scroll_by_whole_tiles_inside_the_work_area() -> Result<(), &'static str> {
        let sources = vec![Some((1600, 900)); 14];
        let at = |first| layout(&sources, slot(1800), DOCK, WIDE, Edge::Bottom, 1.25, first);
        let start = at(0).ok_or("no layout")?;
        // 12 DIP (15 px) inside the work area's sides, wherever the app is.
        assert!(
            start.card.left >= 15 && start.card.right <= 1905,
            "{:?}",
            start.card
        );
        // The smallest tiles: 120 DIP thumbnails.
        assert_eq!(start.tiles[0].thumb.width(), to_px(120.0, 1.25));
        let visible = start.visible;
        assert!(visible > 1 && visible < 14, "{visible}");
        assert_eq!(start.first, 0);
        // Whole tiles in view, inside the card; the rest off it or peeking.
        let card_width = start.card.width();
        for (at, tile) in start.tiles.iter().enumerate() {
            assert_eq!(tile.shown, at < visible);
            if tile.shown {
                assert!(tile.frame.left >= 0 && tile.frame.right <= card_width);
            }
        }
        // The tile after the last in view peeks in at the far side.
        let next = start.tiles[visible].frame;
        assert!(
            next.left < card_width && next.right > card_width,
            "{next:?}"
        );

        // Scrolled by one: the card stays put, every tile moves one along.
        let step = at(1).ok_or("no layout")?;
        assert_eq!(step.card, start.card);
        assert_eq!(step.first, 1);
        assert_eq!(
            start.tiles[1].frame.left - step.tiles[1].frame.left,
            start.tiles[1].frame.left - start.tiles[0].frame.left
        );
        assert!(!step.tiles[0].shown && step.tiles[visible].shown);

        // Scrolled past the end: the last tiles fill the card.
        let end = at(99).ok_or("no layout")?;
        assert_eq!(end.first, 14 - visible);
        assert!(end.tiles[13].shown && end.tiles[13].frame.right <= card_width);
        Ok(())
    }

    #[test]
    fn small_windows_are_not_enlarged_and_minimised_ones_get_the_box() -> Result<(), &'static str> {
        let preview = layout(
            &[Some((100, 50)), None],
            slot(938),
            DOCK,
            MONITOR,
            Edge::Bottom,
            1.0,
            0,
        )
        .ok_or("no layout")?;
        assert_eq!(
            (
                preview.tiles[0].thumb.width(),
                preview.tiles[0].thumb.height()
            ),
            (100, 50)
        );
        assert_eq!(preview.tiles[1].thumb.width(), 200);
        assert_eq!(preview.tiles[1].thumb.height(), 124);
        Ok(())
    }
    #[test]
    fn side_docks_stack_tiles_beside_the_dock() -> Result<(), &'static str> {
        let dock = Rect {
            left: 8,
            top: 32,
            right: 70,
            bottom: 1048,
        };
        let anchor = Rect {
            left: 16,
            top: 500,
            right: 60,
            bottom: 544,
        };
        let sources = [Some((1600, 900)), Some((1600, 900))];
        let left =
            layout(&sources, anchor, dock, MONITOR, Edge::Left, 1.0, 0).ok_or("no layout")?;
        assert_eq!(left.card.left, 82);
        assert_eq!(left.tiles[1].frame.top, left.tiles[0].frame.bottom + 12);
        let right_dock = Rect {
            left: 1850,
            right: 1912,
            ..dock
        };
        let right = layout(&sources, anchor, right_dock, MONITOR, Edge::Right, 1.0, 0)
            .ok_or("no layout")?;
        assert_eq!(right.card.right, 1838);
        Ok(())
    }
    #[test]
    fn on_every_edge_previews_open_toward_the_screen_and_stay_in_the_work_area()
    -> Result<(), &'static str> {
        let (deep, off) = (62, 8);
        for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
            let (mut glass, mut area) = (MONITOR, MONITOR);
            match edge {
                Edge::Bottom => {
                    glass.bottom -= off;
                    glass.top = glass.bottom - deep;
                    area.bottom = glass.top;
                }
                Edge::Top => {
                    glass.top += off;
                    glass.bottom = glass.top + deep;
                    area.top = glass.bottom;
                }
                Edge::Left => {
                    glass.left += off;
                    glass.right = glass.left + deep;
                    area.left = glass.right;
                }
                Edge::Right => {
                    glass.right -= off;
                    glass.left = glass.right - deep;
                    area.right = glass.left;
                }
            }
            for count in [1, 2, 9, 30] {
                // An app at either end of the dock and in the middle.
                for at in [0.0_f64, 0.5, 1.0] {
                    #[allow(clippy::cast_possible_truncation)]
                    let along = |low: i32, high: i32| low + (f64::from(high - low) * at) as i32;
                    let (left, top) = (
                        along(glass.left, glass.right - 44),
                        along(glass.top, glass.bottom - 44),
                    );
                    let anchor = Rect {
                        left,
                        top,
                        right: left + 44,
                        bottom: top + 44,
                    };
                    let sources = vec![Some((1600, 900)); count];
                    let preview =
                        layout(&sources, anchor, glass, area, edge, 1.0, 0).ok_or("no layout")?;
                    let card = preview.card;
                    let gap = match edge {
                        Edge::Bottom => glass.top - card.bottom,
                        Edge::Top => card.top - glass.bottom,
                        Edge::Left => card.left - glass.right,
                        Edge::Right => glass.left - card.right,
                    };
                    assert_eq!(gap, 12, "{edge:?}, {count} windows");
                    let inside = if edge.is_horizontal() {
                        card.left >= area.left + 12 && card.right <= area.right - 12
                    } else {
                        card.top >= area.top + 12 && card.bottom <= area.bottom - 12
                    };
                    assert!(inside, "{edge:?}, {count} windows: {card:?}");
                    // The ones in view are inside the card.
                    for tile in preview.tiles.iter().filter(|tile| tile.shown) {
                        assert!(
                            tile.frame.left >= 0
                                && tile.frame.top >= 0
                                && tile.frame.right <= card.width()
                                && tile.frame.bottom <= card.height(),
                            "{edge:?}, {count} windows"
                        );
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn scales_with_the_display() -> Result<(), &'static str> {
        let preview = layout(
            &[Some((3200, 1800))],
            slot(938),
            DOCK,
            MONITOR,
            Edge::Bottom,
            1.5,
            0,
        )
        .ok_or("no layout")?;
        // The thumbnail, the tile's padding and the card's, all at 1.5.
        assert_eq!(preview.card.width(), 300 + 2 * 12 + 2 * 24);
        Ok(())
    }
    #[test]
    fn nothing_to_preview_without_windows() {
        assert!(layout(&[], slot(938), DOCK, MONITOR, Edge::Bottom, 1.0, 0).is_none());
    }

    #[test]
    fn nine_windows_at_125_percent_centre_on_the_app_or_keep_the_margin() -> Result<(), &'static str>
    {
        // The owner's screen: 1920 x 1200 at 125%, the dock at the bottom.
        let area = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1200,
        };
        let dock = Rect {
            left: 40,
            top: 1092,
            right: 1880,
            bottom: 1200,
        };
        let on = |left: i32| Rect {
            left,
            top: 1112,
            right: left + 55,
            bottom: 1167,
        };
        let sources = vec![Some((1600, 900)); 9];
        let margin = to_px(12.0, 1.25);
        for left in [400, 932, 1800] {
            let preview =
                layout(&sources, on(left), dock, area, Edge::Bottom, 1.25, 0).ok_or("no layout")?;
            let card = preview.card;
            assert!(
                card.left >= margin && card.right <= 1920 - margin,
                "{left}: {card:?}"
            );
            // Centred on the app unless that would cross the margin.
            let centre = i32::midpoint(left, left + 55);
            let centred = (i32::midpoint(card.left, card.right) - centre).abs() <= 1;
            let at_side = card.left == margin || card.right == 1920 - margin;
            assert!(centred || at_side, "{left}: {card:?}");
            // Never a cut tile: each one in view lies wholly inside the card.
            for tile in preview.tiles.iter().filter(|tile| tile.shown) {
                assert!(
                    tile.frame.left >= 0 && tile.frame.right <= card.width(),
                    "{left}: {tile:?}"
                );
            }
        }
        // From the middle of the dock the card is centred on the app.
        let middle =
            layout(&sources, on(932), dock, area, Edge::Bottom, 1.25, 0).ok_or("no layout")?;
        assert!((i32::midpoint(middle.card.left, middle.card.right) - 960).abs() <= 1);
        Ok(())
    }

    #[test]
    fn a_wheel_notch_moves_one_whole_tile() {
        // A notch down (toward the user) or to the right moves on.
        assert_eq!(wheel_tiles(0, -NOTCH, false), (1, 0));
        assert_eq!(wheel_tiles(0, NOTCH, true), (1, 0));
        // Up or to the left moves back.
        assert_eq!(wheel_tiles(0, NOTCH, false), (-1, 0));
        assert_eq!(wheel_tiles(0, -NOTCH, true), (-1, 0));
        // A touchpad's small parts add up to a notch.
        let (tiles, carry) = wheel_tiles(0, -40, false);
        assert_eq!((tiles, carry), (0, 40));
        let (tiles, carry) = wheel_tiles(carry, -40, false);
        assert_eq!((tiles, carry), (0, 80));
        assert_eq!(wheel_tiles(carry, -40, false), (1, 0));
        // A fast spin moves several.
        assert_eq!(wheel_tiles(0, -3 * NOTCH, false), (3, 0));
    }

    #[test]
    fn scrolling_stops_at_either_end() {
        // Eight windows, six in view: the first can be 0 to 2.
        assert_eq!(scrolled(0, 1, 8, 6), 1);
        assert_eq!(scrolled(2, 1, 8, 6), 2);
        assert_eq!(scrolled(0, -1, 8, 6), 0);
        assert_eq!(scrolled(1, -5, 8, 6), 0);
        assert_eq!(scrolled(0, 9, 8, 6), 2);
        // All in view: nowhere to go.
        assert_eq!(scrolled(0, 1, 3, 3), 0);
    }
}
