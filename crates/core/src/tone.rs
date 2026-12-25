//! The dock's tone: Light (dark ink on light glass) or Dark (light ink on
//! dark glass), picked from the wallpaper behind the dock.
//!
//! "Auto", the default in `docs/decisions.md`, follows the wallpaper's tone.
//! The Windows side reads the wallpaper the user set for the dock's monitor
//! and shrinks it; this module works out which part of it the dock covers
//! for each way Windows fits a picture, averages it, and picks the ink with
//! the clearly better contrast. When the wallpaper can't be read, or neither
//! ink is clearly better (a mid-grey picture), Windows' app theme decides.
//!
//! A popup (a menu, the previews, the tooltip, the label under a dragged
//! app) picks its own tone from the screen behind it the same way
//! (`pick_patch`), cell by cell, and takes glass/guard where Clear glass
//! can't hold its ink at 4.5:1 over every cell (a mixed patch).

use std::sync::LazyLock;

use crate::appbar::Rect;
use crate::glass::Fills;
use crate::tokens::{INK_DARK, INK_LIGHT};

/// The dock's tone. Its web views see it as `prefers-color-scheme`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Light,
    Dark,
}

impl Tone {
    #[must_use]
    pub fn is_dark(self) -> bool {
        self == Tone::Dark
    }

    #[must_use]
    pub fn from_dark(dark: bool) -> Self {
        if dark { Tone::Dark } else { Tone::Light }
    }
}

/// How Windows fits the wallpaper picture ("Choose a fit").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Center,
    Tile,
    Stretch,
    Fit,
    Fill,
    /// One picture across all monitors, filling their bounding box.
    Span,
}

/// A part of the picture, as fractions of its width and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// What the dock's area shows: a part of the picture, and the share of the
/// area (0 to 1) where the background colour shows instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coverage {
    pub picture: Option<Part>,
    pub background: f64,
}

/// Where the picture sits: its size in pixels, the fit, the monitor it is
/// on and the bounding box of all monitors (for Span).
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub width: u32,
    pub height: u32,
    pub fit: Fit,
    pub monitor: Rect,
    pub desktop: Rect,
}

/// The part of the picture under `area` (screen pixels).
#[must_use]
pub fn coverage(placement: &Placement, area: Rect) -> Coverage {
    let none = Coverage {
        picture: None,
        background: 1.0,
    };
    if placement.width == 0 || placement.height == 0 || area.width() <= 0 || area.height() <= 0 {
        return none;
    }
    if placement.fit == Fit::Tile {
        return tiled(placement, area);
    }
    let shown = shown_at(placement);
    let Some(seen) = intersect(&shown, &as_f64(area)) else {
        return none;
    };
    let (w, h) = (shown.right - shown.left, shown.bottom - shown.top);
    let area_size = f64::from(area.width()) * f64::from(area.height());
    let seen_size = (seen.right - seen.left) * (seen.bottom - seen.top);
    Coverage {
        picture: Some(Part {
            left: (seen.left - shown.left) / w,
            top: (seen.top - shown.top) / h,
            right: (seen.right - shown.left) / w,
            bottom: (seen.bottom - shown.top) / h,
        }),
        background: (1.0 - seen_size / area_size).clamp(0.0, 1.0),
    }
}

/// Where the picture is drawn on screen for every fit but Tile.
pub fn shown_at(placement: &Placement) -> Part {
    let (iw, ih) = (f64::from(placement.width), f64::from(placement.height));
    let target = as_f64(if placement.fit == Fit::Span {
        placement.desktop
    } else {
        placement.monitor
    });
    let (tw, th) = (target.right - target.left, target.bottom - target.top);
    let scale = match placement.fit {
        Fit::Stretch => {
            return target;
        }
        Fit::Center | Fit::Tile => 1.0,
        Fit::Fit => (tw / iw).min(th / ih),
        Fit::Fill | Fit::Span => (tw / iw).max(th / ih),
    };
    let (w, h) = (iw * scale, ih * scale);
    let left = target.left + (tw - w) / 2.0;
    let top = target.top + (th - h) / 2.0;
    Part {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
}

/// Tiles start at the monitor's top-left corner. The dock's strip crosses
/// the picture's full width once it is a tile wide, so this takes the rows
/// it crosses across the whole width.
fn tiled(placement: &Placement, area: Rect) -> Coverage {
    let ih = f64::from(placement.height);
    let top = f64::from(area.top - placement.monitor.top).rem_euclid(ih);
    let rows = f64::from(area.height());
    let (top, bottom) = if rows >= ih || top + rows > ih {
        (0.0, 1.0)
    } else {
        (top / ih, (top + rows) / ih)
    };
    Coverage {
        picture: Some(Part {
            left: 0.0,
            top,
            right: 1.0,
            bottom,
        }),
        background: 0.0,
    }
}

fn as_f64(rect: Rect) -> Part {
    Part {
        left: f64::from(rect.left),
        top: f64::from(rect.top),
        right: f64::from(rect.right),
        bottom: f64::from(rect.bottom),
    }
}

fn intersect(a: &Part, b: &Part) -> Option<Part> {
    let part = Part {
        left: a.left.max(b.left),
        top: a.top.max(b.top),
        right: a.right.min(b.right),
        bottom: a.bottom.min(b.bottom),
    };
    (part.right > part.left && part.bottom > part.top).then_some(part)
}

/// A colour in linear light, 0 to 1 per channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Linear(pub [f64; 3]);

impl Linear {
    #[must_use]
    pub fn from_rgb(rgb: [u8; 3]) -> Self {
        Self(rgb.map(to_linear))
    }

    #[must_use]
    pub fn to_rgb(&self) -> [u8; 3] {
        // Rounded within 0..=255, so it fits a u8.
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        self.0
            .map(|c| (to_srgb(c.clamp(0.0, 1.0)) * 255.0).round() as u8)
    }
}

/// The average colour of `part` of a small top-down BGRA picture, in linear
/// light. None if the part holds no pixel.
#[must_use]
pub fn average(bgra: &[u8], width: u32, height: u32, part: Part) -> Option<Linear> {
    let span = |from: f64, to: f64, size: u32| {
        let size_f = f64::from(size);
        let first = (from * size_f).floor().clamp(0.0, size_f);
        let last = (to * size_f).ceil().clamp(first + 1.0, size_f);
        // Both are whole numbers within 0..=size, so they fit a u32.
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        (first as u32, last as u32)
    };
    let (x0, x1) = span(part.left, part.right, width);
    let (y0, y1) = span(part.top, part.bottom, height);
    let linear = &*LINEAR;
    let mut sum = [0.0; 3];
    let mut count = 0_u32;
    for y in y0..y1 {
        let from = usize::try_from((y * width + x0) * 4).ok()?;
        let to = usize::try_from((y * width + x1) * 4).ok()?;
        for pixel in bgra.get(from..to)?.chunks_exact(4) {
            for (channel, value) in [pixel[2], pixel[1], pixel[0]].into_iter().enumerate() {
                sum[channel] += linear[usize::from(value)];
            }
        }
        count += x1 - x0;
    }
    (count > 0).then(|| Linear(sum.map(|s| s / f64::from(count))))
}

/// `colour` with `share` (0 to 1) of `background` mixed in, in linear light.
#[must_use]
pub fn with_background(colour: Option<Linear>, background: [u8; 3], share: f64) -> Linear {
    let back = background.map(to_linear);
    match colour {
        None => Linear(back),
        Some(Linear(c)) => Linear([0, 1, 2].map(|i| c[i] * (1.0 - share) + back[i] * share)),
    }
}

/// Why the tone was picked, for the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The wallpaper is clearly light or dark.
    Wallpaper,
    /// The wallpaper is mid-toned: neither ink is clearly better.
    MidToneFollowsWindows,
    /// The wallpaper could not be read.
    UnreadFollowsWindows,
}

/// One ink must beat the other's contrast by this much to decide; below
/// it the picture is mid-toned and Windows' app theme decides.
const CLEAR_WIN: f64 = 1.25;

/// The tone for the colour behind the dock, with the contrast each ink has
/// there (light tone's, dark tone's) for the log.
#[must_use]
pub fn pick(behind: Option<Linear>, apps_dark: bool) -> (Tone, Reason, [f64; 2]) {
    pick_on(Fills::CLEAR, behind, apps_dark)
}

/// [`pick`], for a glass with `fills`.
#[must_use]
pub fn pick_on(fills: Fills, behind: Option<Linear>, apps_dark: bool) -> (Tone, Reason, [f64; 2]) {
    let Some(behind) = behind else {
        return (
            Tone::from_dark(apps_dark),
            Reason::UnreadFollowsWindows,
            [0.0; 2],
        );
    };
    let light = contrast(INK_LIGHT, &glass_over(fills.light, behind));
    let dark = contrast(INK_DARK, &glass_over(fills.dark, behind));
    let contrasts = [round2(light), round2(dark)];
    if light >= dark * CLEAR_WIN {
        (Tone::Light, Reason::Wallpaper, contrasts)
    } else if dark >= light * CLEAR_WIN {
        (Tone::Dark, Reason::Wallpaper, contrasts)
    } else {
        (
            Tone::from_dark(apps_dark),
            Reason::MidToneFollowsWindows,
            contrasts,
        )
    }
}

/// The least contrast text may have over a popup's glass (WCAG AA).
pub const TEXT_CONTRAST: f64 = 4.5;

/// A popup's look: its tone, whether it needs glass/guard, and the least
/// contrast its ink has over any cell behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub tone: Tone,
    pub guard: bool,
    pub worst: f64,
}

/// The look for a popup over `cells` (what is behind it, averaged over
/// cells about the size of Windows' blur). The tone the dock's rule picks
/// for their average comes first, with Clear glass, then the other tone;
/// where neither holds the ink at `TEXT_CONTRAST` over every cell, the
/// patch is mixed and glass/guard is used, first tone first. If nothing
/// holds (it always does: Light guard keeps 6:1 over black), the guarded
/// look with the most contrast. Nothing read: guarded, Windows' theme.
#[must_use]
pub fn pick_patch(cells: &[Linear], apps_dark: bool) -> Look {
    pick_patch_on(Fills::CLEAR, cells, apps_dark)
}

/// [`pick_patch`], for a glass with `fills`.
#[must_use]
pub fn pick_patch_on(fills: Fills, cells: &[Linear], apps_dark: bool) -> Look {
    if cells.is_empty() {
        let tone = Tone::from_dark(apps_dark);
        return Look {
            tone,
            guard: true,
            worst: worst(Fills::GUARD, cells, tone),
        };
    }
    let count = f64::from(u32::try_from(cells.len()).unwrap_or(u32::MAX));
    let mean = Linear([0, 1, 2].map(|i| cells.iter().map(|c| c.0[i]).sum::<f64>() / count));
    let (first, _, _) = pick_on(fills, Some(mean), apps_dark);
    let other = Tone::from_dark(!first.is_dark());
    let looks =
        [(first, false), (other, false), (first, true), (other, true)].map(|(tone, guard)| Look {
            tone,
            guard,
            worst: worst(if guard { Fills::GUARD } else { fills }, cells, tone),
        });
    if let Some(look) = looks.iter().find(|look| look.worst >= TEXT_CONTRAST) {
        return *look;
    }
    if looks[2].worst >= looks[3].worst {
        looks[2]
    } else {
        looks[3]
    }
}

/// The least contrast `tone`'s ink has over a glass with `fills` on any of
/// `cells`.
pub(crate) fn worst(fills: Fills, cells: &[Linear], tone: Tone) -> f64 {
    let (ink, fill) = match tone {
        Tone::Light => (INK_LIGHT, fills.light),
        Tone::Dark => (INK_DARK, fills.dark),
    };
    let least = cells
        .iter()
        .map(|cell| contrast(ink, &glass_over(fill, *cell)))
        .fold(f64::INFINITY, f64::min);
    if least.is_finite() {
        round2(least)
    } else {
        0.0
    }
}

/// A top-down BGRA picture averaged over square cells of `cell` pixels
/// (the last row and column of cells may be smaller), in linear light.
#[must_use]
pub fn cells(bgra: &[u8], width: u32, height: u32, cell: u32) -> Vec<Linear> {
    if width == 0 || height == 0 || cell == 0 {
        return Vec::new();
    }
    let (w, h) = (f64::from(width), f64::from(height));
    let mut out = Vec::new();
    let step = usize::try_from(cell).unwrap_or(usize::MAX);
    for top in (0..height).step_by(step) {
        for left in (0..width).step_by(step) {
            let part = Part {
                left: f64::from(left) / w,
                top: f64::from(top) / h,
                right: f64::from((left + cell).min(width)) / w,
                bottom: f64::from((top + cell).min(height)) / h,
            };
            if let Some(colour) = average(bgra, width, height, part) {
                out.push(colour);
            }
        }
    }
    out
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// The glass fill over `behind`, blended in sRGB as the web view draws it.
/// Returns the result in linear light.
fn glass_over(fill: [u8; 4], behind: Linear) -> Linear {
    let alpha = f64::from(fill[3]) / 255.0;
    Linear([0, 1, 2].map(|i| {
        let under = to_srgb(behind.0[i]);
        let over = f64::from(fill[i]) / 255.0;
        srgb_to_linear(over * alpha + under * (1.0 - alpha))
    }))
}

/// WCAG contrast ratio of an ink over a background.
fn contrast(ink: [u8; 4], background: &Linear) -> f64 {
    let ink = luminance(&Linear([ink[0], ink[1], ink[2]].map(to_linear)));
    let back = luminance(background);
    (ink.max(back) + 0.05) / (ink.min(back) + 0.05)
}

fn luminance(colour: &Linear) -> f64 {
    0.2126 * colour.0[0] + 0.7152 * colour.0[1] + 0.0722 * colour.0[2]
}

/// What each of 8 bits is in linear light: a look at the screen asks for
/// millions, and working one out takes a power.
static LINEAR: LazyLock<[f64; 256]> = LazyLock::new(|| {
    let mut linear = [0.0; 256];
    for (value, slot) in (0..=u8::MAX).zip(&mut linear) {
        *slot = srgb_to_linear(f64::from(value) / 255.0);
    }
    linear
});

pub(crate) fn to_linear(value: u8) -> f64 {
    LINEAR[usize::from(value)]
}

fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(c: f64) -> f64 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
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
    /// The dock's strip near the bottom of the monitor.
    const DOCK: Rect = Rect {
        left: 760,
        top: 990,
        right: 1160,
        bottom: 1052,
    };

    fn placed(width: u32, height: u32, fit: Fit) -> Placement {
        Placement {
            width,
            height,
            fit,
            monitor: MONITOR,
            desktop: MONITOR,
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn stretch_and_fill_map_the_strip_onto_the_picture() -> Result<(), String> {
        let stretch = coverage(&placed(960, 540, Fit::Stretch), DOCK);
        let part = stretch.picture.ok_or("no part")?;
        assert!(close(part.left, 760.0 / 1920.0) && close(part.bottom, 1052.0 / 1080.0));
        assert!(close(stretch.background, 0.0));
        // A square picture filling a wide monitor: its top and bottom are
        // cut off, so the strip sits higher up in the picture's rows.
        let fill = coverage(&placed(1000, 1000, Fit::Fill), DOCK);
        let part = fill.picture.ok_or("no part")?;
        assert!(close(part.top, (990.0 + 420.0) / 1920.0));
        assert!(close(fill.background, 0.0));
        Ok(())
    }

    #[test]
    fn fit_and_center_leave_background_where_the_picture_is_not() {
        // A tall picture fitted: bars at the sides, the dock in the middle
        // is all picture.
        let fit = coverage(&placed(1000, 2000, Fit::Fit), DOCK);
        assert!(fit.picture.is_some() && close(fit.background, 0.0));
        // A small centred picture never reaches the dock: all background.
        let center = coverage(&placed(400, 300, Fit::Center), DOCK);
        assert_eq!(center.picture, None);
        assert!(close(center.background, 1.0));
        // A wide picture fitted to a wide monitor's height leaves bars at
        // top and bottom: the dock, low on screen, is partly on a bar.
        // Here the picture ends at row 860, above the dock's 990.
        let wide = coverage(&placed(3000, 1000, Fit::Fit), DOCK);
        assert_eq!(wide.picture, None);
        assert!(close(wide.background, 1.0));
    }

    #[test]
    fn span_fills_all_monitors_and_tile_repeats() -> Result<(), String> {
        let mut span = placed(3840, 1080, Fit::Span);
        span.desktop = Rect {
            left: 0,
            top: 0,
            right: 3840,
            bottom: 1080,
        };
        let part = coverage(&span, DOCK).picture.ok_or("no part")?;
        assert!(close(part.left, 760.0 / 3840.0));
        let tile = coverage(&placed(256, 256, Fit::Tile), DOCK);
        let part = tile.picture.ok_or("no part")?;
        // 990 mod 256 = 222, and 62 rows run past the tile's bottom: all rows.
        assert!(close(part.top, 0.0) && close(part.bottom, 1.0));
        let low = coverage(
            &placed(256, 256, Fit::Tile),
            Rect {
                top: 1024,
                bottom: 1060,
                ..DOCK
            },
        );
        let part = low.picture.ok_or("no part")?;
        assert!(close(part.top, 0.0) && close(part.bottom, 36.0 / 256.0));
        Ok(())
    }

    fn solid(rgb: [u8; 3], size: u32) -> Vec<u8> {
        (0..size * size)
            .flat_map(|_| [rgb[2], rgb[1], rgb[0], 255])
            .collect()
    }

    #[test]
    fn light_wallpaper_picks_light_and_dark_picks_dark() {
        let whole = Part {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        };
        for (rgb, tone) in [
            ([235, 232, 225], Tone::Light),
            ([250, 210, 120], Tone::Light),
            ([20, 24, 40], Tone::Dark),
            ([60, 30, 90], Tone::Dark),
        ] {
            let avg = average(&solid(rgb, 4), 4, 4, whole);
            // Whatever Windows' app theme says, a clear wallpaper decides.
            for apps_dark in [false, true] {
                let (picked, reason, _) = pick(avg, apps_dark);
                assert_eq!((picked, reason), (tone, Reason::Wallpaper), "{rgb:?}");
            }
        }
    }

    #[test]
    fn mid_tone_or_unreadable_follows_windows() {
        let grey = Some(with_background(None, [118, 118, 118], 1.0));
        assert_eq!(pick(grey, true).0, Tone::Dark);
        assert_eq!(pick(grey, false).0, Tone::Light);
        assert_eq!(pick(grey, false).1, Reason::MidToneFollowsWindows);
        assert_eq!(
            pick(None, true),
            (Tone::Dark, Reason::UnreadFollowsWindows, [0.0; 2])
        );
    }

    #[test]
    fn average_reads_only_the_part_and_background_mixes_in() -> Result<(), String> {
        // Left half black, right half light.
        let mut picture = solid([0, 0, 0], 4);
        for y in 0..4_usize {
            for x in 2..4_usize {
                let at = (y * 4 + x) * 4;
                picture[at..at + 3].copy_from_slice(&[230, 230, 230]);
            }
        }
        let right = Part {
            left: 0.5,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        };
        let avg = average(&picture, 4, 4, right).ok_or("no pixels")?;
        assert!(close(avg.0[0], to_linear(230)));
        assert_eq!(pick(Some(avg), true).0, Tone::Light);
        // Half of the area on a black background turns it dark.
        let mixed = with_background(Some(avg), [0, 0, 0], 0.5);
        assert!(close(mixed.0[1], to_linear(230) / 2.0));
        Ok(())
    }

    fn grey(value: u8) -> Linear {
        Linear([to_linear(value); 3])
    }

    #[test]
    fn a_popup_over_white_is_light_and_over_black_dark_both_on_clear_glass() {
        let white = pick_patch(&[grey(250); 12], true);
        assert_eq!((white.tone, white.guard), (Tone::Light, false));
        assert!(white.worst >= TEXT_CONTRAST, "{white:?}");
        let black = pick_patch(&[grey(0); 12], false);
        assert_eq!((black.tone, black.guard), (Tone::Dark, false));
        assert!(black.worst >= TEXT_CONTRAST, "{black:?}");
    }

    #[test]
    fn a_mixed_patch_takes_guard_and_holds_its_ink() {
        // Half a white document, half a black terminal.
        let mixed: Vec<Linear> = (0..12).map(|i| grey(if i < 6 { 250 } else { 0 })).collect();
        for apps_dark in [false, true] {
            let look = pick_patch(&mixed, apps_dark);
            assert!(look.guard, "{look:?}");
            assert!(look.worst >= TEXT_CONTRAST, "{look:?}");
        }
    }

    #[test]
    fn every_pair_of_greys_behind_a_popup_keeps_its_ink_at_4_5() {
        for a in (0..=255_u8).step_by(15) {
            for b in (0..=255_u8).step_by(15) {
                let look = pick_patch(&[grey(a), grey(b)], a > 128);
                assert!(look.worst >= TEXT_CONTRAST, "{a} and {b}: {look:?}");
                // Clear glass whenever it holds; guard only on a mixed patch.
                let clear_holds = [Tone::Light, Tone::Dark]
                    .into_iter()
                    .any(|tone| worst(Fills::CLEAR, &[grey(a), grey(b)], tone) >= TEXT_CONTRAST);
                assert_eq!(look.guard, !clear_holds, "{a} and {b}: {look:?}");
            }
        }
    }

    #[test]
    fn nothing_read_is_guarded_in_windows_theme() {
        let look = pick_patch(&[], true);
        assert_eq!((look.tone, look.guard), (Tone::Dark, true));
    }

    #[test]
    fn cells_average_each_square_and_the_ragged_edges() {
        // 3 x 2 pixels, cells of 2: a 2 x 2 cell and a 1 x 2 cell.
        let (w, b) = ([250, 250, 250, 255], [0, 0, 0, 255]);
        let row = [w, w, b].concat();
        let picture = [row.clone(), row].concat();
        let found = cells(&picture, 3, 2, 2);
        assert_eq!(found.len(), 2);
        assert!((found[0].0[0] - to_linear(250)).abs() < 1e-9);
        assert!(found[1].0[0].abs() < 1e-9);
        assert!(cells(&picture, 0, 2, 2).is_empty());
    }
}
