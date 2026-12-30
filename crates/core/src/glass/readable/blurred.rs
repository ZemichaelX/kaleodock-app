//! The dock over a window with Windows' blur behind its glass (KD-661).
//!
//! Without a blur a window's words stand sharp behind the dock, so there it
//! takes about 70% of glass/guard, and looks like a white or a black bar. A
//! blur takes the words away by itself. What is left behind a text is a soft
//! colour, so the glass stays thin and only has to give the ink its contrast:
//!
//! - On Auto the tone is the one the dock's texts read in with the least
//!   glass. Its icons need none, so what is behind them doesn't count.
//! - The glass has as much of glass/guard's colour as the texts need and no
//!   more than [`Fill::most`], so what is behind it always shows.
//! - A text that needs more still (a tone the user picked against a window,
//!   or a window that is half light and half dark right there) stands on a
//!   tile, as one does on the bare desktop ([`super::right_behind`]).
//!
//! Only where Windows has that blur and nothing has shown it to be black
//! (`crate::glass::blur`): a black one would leave dark ink on black.
//! Everywhere else [`Desk::dock_look`] holds.

use super::patch::{M_DEEP, right_behind, steps};
use super::{Behind, Desk, Ground, Patch, PatchKind, Surface, TextLook};
use crate::appbar::{Rect, to_px};
use crate::glass::{GlassStyle, ToneChoice, desk_look};
use crate::tone::Tone;

/// So far around a place the blur mixes what is there, in DIP: most of it
/// from the near, and next to nothing from past the far.
const NEAR: f64 = 12.0;
const FAR: f64 = 32.0;
/// A text gets its tile only where so much more glass wouldn't do, in percent
/// (none comes and goes as a window is scrolled for next to nothing).
const SLACK: u8 = 8;
/// The steps the glass is tried in, in percent.
const STEP: usize = 2;

/// How much of glass/guard's colour the blurred dock has, in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fill {
    pub(super) least: u8,
    pub(super) most: u8,
}

impl Fill {
    #[must_use]
    pub(super) const fn of(tone: Tone) -> Self {
        match tone {
            Tone::Light => Self {
                least: 24,
                most: 48,
            },
            Tone::Dark => Self {
                least: 20,
                most: 44,
            },
        }
    }
}

/// One of the dock's texts, with the colours the blur leaves behind it.
struct Seen {
    kind: PatchKind,
    colours: Vec<[u8; 3]>,
}

impl Ground {
    /// Its colour in `area` as a blur leaves it: the plain middle of what is
    /// there, as the screen's values are mixed and not their light.
    pub(in crate::glass) fn mixed_as_drawn(&self, area: Rect) -> Option<[u8; 3]> {
        let looks = self.all_in(area);
        let count = u32::try_from(looks.len()).ok().filter(|count| *count > 0)?;
        let sum = looks.iter().fold([0_u32; 3], |sum, look| {
            [0, 1, 2].map(|at| sum[at] + u32::from(look[at]))
        });
        Some(sum.map(|sum| u8::try_from((sum + count / 2) / count).unwrap_or(u8::MAX)))
    }

    /// What the blur leaves behind `text`, along it, a little in and far.
    pub(super) fn blurred_behind(&self, text: Rect, side: bool, scale: f64) -> Vec<[u8; 3]> {
        let grown = |at: Rect, by: f64| {
            let by = to_px(by, scale);
            Rect {
                left: at.left - by,
                top: at.top - by,
                right: at.right + by,
                bottom: at.bottom + by,
            }
        };
        steps(text, side)
            .into_iter()
            .flat_map(|step| [grown(step, NEAR), grown(step, FAR)])
            .filter_map(|area| self.mixed_as_drawn(area))
            .collect()
    }
}

impl Desk {
    /// The look of the dock `surface` over the window `behind` it, with a
    /// real blur between them, where its `texts` are (physical pixels);
    /// `side`: at the left or the right of the screen. `None` where there is
    /// no window, nothing shows through the glass or the window couldn't be
    /// read: then [`Desk::dock_look`] holds, without a blur.
    #[must_use]
    pub fn dock_look_blurred(
        &self,
        behind: &Behind,
        surface: &Surface,
        (side, scale): (bool, f64),
        texts: &[(Rect, PatchKind)],
    ) -> Option<TextLook> {
        let ground = self.blurs_over(behind, surface.area)?;
        let seen = Self::seen_behind(ground, surface, (side, scale), texts);
        let average = desk_look(self.glass, Some(ground.colour_in(surface.area)), false).tone;
        let tones = if self.glass.tone == ToneChoice::Auto {
            vec![average, Tone::from_dark(!average.is_dark())]
        } else {
            vec![self.tone]
        };
        let tried = tones
            .into_iter()
            .map(|tone| self.least_blurred(surface, tone, &seen));
        // The average's tone comes first, so the other one has to need less.
        let (_, look) = tried.min_by_key(|(needs, _)| *needs)?;
        Some(look)
    }

    /// What stands behind the texts of the dock in that `look`: a tile where
    /// one needs more than the glass has, and all with the strength of the
    /// one that needs most. `now`: the window as it was read last.
    #[must_use]
    pub fn dock_tiles_blurred(
        &self,
        behind: &Behind,
        now: Option<&Ground>,
        surface: &Surface,
        look: TextLook,
        (side, scale): (bool, f64),
        texts: &[(Rect, PatchKind)],
    ) -> Vec<Option<Patch>> {
        let Some(ground) = self.blurs_over(behind, surface.area) else {
            return vec![None; texts.len()];
        };
        let seen = Self::seen_behind(now.unwrap_or(ground), surface, (side, scale), texts);
        let tiles: Vec<_> = seen
            .iter()
            .map(|seen| {
                let denser = TextLook {
                    guard: look.guard.map(|guard| guard.saturating_add(SLACK)),
                    ..look
                };
                if seen.kind != PatchKind::Widget && self.reads_blurred(surface, denser, seen) {
                    return None;
                }
                self.tile_on(surface, look, seen.kind, &seen.colours)
            })
            .collect();
        let most = tiles.iter().flatten().max().copied();
        tiles
            .into_iter()
            .map(|tile| {
                tile.and(most)
                    .map(|tile| Patch::only_a_tile(tile, look.tone))
            })
            .collect()
    }

    /// What was read of the window behind the dock at `area`, where a blur
    /// changes what the glass needs.
    fn blurs_over<'a>(&self, behind: &'a Behind, area: Rect) -> Option<&'a Ground> {
        let clear = matches!(self.glass.style, GlassStyle::Clear | GlassStyle::Prism);
        match behind {
            Behind::Seen(ground, Some(_)) if clear && !self.solid && ground.covers() == area => {
                Some(ground)
            }
            _ => None,
        }
    }

    /// Each of `texts` with what is behind it. Before the page has said where
    /// they are, the tray's end stands for them.
    fn seen_behind(
        ground: &Ground,
        surface: &Surface,
        (side, scale): (bool, f64),
        texts: &[(Rect, PatchKind)],
    ) -> Vec<Seen> {
        let colours = |text: Rect| ground.blurred_behind(text, side, scale);
        if texts.is_empty() {
            let lines = surface.lines(scale).into_iter();
            return lines
                .map(|(_, line)| Seen {
                    kind: PatchKind::Own,
                    colours: colours(line),
                })
                .collect();
        }
        texts
            .iter()
            .map(|(text, kind)| Seen {
                kind: *kind,
                colours: colours(*text),
            })
            .collect()
    }

    /// The thinnest glass in `tone` the texts read on, and how hard that is:
    /// so many of them don't read on the most there is, and so much more than
    /// the least it takes.
    fn least_blurred(
        &self,
        surface: &Surface,
        tone: Tone,
        seen: &[Seen],
    ) -> ((usize, u8), TextLook) {
        let fill = Fill::of(tone);
        let look = |percent: u8| TextLook {
            tone,
            guard: Some(percent),
            help: 0,
        };
        let fails = |percent: u8| {
            let on = look(percent);
            seen.iter()
                .filter(|seen| !self.reads_blurred(surface, on, seen))
                .count()
        };
        let tried = (fill.least..=fill.most).step_by(STEP);
        let enough = tried.clone().find(|percent| fails(*percent) == 0);
        if let Some(percent) = enough {
            return ((0, percent - fill.least), look(percent));
        }
        // More glass would only thicken it for texts that need a tile all
        // the same: as much as helps one of them, and no more.
        let best = tried.min_by_key(|percent| fails(*percent));
        let percent = best.unwrap_or(fill.most);
        ((fails(percent), percent - fill.least), look(percent))
    }

    /// A widget has a tile of its own, which gives its texts what they need.
    fn reads_blurred(&self, surface: &Surface, look: TextLook, seen: &Seen) -> bool {
        if seen.kind == PatchKind::Widget {
            return true;
        }
        let (wide, high) = (surface.area.width(), surface.area.height());
        let drawn = f64::from(wide.min(high)) / M_DEEP;
        self.asks_of(surface, seen.kind, |asks| {
            right_behind(self.glass, look, &seen.colours, asks, drawn).is_none()
        })
        .unwrap_or(true)
    }
}
