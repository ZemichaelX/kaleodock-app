//! Where window previews go: one glass card beside the dock, over the
//! hovered app, with a tile per window (its title above a live thumbnail).
//!
//! Pure geometry in physical pixels, so it is tested on any OS. The Windows
//! side draws the thumbnails with DWM at the rectangles worked out here.

use crate::appbar::{Edge, Rect, to_px};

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
/// Between the card and the dock window, and the card and the screen's
/// sides, in DIPs.
const MARGIN: f64 = 8.0;
/// With many windows the thumbnails shrink to fit the screen, to this at
/// the smallest. Past that the card is cut off at the screen's side.
const MIN_SHRINK: f64 = 0.35;

/// One window's tile, relative to the card's top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    /// The whole tile: its padding, title row and thumbnail box.
    pub frame: Rect,
    /// Where the thumbnail is drawn: the window fitted into the box,
    /// centred. For a minimised window (no thumbnail) it is the whole box.
    pub thumb: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewLayout {
    /// The card on screen.
    pub card: Rect,
    pub tiles: Vec<Tile>,
}

/// Lays out the previews of `sources`, each a window's size in pixels
/// (`None` when minimised), for the app whose slot is `anchor` on a dock
/// whose window is `dock` on `edge` of `monitor`. All in physical pixels.
#[must_use]
pub fn layout(
    sources: &[Option<(i32, i32)>],
    anchor: Rect,
    dock: Rect,
    monitor: Rect,
    edge: Edge,
    scale: f64,
) -> Option<PreviewLayout> {
    let count = i32::try_from(sources.len())
        .ok()
        .filter(|count| *count > 0)?;
    let px = |dip: f64| to_px(dip, scale);
    let (pad, gap, margin) = (px(CARD_PAD), px(GAP), px(MARGIN));
    let tile_pad = px(TILE_PAD);
    // A tile's height above, below and beside its thumbnail.
    let head = tile_pad + px(TITLE_H) + px(TITLE_GAP);
    let chrome_w = 2 * tile_pad;
    let chrome_h = head + tile_pad;
    let row = edge.is_horizontal();

    // Shrink the thumbnails until the card fits along the dock.
    let room = if row {
        monitor.width()
    } else {
        monitor.height()
    } - 2 * margin;
    let natural = if row {
        2 * pad + count * (chrome_w + px(THUMB_W)) + (count - 1) * gap
    } else {
        2 * pad + count * (chrome_h + px(THUMB_H)) + (count - 1) * gap
    };
    let shrink = if natural <= room {
        1.0
    } else {
        let fixed = 2 * pad + (count - 1) * gap + count * if row { chrome_w } else { chrome_h };
        let each = if row { px(THUMB_W) } else { px(THUMB_H) };
        (f64::from(room - fixed) / f64::from(count * each)).clamp(MIN_SHRINK, 1.0)
    };
    let box_w = px(THUMB_W * shrink);
    let box_h = px(THUMB_H * shrink);
    let tile_w = chrome_w + box_w;
    let tile_h = chrome_h + box_h;

    let tiles: Vec<Tile> = sources
        .iter()
        .zip(0..)
        .map(|(source, at)| {
            let (left, top) = if row {
                (pad + at * (tile_w + gap), pad)
            } else {
                (pad, pad + at * (tile_h + gap))
            };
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
            }
        })
        .collect();

    let (width, height) = if row {
        (
            2 * pad + count * tile_w + (count - 1) * gap,
            2 * pad + tile_h,
        )
    } else {
        (
            2 * pad + tile_w,
            2 * pad + count * tile_h + (count - 1) * gap,
        )
    };
    Some(PreviewLayout {
        card: place((width, height), anchor, dock, monitor, edge, margin),
        tiles,
    })
}

/// A card of `size` beside the dock, centred on the app's slot and kept
/// `margin` from the dock and the screen's sides.
fn place(
    (width, height): (i32, i32),
    anchor: Rect,
    dock: Rect,
    monitor: Rect,
    edge: Edge,
    margin: i32,
) -> Rect {
    let centre_x = i32::midpoint(anchor.left, anchor.right);
    let centre_y = i32::midpoint(anchor.top, anchor.bottom);
    let along = |centre: i32, length: i32, low: i32, high: i32| {
        let start = centre - length / 2;
        // The far side first, so a card wider than the screen starts at its
        // near side and is cut off at the far one.
        start.min(high - margin - length).max(low + margin)
    };
    let (left, top) = match edge {
        Edge::Bottom => (
            along(centre_x, width, monitor.left, monitor.right),
            dock.top - margin - height,
        ),
        Edge::Top => (
            along(centre_x, width, monitor.left, monitor.right),
            dock.bottom + margin,
        ),
        Edge::Left => (
            dock.right + margin,
            along(centre_y, height, monitor.top, monitor.bottom),
        ),
        Edge::Right => (
            dock.left - margin - width,
            along(centre_y, height, monitor.top, monitor.bottom),
        ),
    };
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// A window of `size` fitted into `space` (never enlarged), centred.
fn fit((width, height): (i32, i32), space: Rect) -> Rect {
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

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    /// A bottom dock window, 86 px deep (62 of glass, 8 of gap, 16 of
    /// hover room).
    const DOCK: Rect = Rect {
        left: 32,
        top: 994,
        right: 1888,
        bottom: 1080,
    };

    fn slot(left: i32) -> Rect {
        Rect {
            left,
            top: 1010,
            right: left + 44,
            bottom: 1054,
        }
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
        )
        .ok_or("no layout")?;
        // A 216 x 168 tile (8 + 20 + 8 + 124 + 8 tall) in 16 of padding:
        // 248 x 200, centred on the slot.
        assert_eq!(
            preview.card,
            Rect {
                left: 836,
                top: 786,
                right: 1084,
                bottom: 986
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
            layout(&sources, slot(40), DOCK, MONITOR, Edge::Bottom, 1.0).ok_or("no layout")?;
        assert_eq!(left.card.left, 8);
        let right =
            layout(&sources, slot(1840), DOCK, MONITOR, Edge::Bottom, 1.0).ok_or("no layout")?;
        assert_eq!(right.card.right, 1912);
        Ok(())
    }
    #[test]
    fn many_windows_shrink_to_fit_the_screen() -> Result<(), &'static str> {
        let sources = vec![Some((1600, 900)); 12];
        let preview =
            layout(&sources, slot(938), DOCK, MONITOR, Edge::Bottom, 1.0).ok_or("no layout")?;
        assert!(
            preview.card.left >= 8 && preview.card.right <= 1912,
            "{:?}",
            preview.card
        );
        assert!(preview.tiles[0].thumb.width() < 200);
        // Tiles don't overlap.
        assert!(preview.tiles[0].frame.right < preview.tiles[1].frame.left);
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
            left: 0,
            top: 32,
            right: 86,
            bottom: 1048,
        };
        let anchor = Rect {
            left: 16,
            top: 500,
            right: 60,
            bottom: 544,
        };
        let sources = [Some((1600, 900)), Some((1600, 900))];
        let left = layout(&sources, anchor, dock, MONITOR, Edge::Left, 1.0).ok_or("no layout")?;
        assert_eq!(left.card.left, 94);
        assert_eq!(left.tiles[1].frame.top, left.tiles[0].frame.bottom + 12);
        let right_dock = Rect {
            left: 1834,
            right: 1920,
            ..dock
        };
        let right =
            layout(&sources, anchor, right_dock, MONITOR, Edge::Right, 1.0).ok_or("no layout")?;
        assert_eq!(right.card.right, 1826);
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
        )
        .ok_or("no layout")?;
        // The thumbnail, the tile's padding and the card's, all at 1.5.
        assert_eq!(preview.card.width(), 300 + 2 * 12 + 2 * 24);
        Ok(())
    }
    #[test]
    fn nothing_to_preview_without_windows() {
        assert!(layout(&[], slot(938), DOCK, MONITOR, Edge::Bottom, 1.0).is_none());
    }
}
