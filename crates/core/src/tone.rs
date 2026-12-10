//! The dock's tone: Light (dark ink on light glass) or Dark (light ink on
//! dark glass), picked from the wallpaper behind the dock.
//!
//! "Auto", the default in `docs/decisions.md`, follows the wallpaper's tone.
//! The Windows side reads the wallpaper the user set for the dock's monitor
//! and shrinks it; this module works out which part of it the dock covers
//! for each way Windows fits a picture, averages it, and picks the ink with
//! the clearly better contrast. When the wallpaper can't be read, or neither
//! ink is clearly better (a mid-grey picture), Windows' app theme decides.

use crate::appbar::Rect;
use crate::tokens::{GLASS_CLEAR_DARK, GLASS_CLEAR_LIGHT, INK_DARK, INK_LIGHT};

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
fn shown_at(placement: &Placement) -> Part {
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
    let mut sum = [0.0; 3];
    let mut count = 0_u32;
    for y in y0..y1 {
        for x in x0..x1 {
            let at = usize::try_from((y * width + x) * 4).ok()?;
            let pixel = bgra.get(at..at + 3)?;
            for (channel, value) in [pixel[2], pixel[1], pixel[0]].into_iter().enumerate() {
                sum[channel] += to_linear(value);
            }
            count += 1;
        }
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
    let Some(behind) = behind else {
        return (
            Tone::from_dark(apps_dark),
            Reason::UnreadFollowsWindows,
            [0.0; 2],
        );
    };
    let light = contrast(INK_LIGHT, &glass_over(GLASS_CLEAR_LIGHT, behind));
    let dark = contrast(INK_DARK, &glass_over(GLASS_CLEAR_DARK, behind));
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

fn to_linear(value: u8) -> f64 {
    srgb_to_linear(f64::from(value) / 255.0)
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
}
