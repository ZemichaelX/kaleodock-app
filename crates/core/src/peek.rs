//! Peek (Figma "Previews - Peek" 830:36987): resting the pointer on a
//! window's preview shows that window at its own place and size, with
//! every other window on its screen faded to 15% over the wallpaper as it
//! is. The dock and the previews stay above it. The geometry and timing
//! are here; the windows that draw it are `win::peek`.

use std::time::Duration;

use crate::appbar::Rect;
use crate::tone::{Fit, Placement, shown_at};

/// How long the pointer rests on a preview before Peek shows: Windows'
/// own Peek delay for the taskbar's thumbnails.
pub const PEEK_DELAY: Duration = Duration::from_millis(500);

/// How much of each other window shows during Peek: Figma fades them to
/// 15%, which is 38 of 255.
pub const GHOST_OPACITY: u8 = 38;

/// The most other windows Peek fades, nearest the top first. Those further
/// down are hidden under them anyway.
pub const MAX_GHOSTS: usize = 32;

/// Peek fades in and out in this many steps, [`FADE_TICK`] apart: 120 ms
/// in all, under the 150 ms a fade may take.
pub const FADE_STEPS: u8 = 6;
pub const FADE_TICK: Duration = Duration::from_millis(20);

/// Peek's opacity one fade step on from `alpha`, toward `to`.
#[must_use]
pub fn fade_step(alpha: u8, to: u8) -> u8 {
    let step = u8::MAX.div_ceil(FADE_STEPS);
    if alpha < to {
        alpha.saturating_add(step).min(to)
    } else {
        alpha.saturating_sub(step).max(to)
    }
}

/// Where a minimised window would be once restored, in screen pixels.
///
/// `normal` is its restored place as Windows keeps it (`rcNormalPosition`),
/// which is in workspace coordinates, measured from the work area of its
/// monitor, unless the window is a tool window. `monitor` and `work` are
/// that monitor's bounds and work area. A window that restores maximised
/// fills the work area.
#[must_use]
pub fn restored(
    normal: Rect,
    monitor: Rect,
    work: Rect,
    tool_window: bool,
    maximized: bool,
) -> Rect {
    if maximized {
        return work;
    }
    if tool_window {
        return normal;
    }
    normal.offset(work.left - monitor.left, work.top - monitor.top)
}

/// Where Peek draws a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeekPlace {
    /// The lens window that shows the window, in screen pixels: the
    /// window's place, cut to its monitor.
    pub lens: Rect,
    /// Where the thumbnail goes in the lens, in the lens's pixels.
    pub dest: Rect,
    /// The part of the window to show, in its own pixels, when only part
    /// of it is on the monitor. `None`: all of it.
    pub source: Option<Rect>,
}

/// Where Peek draws the window at `target` (screen pixels) on the monitor
/// `monitor`. `source` is the size DWM draws the window from, when known
/// (it isn't for a minimised window). `None` when the window is off the
/// monitor or has no size.
#[must_use]
pub fn place(target: Rect, monitor: Rect, source: Option<(i32, i32)>) -> Option<PeekPlace> {
    if target.width() <= 0 || target.height() <= 0 {
        return None;
    }
    let lens = target.intersection(&monitor)?;
    let whole = Rect {
        left: 0,
        top: 0,
        right: lens.width(),
        bottom: lens.height(),
    };
    if lens == target {
        return Some(PeekPlace {
            lens,
            dest: whole,
            source: None,
        });
    }
    let Some((width, height)) = source.filter(|(w, h)| *w > 0 && *h > 0) else {
        // The whole window, scaled from a size we don't know: it goes at
        // its full place and the lens cuts it.
        return Some(PeekPlace {
            lens,
            dest: target.offset(-lens.left, -lens.top),
            source: None,
        });
    };
    let scale = |at: i32, from: i32, size: i32, to: i32| -> i32 {
        let scaled = i64::from(at - from) * i64::from(to) / i64::from(size);
        i32::try_from(scaled).unwrap_or(0)
    };
    let part = Rect {
        left: scale(lens.left, target.left, target.width(), width),
        top: scale(lens.top, target.top, target.height(), height),
        right: scale(lens.right, target.left, target.width(), width),
        bottom: scale(lens.bottom, target.top, target.height(), height),
    };
    Some(PeekPlace {
        lens,
        dest: whole,
        source: Some(part),
    })
}

/// Where another window goes on Peek's surface, which covers `monitor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ghost {
    /// Where its thumbnail goes, in the surface's pixels.
    pub dest: Rect,
    /// The part of the window to show, in its own pixels. `None`: all of it.
    pub source: Option<Rect>,
}

/// Where Peek draws the window whose rectangle is `window` (screen pixels)
/// and whose visible frame (without Windows' invisible resize borders) is
/// `frame`, on a surface covering `monitor`: only its frame, where it is.
/// `source` is the size DWM draws the window from, when known. `None`
/// when the frame is off the monitor.
#[must_use]
pub fn ghost(
    window: Rect,
    frame: Rect,
    monitor: Rect,
    source: Option<(i32, i32)>,
) -> Option<Ghost> {
    let seen = frame.intersection(&window)?.intersection(&monitor)?;
    let at = place(window, seen, source)?;
    Some(Ghost {
        dest: at
            .dest
            .offset(at.lens.left - monitor.left, at.lens.top - monitor.top),
        source: at.source,
    })
}

/// How the wallpaper's picture lands on Peek's surface for every fit but
/// Tile: scaled to `size`, its part `from` (in the scaled picture's
/// pixels) goes at `at` (the surface's pixels; the surface covers the
/// monitor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PicturePart {
    pub size: (u32, u32),
    pub from: Rect,
    pub at: (i32, i32),
}

/// Where the picture of `placement` shows on its monitor. `None` for a
/// tiled picture (see [`tile_into`]), an empty one, or one off the monitor
/// (Fit or Center leave the rest to the background colour).
#[must_use]
pub fn picture_part(placement: &Placement) -> Option<PicturePart> {
    if placement.width == 0 || placement.height == 0 || placement.fit == Fit::Tile {
        return None;
    }
    let shown = shown_at(placement);
    let drawn = Rect {
        left: whole(shown.left),
        top: whole(shown.top),
        right: whole(shown.right),
        bottom: whole(shown.bottom),
    };
    let width = u32::try_from(drawn.width()).ok().filter(|w| *w > 0)?;
    let height = u32::try_from(drawn.height()).ok().filter(|h| *h > 0)?;
    let monitor = placement.monitor;
    let seen = drawn.intersection(&monitor)?;
    Some(PicturePart {
        size: (width, height),
        from: seen.offset(-drawn.left, -drawn.top),
        at: (seen.left - monitor.left, seen.top - monitor.top),
    })
}

/// The nearest whole pixel.
fn whole(at: f64) -> i32 {
    let at = at.round().clamp(f64::from(i32::MIN), f64::from(i32::MAX));
    // In range and whole, so nothing is lost.
    #[expect(clippy::cast_possible_truncation)]
    let whole = at as i32;
    whole
}

/// Fills `out` (rows of `width` BGRA pixels) with the picture `tile`
/// (rows of `tile_width` BGRA pixels) repeated from its top-left corner,
/// as Windows tiles a wallpaper from the monitor's corner.
pub fn tile_into(out: &mut [u8], width: usize, tile: &[u8], tile_width: usize) {
    if width == 0 || tile_width == 0 {
        return;
    }
    let rows: Vec<&[u8]> = tile.chunks_exact(tile_width * 4).collect();
    if rows.is_empty() {
        return;
    }
    for (y, row) in out.chunks_exact_mut(width * 4).enumerate() {
        let from = rows[y % rows.len()];
        for piece in row.chunks_mut(from.len()) {
            piece.copy_from_slice(&from[..piece.len()]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    const SCREEN: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };

    #[test]
    fn a_window_on_its_screen_shows_whole_where_it_is() -> Result<(), &'static str> {
        let window = rect(200, 72, 1240, 692);
        let place = place(window, SCREEN, Some((1040, 620))).ok_or("no place")?;
        assert_eq!(place.lens, window);
        assert_eq!(place.dest, rect(0, 0, 1040, 620));
        assert_eq!(place.source, None);
        Ok(())
    }

    #[test]
    fn a_window_half_off_its_screen_shows_the_half_on_it() -> Result<(), &'static str> {
        // 400 px of the window hang off the right edge.
        let window = rect(1520, 100, 2320, 700);
        let place = place(window, SCREEN, Some((800, 600))).ok_or("no place")?;
        assert_eq!(place.lens, rect(1520, 100, 1920, 700));
        assert_eq!(place.dest, rect(0, 0, 400, 600));
        assert_eq!(place.source, Some(rect(0, 0, 400, 600)));
        // Drawn from a source of another size, the same share of it.
        let half = super::place(window, SCREEN, Some((400, 300))).ok_or("no place")?;
        assert_eq!(half.source, Some(rect(0, 0, 200, 300)));
        Ok(())
    }

    #[test]
    fn a_window_on_a_second_screen_is_placed_on_that_screen() -> Result<(), &'static str> {
        let second = rect(-1280, 0, 0, 1024);
        let window = rect(-1400, 200, -600, 800);
        let place = place(window, second, Some((800, 600))).ok_or("no place")?;
        assert_eq!(place.lens, rect(-1280, 200, -600, 800));
        assert_eq!(place.source, Some(rect(120, 0, 800, 600)));
        assert_eq!(place.dest, rect(0, 0, 680, 600));
        Ok(())
    }

    #[test]
    fn a_cut_window_of_unknown_size_goes_at_its_full_place() -> Result<(), &'static str> {
        let window = rect(1520, 100, 2320, 700);
        let place = place(window, SCREEN, None).ok_or("no place")?;
        assert_eq!(place.lens, rect(1520, 100, 1920, 700));
        assert_eq!(place.dest, rect(0, 0, 800, 600));
        assert_eq!(place.source, None);
        Ok(())
    }

    #[test]
    fn nothing_for_a_window_off_the_screen_or_without_a_size() {
        assert_eq!(place(rect(2000, 0, 2400, 300), SCREEN, None), None);
        assert_eq!(place(rect(10, 10, 10, 300), SCREEN, None), None);
    }

    #[test]
    fn a_minimised_window_peeks_where_it_restores_to() {
        // The taskbar (or a reserved dock) on top: the work area starts 48
        // px down, and workspace coordinates start there too.
        let work = rect(0, 48, 1920, 1080);
        let normal = rect(100, 100, 900, 700);
        assert_eq!(
            restored(normal, SCREEN, work, false, false),
            rect(100, 148, 900, 748)
        );
        // At the bottom, the work area starts at the screen's corner.
        let bottom = rect(0, 0, 1920, 1032);
        assert_eq!(restored(normal, SCREEN, bottom, false, false), normal);
        // A tool window keeps screen coordinates.
        assert_eq!(restored(normal, SCREEN, work, true, false), normal);
        // On a second screen, its own work area counts.
        let second = rect(1920, 0, 3200, 1024);
        let second_work = rect(1980, 0, 3200, 1024);
        assert_eq!(
            restored(rect(2000, 50, 2600, 450), second, second_work, false, false),
            rect(2060, 50, 2660, 450)
        );
        // One that restores maximised fills the work area.
        assert_eq!(restored(normal, SCREEN, work, false, true), work);
    }

    #[test]
    fn peek_fades_in_and_out_in_its_steps() {
        let mut alpha = 0;
        let mut steps = 0;
        while alpha != u8::MAX {
            alpha = fade_step(alpha, u8::MAX);
            steps += 1;
        }
        assert_eq!(steps, FADE_STEPS);
        while alpha != 0 {
            alpha = fade_step(alpha, 0);
            steps += 1;
        }
        assert_eq!(steps, 2 * FADE_STEPS);
        let fade = FADE_TICK * u32::from(FADE_STEPS);
        assert!(fade < Duration::from_millis(150), "{fade:?}");
        assert_eq!(PEEK_DELAY, Duration::from_millis(500));
    }

    #[test]
    fn other_windows_show_at_15_percent() {
        // Figma: 15%, to the nearest percent.
        assert_eq!((u32::from(GHOST_OPACITY) * 100 + 127) / 255, 15);
    }

    #[test]
    fn a_ghost_shows_its_frame_where_it_is() -> Result<(), &'static str> {
        // Windows 11: 7 px of invisible resize border left, right and below.
        let window = rect(193, 72, 1047, 699);
        let frame = rect(200, 72, 1040, 692);
        let ghost = ghost(window, frame, SCREEN, Some((854, 627))).ok_or("no ghost")?;
        assert_eq!(ghost.dest, frame);
        assert_eq!(ghost.source, Some(rect(7, 0, 847, 620)));
        Ok(())
    }

    #[test]
    fn a_ghost_on_a_second_screen_is_placed_on_that_screen() -> Result<(), &'static str> {
        let second = rect(1920, 0, 3200, 1024);
        let window = rect(1800, 100, 2400, 500);
        let on = ghost(window, window, second, Some((600, 400))).ok_or("no ghost")?;
        assert_eq!(on.dest, rect(0, 100, 480, 500));
        assert_eq!(on.source, Some(rect(120, 0, 600, 400)));
        assert_eq!(ghost(window, window, rect(0, 600, 1920, 1080), None), None);
        Ok(())
    }

    #[test]
    fn a_maximised_ghost_fills_the_work_area() -> Result<(), &'static str> {
        // Maximised: the window hangs 8 px off each edge, its frame is the
        // work area.
        let window = rect(-8, -8, 1928, 1040);
        let frame = rect(0, 0, 1920, 1032);
        let ghost = ghost(window, frame, SCREEN, Some((1936, 1048))).ok_or("no ghost")?;
        assert_eq!(ghost.dest, frame);
        assert_eq!(ghost.source, Some(rect(8, 8, 1928, 1040)));
        Ok(())
    }

    fn placed(width: u32, height: u32, fit: Fit, monitor: Rect) -> Placement {
        Placement {
            width,
            height,
            fit,
            monitor,
            desktop: rect(0, 0, 3200, 1080),
        }
    }

    #[test]
    fn a_filled_picture_covers_the_screen() -> Result<(), &'static str> {
        let same = picture_part(&placed(1920, 1080, Fit::Fill, SCREEN)).ok_or("no part")?;
        assert_eq!(same.size, (1920, 1080));
        assert_eq!(same.from, SCREEN);
        assert_eq!(same.at, (0, 0));
        // A 4:3 picture fills the width and is cut top and bottom.
        let tall = picture_part(&placed(1600, 1200, Fit::Fill, SCREEN)).ok_or("no part")?;
        assert_eq!(tall.size, (1920, 1440));
        assert_eq!(tall.from, rect(0, 180, 1920, 1260));
        assert_eq!(tall.at, (0, 0));
        Ok(())
    }

    #[test]
    fn a_fitted_or_centred_picture_leaves_the_rest_to_the_background() -> Result<(), &'static str> {
        let fit = picture_part(&placed(1600, 1200, Fit::Fit, SCREEN)).ok_or("no part")?;
        assert_eq!(fit.size, (1440, 1080));
        assert_eq!(fit.from, rect(0, 0, 1440, 1080));
        assert_eq!(fit.at, (240, 0));
        let centre = picture_part(&placed(800, 600, Fit::Center, SCREEN)).ok_or("no part")?;
        assert_eq!(centre.size, (800, 600));
        assert_eq!(centre.at, (560, 240));
        assert_eq!(picture_part(&placed(800, 600, Fit::Tile, SCREEN)), None);
        assert_eq!(picture_part(&placed(0, 600, Fit::Fill, SCREEN)), None);
        Ok(())
    }

    #[test]
    fn a_spanned_picture_shows_its_share_on_each_screen() -> Result<(), &'static str> {
        let second = rect(1920, 0, 3200, 1080);
        let part = picture_part(&placed(3200, 1080, Fit::Span, second)).ok_or("no part")?;
        assert_eq!(part.size, (3200, 1080));
        assert_eq!(part.from, rect(1920, 0, 3200, 1080));
        assert_eq!(part.at, (0, 0));
        Ok(())
    }

    #[test]
    fn a_tiled_picture_repeats_from_the_corner() {
        // A 2 x 2 tile of pixels 1, 2 / 3, 4 over a 5 x 3 screen.
        let px = |v: u8| [v, v, v, 255];
        let tile: Vec<u8> = [1, 2, 3, 4].into_iter().flat_map(px).collect();
        let mut out = vec![0; 5 * 3 * 4];
        tile_into(&mut out, 5, &tile, 2);
        let firsts: Vec<u8> = out.chunks_exact(4).map(|p| p[0]).collect();
        assert_eq!(firsts, [1, 2, 1, 2, 1, 3, 4, 3, 4, 3, 1, 2, 1, 2, 1]);
        // A tile wider than the screen is cut.
        let mut narrow = vec![0; 3 * 4];
        let wide: Vec<u8> = [5, 6, 7, 8, 9].into_iter().flat_map(px).collect();
        tile_into(&mut narrow, 3, &wide, 5);
        assert_eq!(
            narrow.chunks_exact(4).map(|p| p[0]).collect::<Vec<_>>(),
            [5, 6, 7]
        );
    }
}
