//! The glass every surface is made of, as the user picked it: Clear, Prism,
//! Frost or Solid, and whether it is light or dark.
//!
//! Pure rules, so they can be tested anywhere: which fill a style has, which
//! tone a choice gives, when a tone the wallpaper would not have picked needs
//! glass/guard to stay readable, and the blurred wallpaper Frost shows.
//!
//! Frost's blur is made here, once per wallpaper, from the small picture the
//! tone rule reads anyway: what is behind the dock and the widgets is the
//! wallpaper, so a still picture of it, already blurred, looks the same as a
//! live blur and costs nothing while idle.

pub mod black;
pub mod blur;
mod readable;
#[rustfmt::skip] // As scripts/readable.mjs writes it.
mod texts;

use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::appbar::Rect;
use crate::tokens::{
    GLASS_CLEAR_DARK, GLASS_CLEAR_LIGHT, GLASS_FROST_DARK, GLASS_FROST_LIGHT, GLASS_GUARD_DARK,
    GLASS_GUARD_LIGHT, GLASS_PRISM_DARK, GLASS_PRISM_LIGHT,
};
use crate::tone::{
    Linear, Placement, Reason, TEXT_CONTRAST, Tone, average, coverage, pick_on, with_background,
    worst,
};
pub use readable::{
    Behind, Desk, FaintOn, GLYPH_CONTRAST, Ground, InTone, Looks, PopupLook, Shows, Surface,
    TextLook, Under, Well, fine_size, popup_look, text_look, together,
};

/// What the glass is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GlassStyle {
    #[default]
    Clear,
    /// Clear with a rim and an inner glow in the Scene's accent.
    Prism,
    /// A milky fill over the wallpaper, blurred.
    Frost,
    /// No glass at all.
    Solid,
}

/// Why every surface is solid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolidFor {
    /// No graphics adapter here draws the blur (KD-071).
    NoBlur,
    /// Windows' transparency effects are off, or the user's glass is Solid.
    Chosen,
    /// Energy saver is on: Windows takes its own see-through surfaces away
    /// then, and the blur behind ours may come out black (KD-214).
    EnergySaver,
}

/// Why every surface is to be solid now, if it is.
#[must_use]
pub fn solid_for(
    style: GlassStyle,
    transparency: bool,
    energy_saver: bool,
    blur_drawn: bool,
) -> Option<SolidFor> {
    if !blur_drawn {
        Some(SolidFor::NoBlur)
    } else if !transparency || style == GlassStyle::Solid {
        Some(SolidFor::Chosen)
    } else {
        energy_saver.then_some(SolidFor::EnergySaver)
    }
}

/// Who decides between light and dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToneChoice {
    /// The wallpaper behind the dock (`tone::pick`).
    #[default]
    Auto,
    Light,
    Dark,
    /// Windows' app mode.
    Windows,
}

/// The glass section of settings.json.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GlassSettings {
    pub style: GlassStyle,
    pub tone: ToneChoice,
}

/// A style's fill in each tone, as RGBA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fills {
    pub light: [u8; 4],
    pub dark: [u8; 4],
}

impl Fills {
    pub const CLEAR: Self = Self {
        light: GLASS_CLEAR_LIGHT,
        dark: GLASS_CLEAR_DARK,
    };
    /// glass/guard, on its own.
    pub const GUARD: Self = Self {
        light: GLASS_GUARD_LIGHT,
        dark: GLASS_GUARD_DARK,
    };

    /// glass/guard drawn over these fills, as glass.css does in a tone the
    /// user asked for: on its own, Dark guard leaves its ink at 3.8:1 over a
    /// bright wallpaper, which the wallpaper's own tone never meets.
    #[must_use]
    pub fn guarded(self) -> Self {
        Self {
            light: over(Self::GUARD.light, self.light),
            dark: over(Self::GUARD.dark, self.dark),
        }
    }
}

/// `top` over `under`, both the same colour (a tone's fills all are).
fn over(top: [u8; 4], under: [u8; 4]) -> [u8; 4] {
    let clear = |fill: [u8; 4]| 255 - u16::from(fill[3]);
    let through = clear(top) * clear(under) / 255;
    let alpha = u8::try_from(255 - through).unwrap_or(u8::MAX);
    [top[0], top[1], top[2], alpha]
}

impl GlassStyle {
    /// What the ink is read on. Solid shows nothing of what is behind it, so
    /// the tone it would have had as Clear stands.
    #[must_use]
    pub fn fills(self) -> Fills {
        match self {
            Self::Clear | Self::Solid => Fills::CLEAR,
            Self::Prism => Fills {
                light: GLASS_PRISM_LIGHT,
                dark: GLASS_PRISM_DARK,
            },
            Self::Frost => Fills {
                light: GLASS_FROST_LIGHT,
                dark: GLASS_FROST_DARK,
            },
        }
    }
}

impl ToneChoice {
    /// The tone the user asked for; `None` leaves it to the wallpaper.
    #[must_use]
    pub fn asked(self, apps_dark: bool) -> Option<Tone> {
        match self {
            Self::Auto => None,
            Self::Light => Some(Tone::Light),
            Self::Dark => Some(Tone::Dark),
            Self::Windows => Some(Tone::from_dark(apps_dark)),
        }
    }
}

/// The tone of the whole desk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeskLook {
    pub tone: Tone,
    /// Why the wallpaper's tone is what it is, for the log.
    pub reason: Reason,
    /// The contrast each ink has there (light tone's, dark tone's).
    pub contrast: [f64; 2],
}

/// The tone over `behind`, the colour behind the dock: the wallpaper's, or
/// the one the user asked for. The dock and each widget start from it and see
/// for themselves whether they can be read in it ([`text_look`]).
#[must_use]
pub fn desk_look(glass: GlassSettings, behind: Option<Linear>, apps_dark: bool) -> DeskLook {
    let (picked, reason, contrast) = pick_on(glass.style.fills(), behind, apps_dark);
    DeskLook {
        tone: glass.tone.asked(apps_dark).unwrap_or(picked),
        reason,
        contrast,
    }
}

/// Whether the surfaces that move about the screen (the Island, the toast)
/// need glass/guard: only in a tone the user asked for, where its ink can't be
/// read over one of `cells` ([`screen_cells`]). On Auto the Island sees for
/// itself what is behind it.
#[must_use]
pub fn desk_guard(glass: GlassSettings, cells: &[Linear], apps_dark: bool) -> bool {
    if glass.style == GlassStyle::Solid {
        return false;
    }
    glass.tone.asked(apps_dark).is_some_and(|tone| {
        cells.is_empty() || worst(glass.style.fills(), cells, tone) < TEXT_CONTRAST
    })
}

/// One cell of Frost's picture, in DIP: the page stretches it back over the
/// screen, which smooths it further.
const CELL_DIP: f64 = 12.0;
/// The reach of the blur (its standard deviation), in DIP: Figma's Frost is
/// a background blur of 30, which CSS and this count as half.
const BLUR_DIP: f64 = 15.0;
/// The most cells a side has, for a very wide screen.
const MOST_CELLS: u32 = 480;

/// The wallpaper on one monitor, blurred.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frosted(Grid);

/// What one monitor shows, in cells: top-down rows of RGB.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Grid {
    rgb: Vec<[u8; 3]>,
    width: u32,
    height: u32,
}

/// The small picture Windows' wallpaper was read into (top-down BGRA).
#[derive(Clone, Copy, Debug)]
pub struct Small<'a> {
    pub bgra: &'a [u8],
    pub width: u32,
    pub height: u32,
}

/// Draws what `placement.monitor` shows (`picture` as Windows fits it, over
/// `background`) small, and blurs it. `scale` is the monitor's.
#[must_use]
pub fn frost(
    picture: Option<Small<'_>>,
    placement: &Placement,
    background: [u8; 3],
    scale: f64,
) -> Frosted {
    let cell = CELL_DIP * scale.max(0.5);
    let width = cells_across(placement.monitor.width(), cell);
    let height = cells_across(placement.monitor.height(), cell);
    let drawn = draw(picture, placement, background, width, height);
    let reach = BLUR_DIP / CELL_DIP;
    let across = blurred(&drawn, size(width), size(height), 1, size(width), reach);
    let both = blurred(&across, size(height), size(width), size(width), 1, reach);
    Frosted(Grid {
        rgb: both.iter().map(Linear::to_rgb).collect(),
        width,
        height,
    })
}

/// The wallpaper on `placement.monitor` in 8 by 5 average colours, each
/// about the size of a widget on a common screen.
#[must_use]
pub fn screen_cells(
    picture: Option<Small<'_>>,
    placement: &Placement,
    background: [u8; 3],
) -> Vec<Linear> {
    draw(picture, placement, background, 8, 5)
}

/// What `placement.monitor` shows, averaged over `width` by `height` cells,
/// a row at a time.
fn draw(
    picture: Option<Small<'_>>,
    placement: &Placement,
    background: [u8; 3],
    width: u32,
    height: u32,
) -> Vec<Linear> {
    let monitor = placement.monitor;
    let edge = |from: i32, length: i32, at: u32, of: u32| {
        from + whole(f64::from(length) * f64::from(at) / f64::from(of))
    };
    let mut drawn = Vec::with_capacity(size(width) * size(height));
    for y in 0..height {
        for x in 0..width {
            let area = Rect {
                left: edge(monitor.left, monitor.width(), x, width),
                top: edge(monitor.top, monitor.height(), y, height),
                right: edge(monitor.left, monitor.width(), x + 1, width),
                bottom: edge(monitor.top, monitor.height(), y + 1, height),
            };
            let colour = picture.map(|small| {
                let covered = coverage(placement, area);
                let colour = covered
                    .picture
                    .and_then(|part| average(small.bgra, small.width, small.height, part));
                with_background(colour, background, covered.background)
            });
            drawn.push(colour.unwrap_or_else(|| with_background(None, background, 1.0)));
        }
    }
    drawn
}

/// One pass of a Gaussian over `lines` lines of `length` pixels, where
/// `step` leads to the next pixel of a line and `next` to the next line. A
/// line's ends repeat past it.
fn blurred(
    from: &[Linear],
    length: usize,
    lines: usize,
    step: usize,
    next: usize,
    reach: f64,
) -> Vec<Linear> {
    let far = u32::try_from(whole((reach * 3.0).ceil())).unwrap_or(1);
    let weights: Vec<f64> = (0..=far)
        .map(|at| (-0.5 * (f64::from(at) / reach).powi(2)).exp())
        .collect();
    let total = weights[0] + 2.0 * weights[1..].iter().sum::<f64>();
    let mut out = from.to_vec();
    for line in 0..lines {
        for at in 0..length {
            let pixel = |at: usize| from[line * next + at.min(length - 1) * step].0;
            let mut sum = pixel(at).map(|c| c * weights[0]);
            for (away, weight) in weights.iter().enumerate().skip(1) {
                let (one, other) = (pixel(at.saturating_sub(away)), pixel(at + away));
                for channel in 0..3 {
                    sum[channel] += (one[channel] + other[channel]) * weight;
                }
            }
            out[line * next + at * step] = Linear(sum.map(|c| c / total));
        }
    }
    out
}

impl Frosted {
    /// The picture as a `data:` URL the page can stretch over the screen. A
    /// 24-bit BMP: it is a few dozen KB either way, and needs no encoder.
    #[must_use]
    pub fn url(&self) -> String {
        const HEAD: u32 = 14 + 40;
        let row = (self.0.width * 3).next_multiple_of(4);
        let bytes = row * self.0.height;
        let mut bmp = Vec::with_capacity(size(HEAD + bytes));
        bmp.extend_from_slice(b"BM");
        for field in [HEAD + bytes, 0, HEAD, 40, self.0.width, self.0.height] {
            bmp.extend_from_slice(&field.to_le_bytes());
        }
        // One plane, 24 bits a pixel.
        bmp.extend_from_slice(&[1, 0, 24, 0]);
        // Not compressed; 96 DPI; no palette.
        for field in [0, bytes, 3780, 3780, 0, 0] {
            bmp.extend_from_slice(&field.to_le_bytes());
        }
        let padding = size(row - self.0.width * 3);
        // Bottom row first, each pixel as BGR.
        for line in self.0.rgb.chunks(size(self.0.width)).rev() {
            for [red, green, blue] in line {
                bmp.extend_from_slice(&[*blue, *green, *red]);
            }
            bmp.resize(bmp.len() + padding, 0);
        }
        format!(
            "data:image/bmp;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bmp)
        )
    }

    /// The average colour of the cells `area` touches, where both it and
    /// `monitor` are in the same pixels: what a small surface that moves
    /// (the Island) shows instead of the picture.
    #[must_use]
    pub fn tint(&self, monitor: Rect, area: Rect) -> [u8; 3] {
        let mut sum = [0.0; 3];
        let mut count = 0.0;
        for rgb in self.0.under(monitor, area) {
            let Linear(colour) = Linear::from_rgb(rgb);
            for channel in 0..3 {
                sum[channel] += colour[channel];
            }
            count += 1.0;
        }
        if count == 0.0 {
            return [0; 3];
        }
        Linear(sum.map(|c| c / count)).to_rgb()
    }
}

impl Grid {
    /// `placement.monitor` in square cells of `cell` pixels, as [`draw`].
    fn drawn(
        picture: Option<Small<'_>>,
        placement: &Placement,
        background: [u8; 3],
        cell: f64,
    ) -> Self {
        let width = cells_across(placement.monitor.width(), cell);
        let height = cells_across(placement.monitor.height(), cell);
        let drawn = draw(picture, placement, background, width, height);
        Self {
            rgb: drawn.iter().map(Linear::to_rgb).collect(),
            width,
            height,
        }
    }

    /// The cells `area` touches; the nearest ones where it is off `monitor`.
    fn under(&self, monitor: Rect, area: Rect) -> impl Iterator<Item = [u8; 3]> + '_ {
        let span = |from: i32, to: i32, start: i32, length: i32, cells: u32| {
            let at =
                |edge: i32| f64::from(edge - start) / f64::from(length.max(1)) * f64::from(cells);
            let last = cells.saturating_sub(1);
            let first = u32::try_from(whole(at(from).floor()))
                .unwrap_or(0)
                .min(last);
            let end = u32::try_from(whole(at(to).ceil())).unwrap_or(0);
            first..end.clamp(first + 1, cells.max(first + 1))
        };
        let across = span(
            area.left,
            area.right,
            monitor.left,
            monitor.width(),
            self.width,
        );
        let down = span(
            area.top,
            area.bottom,
            monitor.top,
            monitor.height(),
            self.height,
        );
        down.flat_map(move |y| across.clone().map(move |x| (x, y)))
            .filter_map(|(x, y)| self.rgb.get(size(y * self.width + x)).copied())
    }
}

fn cells_across(length: i32, cell: f64) -> u32 {
    u32::try_from(whole((f64::from(length) / cell).ceil()))
        .unwrap_or(1)
        .clamp(1, MOST_CELLS)
}

/// The nearest whole number; screens are far below 2^31 pixels.
#[expect(clippy::cast_possible_truncation)]
fn whole(value: f64) -> i32 {
    value.round() as i32
}

fn size(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tone::Fit;

    const STYLES: [GlassStyle; 4] = [
        GlassStyle::Clear,
        GlassStyle::Prism,
        GlassStyle::Frost,
        GlassStyle::Solid,
    ];
    const MONITOR: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };

    fn grey(value: u8) -> Linear {
        Linear::from_rgb([value; 3])
    }

    fn glass(style: GlassStyle, tone: ToneChoice) -> GlassSettings {
        GlassSettings { style, tone }
    }

    fn placement(width: u32, height: u32, fit: Fit) -> Placement {
        Placement {
            width,
            height,
            fit,
            monitor: MONITOR,
            desktop: MONITOR,
        }
    }

    #[test]
    fn the_file_says_the_style_and_the_tone_and_starts_as_clear_and_auto() -> serde_json::Result<()>
    {
        assert_eq!(
            serde_json::to_string(&GlassSettings::default())?,
            r#"{"style":"clear","tone":"auto"}"#
        );
        assert_eq!(
            serde_json::from_str::<GlassSettings>(r#"{"style":"frost","tone":"windows"}"#)?,
            glass(GlassStyle::Frost, ToneChoice::Windows)
        );
        Ok(())
    }

    #[test]
    fn auto_on_clear_is_the_tone_rule_as_it_was() {
        for value in 0..=255 {
            for apps_dark in [false, true] {
                let look = desk_look(GlassSettings::default(), Some(grey(value)), apps_dark);
                let (tone, reason, contrast) = crate::tone::pick(Some(grey(value)), apps_dark);
                assert_eq!(look.tone, tone, "{value}");
                assert_eq!((look.reason, look.contrast), (reason, contrast), "{value}");
            }
        }
    }

    #[test]
    fn a_tone_asked_for_is_the_tone_given() {
        for value in [0, 90, 118, 160, 255] {
            for style in STYLES {
                for (choice, apps_dark, tone) in [
                    (ToneChoice::Light, true, Tone::Light),
                    (ToneChoice::Dark, false, Tone::Dark),
                    (ToneChoice::Windows, true, Tone::Dark),
                    (ToneChoice::Windows, false, Tone::Light),
                ] {
                    let glass = glass(style, choice);
                    assert_eq!(desk_look(glass, Some(grey(value)), apps_dark).tone, tone);
                    let popup = popup_look(glass, &[grey(value)], apps_dark, "menu", "desktop");
                    assert_eq!(popup.look.tone, tone);
                }
            }
        }
    }

    #[test]
    fn the_island_in_an_asked_tone_takes_guard_if_any_part_of_the_screen_needs_it() {
        let light = [grey(230), grey(210)];
        let mixed = [grey(230), grey(20)];
        for (tone, cells, guard) in [
            (ToneChoice::Light, &light, false),
            (ToneChoice::Light, &mixed, true),
            (ToneChoice::Dark, &light, true),
            (ToneChoice::Auto, &light, false),
            (ToneChoice::Auto, &mixed, false),
        ] {
            assert_eq!(
                desk_guard(glass(GlassStyle::Clear, tone), cells, false),
                guard,
                "{tone:?}"
            );
        }
        assert!(desk_guard(
            glass(GlassStyle::Clear, ToneChoice::Dark),
            &[],
            false
        ));
        assert!(!desk_guard(
            glass(GlassStyle::Solid, ToneChoice::Dark),
            &light,
            false
        ));
    }

    /// Left half black, right half light, 64 by 36.
    fn halves() -> Vec<u8> {
        (0..36)
            .flat_map(|_| 0..64)
            .flat_map(|x| {
                let value = if x < 32 { 0 } else { 240 };
                [value, value, value, 255]
            })
            .collect()
    }

    #[test]
    fn frost_keeps_the_picture_and_loses_its_edges() {
        let bgra = halves();
        let small = Small {
            bgra: &bgra,
            width: 64,
            height: 36,
        };
        let frosted = frost(Some(small), &placement(3840, 2160, Fit::Fill), [0; 3], 1.0);
        assert_eq!((frosted.0.width, frosted.0.height), (160, 90));
        let row: Vec<u8> = frosted.0.rgb[45 * 160..46 * 160]
            .iter()
            .map(|c| c[0])
            .collect();
        assert_eq!((row[10], row[150]), (0, 240));
        let steps = row
            .windows(2)
            .map(|two| i32::from(two[1]) - i32::from(two[0]));
        assert!(steps.clone().all(|step| step >= 0), "{row:?}");
        // The hard edge is now several steps, none near the whole of it.
        assert!(steps.filter(|step| *step > 2).count() >= 4, "{row:?}");
    }

    #[test]
    fn frost_without_a_picture_is_the_background_colour() {
        let flat = frost(None, &placement(0, 0, Fit::Fill), [30, 60, 90], 1.5);
        assert_eq!((flat.0.width, flat.0.height), (107, 60));
        assert!(flat.0.rgb.iter().all(|colour| *colour == [30, 60, 90]));
        assert_eq!(flat.tint(MONITOR, MONITOR), [30, 60, 90]);
    }

    #[test]
    fn a_picture_that_does_not_fill_the_screen_has_the_background_beside_it() {
        // Square, fitted: 420 px of background at either side.
        let bgra = [200, 200, 200, 255].repeat(16);
        let small = Small {
            bgra: &bgra,
            width: 4,
            height: 4,
        };
        let frosted = frost(Some(small), &placement(500, 500, Fit::Fit), [0; 3], 1.0);
        let middle = &frosted.0.rgb[45 * 160..46 * 160];
        assert_eq!(
            (middle[5], middle[80], middle[155]),
            ([0; 3], [200; 3], [0; 3])
        );
    }

    #[test]
    fn a_tint_is_what_is_behind_that_part_of_the_screen() {
        let bgra = halves();
        let small = Small {
            bgra: &bgra,
            width: 64,
            height: 36,
        };
        let frosted = frost(Some(small), &placement(3840, 2160, Fit::Fill), [0; 3], 1.0);
        let part = |left, right| Rect {
            left,
            right,
            top: 0,
            bottom: 200,
        };
        assert_eq!(frosted.tint(MONITOR, part(0, 400)), [0; 3]);
        assert_eq!(frosted.tint(MONITOR, part(1500, 1920)), [240; 3]);
        // Past the screen counts as its nearest edge.
        assert_eq!(frosted.tint(MONITOR, part(1900, 2500)), [240; 3]);
    }

    #[test]
    fn the_url_is_a_bitmap_browsers_read() -> Result<(), Box<dyn std::error::Error>> {
        let frosted = Frosted(Grid {
            rgb: vec![[1, 2, 3], [4, 5, 6]],
            width: 1,
            height: 2,
        });
        let url = frosted.url();
        let data = url.strip_prefix("data:image/bmp;base64,").ok_or("a BMP")?;
        let bmp = base64::engine::general_purpose::STANDARD.decode(data)?;
        assert_eq!(&bmp[..2], b"BM");
        assert_eq!(bmp.len(), 54 + 8);
        assert_eq!(bmp[2..6], 62_u32.to_le_bytes());
        // The bottom row first, blue first, padded to four bytes.
        assert_eq!(bmp[54..], [6, 5, 4, 0, 3, 2, 1, 0]);
        Ok(())
    }

    #[test]
    fn energy_saver_makes_every_glass_solid_and_only_while_it_is_on() {
        use GlassStyle::{Clear, Frost, Prism, Solid};
        for style in [Clear, Prism, Frost] {
            assert_eq!(solid_for(style, true, false, true), None);
            assert_eq!(
                solid_for(style, true, true, true),
                Some(SolidFor::EnergySaver)
            );
            assert_eq!(solid_for(style, true, false, true), None);
        }
        // What is solid anyway stays so when it goes off.
        for on in [true, false] {
            assert_eq!(solid_for(Solid, true, on, true), Some(SolidFor::Chosen));
            assert_eq!(solid_for(Clear, false, on, true), Some(SolidFor::Chosen));
            assert_eq!(solid_for(Clear, true, on, false), Some(SolidFor::NoBlur));
        }
    }
}
