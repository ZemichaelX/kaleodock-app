//! Whether a surface over the wallpaper can be read where it is: the dock
//! along its own length, and each widget over its own patch.
//!
//! The desk has one tone, the wallpaper's behind the dock (or the user's). A
//! widget keeps it wherever its own texts can be read in it. Where they
//! can't, Auto gives it the other tone if they can be read in that one, and
//! only where neither does its glass grow thicker, as little as it takes.
//! What its texts are is `texts.rs`, taken from the widgets as they are
//! drawn, so the faintest one decides and not only the main ink.

use std::sync::LazyLock;

use super::texts::{SCENES, TEXTS, of};
use super::{Fills, GlassSettings, GlassStyle, Grid, ToneChoice};
use crate::appbar::Rect;
use crate::tokens::{GLASS_GUARD_DARK, GLASS_GUARD_LIGHT};
use crate::tone::{TEXT_CONTRAST, Tone};
use crate::widgets::{WidgetKind, WidgetSize};

/// A text's colour and what is painted between it and the glass, as RGBA.
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub ink: [u8; 4],
    pub ground: [u8; 4],
}

/// A text as it is in each tone.
#[derive(Clone, Copy, Debug)]
pub struct Text {
    pub light: Pair,
    pub dark: Pair,
}

/// Where a widget is drawn: its size on the desktop, or its tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    S,
    M,
    L,
    Dock,
}

impl From<WidgetSize> for Place {
    fn from(size: WidgetSize) -> Self {
        match size {
            WidgetSize::S => Self::S,
            WidgetSize::M => Self::M,
            WidgetSize::L => Self::L,
        }
    }
}

/// The tone a surface takes, and how much of glass/guard's colour lies over
/// the wallpaper in it (percent). `None` is the style's own fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextLook {
    pub tone: Tone,
    pub guard: Option<u8>,
}

/// One surface to look at: what stands on it and where it is on the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surface {
    /// A widget on the desktop: its kind and its place. The dock: the kinds
    /// in it, beside its own tiles.
    pub shows: Shows,
    /// In physical pixels.
    pub area: Rect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shows {
    Widget(WidgetKind, WidgetSize),
    Dock(Vec<WidgetKind>),
}

impl Shows {
    /// Which of [`TEXTS`] are on it.
    fn nths(&self) -> Vec<usize> {
        let mut nths = match self {
            Self::Widget(kind, size) => of(Some(*kind), (*size).into()).to_vec(),
            Self::Dock(kinds) => kinds
                .iter()
                .map(|kind| Some(*kind))
                .chain([None])
                .flat_map(|kind| of(kind, Place::Dock))
                .copied()
                .collect(),
        };
        nths.sort_unstable();
        nths.dedup();
        nths
    }

    /// The texts on it, in the accent of `scene`; in all of them if this
    /// doesn't know it.
    fn texts(&self, scene: &str) -> Vec<Text> {
        let nths = self.nths();
        let known = SCENES.iter().position(|name| *name == scene);
        let scenes = known.map_or(0..SCENES.len(), |nth| nth..nth + 1);
        TEXTS[scenes]
            .iter()
            .flat_map(|texts| nths.iter().map(|nth| texts[*nth]))
            .collect()
    }
}

/// What the wallpaper could be where it can't be read.
const UNREAD: [[u8; 3]; 2] = [[0; 3], [255; 3]];
/// How much thicker the glass gets at a time, in percent.
const STEP: usize = 2;

/// The look of a surface with `texts` over `cells` (what is behind it), on a
/// desk in `desk`'s tone. In a tone the user picked it is always that one.
#[must_use]
pub fn text_look(glass: GlassSettings, desk: Tone, cells: &[[u8; 3]], texts: &[Text]) -> TextLook {
    let bare = |tone| TextLook { tone, guard: None };
    if glass.style == GlassStyle::Solid {
        return bare(desk);
    }
    let cells = if cells.is_empty() { &UNREAD } else { cells };
    let fills = glass.style.fills();
    let other = Tone::from_dark(!desk.is_dark());
    let tones: &[Tone] = if glass.tone == ToneChoice::Auto {
        &[desk, other]
    } else {
        &[desk]
    };
    if let Some(tone) = tones
        .iter()
        .find(|tone| reads(fill_of(fills, **tone), **tone, cells, texts))
    {
        return bare(*tone);
    }
    let guarded = tones.iter().map(|tone| {
        let enough = (least_guard(*tone)..100)
            .step_by(STEP)
            .find(|percent| reads(guard_at(*tone, *percent), *tone, cells, texts));
        // All of it is the page's own colour, where every text reads.
        (enough.unwrap_or(100), *tone)
    });
    // The desk's tone comes first, so the other needs less to be taken.
    let (percent, tone) = guarded
        .min_by_key(|(percent, _)| *percent)
        .unwrap_or((100, desk));
    TextLook {
        tone,
        guard: Some(percent),
    }
}

fn fill_of(fills: Fills, tone: Tone) -> [u8; 4] {
    match tone {
        Tone::Light => fills.light,
        Tone::Dark => fills.dark,
    }
}

/// glass/guard's own share, in percent: Light 62, Dark 55.
fn least_guard(tone: Tone) -> u8 {
    let alpha = u16::from(fill_of(Fills::GUARD, tone)[3]);
    u8::try_from((alpha * 100 + 127) / 255).unwrap_or(100)
}

/// `percent` of glass/guard's colour, as the pages draw it.
fn guard_at(tone: Tone, percent: u8) -> [u8; 4] {
    let [red, green, blue, _] = match tone {
        Tone::Light => GLASS_GUARD_LIGHT,
        Tone::Dark => GLASS_GUARD_DARK,
    };
    let alpha = u8::try_from(u16::from(percent) * 255 / 100).unwrap_or(u8::MAX);
    [red, green, blue, alpha]
}

/// Whether every text can be read over every cell through `fill`.
fn reads(fill: [u8; 4], tone: Tone, cells: &[[u8; 3]], texts: &[Text]) -> bool {
    cells.iter().all(|cell| {
        let glass = over(fill, cell.map(f64::from));
        texts.iter().all(|text| {
            let pair = match tone {
                Tone::Light => text.light,
                Tone::Dark => text.dark,
            };
            contrast(pair, glass) >= TEXT_CONTRAST
        })
    })
}

/// The WCAG contrast of a text on `glass`, in the 8 bits a page is drawn in.
fn contrast(pair: Pair, glass: [f64; 3]) -> f64 {
    let ground = over(pair.ground, glass);
    let (one, two) = (luminance(over(pair.ink, ground)), luminance(ground));
    (one.max(two) + 0.05) / (one.min(two) + 0.05)
}

/// `top` over an opaque `under`, blended in sRGB as the web view does.
fn over(top: [u8; 4], under: [f64; 3]) -> [f64; 3] {
    let alpha = f64::from(top[3]) / 255.0;
    [0, 1, 2].map(|at| f64::from(top[at]) * alpha + under[at] * (1.0 - alpha))
}

/// What each of 8 bits is in linear light: a look asks for thousands.
static LINEAR: LazyLock<[f64; 256]> = LazyLock::new(|| {
    let mut linear = [0.0; 256];
    for (value, slot) in (0..=u8::MAX).zip(&mut linear) {
        *slot = crate::tone::to_linear(value);
    }
    linear
});

fn luminance(colour: [f64; 3]) -> f64 {
    // Mixed from 8 bits, so within them.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let [red, green, blue] = colour.map(|c| LINEAR[usize::from(c.round() as u8)]);
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

/// The size of a cell, in DIP: as for a popup, about the reach of a blur.
const CELL_DIP: f64 = 16.0;
/// How far within a surface's edge no text stands, in DIP.
const EDGE_DIP: f64 = 8.0;

/// The wallpaper on one monitor, in cells of 16 DIP.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    grid: Grid,
    monitor: Rect,
    scale: f64,
}

impl Ground {
    #[must_use]
    pub fn new(
        picture: Option<super::Small<'_>>,
        placement: &crate::tone::Placement,
        background: [u8; 3],
        scale: f64,
    ) -> Self {
        Self {
            grid: Grid::drawn(picture, placement, background, CELL_DIP * scale.max(0.5)),
            monitor: placement.monitor,
            scale,
        }
    }

    /// The colours behind `area` (physical pixels), each once.
    #[must_use]
    pub fn behind(&self, area: Rect) -> Vec<[u8; 3]> {
        let edge = super::whole(EDGE_DIP * self.scale);
        let within = Rect {
            left: area.left + edge,
            top: area.top + edge,
            right: area.right - edge,
            bottom: area.bottom - edge,
        };
        let mut cells: Vec<_> = self.grid.under(self.monitor, within).collect();
        cells.sort_unstable();
        cells.dedup();
        cells
    }
}

/// What every look is worked out from beside the surface itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Desk {
    pub glass: GlassSettings,
    pub tone: Tone,
    /// Everything is solid, whatever the user's glass is.
    pub solid: bool,
    /// `None` where the wallpaper can't be read.
    pub ground: Option<Ground>,
    pub scene: &'static str,
}

impl Desk {
    /// The look of `surface` on this desk.
    #[must_use]
    pub fn look(&self, surface: &Surface) -> TextLook {
        if self.solid {
            return TextLook {
                tone: self.tone,
                guard: None,
            };
        }
        let cells = self.ground.as_ref().map(|at| at.behind(surface.area));
        let texts = surface.shows.texts(self.scene);
        text_look(self.glass, self.tone, &cells.unwrap_or_default(), &texts)
    }
}

/// The looks the surfaces have, so each is worked out once: again only when
/// the desk changed ([`Self::forget`]) or the surface did.
#[derive(Debug, Default)]
pub struct Looks(Vec<(Surface, TextLook)>);

impl Looks {
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    pub fn forget(&mut self) {
        self.0.clear();
    }

    /// The look of each of `surfaces`, and only theirs are kept.
    pub fn of(
        &mut self,
        surfaces: Vec<Surface>,
        look: impl Fn(&Surface) -> TextLook,
    ) -> Vec<TextLook> {
        self.0 = surfaces
            .into_iter()
            .map(|surface| {
                let known = self.0.iter().find(|(known, _)| *known == surface);
                let look = known.map_or_else(|| look(&surface), |(_, look)| *look);
                (surface, look)
            })
            .collect();
        self.0.iter().map(|(_, look)| *look).collect()
    }
}

#[cfg(test)]
mod tests;
