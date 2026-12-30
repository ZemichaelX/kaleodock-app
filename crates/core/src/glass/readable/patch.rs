//! What stands right behind each of the dock's texts where something lies
//! behind the dock (KD-479): a soft patch in the colour the bar shows at that
//! place, so what is behind is covered and the patch itself isn't seen.
//!
//! - A text over a window has one. The window may be scrolled to other words
//!   at any time, and Windows doesn't say so: the patches don't go by its
//!   words, only by its being there. One beside every window, over the bare
//!   desktop, has none for it (KD-563).
//! - On the bare desktop only a text that lies on an icon has one: the whole
//!   of it over the icon's name, and over its picture a share of it, only
//!   where the text would be too faint without.
//! - In a tone the user picked against the wallpaper Clear stays clear, and
//!   a text can be too faint on the bare glass alone (KD-484), and on Auto
//!   where a wallpaper is light and dark at once. Then that one
//!   text has as much of glass/guard's colour behind it as it needs, and one
//!   that reads has none ([`right_behind`], the same rule for the dock, the
//!   widgets and the Island). That one can be seen, so it isn't soft: it is
//!   drawn as a tile, and all of the dock's have the strength of the one that
//!   needs most, so that they stay one look.
//!
//! Boxes and a picture in, patches out; the page draws them
//! (`src/dock/patches.ts`).

use super::super::beside::{LETTERS, plain};
use super::super::names::{Behind as Icon, Placed, behind_each};
use super::super::{GlassSettings, GlassStyle};
use super::{
    Behind, Desk, GLYPH_CONTRAST, Ground, Pair, Place, Shows, Surface, Text, TextLook, UNREAD,
    What, contrast, fill_of, guard_at, in_scene, looks_in, luminance, of, over, reads_at,
};
use crate::appbar::{Rect, to_px};
use crate::tokens::{INK_DARK, INK_LIGHT};
use crate::tone::{TEXT_CONTRAST, Tone};

/// In so many steps along the dock a patch follows the colour of the bar.
pub const STEPS: usize = 5;
/// How much of a patch there is over an icon's picture, in percent. That one
/// has no words to hide and only has to leave the text its contrast: signs
/// keep 3:1 and texts 4.5:1 on any picture, and it stays one picture.
pub const OVER_PICTURE: u8 = 60;
/// The contrast a text has on a whole patch. More than it needs: the patch
/// is soft, and thinner at its rim.
const ON_PATCH: f64 = 6.0;
/// A patch that reaches past its text ends this far from the bar's own edge,
/// in DIP, just inside its line, and this far beyond the name it covers, as
/// its rim is soft. The bar's shape cuts what goes past it.
const RIM: f64 = 1.5;
const SOFT: f64 = 3.0;
/// How far it reaches at most towards the next text on a side dock, in DIP.
const BETWEEN: f64 = 5.0;

/// Thin strokes come out fainter on the screen than their ink is: so much
/// more contrast a text or a sign has to have on bare glass, worked out, to
/// have what it needs when it is measured there; and the fewer pixels a
/// stroke has, the more. Measured with a DIP of the design at 1.25, 1, 0.97
/// and 0.77 pixels.
pub(super) const FAINTER: f64 = 1.15;
const THIN_BELOW: f64 = 1.1;
const THINNER: f64 = 1.35;
/// A dark letter's edges come out fainter still, on a tile of the dock: so
/// much more there. The right end has one strength, so it goes by its weakest
/// text, the language's second line (KD-533).
const FAINTER_IN_LIGHT: f64 = 1.15;

/// [`FAINTER`] where a DIP of the design is `drawn` in so many pixels: the
/// display's scale, and in the dock its size as well.
pub(super) fn fainter(drawn: f64) -> f64 {
    FAINTER * thinner(drawn)
}

/// What a stroke loses to having few pixels.
fn thinner(drawn: f64) -> f64 {
    1.0 + (THIN_BELOW - drawn).max(0.0) * THINNER
}

/// In a tone the user picked against the wallpaper the letters of a widget and
/// of the Island stand on a panel, and there Windows leaves less of them: of
/// the lowest texts in 240 pictures of all widgets 0.82 of a light one's at a
/// tenth, and 0.79 of a dark one's (KD-484). So 5.5 to 1 is worked out in Dark
/// and 5.8 in Light. Only there: on Auto the glass and what lies behind a
/// text stay as thin as they were.
pub(super) fn fainter_picked(tone: Tone, drawn: f64) -> f64 {
    thinner(drawn)
        * match tone {
            Tone::Light => 1.29,
            Tone::Dark => 1.23,
        }
}

/// How much more than [`fainter_picked`] a plain word is asked for in Frost,
/// where it keeps its own ink. Of a dark one's contrast 0.72 is left on the
/// screen: 'of 25 min' had 4.3 on what was worked out as 6.0 (KD-582).
pub(super) fn fainter_in_frost(tone: Tone) -> f64 {
    match tone {
        Tone::Light => 1.1,
        Tone::Dark => 1.0,
    }
}

/// The same for one on wells of its own, which can't have all of that.
pub(super) fn fainter_on_wells(tone: Tone) -> f64 {
    match tone {
        Tone::Light => 1.24,
        Tone::Dark => 1.15,
    }
}

/// How deep the M dock is, in DIP: the size its texts are designed at.
pub(super) const M_DEEP: f64 = 62.0;

/// Beyond these percentiles of what a picture shows behind a text it is a
/// speck.
const ENDS: [usize; 2] = [5, 95];

/// What one of the dock's texts is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Start: a picture itself, so another one behind it takes nothing from
    /// it. Words do.
    Start,
    /// A sign alone, in the full ink.
    Sign,
    /// Of the dock's own: the clock, the language.
    Own,
    /// A widget's, which may have fainter lines.
    Widget,
}

/// What has to read, for [`right_behind`].
#[derive(Clone, Copy, Debug)]
pub enum Asks<'a> {
    /// A sign in the full ink, at 3:1.
    Sign,
    /// Texts, at 4.5:1.
    Texts(&'a [Text]),
}

impl Asks<'_> {
    /// Whether it reads on the glass `on`, in the full ink or in its own. A
    /// text that has a colour of its own under it and doesn't gain from more
    /// glass is left out.
    fn reads(self, tone: Tone, on: [f64; 3], what: What, fainter: f64) -> bool {
        match self {
            Self::Sign => ink_on(tone, on) >= GLYPH_CONTRAST * fainter,
            Self::Texts(texts) => {
                let needs = TEXT_CONTRAST * fainter;
                let clear = [0; 4];
                texts
                    .iter()
                    .map(std::slice::from_ref)
                    .filter(|text| {
                        let best = full(tone).map(byte);
                        reads_at(clear, tone, best, text, What::InFullInk, needs)
                    })
                    .all(|text| reads_at(clear, tone, on.map(byte), text, what, needs))
            }
        }
    }
}

/// How much of glass/guard's colour one text or sign needs right behind it
/// on a surface in `look`, in percent; `None` where it reads as it is, on
/// every colour in `seen` that is there behind the glass. On Auto too: a
/// wallpaper that is light and dark at once leaves some of its texts on the
/// wrong half. The shade around the letters isn't counted: measured on the
/// screen it is a quarter of what it was asked for at most, and it goes where
/// this is.
/// `drawn`: how many pixels a DIP of the design has there.
#[must_use]
pub fn right_behind(
    glass: GlassSettings,
    look: TextLook,
    seen: &[[u8; 3]],
    asks: Asks<'_>,
    drawn: f64,
) -> Option<u8> {
    if glass.style == GlassStyle::Solid {
        return None;
    }
    let seen = if seen.is_empty() { &UNREAD } else { seen };
    let fill = fill_in(glass.style, look);
    let fainter = match look.tone {
        Tone::Light => fainter(drawn) * FAINTER_IN_LIGHT,
        Tone::Dark => fainter(drawn),
    };
    let reads = |percent: u8, what: What| {
        seen.iter().all(|seen| {
            let bar = over(fill, seen.map(f64::from));
            asks.reads(
                look.tone,
                over(guard_at(look.tone, percent), bar),
                what,
                fainter,
            )
        })
    };
    let as_it_is = if look.help > 0 {
        What::InFullInk
    } else {
        What::Texts
    };
    if reads(0, as_it_is) {
        return None;
    }
    Some(
        (1..100)
            .find(|percent| reads(*percent, What::InFullInk))
            .unwrap_or(100),
    )
}

/// What the glass is in `look`, over what lies behind it.
pub(super) fn fill_in(style: GlassStyle, look: TextLook) -> [u8; 4] {
    look.guard.map_or_else(
        || fill_of(style.fills(), look.tone),
        |guard| guard_at(look.tone, guard),
    )
}

/// What stands behind one of the dock's texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patch {
    /// How much of it there is, in percent.
    pub strength: u8,
    /// Its colours along the dock.
    pub colours: [[u8; 3]; STEPS],
    /// How far it reaches past the text, up and down, in physical pixels: a
    /// line of a name isn't cut through its letters.
    pub up: i32,
    pub down: i32,
    /// The text is too faint on the bar's own glass: it stands on a tile, as
    /// the dock's others, that has so much more of glass/guard's colour, in
    /// percent. It is seen. What `strength` says lies under it.
    pub tile: Option<u8>,
}

impl Patch {
    /// Nothing lies behind: a tile and nothing under it.
    pub(super) fn only_a_tile(tile: u8, tone: Tone) -> Self {
        Self {
            strength: 0,
            colours: [full(tone).map(byte); STEPS],
            up: 0,
            down: 0,
            tile: Some(tile),
        }
    }
}

/// What is behind the dock, for its patches.
#[derive(Clone, Copy, Debug)]
pub struct Under<'a> {
    pub behind: &'a Behind,
    /// Where the other windows are, that lie under the one `behind` tells of
    /// and may show beside it.
    pub windows: &'a [Rect],
    /// The window there as it was read last, where it has scrolled since.
    pub now: Option<&'a Ground>,
    /// Frost has its picture of the wallpaper.
    pub pictured: bool,
    /// The desktop's icons; `None` where Windows never said where they are.
    pub icons: Option<&'a [Placed]>,
    /// The bare desktop as the screen showed it at the dock's place, with
    /// its icons' pictures, where it was read since they last changed.
    pub desktop: Option<&'a Ground>,
}

impl Desk {
    /// The patch behind each of `texts` (physical pixels) of the dock
    /// `surface` as it stands in `look`; `side`: at the left or the right of
    /// the screen.
    #[must_use]
    pub fn dock_patches(
        &self,
        surface: &Surface,
        look: TextLook,
        under: &Under<'_>,
        (side, scale): (bool, f64),
        texts: &[(Rect, Kind)],
    ) -> Vec<Option<Patch>> {
        if !self.shows_through(under.pictured) || !matches!(surface.shows, Shows::Dock(..)) {
            return vec![None; texts.len()];
        }
        let window = under.behind.is_window(surface.area);
        let over_one = |text: Rect| {
            let first = under.behind.under().map(|(_, frame)| frame);
            let mut frames = first.iter().chain(under.windows);
            window && frames.any(|frame| frame.intersection(&text).is_some())
        };
        let boxes: Vec<_> = texts.iter().map(|(text, _)| *text).collect();
        let icons = behind_each(under.icons, &boxes);
        let read = self
            .behind_dock(under.behind, surface.area, under.pictured)
            .ground;
        let ground = under.now.filter(|_| window).or(read.as_ref());
        let fill = fill_in(self.glass.style, look);
        // What a tile is made of (src/tray/Tray.css).
        let tile_glass = fill_of(self.glass.style.fills(), look.tone);
        let mut patches: Vec<_> = icons
            .into_iter()
            .zip(texts)
            .map(|(icon, (text, kind))| {
                // Its words may be right behind it.
                let window = over_one(*text);
                let icon = if window {
                    Some(Icon::Name)
                } else {
                    icon.filter(|icon| {
                        *icon == Icon::Name
                            || !self.reads_on_picture(surface, look, under, *text, *kind)
                    })
                };
                let tile = if window {
                    None
                } else {
                    self.tile_behind(surface, look, *text, *kind)
                };
                let Some(icon) = icon else {
                    return tile.map(|tile| Patch::only_a_tile(tile, look.tone));
                };
                // The text's own tile lies over the patch, and gives it what
                // it needs there.
                let tiled = |colour: [f64; 3]| {
                    tile.map_or(colour, |tile| {
                        over(guard_at(look.tone, tile), over(tile_glass, colour))
                    })
                };
                let needs = match (tile, kind) {
                    // No letters: the bar's own colour, that nobody sees.
                    (_, Kind::Start) => 0.0,
                    (None, _) => ON_PATCH,
                    (Some(_), Kind::Sign) => GLYPH_CONTRAST,
                    (Some(_), _) => TEXT_CONTRAST,
                };
                let reads = |colour: [u8; 3]| match icon {
                    Icon::Name => ink_on(look.tone, tiled(colour.map(f64::from))) >= needs,
                    // Over the darkest and the brightest there is.
                    Icon::Picture => [0.0, 255.0].into_iter().all(|picture| {
                        let bar = over(fill, [picture; 3]);
                        let patched = over(shaded(colour, OVER_PICTURE), bar);
                        ink_on(look.tone, tiled(patched)) >= TEXT_CONTRAST
                    }),
                };
                let colours = steps(*text, side).map(|step| {
                    let ground = ground.and_then(|ground| ground.plain_in(step, side));
                    let bar = ground.map_or_else(
                        || full(look.tone),
                        |ground| over(fill, ground.map(f64::from)),
                    );
                    toned(bar, look.tone, reads)
                });
                let (up, down) = match under.icons {
                    Some(icons) if !window && icon == Icon::Name => {
                        reach(icons, *text, surface.area, side, scale)
                    }
                    _ => (0, 0),
                };
                Some(Patch {
                    strength: match icon {
                        Icon::Name => 100,
                        Icon::Picture => OVER_PICTURE,
                    },
                    colours,
                    up,
                    down,
                    tile,
                })
            })
            .collect();
        // One look: all have what the one needs that needs most.
        let most = patches
            .iter()
            .flatten()
            .filter_map(|patch| patch.tile)
            .max();
        for patch in patches.iter_mut().flatten() {
            patch.tile = patch.tile.and(most);
        }
        patches
    }

    /// How much denser than the bar's a tile of the dock's own has to be for
    /// a text of `kind` at `text`, the wallpaper alone behind it; `None`
    /// where the text reads as it is.
    fn tile_behind(&self, surface: &Surface, look: TextLook, text: Rect, kind: Kind) -> Option<u8> {
        let ground = self.ground.as_ref();
        let bare = ground.map_or_else(|| UNREAD.to_vec(), |ground| ground.ends_in(text));
        self.tile_on(surface, look, kind, &bare)
    }

    /// The same with the colours in `bare` behind the bar at the text.
    pub(super) fn tile_on(
        &self,
        surface: &Surface,
        look: TextLook,
        kind: Kind,
        bare: &[[u8; 3]],
    ) -> Option<u8> {
        // Its own glass is in the bar's colour, so it counts the same below
        // the bar.
        let glass = fill_of(self.glass.style.fills(), look.tone);
        let tiled: Vec<_> = bare
            .iter()
            .map(|seen| over(glass, seen.map(f64::from)).map(byte))
            .collect();
        let (wide, high) = (surface.area.width(), surface.area.height());
        let drawn = f64::from(wide.min(high)) / M_DEEP;
        self.asks_of(surface, kind, |asks| {
            let behind = |seen: &[[u8; 3]]| right_behind(self.glass, look, seen, asks, drawn);
            // A widget has its tile anyway, the others only get it where they
            // don't read on the bar.
            if kind != Kind::Widget {
                behind(bare)?;
                return Some(behind(&tiled).unwrap_or(0));
            }
            behind(&tiled)
        })
        .flatten()
    }

    /// What has to read on the dock where one of `kind` stands, given to
    /// `then`; `None` for a picture, which reads on anything.
    pub(super) fn asks_of<T>(
        &self,
        surface: &Surface,
        kind: Kind,
        then: impl FnOnce(Asks<'_>) -> T,
    ) -> Option<T> {
        let texts = self.texts_of(surface, kind);
        match kind {
            Kind::Start => None,
            Kind::Sign => Some(then(Asks::Sign)),
            Kind::Own | Kind::Widget => Some(then(Asks::Texts(&texts))),
        }
    }

    /// The texts one of `kind` may have on it.
    fn texts_of(&self, surface: &Surface, kind: Kind) -> Vec<Text> {
        match kind {
            Kind::Start | Kind::Sign => Vec::new(),
            Kind::Own => in_scene(self.scene, of(None, Place::Dock)),
            Kind::Widget => surface.shows.texts(self.scene),
        }
    }

    /// Whether a text of the dock reads as it is over the icons' pictures
    /// behind it: all of it, at what a text needs, a sign at what a sign
    /// needs, the shade around it not counted. `false` where nobody knows what
    /// the pictures show.
    fn reads_on_picture(
        &self,
        surface: &Surface,
        look: TextLook,
        under: &Under<'_>,
        text: Rect,
        kind: Kind,
    ) -> bool {
        if kind == Kind::Start {
            return true;
        }
        let Some(desktop) = under
            .desktop
            .filter(|desktop| desktop.covers() == surface.area)
        else {
            return false;
        };
        let texts = self.texts_of(surface, kind);
        let what = if look.help > 0 {
            What::InFullInk
        } else {
            What::Texts
        };
        let fill = fill_in(self.glass.style, look);
        let reads = |seen: [u8; 3]| {
            let on = over(fill, seen.map(f64::from));
            let least = if kind == Kind::Sign {
                GLYPH_CONTRAST
            } else {
                TEXT_CONTRAST
            };
            ink_on(look.tone, on) >= least
                && reads_at([0; 4], look.tone, on.map(byte), &texts, what, TEXT_CONTRAST)
        };
        under
            .icons
            .into_iter()
            .flatten()
            .filter_map(|icon| {
                icon.picture
                    .intersection(&text)?
                    .intersection(&surface.area)
            })
            .all(|picture| {
                let ends = desktop.ends_in(picture);
                !ends.is_empty() && ends.into_iter().all(reads)
            })
    }
}

impl Behind {
    /// Whether a window is behind the dock at `area`.
    pub(super) fn is_window(&self, area: Rect) -> bool {
        match self {
            Self::Wallpaper | Self::Seen(_, None) | Self::Clear(_) => false,
            Self::Seen(ground, Some(_)) => ground.covers() == area,
            Self::Unread(_) => true,
        }
    }
}

impl Ground {
    /// Every look at it in `area`, the darkest first.
    pub(super) fn all_in(&self, area: Rect) -> Vec<[u8; 3]> {
        let Some(area) = area.intersection(&self.monitor) else {
            return Vec::new();
        };
        let grid = self.fine.as_deref().unwrap_or(&self.grid);
        let on = self.monitor;
        let across = looks_in(area.left, area.right, on.left, on.right, grid.width);
        let down = looks_in(area.top, area.bottom, on.top, on.bottom, grid.height);
        let mut looks: Vec<[u8; 3]> = down
            .flat_map(|y| across.clone().map(move |x| y * grid.width + x))
            .filter_map(|at| grid.rgb.get(usize::try_from(at).ok()?).copied())
            .collect();
        looks.sort_by_cached_key(|look| luminance(look.map(f64::from)).to_bits());
        looks
    }

    /// The darkest and the brightest of it in `area`, but for specks.
    fn ends_in(&self, area: Rect) -> Vec<[u8; 3]> {
        let looks = self.all_in(area);
        let last = looks.len().saturating_sub(1);
        ENDS.into_iter()
            .filter_map(|percent| looks.get((last * percent + 50) / 100).copied())
            .collect()
    }

    /// Its colour in `area` of a dock on its `side` as a plain one. Of the
    /// wallpaper the average; of what was read off the screen the paper there
    /// and not its letters, looked for in a wider place, as one letter can
    /// fill a narrow one. Red, green and blue each for itself, as Windows
    /// draws a letter's edges in colour (KD-520).
    fn plain_in(&self, area: Rect, side: bool) -> Option<[u8; 3]> {
        if let Some(bare) = &self.bare {
            return bare.plain_in(area, side);
        }
        let near = to_px(LETTERS, self.scale);
        if let Some(paper) = &self.paper {
            let (from, to) = if side {
                (area.top - self.monitor.top, area.bottom - self.monitor.top)
            } else {
                (
                    area.left - self.monitor.left,
                    area.right - self.monitor.left,
                )
            };
            let at = |along: i32| usize::try_from(along).unwrap_or(0).min(paper.len());
            return plain(paper.get(at(from)..at(to))?.iter().copied());
        }
        if self.seen {
            let wide = if side {
                Rect {
                    top: area.top - near,
                    bottom: area.bottom + near,
                    ..area
                }
            } else {
                Rect {
                    left: area.left - near,
                    right: area.right + near,
                    ..area
                }
            };
            return plain(self.all_in(wide).into_iter());
        }
        let looks = self.all_in(area);
        let count = u32::try_from(looks.len()).ok().filter(|count| *count > 0)?;
        let sum = looks.iter().fold([0_u32; 3], |sum, look| {
            [0, 1, 2].map(|at| sum[at] + u32::from(look[at]))
        });
        Some(sum.map(|sum| u8::try_from((sum + count / 2) / count).unwrap_or(u8::MAX)))
    }
}

/// `text` in [`STEPS`] along the dock, which is `down` the screen on a side.
pub(super) fn steps(text: Rect, down: bool) -> [Rect; STEPS] {
    std::array::from_fn(|step| {
        let at = |from: i32, to: i32, step: usize| {
            let part = |of: usize| i32::try_from(of).unwrap_or(1);
            from + (to - from) * part(step) / part(STEPS)
        };
        if down {
            Rect {
                top: at(text.top, text.bottom, step),
                bottom: at(text.top, text.bottom, step + 1),
                ..text
            }
        } else {
            Rect {
                left: at(text.left, text.right, step),
                right: at(text.left, text.right, step + 1),
                ..text
            }
        }
    })
}

/// The contrast of the tone's full ink on `colour`: a text on a patch is in
/// that one (src/styles/legible.css).
pub(super) fn ink_on(tone: Tone, colour: [f64; 3]) -> f64 {
    let ink = match tone {
        Tone::Light => INK_LIGHT,
        Tone::Dark => INK_DARK,
    };
    let pair = Pair {
        ink,
        ground: [0; 4],
    };
    contrast(pair, colour)
}

/// `percent` of `colour`.
pub(super) fn shaded(colour: [u8; 3], percent: u8) -> [u8; 4] {
    let [red, green, blue] = colour;
    let alpha = u8::try_from(u16::from(percent) * 255 / 100).unwrap_or(u8::MAX);
    [red, green, blue, alpha]
}

/// glass/guard's colour, all of it.
pub(super) fn full(tone: Tone) -> [f64; 3] {
    let [red, green, blue, _] = guard_at(tone, 100);
    [red, green, blue].map(f64::from)
}

/// `bar`, or as much nearer to glass/guard's colour as its text needs.
pub(super) fn toned(bar: [f64; 3], tone: Tone, reads: impl Fn([u8; 3]) -> bool) -> [u8; 3] {
    let to = full(tone);
    let mixed = |share: u8| {
        let share = f64::from(share) / 20.0;
        [0, 1, 2].map(|at: usize| byte(bar[at] + (to[at] - bar[at]) * share))
    };
    (0..20)
        .map(mixed)
        .find(|colour| reads(*colour))
        .unwrap_or_else(|| mixed(20))
}

pub(super) fn byte(value: f64) -> u8 {
    // Within a byte by the clamp.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = value.round().clamp(0.0, 255.0) as u8;
    byte
}

/// How far the patch behind `text` reaches up and down over the names it
/// lies on, within the bar.
fn reach(icons: &[Placed], text: Rect, bar: Rect, side: bool, scale: f64) -> (i32, i32) {
    let (rim, soft) = (to_px(RIM, scale), to_px(SOFT, scale));
    let most = if side {
        to_px(BETWEEN, scale)
    } else {
        i32::MAX
    };
    let names = icons
        .iter()
        .map(|icon| icon.name)
        .filter(|name| name.intersection(&text).is_some());
    names.fold((0, 0), |(up, down), name| {
        let above = text.top - (name.top - soft).max(bar.top + rim);
        let below = (name.bottom + soft).min(bar.bottom - rim) - text.bottom;
        (up.max(above.min(most)), down.max(below.min(most)))
    })
}
