//! Whether a surface over the wallpaper can be read where it is: the dock
//! along its own length, and each widget over its own patch.
//!
//! The desk has one tone, the wallpaper's behind the dock (or the user's). A
//! widget keeps it wherever its own texts can be read in it. Where they
//! can't, Auto gives it the other tone if they can be read in that one, and
//! only where neither does its glass grow thicker, as little as it takes.
//! What its texts are is `texts.rs`, taken from the widgets as they are
//! drawn, so the faintest one decides and not only the main ink.
//!
//! That is judged by the wallpaper's average colour, a patch at a time. Fine
//! stripes (blinds, a city's windows, big letters) average out to a grey the
//! text reads on, and are still there behind it: Clear and Prism don't blur.
//! So each line is then judged by the darkest and the lightest it stands on,
//! and only where one can't be read there does the look change again.

use std::ops::Range;
use std::sync::{Arc, LazyLock};

use super::texts::{GRAIN, SCENES, TEXTS, lines, of, of_popup};
use super::{Fills, GlassSettings, GlassStyle, Grid, Small, ToneChoice, whole};
use crate::appbar::Rect;
use crate::tokens::{GLASS_GUARD_DARK, GLASS_GUARD_LIGHT};
use crate::tone::{Fit, Linear, Placement, TEXT_CONTRAST, Tone, pick_patch_on, shown_at};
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
        in_scene(scene, &self.nths())
    }
}

fn in_scene(scene: &str, nths: &[usize]) -> Vec<Text> {
    let known = SCENES.iter().position(|name| *name == scene);
    let scenes = known.map_or(0..SCENES.len(), |nth| nth..nth + 1);
    TEXTS[scenes]
        .iter()
        .flat_map(|texts| nths.iter().map(|nth| texts[*nth]))
        .collect()
}

/// The dock's thickness at M, and how much of its end the tray's tiles take
/// there at most, in DIP: without a widget no other text is on the glass.
const DOCK_M_DIP: i32 = 62;
const TRAY_DIP: i32 = 420;

impl Surface {
    /// Which text stands where: a line's texts, and its box on the screen.
    fn lines(&self, scale: f64) -> Vec<(Vec<usize>, Rect)> {
        let area = self.area;
        let known = match &self.shows {
            Shows::Widget(kind, size) => lines(*kind, (*size).into()),
            Shows::Dock(kinds) => {
                let within = inset(area, scale);
                let tray = area.height() * TRAY_DIP / DOCK_M_DIP;
                let left = if kinds.is_empty() && area.width() > area.height() {
                    within.left.max(area.right - tray)
                } else {
                    within.left
                };
                return vec![(self.shows.nths(), Rect { left, ..within })];
            }
        };
        // Never drawn yet: any of its texts could be anywhere.
        let Some(known) = known else {
            return vec![(self.shows.nths(), inset(area, scale))];
        };
        let at = |from: i32, grains: u8| from + whole(f64::from(grains) * GRAIN * scale);
        let boxed = known.iter().map(|(nth, [left, top, right, bottom])| {
            let line = Rect {
                left: at(area.left, *left),
                top: at(area.top, *top),
                right: at(area.left, *right).min(area.right),
                bottom: at(area.top, *bottom).min(area.bottom),
            };
            (vec![usize::from(*nth)], line)
        });
        boxed.collect()
    }
}

/// `area` without its edge, where no text stands.
fn inset(area: Rect, scale: f64) -> Rect {
    let edge = whole(EDGE_DIP * scale);
    Rect {
        left: area.left + edge,
        top: area.top + edge,
        right: area.right - edge,
        bottom: area.bottom - edge,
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
    let cells = if cells.is_empty() { &UNREAD } else { cells };
    first_that_reads(glass, desk, |fill, tone| {
        cells.iter().all(|cell| read_on(fill, tone, *cell, texts))
    })
}

/// A popup's look, and the least contrast a text of it has there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupLook {
    pub look: TextLook,
    pub worst: f64,
}

/// The look of the popup `name` (`tone::look_behind`) over `cells`, what of
/// the screen is behind it: in the tone the popups' rule picks first
/// (`tone::pick_patch`), or the one the user asked for. Its faintest text
/// decides, on whatever it stands on. Nothing read: guard, in Windows' own
/// tone.
#[must_use]
pub fn popup_look(
    glass: GlassSettings,
    cells: &[Linear],
    apps_dark: bool,
    name: &str,
    scene: &str,
) -> PopupLook {
    let fills = glass.style.fills();
    let picked = pick_patch_on(fills, cells, apps_dark).tone;
    let tone = glass.tone.asked(apps_dark).unwrap_or(picked);
    let read = !cells.is_empty();
    let glass = GlassSettings {
        tone: if read {
            glass.tone
        } else {
            ToneChoice::Windows
        },
        ..glass
    };
    let cells = if read {
        once(cells.iter().map(Linear::to_rgb))
    } else {
        UNREAD.to_vec()
    };
    let texts = in_scene(scene, of_popup(name));
    let look = text_look(glass, tone, &cells, &texts);
    let fill = look.guard.map_or_else(
        || fill_of(fills, look.tone),
        |percent| guard_at(look.tone, percent),
    );
    let contrasts = cells
        .iter()
        .map(|cell| least_contrast(fill, look.tone, *cell, &texts));
    PopupLook {
        look,
        worst: contrasts.fold(f64::INFINITY, f64::min),
    }
}

/// The first look `reads` says yes to: the style's own fill in the desk's
/// tone, then in the other one, then as little guard as it takes.
fn first_that_reads(
    glass: GlassSettings,
    desk: Tone,
    reads: impl Fn([u8; 4], Tone) -> bool,
) -> TextLook {
    let bare = |tone| TextLook { tone, guard: None };
    if glass.style == GlassStyle::Solid {
        return bare(desk);
    }
    let fills = glass.style.fills();
    let other = Tone::from_dark(!desk.is_dark());
    let tones: &[Tone] = if glass.tone == ToneChoice::Auto {
        &[desk, other]
    } else {
        &[desk]
    };
    if let Some(tone) = tones
        .iter()
        .find(|tone| reads(fill_of(fills, **tone), **tone))
    {
        return bare(*tone);
    }
    let guarded = tones.iter().map(|tone| {
        let enough = (least_guard(*tone)..100)
            .step_by(STEP)
            .find(|percent| reads(guard_at(*tone, *percent), *tone));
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

/// Whether each of `texts` can be read over `cell` through `fill`.
fn read_on(fill: [u8; 4], tone: Tone, cell: [u8; 3], texts: &[Text]) -> bool {
    contrasts(fill, tone, cell, texts).all(|contrast| contrast >= TEXT_CONTRAST)
}

fn least_contrast(fill: [u8; 4], tone: Tone, cell: [u8; 3], texts: &[Text]) -> f64 {
    contrasts(fill, tone, cell, texts).fold(f64::INFINITY, f64::min)
}

fn contrasts(
    fill: [u8; 4],
    tone: Tone,
    cell: [u8; 3],
    texts: &[Text],
) -> impl Iterator<Item = f64> {
    let glass = over(fill, cell.map(f64::from));
    texts.iter().map(move |text| {
        let pair = match tone {
            Tone::Light => text.light,
            Tone::Dark => text.dark,
        };
        contrast(pair, glass)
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

/// The size of the patches a line is judged by, in DIP: about a letter.
const PATCH_DIP: f64 = 8.0;
/// How many times a patch is looked at along each side: every 2 DIP, so a
/// stripe as thick as a letter's own strokes shows.
const LOOKS: u32 = 4;
/// How many of a patch's looks are averaged to its darkest and its lightest:
/// a speck that is smaller than that is not what a letter gets lost in.
const END: usize = 4;

/// How large to read a picture of `size` for [`Ground::new`]'s `fine`, where
/// it is shown as `placement` says on a screen of `scale`: a pixel for each
/// look, and never more than there are.
#[must_use]
pub fn fine_size(placement: &Placement, scale: f64) -> (u32, u32) {
    let shown = shown_at(placement);
    let step = PATCH_DIP * scale.max(0.5) / f64::from(LOOKS);
    let side = |length: f64, full: u32| {
        let looks = u32::try_from(whole((length / step).ceil())).unwrap_or(1);
        looks.clamp(1, full.clamp(1, MOST_FINE))
    };
    (
        side(shown.right - shown.left, placement.width),
        side(shown.bottom - shown.top, placement.height),
    )
}

/// The most looks along a side, and so pixels the picture is read at.
const MOST_FINE: u32 = 2048;

/// The wallpaper on one monitor.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    /// In cells of 16 DIP, each its average colour.
    grid: Grid,
    /// As it is looked at for a line, every 2 DIP: 1.5 MB on a screen of
    /// 1920 by 1080 DIP. `None` where the picture could only be read small.
    fine: Option<Arc<Grid>>,
    monitor: Rect,
    scale: f64,
}

impl Ground {
    /// From the small picture the tone is picked from, and a finer one
    /// ([`fine_size`]). No picture: `background` everywhere.
    #[must_use]
    pub fn new(
        picture: Option<Small<'_>>,
        fine: Option<Small<'_>>,
        placement: &Placement,
        background: [u8; 3],
        scale: f64,
    ) -> Self {
        let step = PATCH_DIP * scale.max(0.5) / f64::from(LOOKS);
        Self {
            grid: Grid::drawn(picture, placement, background, CELL_DIP * scale.max(0.5)),
            fine: fine.map(|fine| Arc::new(looks(fine, placement, background, step))),
            monitor: placement.monitor,
            scale,
        }
    }

    /// The colours behind `area` (physical pixels), each once.
    #[must_use]
    pub fn behind(&self, area: Rect) -> Vec<[u8; 3]> {
        once(self.grid.under(self.monitor, inset(area, self.scale)))
    }

    /// The darkest and the lightest in each patch of `line`, each once. The
    /// patches lie from its own corner, the last ones flush with its end:
    /// all of it counts, and nothing beside it.
    fn ends_behind(&self, line: Rect) -> Option<Vec<[u8; 3]>> {
        let fine = self.fine.as_ref()?;
        let across = patches(looks_in(
            line.left,
            line.right,
            self.monitor.left,
            self.monitor.right,
            fine.width,
        ));
        let down = patches(looks_in(
            line.top,
            line.bottom,
            self.monitor.top,
            self.monitor.bottom,
            fine.height,
        ));
        let mut both = Vec::new();
        for rows in &down {
            for columns in &across {
                let mut seen: Vec<_> = rows
                    .clone()
                    .flat_map(|y| columns.clone().map(move |x| y * fine.width + x))
                    .filter_map(|at| fine.rgb.get(usize::try_from(at).ok()?))
                    .map(|seen| (luminance(seen.map(f64::from)), *seen))
                    .collect();
                seen.sort_unstable_by(|one, two| one.0.total_cmp(&two.0));
                let end = END.min(seen.len());
                both.extend([mean(&seen[..end]), mean(&seen[seen.len() - end..])]);
            }
        }
        Some(once(both.into_iter()))
    }
}

fn once(colours: impl Iterator<Item = [u8; 3]>) -> Vec<[u8; 3]> {
    let mut colours: Vec<_> = colours.collect();
    colours.sort_unstable();
    colours.dedup();
    colours
}

/// Which of the `count` looks along a monitor's side have their middle
/// between `from` and `to`; the nearest one where none has.
fn looks_in(from: i32, to: i32, start: i32, end: i32, count: u32) -> Range<u32> {
    let step = f64::from((end - start).max(1)) / f64::from(count.max(1));
    let first = |edge: i32| {
        let look = whole((f64::from(edge - start) / step - 0.5).ceil());
        u32::try_from(look).unwrap_or(0).min(count)
    };
    let from = first(from).min(count.saturating_sub(1));
    from..first(to).max(from + 1)
}

/// `looks` in patches of [`LOOKS`].
fn patches(looks: Range<u32>) -> Vec<Range<u32>> {
    let last = looks.end.saturating_sub(LOOKS).max(looks.start);
    let step = usize::try_from(LOOKS).unwrap_or(1);
    (looks.start..last)
        .step_by(step)
        .chain([last])
        .map(|from| from..(from + LOOKS).min(looks.end))
        .collect()
}

/// What `placement.monitor` shows every `step` pixels.
fn looks(picture: Small<'_>, placement: &Placement, background: [u8; 3], step: f64) -> Grid {
    let monitor = placement.monitor;
    let across = |length: i32| {
        let looks = whole((f64::from(length) / step).ceil());
        u32::try_from(looks).unwrap_or(1).clamp(1, MOST_FINE)
    };
    let (width, height) = (across(monitor.width()), across(monitor.height()));
    // Where each look along a side falls in the picture, if it does.
    let along = |looks: u32, length: i32, start: i32, from: f64, to: f64, own: u32, size: u32| {
        let at = move |look: u32| {
            let on = f64::from(length) * (f64::from(look) + 0.5) / f64::from(looks);
            let share = if placement.fit == Fit::Tile {
                (on / f64::from(own.max(1))).fract()
            } else {
                (f64::from(start) + on - from) / (to - from)
            };
            let pixel = whole((share * f64::from(size)).floor());
            u32::try_from(pixel).ok().filter(|pixel| *pixel < size)
        };
        (0..looks).map(at).collect::<Vec<_>>()
    };
    let shown = shown_at(placement);
    let (own, size) = (
        (placement.width, placement.height),
        (picture.width, picture.height),
    );
    let across = along(
        width,
        monitor.width(),
        monitor.left,
        shown.left,
        shown.right,
        own.0,
        size.0,
    );
    let down = along(
        height,
        monitor.height(),
        monitor.top,
        shown.top,
        shown.bottom,
        own.1,
        size.1,
    );
    let colour = |x: Option<u32>, y: Option<u32>| {
        let at = usize::try_from((y? * picture.width + x?) * 4).ok()?;
        let pixel = picture.bgra.get(at..at + 3)?;
        Some([pixel[2], pixel[1], pixel[0]])
    };
    let rgb = down
        .iter()
        .flat_map(|y| across.iter().map(|x| colour(*x, *y).unwrap_or(background)))
        .collect();
    Grid { rgb, width, height }
}

fn mean(seen: &[(f64, [u8; 3])]) -> [u8; 3] {
    let count = u32::try_from(seen.len()).unwrap_or(1).max(1);
    [0, 1, 2].map(|at| {
        let sum: u32 = seen.iter().map(|(_, colour)| u32::from(colour[at])).sum();
        u8::try_from((sum + count / 2) / count).unwrap_or(u8::MAX)
    })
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

/// A line's texts, and the darkest and the lightest they stand on.
struct Line {
    texts: Vec<Text>,
    ends: Vec<[u8; 3]>,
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
        let cells = cells.filter(|cells| !cells.is_empty());
        let cells = cells.unwrap_or_else(|| UNREAD.to_vec());
        let texts = surface.shows.texts(self.scene);
        let look = text_look(self.glass, self.tone, &cells, &texts);
        let Some(lines) = self.lines(surface) else {
            return look;
        };
        let reads = |fill, tone| {
            lines.iter().all(|Line { texts, ends }| {
                let mut ends = ends.iter();
                ends.all(|end| read_on(fill, tone, *end, texts))
            })
        };
        let fill = look.guard.map_or_else(
            || fill_of(self.glass.style.fills(), look.tone),
            |percent| guard_at(look.tone, percent),
        );
        if reads(fill, look.tone) {
            return look;
        }
        first_that_reads(self.glass, self.tone, |fill, tone| {
            reads(fill, tone) && cells.iter().all(|cell| read_on(fill, tone, *cell, &texts))
        })
    }

    /// Each line of `surface`. `None` where what is behind them isn't known,
    /// or not what shows: Frost has the wallpaper blurred.
    fn lines(&self, surface: &Surface) -> Option<Vec<Line>> {
        if !matches!(self.glass.style, GlassStyle::Clear | GlassStyle::Prism) {
            return None;
        }
        let ground = self.ground.as_ref()?;
        let lines = surface.lines(ground.scale).into_iter();
        lines
            .map(|(nths, area)| {
                Some(Line {
                    texts: in_scene(self.scene, &nths),
                    ends: ground.ends_behind(area)?,
                })
            })
            .collect()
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
