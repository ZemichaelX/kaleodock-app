//! Peek (Figma "Previews - Peek" 830:36987): resting the pointer on a
//! window's preview shows that window at its own place and size, over a
//! scrim that ghosts everything else on its screen. The dock and the
//! previews stay above it. The geometry and timing are here; the windows
//! that draw it are `win::peek`.

use std::time::Duration;

use crate::appbar::Rect;
use crate::tokens::{PAGE_BASE_DARK, PAGE_BASE_LIGHT};

/// How long the pointer rests on a preview before Peek shows: Windows'
/// own Peek delay for the taskbar's thumbnails.
pub const PEEK_DELAY: Duration = Duration::from_millis(500);

/// The scrim's opacity. Figma ghosts the other windows to 15%, so the
/// scrim covers them at 85%.
pub const SCRIM_ALPHA: u8 = 217;

/// The scrim fades in and out in this many steps, [`FADE_TICK`] apart:
/// 120 ms in all, under the 150 ms a fade may take.
pub const FADE_STEPS: u8 = 6;
pub const FADE_TICK: Duration = Duration::from_millis(20);

/// The scrim's colour: page/base of the previews' tone, as RGB.
#[must_use]
pub fn scrim_colour(dark: bool) -> [u8; 3] {
    let [r, g, b, _] = if dark {
        PAGE_BASE_DARK
    } else {
        PAGE_BASE_LIGHT
    };
    [r, g, b]
}

/// The scrim's opacity one fade step on from `alpha`, toward `to`.
#[must_use]
pub fn fade_step(alpha: u8, to: u8) -> u8 {
    let step = SCRIM_ALPHA.div_ceil(FADE_STEPS);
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
    fn the_scrim_fades_in_and_out_in_its_steps() {
        let mut alpha = 0;
        let mut steps = 0;
        while alpha != SCRIM_ALPHA {
            alpha = fade_step(alpha, SCRIM_ALPHA);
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
    }

    #[test]
    fn the_scrim_is_the_page_colour_of_the_tone_and_never_white() {
        assert_eq!(scrim_colour(false), [242, 240, 235]);
        assert_eq!(scrim_colour(true), [16, 17, 20]);
        assert_ne!(scrim_colour(false), [255, 255, 255]);
        assert_eq!(PEEK_DELAY, Duration::from_millis(500));
    }
}
