//! Whether a surface over the wallpaper can be read where it is: the dock
//! along its own length, and each widget over its own patch.
//!
//! The desk has one tone, the wallpaper's behind the dock (or the user's). A
//! widget keeps it wherever its own texts can be read in it. Where they
//! can't, Auto gives it the other tone if they can be read in that one, and
//! only where neither does its glass grow thicker, as little as it takes.
//! The dock's tone is the wallpaper's alone ([`Desk::dock_tone`]): how long
//! its tray is at the moment only says how thick its glass has to be.
//! What its texts are is `texts.rs`, taken from the widgets as they are
//! drawn, so the faintest one decides and not only the main ink.
//!
//! Each line of text is judged by itself, by how bright what it stands on is
//! at screen size: the middle of it must give 4.5:1, and the 5th and the
//! 95th percentile 3:1. So the dark and the light of fine stripes (blinds, a
//! city's windows, big letters) both count on Clear and Prism, which don't
//! blur, and a speck doesn't. A line that has that needs no guard.

use std::ops::Range;
use std::sync::Arc;

use super::made::Made;
use super::names::Placed;
mod named;
mod patch;
mod pill;
pub use named::{Named, Written};
pub use patch::{
    Asks, Kind as PatchKind, OVER_PICTURE, Patch, STEPS, Under as PatchUnder, right_behind,
};
pub use pill::pill_look;

use super::texts::{GRAIN, SCENES, TEXTS, lines, of, of_popup};
use super::{Fills, GlassSettings, GlassStyle, Grid, Small, ToneChoice, whole};
use crate::appbar::Rect;
use crate::tokens::{GLASS_GUARD_DARK, GLASS_GUARD_LIGHT, INK_DARK, INK_LIGHT, LINKS_ON_LIGHT};
use crate::tone::{Fit, Linear, Placement, TEXT_CONTRAST, Tone, pick_patch_on, shown_at};
use crate::widgets::{WidgetKind, WidgetSize};

/// A text's colour and what is painted between it and the glass, as RGBA.
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub ink: [u8; 4],
    pub ground: [u8; 4],
}

impl Pair {
    /// Whether it stands on a colour of its own, whatever the glass is.
    fn has_ground(self) -> bool {
        self.ground[3] >= 128
    }

    /// Whether its ink on Light is fainter than ink/secondary: ink/tertiary,
    /// a link, a state.
    fn is_faint_on_light(self) -> bool {
        luminance(over(self.ink, [0.0; 3])) > 0.03
    }

    /// With the tone's full ink, on wells in the glass's own colour
    /// (src/styles/legible.css). A text on a colour of its own (a chip in
    /// the accent) keeps both.
    fn in_full_ink(self, tone: Tone) -> Self {
        if self.has_ground() {
            return self;
        }
        let ink = match tone {
            Tone::Light => INK_LIGHT,
            Tone::Dark => INK_DARK,
        };
        Self {
            ink,
            ground: [0; 4],
        }
    }
}

/// A text as it is in each tone, or a mark in the accent (a ring, a bar).
#[derive(Clone, Copy, Debug)]
pub struct Text {
    pub light: Pair,
    pub dark: Pair,
    /// A mark: a graphic, read at [`GLYPH_CONTRAST`], not [`TEXT_CONTRAST`]
    /// (WCAG 1.4.11). Without it a card whose texts read got no guard
    /// although its ring didn't (KD-324: 1.87:1 on Light).
    pub mark: bool,
}

impl Text {
    /// In the full ink, with nothing between it and the glass.
    fn is_plain(&self) -> bool {
        let in_ink = self.light.ink == INK_LIGHT && self.dark.ink == INK_DARK;
        in_ink && self.light.ground[3] == 0 && !self.mark
    }

    /// A link of a panel (accent/link) in accent/text, which it is drawn
    /// stronger than in the light tone.
    fn as_accent_text(mut self) -> Option<Self> {
        let of = |(link, text): &([u8; 4], [u8; 4])| (*link == self.light.ink).then_some(*text);
        self.light.ink = LINKS_ON_LIGHT.iter().find_map(of)?;
        Some(self)
    }

    /// How much more than its ink's contrast this text is asked for where a
    /// letter comes out `fainter` than its ink ([`What::fainter`]). Not on a
    /// ground of its own: no glass changes what it has there.
    fn as_drawn(&self, tone: Tone, fainter: f64) -> f64 {
        if self.in_tone(tone).has_ground() {
            1.0
        } else {
            fainter
        }
    }

    /// Not in one of the plain inks: the accent, a warning, a fault.
    fn in_colour(&self, tone: Tone) -> bool {
        let [red, green, blue, _] = self.in_tone(tone).ink;
        red.max(green).max(blue) - red.min(green).min(blue) > 24
    }

    /// The word of a state, in a colour of its own (a fault, a warning, done):
    /// it keeps that in the full ink too. The accent doesn't.
    fn is_state(&self) -> bool {
        let accent = |(link, text): &([u8; 4], [u8; 4])| [*link, *text].contains(&self.light.ink);
        self.in_colour(Tone::Light) && !LINKS_ON_LIGHT.iter().any(accent)
    }

    /// A word in one of the plain inks that isn't the full one, on the glass.
    fn is_quiet(&self, tone: Tone) -> bool {
        let pair = self.in_tone(tone);
        let full = pair.in_full_ink(tone).ink == pair.ink;
        !self.mark && !full && !pair.has_ground() && !self.in_colour(tone)
    }

    fn in_tone(&self, tone: Tone) -> Pair {
        match tone {
            Tone::Light => self.light,
            Tone::Dark => self.dark,
        }
    }

    /// The contrast it needs where a text needs `text`: a mark needs
    /// [`GLYPH_CONTRAST`] everywhere, also where a text may have less.
    fn needs(&self, text: f64) -> f64 {
        if self.mark { GLYPH_CONTRAST } else { text }
    }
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
    /// The help its texts need right behind them where the glass may not
    /// have as much as they take (KD-443), in percent of glass/guard's
    /// colour over what the glass already has; 0 is none, and then its faint
    /// ink stays faint too (src/styles/legible.css). As much has to be there
    /// beside the letters, as the screen shows it (KD-484, scripts/help.mjs).
    pub help: u8,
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
    /// The widgets in it, and how far from its end the tray begins, in
    /// physical pixels; None before its page has said.
    Dock(Vec<WidgetKind>, Option<i32>),
}

impl Shows {
    /// Which of [`TEXTS`] are on it.
    fn nths(&self) -> Vec<usize> {
        let mut nths = match self {
            Self::Widget(kind, size) => of(Some(*kind), (*size).into()).to_vec(),
            Self::Dock(kinds, _) => kinds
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

/// The texts of the popup `name`, and beside them one in the tone's plain
/// ink. A text drawn stronger than that, as a preview's title is, then reads
/// better on the same glass; without it the glass got thinner by as much, and
/// nothing was won (KD-539). A link, drawn stronger than accent/text, has
/// that beside it too.
fn popup_texts(scene: &str, name: &str) -> Vec<Text> {
    let plain = TEXTS[0].iter().copied().filter(Text::is_plain);
    in_scene(scene, of_popup(name))
        .into_iter()
        .flat_map(|text| [Some(text), text.as_accent_text()])
        .flatten()
        .chain(plain)
        .collect()
}

/// The dock's thickness at M, and how much of its end counts as the tray
/// until its page has said where it begins, in DIP. Without a widget no
/// other text is on the glass.
const DOCK_M_DIP: i32 = 62;
const TRAY_DIP: i32 = 420;
/// Where a line's place isn't known (in the dock, on a widget never drawn
/// yet) every box of this size counts as one, in DIP: a tile's width, and a
/// caption's height.
const LINE_DIP: (f64, f64) = (48.0, 16.0);

impl Surface {
    /// Which text stands where: a line's texts, and its box on the screen.
    fn lines(&self, scale: f64) -> Vec<(Vec<usize>, Rect)> {
        let area = self.area;
        let known = match &self.shows {
            Shows::Widget(kind, size) => lines(*kind, (*size).into()),
            Shows::Dock(kinds, tray) => {
                let mut within = inset(area, scale);
                let deep = area.width().min(area.height());
                let tray = tray.unwrap_or(deep * TRAY_DIP / DOCK_M_DIP);
                if !kinds.is_empty() {
                    // A widget's tile can be anywhere before it.
                } else if area.width() > area.height() {
                    within.left = within.left.max(area.right - tray);
                } else {
                    within.top = within.top.max(area.bottom - tray);
                }
                return self.anywhere(within, scale);
            }
        };
        // Never drawn yet: any of its texts could be anywhere.
        let Some(known) = known else {
            return self.anywhere(inset(area, scale), scale);
        };
        let at = |from: i32, grains: u8| from + whole(f64::from(grains) * GRAIN * scale);
        let mut boxed: Vec<_> = known
            .iter()
            .map(|(nth, [left, top, right, bottom])| {
                let line = Rect {
                    left: at(area.left, *left),
                    top: at(area.top, *top),
                    right: at(area.left, *right).min(area.right),
                    bottom: at(area.top, *bottom).min(area.bottom),
                };
                (vec![usize::from(*nth)], line)
            })
            .collect();
        // A face that is all drawing (a clock's hands): that is in the full
        // ink, and has to be made out as a text has.
        if boxed
            .iter()
            .all(|(nths, _)| nths.iter().all(|nth| TEXTS[0][*nth].mark))
        {
            let ink = TEXTS[0].iter().position(Text::is_plain);
            let drawn: Vec<_> = boxed.iter().map(|(_, line)| *line).collect();
            boxed.extend(
                drawn
                    .into_iter()
                    .filter_map(|line| Some((vec![ink?], line))),
            );
        }
        boxed
    }

    /// Where its texts are on the screen: each line of a widget, and the
    /// whole glass of the dock.
    #[must_use]
    pub fn text_boxes(&self) -> Vec<Rect> {
        match &self.shows {
            Shows::Dock(..) => vec![self.area],
            Shows::Widget(_, size) => {
                let scale = f64::from(self.area.width()) / f64::from(size.dip().0);
                self.lines(scale)
                    .into_iter()
                    .map(|(_, line)| line)
                    .collect()
            }
        }
    }

    /// Any of its texts, anywhere in `area`.
    fn anywhere(&self, area: Rect, scale: f64) -> Vec<(Vec<usize>, Rect)> {
        let nths = self.shows.nths();
        let across = parts(area.left, area.right, whole(LINE_DIP.0 * scale));
        let down = parts(area.top, area.bottom, whole(LINE_DIP.1 * scale));
        down.iter()
            .flat_map(|(top, bottom)| {
                across.iter().map(|(left, right)| Rect {
                    left: *left,
                    top: *top,
                    right: *right,
                    bottom: *bottom,
                })
            })
            .map(|line| (nths.clone(), line))
            .collect()
    }
}

/// `from` to `to` in parts of `step`, the last one flush with the end.
fn parts(from: i32, to: i32, step: i32) -> Vec<(i32, i32)> {
    let step = step.max(1);
    let last = (to - step).max(from);
    let mut starts = Vec::new();
    let mut at = from;
    while at < last {
        starts.push(at);
        at += step;
    }
    starts.push(last);
    starts
        .into_iter()
        .map(|start| (start, (start + step).min(to)))
        .collect()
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

/// The most glass a surface in Clear or Prism has on the desktop, in percent
/// of glass/guard's colour: at 30 the wallpaper still comes through it.
pub const DESKTOP_MOST: u8 = 30;
/// The same for the open Island: it may have more, and the desktop is still
/// seen through it.
pub const DESKTOP_OPEN_MOST: u8 = 60;
/// What the wallpaper could be where it can't be read.
const UNREAD: [[u8; 3]; 2] = [[0; 3], [255; 3]];
/// How much thicker the glass gets at a time, in percent.
const STEP: usize = 2;

/// Where a surface is: what is behind it says how thick its glass may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    /// Nothing but the wallpaper and the icons on it. Clear is clear there
    /// (KD-443): at most [`DESKTOP_MOST`], in small steps, for texts alone.
    Desktop,
    /// The open Island there: at most [`DESKTOP_OPEN_MOST`], in small steps.
    Opened,
    /// Windows, or a popup's own mixed patch: what reads there.
    Anything,
}

impl On {
    /// Frost has a look of its own everywhere.
    fn of(glass: GlassSettings, desktop: bool) -> Self {
        let clear = matches!(glass.style, GlassStyle::Clear | GlassStyle::Prism);
        if clear && desktop {
            Self::Desktop
        } else {
            Self::Anything
        }
    }

    /// The most glass there may be here.
    fn most(self) -> u8 {
        match self {
            Self::Desktop => DESKTOP_MOST,
            Self::Opened => DESKTOP_OPEN_MOST,
            Self::Anything => 100,
        }
    }

    /// `look` with no more glass than there may be here, and the rest of
    /// what its texts take right behind them. They have the full ink there,
    /// so that is less than the glass alone would have to be. Where the user
    /// `picked` the tone, also what a letter loses on the screen where the
    /// glass is enough by its ink: right behind it, or in Frost, which isn't
    /// clear, by more glass.
    fn within(
        self,
        glass: GlassSettings,
        look: TextLook,
        picked: bool,
        reads: impl Fn([u8; 4], Tone, What) -> bool,
    ) -> TextLook {
        let as_drawn = match glass.style {
            GlassStyle::Frost if picked => What::InFrost,
            _ => What::AsDrawn,
        };
        let most = self.most();
        let own = fill_of(glass.style.fills(), look.tone);
        let more = look.guard.is_some_and(|guard| guard > most);
        let has = look.guard.map_or(own, |guard| guard_at(look.tone, guard));
        if !more && (!picked || glass.style == GlassStyle::Solid || reads(has, look.tone, as_drawn))
        {
            return look;
        }
        let guard = if more { Some(most) } else { look.guard };
        let from = guard.unwrap_or_else(|| above(own));
        let first = |what| {
            (from..100)
                .find(|percent| reads(guard_at(look.tone, *percent), look.tone, what))
                .unwrap_or(100)
        };
        if self == Self::Anything {
            return TextLook {
                guard: Some(first(as_drawn)),
                ..look
            };
        }
        let needs = if !more && reads(has, look.tone, What::InFullInk) {
            from
        } else {
            first(What::InFullInk)
        };
        // The help lies on the glass there is: bare, that is a little less.
        let under = guard.unwrap_or_else(|| from.saturating_sub(1));
        let left = u16::from(100 - under);
        let help = (u16::from(needs - under) * 100).div_ceil(left);
        TextLook {
            guard,
            help: u8::try_from(help).unwrap_or(100).max(1),
            ..look
        }
    }

    /// What asks for more glass than the style's own.
    fn asks(self) -> What {
        match self {
            Self::Desktop => What::Texts,
            Self::Opened | Self::Anything => What::All,
        }
    }
}

/// The look of a surface with `texts` over `cells` (what is behind it), on a
/// desk in `desk`'s tone. In a tone the user picked it is always that one.
#[must_use]
pub fn text_look(glass: GlassSettings, desk: Tone, cells: &[[u8; 3]], texts: &[Text]) -> TextLook {
    text_look_on(On::Anything, glass, desk, cells, texts, false)
}

fn text_look_on(
    on: On,
    glass: GlassSettings,
    desk: Tone,
    cells: &[[u8; 3]],
    texts: &[Text],
    picked: bool,
) -> TextLook {
    let cells = if cells.is_empty() { &UNREAD } else { cells };
    look_that_reads(
        on,
        glass,
        &tones(glass, desk),
        picked,
        |fill, tone, what| {
            cells
                .iter()
                .all(|cell| read_on(fill, tone, *cell, texts, what, picked))
        },
    )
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
    popup_look_on(On::Anything, glass, cells, apps_dark, name, scene, false)
}

/// 5.4 to 1 worked out instead of 5.2.
const FAINT_ON_LIGHT: f64 = 1.045;

/// [`popup_look`] for a popup whose DIPs are `drawn` in so many pixels each:
/// a thin letter comes out fainter on the screen than its ink is, so its
/// texts have as much more as it takes (on test Windows "Recent" in an app's
/// menu had 4 to 1 where 4.5 was worked out). A faint or coloured one in Light
/// has [`FAINT_ON_LIGHT`] times that ("Language settings" had 4.3), which its
/// stronger ink gives without more glass. The tone is the one it has without
/// that, and there is only more glass, as little as does it.
#[must_use]
pub fn popup_look_drawn(
    glass: GlassSettings,
    cells: &[Linear],
    apps_dark: bool,
    name: &str,
    scene: &str,
    drawn: f64,
) -> PopupLook {
    let picked = popup_look(glass, cells, apps_dark, name, scene);
    if glass.style == GlassStyle::Solid {
        return picked;
    }
    let tone = picked.look.tone;
    let cells = if cells.is_empty() {
        UNREAD.to_vec()
    } else {
        once(cells.iter().map(Linear::to_rgb))
    };
    let texts = popup_texts(scene, name);
    let needs = |text: &Text| {
        let faint = tone == Tone::Light && text.light.is_faint_on_light();
        TEXT_CONTRAST * patch::fainter(drawn) * if faint { FAINT_ON_LIGHT } else { 1.0 }
    };
    // One that never has so much, on a ground of its own, has what it had.
    let gains = |text: &&Text| {
        let one = std::slice::from_ref(*text);
        reads_at(
            [0; 4],
            tone,
            patch::full(tone).map(patch::byte),
            one,
            What::All,
            needs(text),
        )
    };
    let gaining: Vec<Text> = texts.iter().filter(gains).copied().collect();
    let reads = |fill: [u8; 4]| {
        cells.iter().all(|cell| {
            gaining.iter().all(|text| {
                let one = std::slice::from_ref(text);
                reads_at(fill, tone, *cell, one, What::All, needs(text))
            })
        })
    };
    let bare = fill_of(glass.style.fills(), tone);
    let has = picked
        .look
        .guard
        .map_or(bare, |guard| guard_at(tone, guard));
    if reads(has) {
        return picked;
    }
    let from = picked.look.guard.unwrap_or_else(|| above(bare));
    let guard = (from..100)
        .find(|percent| reads(guard_at(tone, *percent)))
        .unwrap_or(100);
    let contrasts = cells
        .iter()
        .map(|cell| least_contrast(guard_at(tone, guard), tone, *cell, &texts));
    PopupLook {
        look: TextLook {
            guard: Some(guard),
            ..picked.look
        },
        worst: contrasts.fold(f64::INFINITY, f64::min),
    }
}

fn popup_look_on(
    on: On,
    glass: GlassSettings,
    cells: &[Linear],
    apps_dark: bool,
    name: &str,
    scene: &str,
    by_hand: bool,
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
    let texts = popup_texts(scene, name);
    let look = text_look_on(on, glass, tone, &cells, &texts, by_hand);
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

/// The look of the Island (`name`) over the wallpaper's own `cells`, with no
/// window behind it, closed or `open`, in a tone the user `picked` or not.
#[must_use]
pub fn desktop_look(
    glass: GlassSettings,
    cells: &[Linear],
    apps_dark: bool,
    name: &str,
    scene: &str,
    open: bool,
    picked: bool,
) -> PopupLook {
    let on = match On::of(glass, true) {
        On::Desktop if open => On::Opened,
        on => on,
    };
    popup_look_on(on, glass, cells, apps_dark, name, scene, picked)
}

/// The tones a surface may take, the desk's first.
fn tones(glass: GlassSettings, desk: Tone) -> Vec<Tone> {
    let mut tones = vec![desk];
    if glass.tone == ToneChoice::Auto {
        tones.push(Tone::from_dark(!desk.is_dark()));
    }
    tones
}

/// What has to read for a look to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    /// The texts alone: they pick the tone.
    Texts,
    /// The texts alone, all of them in the tone's full ink, as Windows draws
    /// them.
    InFullInk,
    /// The texts alone in their own inks, as Windows draws them.
    AsDrawn,
    /// The same in Frost in a tone the user picked: no help stands right
    /// behind them there.
    InFrost,
    /// The texts alone in their own inks, with what a thin stroke loses on
    /// the screen, in any tone, but for a state's, whose colour stays. It asks
    /// for no glass ([`Desk::in_full_ink`]).
    Thin,
    /// The words in one of the plain faint inks alone, with what they lose on
    /// a display at 100 % ([`patch::QUIET_AT_100`]). It asks for no glass
    /// either ([`Desk::quiet_in_full_ink`]).
    Quiet,
    /// The marks in the accent too: they only ever ask for more glass, and
    /// on the desktop not even that.
    All,
}

impl What {
    /// How much more contrast a letter has to have for this, `drawn` as it is,
    /// in a tone the user `picked` or not. What picks the tone and the glass
    /// is the same either way, and on Auto there is nothing more: Clear is as
    /// clear as it was (the core chat, 27 December).
    fn fainter(self, tone: Tone, drawn: f64, picked: bool) -> f64 {
        match self {
            Self::Thin => patch::FAINTER,
            Self::Quiet => patch::fainter_quiet(drawn),
            Self::InFullInk | Self::AsDrawn | Self::InFrost if picked => {
                patch::fainter_picked(tone, drawn)
            }
            _ => 1.0,
        }
    }
}

/// The look everything reads in, by `reads`. Where only a mark in the accent
/// is too faint, the surface keeps the tone its texts picked and gets more
/// glass (KD-328: a ring turned one Light card in five Dark), but not on the
/// desktop.
fn look_that_reads(
    on: On,
    glass: GlassSettings,
    tones: &[Tone],
    picked: bool,
    reads: impl Fn([u8; 4], Tone, What) -> bool,
) -> TextLook {
    let by_texts = first_that_reads(on, glass, tones, |fill, tone| {
        reads(fill, tone, What::Texts)
    });
    let look = match on.asks() {
        What::All => first_that_reads(on, glass, &[by_texts.tone], |fill, tone| {
            reads(fill, tone, What::All)
        }),
        _ => by_texts,
    };
    on.within(glass, look, picked, reads)
}

/// The first look `reads` says yes to: the style's own fill in the first of
/// `tones`, then in the next one, then as little guard as it takes. What it
/// takes, not what it may have: that picks the tone ([`On::within`]).
fn first_that_reads(
    on: On,
    glass: GlassSettings,
    tones: &[Tone],
    reads: impl Fn([u8; 4], Tone) -> bool,
) -> TextLook {
    let bare = |tone| TextLook {
        tone,
        guard: None,
        help: 0,
    };
    if glass.style == GlassStyle::Solid {
        return bare(tones[0]);
    }
    let fills = glass.style.fills();
    if let Some(tone) = tones
        .iter()
        .find(|tone| reads(fill_of(fills, **tone), **tone))
    {
        return bare(*tone);
    }
    let guarded = tones.iter().map(|tone| {
        // From the style's own fill up to where Clear is still clear, and
        // then what glass/guard has.
        let little = (on != On::Anything).then(|| above(fill_of(fills, *tone))..=on.most());
        let enough = little
            .into_iter()
            .flatten()
            .chain((least_guard(*tone)..100).step_by(STEP))
            .find(|percent| reads(guard_at(*tone, *percent), *tone));
        // All of it is the page's own colour, where every text reads.
        (enough.unwrap_or(100), *tone)
    });
    // The desk's tone comes first, so the other needs less to be taken.
    let (percent, tone) = guarded
        .min_by_key(|(percent, _)| *percent)
        .unwrap_or((100, tones[0]));
    TextLook {
        tone,
        guard: Some(percent),
        help: 0,
    }
}

/// The least percent of glass/guard's colour that is more than `fill`: a
/// style's fill has the same colour.
fn above(fill: [u8; 4]) -> u8 {
    let more = (u16::from(fill[3]) + 1) * 100;
    u8::try_from(more.div_ceil(255)).unwrap_or(100)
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

/// Whether each of `texts` can be read over `cell` through `fill`: a text
/// at [`TEXT_CONTRAST`] as Windows draws it, a mark at [`GLYPH_CONTRAST`]. In
/// a tone the user `picked` or not.
fn read_on(
    fill: [u8; 4],
    tone: Tone,
    cell: [u8; 3],
    texts: &[Text],
    what: What,
    picked: bool,
) -> bool {
    let fainter = what.fainter(tone, DRAWN, picked);
    reads_drawn(fill, tone, cell, texts, what, TEXT_CONTRAST, fainter)
}

/// How many pixels a DIP has where nobody says: enough for a whole stroke.
const DRAWN: f64 = 1.25;

/// Whether each of `texts` has what it needs over `cell` through `fill`,
/// where a text needs `text`.
fn reads_at(
    fill: [u8; 4],
    tone: Tone,
    cell: [u8; 3],
    texts: &[Text],
    what: What,
    text: f64,
) -> bool {
    reads_drawn(fill, tone, cell, texts, what, text, 1.0)
}

/// The same where a letter comes out `fainter` than its ink is
/// ([`Text::as_drawn`]).
fn reads_drawn(
    fill: [u8; 4],
    tone: Tone,
    cell: [u8; 3],
    texts: &[Text],
    what: What,
    text: f64,
    fainter: f64,
) -> bool {
    contrasts(fill, tone, cell, texts, what).all(|(one, has)| {
        // A word in a colour of its own takes far more glass than a plain one:
        // with more still, the widget that has it would be a solid plate.
        let mut asked = match what {
            What::InFrost if !one.in_colour(tone) => {
                one.as_drawn(tone, fainter * patch::fainter_in_frost(tone))
            }
            _ => one.as_drawn(tone, fainter),
        };
        // One on wells of its own never has all of that, however much glass
        // there is, and more of it would only be a solid plate: it has what
        // a popup's letters have.
        if matches!(what, What::AsDrawn | What::InFrost)
            && contrast(one.in_tone(tone), patch::full(tone)) < TEXT_CONTRAST * asked
        {
            asked = asked.min(patch::fainter_on_wells(tone));
        }
        let needs = one.needs(text * asked);
        let left_out = match what {
            What::All => false,
            What::Thin => one.mark || one.is_state(),
            What::Quiet => !one.is_quiet(tone),
            _ => one.mark,
        };
        has >= needs || left_out
    })
}

/// The least contrast over `cell`, on a text's scale: a mark that has the
/// [`GLYPH_CONTRAST`] it needs counts as a text with [`TEXT_CONTRAST`].
fn least_contrast(fill: [u8; 4], tone: Tone, cell: [u8; 3], texts: &[Text]) -> f64 {
    contrasts(fill, tone, cell, texts, What::All)
        .map(|(one, contrast)| contrast * TEXT_CONTRAST / one.needs(TEXT_CONTRAST))
        .fold(f64::INFINITY, f64::min)
}

fn contrasts(
    fill: [u8; 4],
    tone: Tone,
    cell: [u8; 3],
    texts: &[Text],
    what: What,
) -> impl Iterator<Item = (&Text, f64)> {
    let glass = over(fill, cell.map(f64::from));
    texts.iter().map(move |text| {
        let pair = match what {
            What::InFullInk => text.in_tone(tone).in_full_ink(tone),
            _ => text.in_tone(tone),
        };
        (text, contrast(pair, glass))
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

pub(super) fn luminance(colour: [f64; 3]) -> f64 {
    // Mixed from 8 bits, so within them.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let [red, green, blue] = colour.map(|c| crate::tone::to_linear(c.round() as u8));
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

/// The size of a cell, in DIP: as for a popup, about the reach of a blur.
const CELL_DIP: f64 = 16.0;
/// How far within a surface's edge no text stands, in DIP.
const EDGE_DIP: f64 = 8.0;

/// How far apart the wallpaper is looked at behind a line, in DIP: a stripe
/// as thick as a letter's own strokes shows.
const LOOK_DIP: f64 = 2.0;
/// The contrast a line needs at its dark and its light end, the 5th and the
/// 95th percentile of what it stands on; beyond them is a speck. In the
/// middle it is [`TEXT_CONTRAST`].
const END_CONTRAST: f64 = 3.0;
/// The percentiles that are looked at, a little beyond the 5th, the 50th and
/// the 95th. A look is one pixel of the four it stands for; a line's box is
/// known to 4 DIP; and where half of it is dark and half light, a hair
/// decides which one is the middle.
const SPOTS: [(usize, f64); 4] = [
    (2, END_CONTRAST),
    (42, TEXT_CONTRAST),
    (58, TEXT_CONTRAST),
    (98, END_CONTRAST),
];

/// How large to read a picture of `size` for [`Ground::new`]'s `fine`, where
/// it is shown as `placement` says on a screen of `scale`: a pixel for each
/// DIP, and never more than there are. At a pixel for each look, a thin
/// bright line would already be mixed with the dark beside it.
#[must_use]
pub fn fine_size(placement: &Placement, scale: f64) -> (u32, u32) {
    let shown = shown_at(placement);
    let step = scale.max(0.5);
    let side = |length: f64, full: u32| {
        let pixels = u32::try_from(whole((length / step).ceil())).unwrap_or(1);
        pixels.clamp(1, full.clamp(1, MOST_READ))
    };
    (
        side(shown.right - shown.left, placement.width),
        side(shown.bottom - shown.top, placement.height),
    )
}

/// The most pixels along a side the picture is read at: 8 MB for a moment on
/// a screen of 1920 by 1080 DIP, 33 on one of 3840 by 2160.
const MOST_READ: u32 = 3840;
/// The most looks along a side.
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
    /// Read off the screen ([`Ground::seen`]), not the wallpaper: no
    /// surface draws a blurred picture of it.
    seen: bool,
    /// The colour of what the words there stand on, for each pixel along the
    /// dock, where that is known by itself ([`Ground::on_paper`]).
    paper: Option<Arc<[[u8; 3]]>>,
    /// The same without its words, where one colour for each pixel along the
    /// dock doesn't say it ([`Ground::without_words`]).
    bare: Option<Arc<Ground>>,
}

/// How far a look has to stand out from what is around it (the 16 DIP
/// square it is in) to be part of something that can be read: a word, an
/// icon's name. Words read from about here; a soft picture has none.
const WORD_CONTRAST: f64 = 2.0;
/// How far a cell of the screen may be from the wallpaper's, in each colour
/// of 255: Windows scales a picture a little differently than Kaleo does.
/// And more where the picture is busy, a share of how far its looks spread
/// there: they are points of it, and miss some of what is between.
const SAME: f64 = 14.0;
const SPREAD: f64 = 0.5;
/// So many cells of a hundred may be another colour all the same: the caret
/// of a screenshot, a speck.
const OTHER: usize = 2;
/// How many such looks make something to read: a short word has about as
/// many. Fewer is a speck.
const WORDS: usize = 6;
/// The looks along a side of the square a look is held against: 16 DIP.
const AROUND: u32 = 8;

/// Colours taken together, as light mixes: each part, of 255, how far
/// theirs spread, and of how many colours.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mixed {
    parts: [(f64, f64); 3],
    of: f64,
}

/// `None` where there are none.
pub(super) fn mixed(colours: &[[u8; 3]]) -> Option<Mixed> {
    let of = f64::from(u32::try_from(colours.len()).ok()?);
    if colours.is_empty() {
        return None;
    }
    let sum = colours.iter().fold([0.0; 3], |sum, colour| {
        let Linear(colour) = Linear::from_rgb(*colour);
        [0, 1, 2].map(|at| sum[at] + colour[at] / of)
    });
    let mixed = Linear(sum).to_rgb().map(f64::from);
    let parts = [0, 1, 2].map(|at| {
        let off = colours
            .iter()
            .map(|colour| (f64::from(colour[at]) - mixed[at]).powi(2));
        (mixed[at], (off.sum::<f64>() / of).sqrt())
    });
    Some(Mixed { parts, of })
}

/// Whether a stretch of the screen is the wallpaper, cell by cell.
#[derive(Debug, Default)]
pub(super) struct Same {
    judged: usize,
    other: usize,
    /// How far the wallpaper's colours spread within its cells, all added
    /// up, and how far those of the screen do.
    spread: f64,
    apart: f64,
}

impl Same {
    /// `cell` of the screen shows `seen`. One with an icon in it tells
    /// nothing. `dim`: how much darker the dock's shadow may make it there.
    /// Letters leave a cell's colour nearly as it is where they are thin, but
    /// not how far its parts are from each other.
    pub(super) fn look(
        &mut self,
        wallpaper: &Ground,
        icons: &[Rect],
        cell: Rect,
        seen: Mixed,
        dim: f64,
    ) {
        if icons.iter().any(|icon| icon.intersection(&cell).is_some()) {
            return;
        }
        self.judged += 1;
        // Thin things may lie between the looks of one cell and be hit in the
        // next, so how busy it is there comes from around it too.
        let (more, down) = (cell.width() / 2, cell.height() / 2);
        let around = Rect {
            left: cell.left - more,
            top: cell.top - down,
            right: cell.right + more,
            bottom: cell.bottom + down,
        };
        let Some((paper, around)) = wallpaper.mixed_in(cell).zip(wallpaper.mixed_in(around)) else {
            self.other += 1;
            return;
        };
        // Few looks tell its colour less well.
        let share = SPREAD.max(3.0 / paper.of.sqrt());
        let near = [0, 1, 2].into_iter().all(|at| {
            let ((paper, spread), (seen, apart)) = (paper.parts[at], seen.parts[at]);
            let spread = spread.max(around.parts[at].1);
            let more = SAME + share * spread;
            (paper * (1.0 - dim) - more..=paper + more).contains(&seen)
                && apart <= 2.0 * spread + 2.0 * SAME
        });
        for at in 0..3 {
            self.spread += paper.parts[at].1 / 3.0;
            self.apart += seen.parts[at].1 / 3.0;
        }
        self.other += usize::from(!near);
    }

    /// Nothing was looked at, or nothing but icons.
    pub(super) const fn is_empty(&self) -> bool {
        self.judged == 0
    }

    /// Nothing looked at is no wallpaper, and neither is a flat place where
    /// the wallpaper is busy: a window in its middle colour.
    pub(super) fn is_it(&self) -> bool {
        self.is_near() && self.apart >= self.spread / 2.0
    }

    /// Its colours could be the wallpaper's: all a strip can say that is too
    /// thin to have what makes the wallpaper busy in it.
    pub(super) const fn is_near(&self) -> bool {
        self.judged > 0 && self.other * 100 <= self.judged * OTHER
    }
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
        let step = LOOK_DIP * scale.max(0.5);
        Self {
            grid: Grid::drawn(picture, placement, background, CELL_DIP * scale.max(0.5)),
            fine: fine.map(|fine| Arc::new(looks(fine, placement, background, step))),
            monitor: placement.monitor,
            scale,
            seen: false,
            paper: None,
            bare: None,
        }
    }

    /// What the screen shows in `covers` (physical pixels), from its
    /// `pixels`: what a dock that lies over windows is read on, in the
    /// wallpaper's place (KD-404). It is looked at as finely as a wallpaper.
    #[must_use]
    pub fn seen(pixels: Small<'_>, covers: Rect, scale: f64) -> Self {
        let placement = Placement {
            width: pixels.width,
            height: pixels.height,
            fit: Fit::Stretch,
            monitor: covers,
            desktop: covers,
        };
        Self {
            seen: true,
            ..Self::new(Some(pixels), Some(pixels), &placement, [0; 3], scale)
        }
    }

    /// The same, its words standing on `paper`.
    #[must_use]
    pub(super) fn on_paper(self, paper: &[[u8; 3]]) -> Self {
        Self {
            paper: Some(paper.into()),
            ..self
        }
    }

    /// The same, and `bare` is what its words stand on.
    #[must_use]
    pub(super) fn without_words(self, bare: Self) -> Self {
        Self {
            bare: Some(Arc::new(bare)),
            ..self
        }
    }

    /// The colour it has in `area`, taken together: what a tone is picked
    /// over, as over the wallpaper behind the dock.
    fn colour_in(&self, area: Rect) -> Linear {
        let cells: Vec<_> = self.grid.under(self.monitor, area).collect();
        let count = f64::from(u32::try_from(cells.len()).unwrap_or(u32::MAX).max(1));
        let sum = cells.iter().fold([0.0; 3], |sum, cell| {
            let Linear(cell) = Linear::from_rgb(*cell);
            [0, 1, 2].map(|at| sum[at] + cell[at] / count)
        });
        Linear(sum)
    }

    /// Its colour in `area` taken together, as finely as it was looked at;
    /// `None` where `area` is not on it.
    pub(super) fn average_in(&self, area: Rect) -> Option<[u8; 3]> {
        let Mixed { parts, .. } = self.mixed_in(area)?;
        Some(parts.map(|(part, _)| u8::try_from(whole(part)).unwrap_or(u8::MAX)))
    }

    /// Its colours in `area`, cell by cell; `None` where `area` is on
    /// another screen.
    #[must_use]
    pub fn colours_in(&self, area: Rect) -> Option<Vec<Linear>> {
        self.monitor.intersection(&area)?;
        let cells = self.grid.under(self.monitor, area);
        Some(cells.map(Linear::from_rgb).collect())
    }

    /// Whether there is something to read in it: a window's words, an icon's
    /// name.
    pub(super) fn has_words(&self) -> bool {
        self.stands_out(self.monitor) >= WORDS
    }

    /// How many of its looks in `area` stand out from what is around them
    /// ([`WORD_CONTRAST`]): what words, an icon's name or any other fine,
    /// strong detail are made of. A flat place has none, and a soft picture
    /// few. 0 where it could only be read small.
    fn stands_out(&self, area: Rect) -> usize {
        let Some(fine) = &self.fine else {
            return 0;
        };
        let monitor = self.monitor;
        let across = looks_in(
            area.left,
            area.right,
            monitor.left,
            monitor.right,
            fine.width,
        );
        let down = looks_in(
            area.top,
            area.bottom,
            monitor.top,
            monitor.bottom,
            fine.height,
        );
        let at = |x: u32, y: u32| {
            let at = usize::try_from(y * fine.width + x).ok()?;
            fine.rgb.get(at).copied()
        };
        let squares = |looks: Range<u32>| {
            let end = looks.end;
            looks
                .step_by(AROUND as usize)
                .map(move |from| from..(from + AROUND).min(end))
        };
        squares(down)
            .flat_map(|rows| squares(across.clone()).map(move |columns| (rows.clone(), columns)))
            .map(|(rows, columns)| {
                let looks: Vec<_> = rows
                    .flat_map(|y| columns.clone().filter_map(move |x| at(x, y)))
                    .collect();
                let count = f64::from(u32::try_from(looks.len()).unwrap_or(u32::MAX).max(1));
                let sum = looks.iter().fold([0.0; 3], |sum, look| {
                    [0, 1, 2].map(|at| sum[at] + f64::from(look[at]))
                });
                let around = luminance(sum.map(|sum| sum / count));
                looks
                    .iter()
                    .filter(|look| {
                        let look = luminance(look.map(f64::from));
                        (look.max(around) + 0.05) / (look.min(around) + 0.05) >= WORD_CONTRAST
                    })
                    .count()
            })
            .sum()
    }

    /// Whether what was read off the screen is the `wallpaper`, cell by cell,
    /// beside the desktop's `icons`.
    fn is_of(&self, wallpaper: &Self, icons: &[Rect]) -> bool {
        let on = self.monitor;
        let at = |cell: u32, from: i32, to: i32, count: u32| {
            let along = f64::from(to - from) * f64::from(cell) / f64::from(count.max(1));
            from + crate::appbar::to_px(along, 1.0)
        };
        let mut same = Same::default();
        let cells = (0..self.grid.height).flat_map(|y| (0..self.grid.width).map(move |x| (x, y)));
        for (x, y) in cells {
            let cell = Rect {
                left: at(x, on.left, on.right, self.grid.width),
                top: at(y, on.top, on.bottom, self.grid.height),
                right: at(x + 1, on.left, on.right, self.grid.width),
                bottom: at(y + 1, on.top, on.bottom, self.grid.height),
            };
            if let Some(seen) = self.mixed_in(cell) {
                same.look(wallpaper, icons, cell, seen, 0.0);
            }
        }
        same.is_it()
    }

    /// Its colour in `area` taken together, as finely as it was looked at,
    /// and how far each part of that spreads. `None` where `area` is not on
    /// it.
    fn mixed_in(&self, area: Rect) -> Option<Mixed> {
        let area = area.intersection(&self.monitor)?;
        let grid = self.fine.as_deref().unwrap_or(&self.grid);
        let on = self.monitor;
        let across = looks_in(area.left, area.right, on.left, on.right, grid.width);
        let down = looks_in(area.top, area.bottom, on.top, on.bottom, grid.height);
        let looks: Vec<_> = down
            .flat_map(|y| across.clone().map(move |x| y * grid.width + x))
            .filter_map(|at| grid.rgb.get(usize::try_from(at).ok()?).copied())
            .collect();
        mixed(&looks)
    }

    /// The part of the screen it is of.
    #[must_use]
    pub fn covers(&self) -> Rect {
        self.monitor
    }

    /// What `line` stands on at each of [`SPOTS`], `blurred` in cells.
    fn behind_line(&self, line: Rect, blurred: bool) -> [[u8; 3]; SPOTS.len()] {
        let grid = match &self.fine {
            Some(fine) if !blurred => fine,
            _ => &self.grid,
        };
        let monitor = self.monitor;
        let across = looks_in(
            line.left,
            line.right,
            monitor.left,
            monitor.right,
            grid.width,
        );
        let down = looks_in(
            line.top,
            line.bottom,
            monitor.top,
            monitor.bottom,
            grid.height,
        );
        let mut seen: Vec<_> = down
            .flat_map(|y| across.clone().map(move |x| y * grid.width + x))
            .filter_map(|at| grid.rgb.get(usize::try_from(at).ok()?))
            .map(|seen| (luminance(seen.map(f64::from)), *seen))
            .collect();
        seen.sort_unstable_by(|one, two| one.0.total_cmp(&two.0));
        let Some(last) = seen.len().checked_sub(1) else {
            return [[0; 3]; SPOTS.len()];
        };
        SPOTS.map(|(percent, _)| seen[(last * percent + 50) / 100].1)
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

/// Which quarter of its square the look at `x`, `y` is taken in: as good as
/// by chance, so a pattern can't hide between the looks.
fn quarter(x: u32, y: u32) -> (usize, usize) {
    let mixed = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA6B);
    let mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2C1B_3C6D);
    (
        usize::from(mixed & 1 << 30 != 0),
        usize::from(mixed >> 31 != 0),
    )
}

/// What `placement.monitor` shows every `step` pixels: one pixel of each
/// square, not the square's average, so that of a line's looks as many are
/// bright as of its pixels.
fn looks(picture: Small<'_>, placement: &Placement, background: [u8; 3], step: f64) -> Grid {
    let monitor = placement.monitor;
    let across = |length: i32| {
        let looks = whole((f64::from(length) / step).ceil());
        u32::try_from(looks).unwrap_or(1).clamp(1, MOST_FINE)
    };
    let (width, height) = (across(monitor.width()), across(monitor.height()));
    // Where each look along a side falls in the picture, if it does: in the
    // first half of its square, and in the second.
    let along = |looks: u32, length: i32, start: i32, from: f64, to: f64, own: u32, size: u32| {
        let at = move |look: u32, half: f64| {
            let on = f64::from(length) * (f64::from(look) + half) / f64::from(looks);
            let share = if placement.fit == Fit::Tile {
                (on / f64::from(own.max(1))).fract()
            } else {
                (f64::from(start) + on - from) / (to - from)
            };
            let pixel = whole((share * f64::from(size)).floor());
            u32::try_from(pixel).ok().filter(|pixel| *pixel < size)
        };
        (0..looks)
            .map(|look| [at(look, 0.25), at(look, 0.75)])
            .collect::<Vec<_>>()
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
    let rgb = (0_u32..)
        .zip(&down)
        .flat_map(|(row, y)| {
            (0_u32..).zip(&across).map(move |(column, x)| {
                let (right, low) = quarter(column, row);
                colour(x[right], y[low]).unwrap_or(background)
            })
        })
        .collect();
    Grid { rgb, width, height }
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

/// A window under a place on the screen: its name (`stands::behind`) and its frame. Two
/// that are equal are taken for the same picture behind the place.
pub type Under = (isize, Rect);

/// What a dock that can lie over windows is read on (Hide on Always or In
/// the way, KD-404). A dock that windows keep clear of is always on the
/// wallpaper.
#[derive(Clone, Debug, PartialEq)]
pub enum Behind {
    /// The wallpaper.
    Wallpaper,
    /// The screen at the dock's place, read while the dock's glass was away,
    /// and the window that was under the place then.
    Seen(Ground, Option<Under>),
    /// Another window has come under the dock since, and nothing can be read
    /// through the dock: it could be anything.
    Unread(Under),
    /// A window is there and nothing of it can be seen at the dock's place,
    /// only the wallpaper: a gadget or a helper that is clear there (KD-496).
    /// As good as none.
    Clear(Under),
}

impl Behind {
    /// The window that is behind the dock, as far as it was read or named.
    #[must_use]
    pub const fn under(&self) -> Option<Under> {
        match self {
            Self::Wallpaper => None,
            Self::Seen(_, under) => *under,
            Self::Unread(under) | Self::Clear(under) => Some(*under),
        }
    }

    /// Whether it is read again now that `icons` of the dock are magnified
    /// where `were` before: once they are back, where nothing could be read
    /// while they covered next to all of a short dock (KD-523). Windows says
    /// nothing of that.
    #[must_use]
    pub const fn once_icons_are_back(&self, were: usize, icons: usize) -> bool {
        matches!(self, Self::Unread(_)) && were > 0 && icons == 0
    }

    /// What the dock is read on once Windows says something changed behind
    /// it while it shows, with `now` under its place. The same window in the
    /// same place: nothing new, what was read still holds. Another window:
    /// unread, until the dock is away again and the screen can be read. No
    /// window any more: the wallpaper, where one was read; what was read
    /// with none there holds (the desktop's icons are in it).
    #[must_use]
    pub fn after_change(self, now: Option<Under>) -> Self {
        match (self, now) {
            (Self::Seen(ground, was), now) if was == now => Self::Seen(ground, was),
            (Self::Unread(was), Some(now)) if was == now => Self::Unread(was),
            (Self::Clear(was), Some(now)) if was == now => Self::Clear(was),
            (_, Some(now)) => Self::Unread(now),
            (_, None) => Self::Wallpaper,
        }
    }

    /// What the dock, whose glass is at `glass`, is read on once the
    /// wallpaper has changed while it shows: what was read of the bare
    /// desktop is of the old one, so the new wallpaper; a window that
    /// covers all of the glass still does, and what was read holds; one
    /// that covers a part of it leaves the rest to the new wallpaper, which
    /// can't be read through the dock.
    #[must_use]
    pub fn after_wallpaper(self, glass: Rect) -> Self {
        match self {
            Self::Seen(_, None) => Self::Wallpaper,
            Self::Seen(_, Some(under)) if under.1.intersection(&glass) != Some(glass) => {
                Self::Unread(under)
            }
            held => held,
        }
    }
}

/// A line's texts, and what they stand on at each of [`SPOTS`].
struct Line {
    texts: Vec<Text>,
    on: [[u8; 3]; SPOTS.len()],
    /// How many pixels a DIP has there.
    drawn: f64,
    /// Whether the user picked the tone.
    picked: bool,
}

impl Line {
    fn reads(&self, fill: [u8; 4], tone: Tone, what: What) -> bool {
        let fainter = what.fainter(tone, self.drawn, self.picked);
        self.on
            .iter()
            .zip(SPOTS)
            .all(|(on, (_, needs))| reads_drawn(fill, tone, *on, &self.texts, what, needs, fainter))
    }
}

impl Desk {
    /// The look of `surface` on this desk, by itself, with nothing but the
    /// desktop behind it: the dock's.
    #[must_use]
    pub fn look(&self, surface: &Surface) -> TextLook {
        let tones = match surface.shows {
            Shows::Dock(..) => vec![self.dock_tone(surface.area)],
            Shows::Widget(..) => tones(self.glass, self.tone),
        };
        self.look_on(On::of(self.glass, true), surface, &tones)
    }

    /// Where the lines of `surface` are that read on the glass of `look`
    /// alone, in the full ink a surface with help has: they get no patch
    /// (KD-484). As a thin letter comes out fainter on the screen than its ink
    /// is, one reads there only with that much more ([`patch::fainter`]). In
    /// physical pixels on the screen.
    #[must_use]
    pub fn read_alone(&self, surface: &Surface, look: TextLook) -> Vec<Rect> {
        let (Some(ground), Some(guard)) = (&self.ground, look.guard) else {
            return Vec::new();
        };
        let fill = guard_at(look.tone, guard);
        let fainter = if self.picked(surface) {
            What::InFullInk.fainter(look.tone, ground.scale, true)
        } else {
            patch::fainter(ground.scale)
        };
        let reads = |(nths, at): (Vec<usize>, Rect)| {
            let texts = in_scene(self.scene, &nths);
            let on = ground.behind_line(at, false);
            let reads = on.iter().zip(SPOTS).all(|(on, (_, needs))| {
                let what = What::InFullInk;
                reads_drawn(fill, look.tone, *on, &texts, what, needs, fainter)
            });
            (at, reads)
        };
        let (alone, helped): (Vec<_>, Vec<_>) = surface
            .lines(ground.scale)
            .into_iter()
            .map(reads)
            .partition(|(_, reads)| *reads);
        // Where two lines share a place, one that needs help decides for it.
        let shared = |at: &Rect| {
            helped
                .iter()
                .any(|(other, _)| at.intersection(other).is_some())
        };
        let mut alone: Vec<_> = alone.into_iter().map(|(at, _)| at).collect();
        alone.retain(|at| !shared(at));
        alone.dedup();
        alone
    }

    /// Whether the name or the picture of one of the desktop's `icons` lies
    /// behind a text of `surface` and shows through its glass (KD-462): then what is right
    /// behind the texts covers it. The dock has its own rule, text by text
    /// ([`Desk::dock_patches`]). `icons` in physical pixels; `None` where Windows
    /// didn't say.
    #[must_use]
    pub fn over_names(
        &self,
        behind: &Behind,
        surface: &Surface,
        pictured: bool,
        icons: Option<&[Placed]>,
    ) -> bool {
        let bare = matches!(
            behind,
            Behind::Wallpaper | Behind::Seen(_, None) | Behind::Clear(_)
        );
        bare && self.shows_through(pictured) && super::names::behind(icons, &surface.text_boxes())
    }

    /// Whether the widget `surface` on Auto is drawn in the tone's full ink,
    /// as one with help is: a faint line of it has its 4.5 on the glass of
    /// `look` by its colour, but not once a thin letter is drawn in it (KD-510:
    /// over a flat mid grey 'Memory' came out at 4.2). It changes the ink and
    /// nothing else: on Auto the glass stays as clear as it is. In a tone the
    /// user picked, more glass or a panel does it.
    #[must_use]
    pub fn in_full_ink(&self, surface: &Surface, look: TextLook) -> bool {
        if self.picked(surface) || look.help > 0 || self.glass.style == GlassStyle::Solid {
            return false;
        }
        let fill = patch::fill_in(self.glass.style, look);
        self.with_reads(surface, |reads| !reads(fill, look.tone, What::Thin))
    }

    /// Whether the plain faint words of the widget `surface` on Auto are drawn
    /// in the tone's full ink, and only they: what is in the accent keeps its
    /// colour. On a display at 100 % a thin letter loses far more than
    /// [`Self::in_full_ink`] asks for, which is right from 125 % on (KD-510:
    /// on Chill's wallpaper '44 more' had 6.0 by its colour and 4.2 as drawn).
    /// No glass here either.
    #[must_use]
    pub fn quiet_in_full_ink(&self, surface: &Surface, look: TextLook) -> bool {
        if self.picked(surface) || look.help > 0 || self.glass.style == GlassStyle::Solid {
            return false;
        }
        let fill = patch::fill_in(self.glass.style, look);
        self.with_reads(surface, |reads| !reads(fill, look.tone, What::Quiet))
    }

    /// Whether `surface` has a tone the user picked. The dock has its own rule
    /// for that, text by text.
    fn picked(&self, surface: &Surface) -> bool {
        self.glass.tone != ToneChoice::Auto && matches!(surface.shows, Shows::Widget(..))
    }

    fn look_on(&self, on: On, surface: &Surface, tones: &[Tone]) -> TextLook {
        self.with_reads(surface, |reads| {
            look_that_reads(on, self.glass, tones, self.picked(surface), reads)
        })
    }

    /// Whether what is behind a surface shows through its glass. Not where
    /// everything is solid, and not through Frost with its picture
    /// (`pictured`): that one draws the still, blurred wallpaper, whatever
    /// lies behind it.
    fn shows_through(&self, pictured: bool) -> bool {
        let frosted = self.glass.style == GlassStyle::Frost && pictured;
        !self.solid && self.glass.style != GlassStyle::Solid && !frosted
    }

    /// `behind` as it counts: where the screen showed the wallpaper and the
    /// desktop's `icons` at the dock's place, the window there is clear and
    /// nobody sees it. Only Windows' word for where the icons are leaves them
    /// out; without it, or without the wallpaper, a window is a window.
    /// What the window draws is missed only on a wallpaper that is as busy:
    /// the dock has the glass for that one already.
    #[must_use]
    pub fn seen_through(&self, behind: Behind, icons: Option<&[Rect]>) -> Behind {
        match (behind, &self.ground, icons) {
            (Behind::Seen(seen, Some(under)), Some(wallpaper), Some(icons))
                if seen.is_of(wallpaper, icons) =>
            {
                Behind::Clear(under)
            }
            (behind, ..) => behind,
        }
    }

    /// This desk as the dock at `area` is read on it, with `behind` it;
    /// `pictured`: Frost has its picture of the wallpaper. What was read for
    /// another place tells nothing of this one: the wallpaper. So does what
    /// was read of the bare desktop: the names of its icons pick no tone and
    /// thicken nothing (KD-443). And a dock nothing shows through stays on
    /// the wallpaper it draws.
    #[must_use]
    pub fn behind_dock(&self, behind: &Behind, area: Rect, pictured: bool) -> Self {
        if !self.shows_through(pictured) {
            return self.clone();
        }
        let ground = match behind {
            Behind::Seen(ground, Some(_)) if ground.covers() == area => ground,
            Behind::Wallpaper | Behind::Seen(..) | Behind::Clear(_) => return self.clone(),
            Behind::Unread(_) => {
                return Self {
                    ground: None,
                    ..self.clone()
                };
            }
        };
        // The tone to start from is the one for what is there, picked as
        // the desk's is over the wallpaper behind the dock: over a dark
        // window with light words in it neither ink reads as it is, and the
        // dock would keep a light wallpaper's tone and stand there as a
        // light bar. One the user asked for stays.
        let tone = if self.glass.tone == ToneChoice::Auto {
            super::desk_look(self.glass, Some(ground.colour_in(area)), false).tone
        } else {
            self.tone
        };
        Self {
            ground: Some(ground.clone()),
            tone,
            ..self.clone()
        }
    }

    /// The look of the dock `surface` before the wallpaper was read, in
    /// Windows' tone or the one the user picked: with the glass that reads
    /// over anything, as a PC's first read of a picture takes seconds
    /// (KD-525).
    #[must_use]
    pub fn before_a_look(
        glass: GlassSettings,
        tone: Tone,
        solid: bool,
        scene: &'static str,
        surface: &Surface,
    ) -> TextLook {
        let desk = Self {
            glass,
            tone,
            solid,
            ground: None,
            scene,
        };
        desk.dock_look(&Behind::Unread((0, surface.area)), surface, false)
    }

    /// The look of the dock `surface` with `behind` it (KD-404). With no
    /// window there it is the desktop's: the wallpaper alone, and Clear
    /// stays clear (KD-443). Over a window its own rule on what is there, so
    /// that its texts read; and where the window has words in it at least
    /// the glass it has over what it can't read at all, as the Island has
    /// over windows: its texts read and the words behind it don't (KD-411).
    /// A flat place gets none for that.
    #[must_use]
    pub fn dock_look(&self, behind: &Behind, surface: &Surface, pictured: bool) -> TextLook {
        if !behind.is_window(surface.area) || !self.shows_through(pictured) {
            return self.look(surface);
        }
        let over = self.behind_dock(behind, surface.area, pictured);
        let tones = [over.dock_tone(surface.area)];
        let look = over.look_on(On::Anything, surface, &tones);
        let words =
            matches!(behind, Behind::Seen(seen, _) if seen.stands_out(surface.area) >= WORDS);
        if !words {
            return look;
        }
        let hides = over.over_anything(surface, look.tone);
        TextLook {
            help: 0,
            tone: look.tone,
            guard: Some(look.guard.map_or(hides, |guard| guard.max(hides))),
        }
    }

    /// What the dock's glass is made of in `look`, as its page draws it, if
    /// what is behind it shows through ([`super::beside`]).
    #[must_use]
    pub fn dock_made(&self, look: TextLook, pictured: bool) -> Option<Made> {
        self.shows_through(pictured).then(|| {
            let fill = match look.guard {
                Some(guard) => guard_at(look.tone, guard),
                None => fill_of(self.glass.style.fills(), look.tone),
            };
            Made::new(self.glass.style, look.tone, self.scene, fill)
        })
    }

    /// The glass `surface` has in `tone` over what can't be read at all, in
    /// percent of glass/guard.
    fn over_anything(&self, surface: &Surface, tone: Tone) -> u8 {
        let unread = Self {
            ground: None,
            ..self.clone()
        };
        let look = unread.with_reads(surface, |reads| {
            first_that_reads(On::Anything, self.glass, &[tone], |fill, tone| {
                reads(fill, tone, What::All)
            })
        });
        look.guard.unwrap_or_else(|| least_guard(tone))
    }

    /// The tone of a dock at `area`: the desk's, and the other one only where
    /// its own texts read in that one as it is, all along the dock, and don't
    /// in the desk's. Never by how thick either glass would have to be: Dark
    /// needs less of it than Light over any wallpaper. And never by its tray
    /// or its widgets, which come after the dock's first picture and change
    /// all day: one more tray icon turned a Light dock Dark over a light
    /// wallpaper (KD-359).
    fn dock_tone(&self, area: Rect) -> Tone {
        let whole = Surface {
            shows: Shows::Dock(Vec::new(), Some(area.width().max(area.height()))),
            area,
        };
        let fills = self.glass.style.fills();
        self.with_reads(&whole, |reads| {
            tones(self.glass, self.tone)
                .into_iter()
                .find(|tone| reads(fill_of(fills, *tone), *tone, What::Texts))
                .unwrap_or(self.tone)
        })
    }

    /// The look of the widget `surface` on the desktop in each tone it may
    /// take, the desk's first: what [`together`] picks from.
    #[must_use]
    pub fn look_in_each(&self, surface: &Surface) -> Vec<InTone> {
        let on = On::of(self.glass, true);
        self.with_reads(surface, |reads| {
            tones(self.glass, self.tone)
                .into_iter()
                .map(|tone| {
                    let look = |what| {
                        first_that_reads(on, self.glass, &[tone], |fill, tone| {
                            reads(fill, tone, what)
                        })
                    };
                    InTone {
                        texts: look(What::Texts).guard,
                        look: on.within(self.glass, look(on.asks()), self.picked(surface), reads),
                    }
                })
                .collect()
        })
    }

    /// The text of `surface` on the desktop that asked for as much glass as
    /// `look` has, the last one to read: for the log. `None` where it has
    /// the style's own, or nothing was read behind it.
    #[must_use]
    pub fn asked_by(&self, surface: &Surface, look: TextLook) -> Option<Asker> {
        let ground = self.ground.as_ref()?;
        let own = fill_of(self.glass.style.fills(), look.tone);
        let less = guard_at(look.tone, look.guard?.saturating_sub(1));
        let fill = if less[3] > own[3] { less } else { own };
        surface
            .lines(ground.scale)
            .into_iter()
            .find_map(|(nths, at)| {
                let on = ground.behind_line(at, false);
                let texts = in_scene(self.scene, &nths).into_iter();
                let text = texts.filter(|text| !text.mark).find(|text| {
                    let line = Line {
                        texts: vec![*text],
                        on,
                        drawn: ground.scale,
                        picked: false,
                    };
                    !line.reads(fill, look.tone, What::Texts)
                })?;
                let pair = text.in_tone(look.tone);
                Some(Asker {
                    ink: pair.ink,
                    left: at.left - surface.area.left,
                    top: at.top - surface.area.top,
                })
            })
    }

    /// Gives `work` the rule for `surface`: whether what stands on it reads
    /// through a fill in a tone.
    fn with_reads<T>(
        &self,
        surface: &Surface,
        work: impl FnOnce(&dyn Fn([u8; 4], Tone, What) -> bool) -> T,
    ) -> T {
        if self.solid {
            return work(&|_, _, _| true);
        }
        let Some(ground) = &self.ground else {
            let line = |on| Line {
                texts: surface.shows.texts(self.scene),
                on: [on; SPOTS.len()],
                drawn: DRAWN,
                picked: self.picked(surface),
            };
            let lines = UNREAD.map(line);
            return work(&|fill, tone, what| lines.iter().all(|line| line.reads(fill, tone, what)));
        };
        // Frost blurs the wallpaper's picture; what was read off the screen
        // shows as it is.
        let blurred = self.glass.style == GlassStyle::Frost && !ground.seen;
        let lines: Vec<_> = surface
            .lines(ground.scale)
            .into_iter()
            .map(|(nths, line)| Line {
                texts: in_scene(self.scene, &nths),
                on: ground.behind_line(line, blurred),
                drawn: ground.scale,
                picked: self.picked(surface),
            })
            .collect();
        work(&|fill, tone, what| lines.iter().all(|line| line.reads(fill, tone, what)))
    }
}

/// The text that asked for more glass ([`Desk::asked_by`]): its ink as RGBA,
/// and where its line begins on the surface, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asker {
    pub ink: [u8; 4],
    pub left: i32,
    pub top: i32,
}

/// A widget's look in one tone ([`Desk::look_in_each`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InTone {
    /// The guard its texts alone need in it, also where that is more than
    /// it may have.
    texts: Option<u8>,
    look: TextLook,
}

/// One tone for all the widgets on the desktop, so none stands there in a
/// glass of its own (the owner's PC, 25 December: a Light one among Dark
/// ones). It is the tone in which their texts need the least guard over all
/// of them, and the desk's where both need the same; a widget that can't be
/// read in it gets more glass and no other tone. `each` is what
/// [`Desk::look_in_each`] says of each widget.
#[must_use]
pub fn together(each: &[Vec<InTone>]) -> Vec<TextLook> {
    let choices = each.iter().map(Vec::len).min().unwrap_or(0);
    let guard = |choice: &usize| -> u32 {
        let guards = each.iter().map(|looks| looks[*choice].texts);
        guards.map(|guard| u32::from(guard.unwrap_or(0))).sum()
    };
    let Some(choice) = (0..choices).min_by_key(guard) else {
        return Vec::new();
    };
    each.iter().map(|looks| looks[choice].look).collect()
}

/// The least contrast a glyph may have over what it is drawn on (WCAG
/// 1.4.11, graphical objects): what scripts/readable.mjs holds the dock's
/// own glyphs to.
pub const GLYPH_CONTRAST: f64 = 3.0;

/// The neutral drawn behind another app's tray icon that can't be seen on
/// the dock: ink/800 behind a light one, paper/100 behind a dark one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Well {
    Dark,
    Light,
}

impl Well {
    /// The neutral that sets `ink` off best.
    #[must_use]
    pub fn under(ink: [u8; 3]) -> Self {
        let on = |ground: [u8; 4]| contrast(flat(ink, ground), [0.0; 3]);
        // The light tone's ink is the dark neutral, and the other way round.
        if on(INK_LIGHT) >= on(INK_DARK) {
            Self::Dark
        } else {
            Self::Light
        }
    }
}

/// On which tone of list a glyph in one flat ink can't be seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaintOn {
    Light,
    Dark,
    Both,
}

impl FaintOn {
    /// Where `ink` is under [`GLYPH_CONTRAST`] on a panel's own ground:
    /// the tiles of a list in a panel (Hidden icons) are almost the
    /// panel's tone, so a light glyph is as faint on a light list as on a
    /// light dock (KD-192: 1.21:1), and a dark one on a dark list
    /// (1.63:1). Judged against the panel's ground in each tone at its
    /// most (glass/guard, all of it), which a tile's fill hardly moves.
    #[must_use]
    pub fn of(ink: [u8; 3]) -> Option<Self> {
        let faint = |tone| {
            let [red, green, blue, _] = guard_at(tone, 100);
            contrast(flat(ink, [red, green, blue, 255]), [0.0; 3]) < GLYPH_CONTRAST
        };
        match (faint(Tone::Light), faint(Tone::Dark)) {
            (true, true) => Some(Self::Both),
            (true, false) => Some(Self::Light),
            (false, true) => Some(Self::Dark),
            (false, false) => None,
        }
    }
}

/// A flat ink on `ground` (clear: on the glass itself).
const fn flat(ink: [u8; 3], ground: [u8; 4]) -> Pair {
    Pair {
        ink: [ink[0], ink[1], ink[2], 255],
        ground,
    }
}

impl Desk {
    /// The well a glyph in one flat `ink` needs on `surface` as it is drawn
    /// (`look`): none where it has [`GLYPH_CONTRAST`] over the glass
    /// wherever on the surface it could stand. Judged against the glass as
    /// it is there, its fill over what is behind it, not against light or
    /// dark alone: a mid grey glyph on mid glass needs one as much as a
    /// white one on light glass. Another app's tray icon is such a glyph:
    /// often white, drawn for Windows' dark taskbar.
    #[must_use]
    pub fn well_for(&self, surface: &Surface, look: TextLook, ink: [u8; 3]) -> Option<Well> {
        let fill = if self.solid || self.glass.style == GlassStyle::Solid {
            // All of it is the page's own colour.
            guard_at(look.tone, 100)
        } else {
            look.guard.map_or_else(
                || fill_of(self.glass.style.fills(), look.tone),
                |percent| guard_at(look.tone, percent),
            )
        };
        let cells: Vec<[u8; 3]> = match &self.ground {
            None => UNREAD.to_vec(),
            Some(ground) => {
                let blurred = self.glass.style == GlassStyle::Frost;
                surface
                    .lines(ground.scale)
                    .into_iter()
                    .flat_map(|(_, line)| ground.behind_line(line, blurred))
                    .collect()
            }
        };
        let glyph = flat(ink, [0; 4]);
        let seen = cells
            .iter()
            .all(|cell| contrast(glyph, over(fill, cell.map(f64::from))) >= GLYPH_CONTRAST);
        (!seen).then(|| Well::under(ink))
    }
}

/// The looks the surfaces have, so each is worked out once: again only when
/// the desk changed ([`Self::forget`]) or the surface did.
#[derive(Debug, Default)]
pub struct Looks<Look = TextLook>(Vec<(Surface, Look)>);

impl<Look: Clone> Looks<Look> {
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    pub fn forget(&mut self) {
        self.0.clear();
    }

    /// The look of each of `surfaces`, and only theirs are kept.
    pub fn of(&mut self, surfaces: Vec<Surface>, look: impl Fn(&Surface) -> Look) -> Vec<Look> {
        self.0 = surfaces
            .into_iter()
            .map(|surface| {
                let known = self.0.iter().find(|(known, _)| *known == surface);
                let look = known.map_or_else(|| look(&surface), |(_, look)| look.clone());
                (surface, look)
            })
            .collect();
        self.0.iter().map(|(_, look)| look.clone()).collect()
    }
}

#[cfg(test)]
mod tests;
