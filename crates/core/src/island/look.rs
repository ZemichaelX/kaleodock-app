//! The Island's look: its tone and its glass over what is behind it.
//!
//! The Island opens from a pill 44 DIP high to as much as 410, over things
//! the pill never lay on. Read only once it was open, it opened dark and
//! turned into a nearly solid light card a moment later: the strip it could
//! still read, under its lower edge, ran through the names of the desktop's
//! icons (KD-441). So both sizes are read while it is closed:
//!
//! - One tone for both. It is light only where the place it opens to is
//!   light as a whole too, so it never opens as a light card over
//!   something dark. Over the bare desktop the wallpaper alone says it, not
//!   the names of the icons on it.
//! - Over the bare desktop the glass is read on the wallpaper alone too:
//!   Clear stays clear there, closed with 30% of glass/guard at most, open
//!   with 60, and what a text still needs is right behind it (KD-443).
//! - Open over a window it has the glass that reads over anything: the
//!   window's words ran right through the song's title (KD-446).
//! - While it is open the tone stays.
//! - Closed over a window it can't see what is behind it while it shows. The
//!   row under it says that, and right beside it, on its own rows, whether an
//!   edge runs through there: a light title bar over a dark page. Then, and
//!   only then, its glass is for both ([`beside`], KD-557).
//! - Where a desktop icon lies behind it on the bare desktop, its texts lie
//!   on a cover, as a widget's do (KD-462).
//! - Closed again, it is read afresh.
//!
//! No Windows in here; `src-tauri/src/island/look.rs` reads the screen.

use crate::appbar::Rect;
use crate::glass::names::{self, Placed};
use crate::glass::{
    GlassSettings, GlassStyle, PopupLook, ToneChoice, Under, desk_look, desktop_look, pill_look,
    popup_look, popup_look_drawn,
};
use crate::tone::{Linear, Tone};

/// The name the Island's texts are listed under (`tone::look_behind`).
const NAME: &str = "island";

/// The place it opens to, in DIP: as wide as the panel, and down to the
/// tallest one (src/island/shape.ts, `PANEL` and `BODY`).
const OPEN_WIDTH: f64 = 400.0;
const OPEN_HEIGHT: f64 = 424.0;
/// A closed surface is 44 high (`COMPACT`); one that is taller is open.
const CLOSED_HEIGHT: f64 = 46.0;
/// This far from the surface nothing is its own, in DIP: a hair of its edge
/// may be. (Its shadow falls further and darkens a light window a little,
/// not enough to change which ink is read.)
const EDGE: f64 = 4.0;
/// How many pixels a DIP has at the scale most screens are at: how much of a
/// thin letter Windows leaves goes by it (`popup_look_drawn`).
const DRAWN: f64 = 1.25;
/// So far to its left and right it is looked for an edge behind it, in DIP:
/// a button of a title bar is less than half of that.
const BESIDE: f64 = 44.0;
/// The rows there are taken so many DIP at a time, and so much of the pill's
/// top and bottom has no text.
const BAND: f64 = 4.0;

#[expect(clippy::cast_possible_truncation)] // A screen's pixels fit an i32.
fn px(dip: f64, scale: f64) -> i32 {
    (dip * scale).round() as i32
}

/// Whether a surface from `top` to `bottom` (physical pixels) is open.
#[must_use]
pub fn is_open(top: i32, bottom: i32, scale: f64) -> bool {
    bottom - top > px(CLOSED_HEIGHT, scale)
}

/// The place the surface `closed` opens to: from its top down, around its
/// middle, and never less than it has.
#[must_use]
pub fn opens_to(closed: Rect, scale: f64) -> Rect {
    let middle = i32::midpoint(closed.left, closed.right);
    let half = px(OPEN_WIDTH / 2.0, scale);
    Rect {
        left: closed.left.min(middle - half),
        top: closed.top,
        right: closed.right.max(middle + half),
        bottom: closed.bottom.max(closed.top + px(OPEN_HEIGHT, scale)),
    }
}

/// The surface with the edge that may still be its own.
#[must_use]
pub fn hides(surface: Rect, scale: f64) -> Rect {
    let edge = px(EDGE, scale);
    Rect {
        left: surface.left - edge,
        top: surface.top - edge,
        right: surface.right + edge,
        bottom: surface.bottom + edge,
    }
}

/// The place to read for `closed`'s look while its surface is at `hidden`:
/// all it opens to, and what is beside it.
#[must_use]
pub fn reads(closed: Rect, hidden: Rect, scale: f64) -> Rect {
    let place = opens_to(closed, scale);
    Rect {
        left: place.left.min(hidden.left - px(BESIDE, scale)),
        right: place.right.max(hidden.right + px(BESIDE, scale)),
        ..place
    }
}

/// The columns of `place` out of the picture of `area` ([`reads`]), which has
/// the same rows, and how many they are.
#[must_use]
pub fn columns(bgra: &[u8], area: Rect, place: Rect) -> Option<(Vec<u8>, u32)> {
    let bytes = |pixels: i32| usize::try_from(pixels).ok().map(|pixels| pixels * 4);
    let (row, from) = (bytes(area.width())?, bytes(place.left - area.left)?);
    let to = from + bytes(place.width())?;
    let rows = bgra.chunks_exact(row).filter_map(|row| row.get(from..to));
    let across = u32::try_from(place.width()).ok()?;
    Some((rows.flatten().copied().collect(), across))
}

/// The ground the pill `closed` stands on, from its top down to its bottom:
/// of each band the colour in the middle of all there are, so that words and
/// signs on it don't count. While the Island is at `hidden` the one right
/// beside it, left and right. `bgra` is the screen at `area` ([`reads`]).
#[must_use]
pub fn beside(bgra: &[u8], area: Rect, closed: Rect, hidden: Option<Rect>, scale: f64) -> Beside {
    let (reach, band) = (px(BESIDE, scale), px(BAND, scale).max(1));
    let places: Vec<_> = match hidden {
        Some(on) => vec![(on.left - reach, on.left), (on.right, on.right + reach)],
        None => (closed.left..closed.right)
            .step_by(usize::try_from(reach).unwrap_or(1).max(1))
            .map(|left| (left, (left + reach).min(closed.right)))
            .collect(),
    };
    let mut grounds = Vec::new();
    let mut top = closed.top + band;
    while top + band <= closed.bottom - band {
        for &(left, right) in &places {
            let on = Rect {
                left,
                top,
                right,
                bottom: top + band,
            };
            grounds.extend(ground(bgra, area, on));
        }
        top += band;
    }
    Beside { grounds, scale }
}

/// What the pill stands on, as far as that can be seen ([`beside`]), and how
/// many pixels a DIP has there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Beside {
    grounds: Vec<Linear>,
    scale: f64,
}

/// The colour in the middle of all in `on`, channel by channel; `None` where
/// it isn't all in the picture of `area`.
fn ground(bgra: &[u8], area: Rect, on: Rect) -> Option<Linear> {
    if area.intersection(&on) != Some(on) {
        return None;
    }
    let mut channels: [Vec<u8>; 3] = Default::default();
    for y in on.top..on.bottom {
        for x in on.left..on.right {
            let at = i64::from(y - area.top) * i64::from(area.width()) + i64::from(x - area.left);
            let at = usize::try_from(at * 4).ok()?;
            let pixel = bgra.get(at..at + 3)?;
            for (channel, value) in channels.iter_mut().zip([pixel[2], pixel[1], pixel[0]]) {
                channel.push(value);
            }
        }
    }
    Some(Linear::from_rgb(channels.map(|mut all| {
        let middle = all.len() / 2;
        *all.select_nth_unstable(middle).1
    })))
}

/// What the screen shows at the place the Island opens to, in cells.
#[derive(Clone, Debug, PartialEq)]
pub struct Sight {
    place: Rect,
    /// A cell's side, in pixels.
    cell: i32,
    across: i32,
    /// Row by row; `None` where the Island itself was in the way.
    cells: Vec<Option<Linear>>,
    /// What is right beside it then ([`beside`]).
    beside: Beside,
}

impl Sight {
    /// `cells` as `win::screen::cells_in` gives them for `place`. What
    /// meets `hidden`, the Island's own surface, is not taken.
    #[must_use]
    pub fn new(place: Rect, cell: u32, cells: Vec<Linear>, hidden: Option<Rect>) -> Self {
        let cell = i32::try_from(cell).unwrap_or(16).max(1);
        let mut sight = Self {
            place,
            cell,
            across: (place.width().max(1) + cell - 1) / cell,
            cells: cells.into_iter().map(Some).collect(),
            beside: Beside::default(),
        };
        if let Some(hidden) = hidden {
            for at in 0..sight.cells.len() {
                if sight.at(at).intersection(&hidden).is_some() {
                    sight.cells[at] = None;
                }
            }
        }
        sight
    }

    /// With what the pill stands on ([`beside`]).
    #[must_use]
    pub fn and_beside(self, beside: Beside) -> Self {
        Self { beside, ..self }
    }

    /// Where the cell `at` is on the screen.
    fn at(&self, at: usize) -> Rect {
        let at = i32::try_from(at).unwrap_or(i32::MAX);
        let left = self.place.left + at % self.across * self.cell;
        let top = self.place.top + at / self.across * self.cell;
        Rect {
            left,
            top,
            right: left + self.cell,
            bottom: top + self.cell,
        }
    }

    /// What it saw in `area`.
    #[must_use]
    pub fn within(&self, area: Rect) -> Vec<Linear> {
        let cells = self.cells.iter().enumerate();
        cells
            .filter_map(|(at, cell)| {
                let cell = (*cell)?;
                self.at(at).intersection(&area).map(|_| cell)
            })
            .collect()
    }

    /// All it saw.
    #[must_use]
    pub fn all(&self) -> Vec<Linear> {
        self.cells.iter().flatten().copied().collect()
    }

    /// What a closed surface at `closed` stands on: what was seen there, or
    /// with the Island in the way the row right under it, the nearest place
    /// it does not cover.
    #[must_use]
    pub fn behind(&self, closed: Rect) -> Vec<Linear> {
        let there = self.within(closed);
        if !there.is_empty() {
            return there;
        }
        let under = (0..self.cells.len())
            .filter(|at| self.cells[*at].is_some())
            .map(|at| self.at(at))
            .find(|cell| cell.top >= closed.bottom && cell.left < closed.right);
        under.map_or_else(Vec::new, |row| {
            self.within(Rect {
                top: row.top,
                bottom: row.bottom,
                ..closed
            })
        })
    }
}

/// What the look is worked out with beside what is behind.
#[derive(Clone, Copy, Debug)]
pub struct By {
    pub glass: GlassSettings,
    pub apps_dark: bool,
    pub scene: &'static str,
}

impl By {
    /// The one tone for both sizes. `closed` and `opened`: what is behind
    /// each. `desktop`: nothing but the wallpaper is, and these are the
    /// wallpaper's own colours, without its icons.
    #[must_use]
    pub fn tone(&self, closed: &[Linear], opened: &[Linear], desktop: bool) -> Tone {
        if let Some(asked) = self.glass.tone.asked(self.apps_dark) {
            return asked;
        }
        // Closed over a window: as every popup picks its own.
        let first = if desktop {
            self.whole(closed)
        } else {
            popup_look(self.glass, closed, self.apps_dark, NAME, self.scene)
                .look
                .tone
        };
        let opens_dark = !opened.is_empty() && self.whole(opened).is_dark();
        Tone::from_dark(first.is_dark() || opens_dark)
    }

    /// The tone for `cells` taken together, as the dock's is picked.
    fn whole(&self, cells: &[Linear]) -> Tone {
        let count = f64::from(u32::try_from(cells.len()).unwrap_or(u32::MAX));
        let mean = (!cells.is_empty()).then(|| {
            Linear([0, 1, 2].map(|at| cells.iter().map(|c| c.0[at]).sum::<f64>() / count))
        });
        desk_look(self.glass, mean, self.apps_dark).tone
    }

    /// The glass that has the Island's texts read over `cells` in `tone`, in
    /// percent of glass/guard; 0 where the style's own does. Nothing seen:
    /// what reads over anything.
    #[must_use]
    pub fn guard(&self, tone: Tone, cells: &[Linear]) -> u8 {
        self.glass(tone, cells).guard
    }

    /// [`By::guard`], and the least contrast its texts have there with it.
    fn glass(&self, tone: Tone, cells: &[Linear]) -> Glass {
        let (glass, dark, scene) = (self.asking(tone), self.apps_dark, self.scene);
        // More only in a tone picked by hand: on Auto Clear stays as it was.
        Glass::of(&if self.glass.tone == ToneChoice::Auto {
            popup_look(glass, cells, dark, NAME, scene)
        } else {
            popup_look_drawn(glass, cells, dark, NAME, scene, DRAWN)
        })
    }

    /// The closed pill where a window's edge runs behind it, so that one side
    /// of it takes more glass and the other none (KD-557): as much as its own
    /// lines need on both. Also where they don't read on the `tone` and the
    /// `guard` that what else was seen asks for. `None` everywhere else.
    fn over_edge(
        &self,
        (tone, guard): (Tone, u8),
        beside: &Beside,
        opened: &[Linear],
    ) -> Option<(Tone, Glass)> {
        let Beside { grounds, scale } = beside;
        if grounds.is_empty() {
            return None;
        }
        let look = |tone, has, on: &[Linear]| {
            let has = Some(has).filter(|has| *has > 0);
            Glass::of(&pill_look(self.glass, (tone, has), on, self.scene, *scale))
        };
        let read = look(tone, guard, grounds).guard == guard;
        let tone = self.tone(grounds, opened, false);
        let bare = |ground: &&Linear| look(tone, 0, std::slice::from_ref(*ground)).guard == 0;
        let clear = grounds.iter().filter(bare).count();
        let edge = clear > 0 && clear < grounds.len();
        (edge || !read).then(|| (tone, look(tone, 0, grounds)))
    }

    /// The same over the bare desktop's own `cells`, closed or `open`.
    fn on_desktop(&self, tone: Tone, cells: &[Linear], open: bool) -> Glass {
        let glass = self.asking(tone);
        Glass::of(&desktop_look(
            glass,
            cells,
            self.apps_dark,
            NAME,
            self.scene,
            open,
            self.glass.tone != ToneChoice::Auto,
        ))
    }

    fn asking(&self, tone: Tone) -> GlassSettings {
        GlassSettings {
            tone: match tone {
                Tone::Light => ToneChoice::Light,
                Tone::Dark => ToneChoice::Dark,
            },
            ..self.glass
        }
    }

    /// Whether the wallpaper's colours are all this look needs, so that the
    /// screen needn't be read.
    #[must_use]
    pub fn reads_paper(&self, bare: &Bare) -> bool {
        let both = [bare.closed.as_ref(), bare.opened.as_ref()];
        self.is_clear() && both.into_iter().all(|paper| known(paper).is_some())
    }

    /// Clear and Prism are clear on the desktop; Frost has a look of its own.
    fn is_clear(&self) -> bool {
        matches!(self.glass.style, GlassStyle::Clear | GlassStyle::Prism)
    }
}

/// What the Island is in: a tone, how much of glass/guard (percent), and
/// how strong the help right behind its texts is (`TextLook::help`), where
/// that is all the glass it may have over the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub tone: Tone,
    pub guard: u8,
    pub help: u8,
}

/// The glass and the help a look has, and the least contrast its texts have
/// on that glass alone.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Glass {
    guard: u8,
    help: u8,
    worst: f64,
}

impl Glass {
    fn of(on: &PopupLook) -> Self {
        Self {
            guard: on.look.guard.unwrap_or(0),
            help: on.look.help,
            worst: on.worst,
        }
    }

    /// More glass first; then more help.
    fn strength(self) -> (u8, u8) {
        (self.guard, self.help)
    }
}

/// The wallpaper's own colours behind the pill and behind the place it
/// opens to, each where no window is; empty where the wallpaper isn't known.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bare {
    pub closed: Option<Vec<Linear>>,
    pub opened: Option<Vec<Linear>>,
}

/// Whether one of the desktop's icons, or a text of a widget on the desktop,
/// lies behind it and shows through its glass
/// (`kaleo_core::glass::names`): behind the pill, and behind the place
/// it opens to. Both are known before it opens, so the open one's covers
/// come with its texts and not after them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Names {
    pub closed: bool,
    pub opened: bool,
}

/// The Island's look from one reading of the screen to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    look: Look,
    /// The least contrast its texts have over what it was picked for.
    worst: f64,
    /// The pill, as it was read.
    closed: Rect,
    /// What was last seen of the place it opens to.
    sight: Sight,
    /// The window under that place.
    under: Option<Under>,
    bare: Bare,
    open: bool,
    /// How many of the cells the surface had covered when its glass was
    /// last worked out; all of them where that doesn't matter.
    covered: usize,
}

impl Kept {
    /// Read while it is closed: `sight`, of the place the pill at `closed`
    /// opens to, with the window `under` that place, and the wallpaper's
    /// colours where there is none. A new wallpaper is known before it is on
    /// the screen: `sight` is empty then.
    #[must_use]
    pub fn read(by: &By, closed: Rect, sight: Sight, under: Option<Under>, bare: Bare) -> Self {
        let mut behind = sight.behind(closed);
        let opened = known(bare.opened.as_ref()).map_or_else(|| sight.all(), <[_]>::to_vec);
        let (tone, glass) = match (&bare.closed, by.is_clear()) {
            (Some(paper), true) => {
                let paper = known(Some(paper)).unwrap_or(&behind);
                let tone = by.tone(paper, &opened, true);
                (tone, by.on_desktop(tone, paper, false))
            }
            (Some(paper), false) => {
                let on = known(Some(paper)).unwrap_or(&behind);
                let tone = by.tone(on, &opened, true);
                // The pill in the way of its own reading: the wallpaper is
                // known behind it, the row under it says whether anything
                // lies on it.
                behind.extend_from_slice(paper);
                (tone, by.glass(tone, &behind))
            }
            (None, _) => {
                let tone = by.tone(&behind, &opened, false);
                let glass = by.glass(tone, &behind);
                by.over_edge((tone, glass.guard), &sight.beside, &opened)
                    .unwrap_or((tone, glass))
            }
        };
        Self {
            look: Look {
                tone,
                guard: glass.guard,
                help: glass.help,
            },
            worst: glass.worst,
            closed,
            sight,
            under,
            bare,
            open: false,
            covered: 0,
        }
    }

    #[must_use]
    pub fn look(&self) -> Look {
        self.look
    }

    #[must_use]
    pub fn worst(&self) -> f64 {
        self.worst
    }

    /// Whether the picture or the name of one of `icons` lies behind it, `None`
    /// where Windows never said, or one of `texts`, those of the widgets on the desktop
    /// (KD-497). A widget none of whose texts lies there is no more than
    /// glass on the wallpaper. Not where a window covers the desktop, nor through Frost and
    /// Solid.
    #[must_use]
    pub fn names(&self, by: &By, icons: Option<&[Placed]>, texts: &[Rect]) -> Names {
        let on = |bare: bool, area| {
            let written = names::behind(icons, &[area])
                || texts.iter().any(|text| text.intersection(&area).is_some());
            bare && by.is_clear() && written
        };
        Names {
            closed: on(self.bare.closed.is_some(), self.closed),
            opened: on(self.bare.opened.is_some(), self.sight.place),
        }
    }

    /// What lies behind the place it opens to and the pill, piece by piece:
    /// its page asks for each shape and each line of it (KD-576).
    #[must_use]
    pub fn over(&self, by: &By, icons: Option<&[Placed]>, texts: &[Rect]) -> Vec<Rect> {
        let Names { closed, opened } = self.names(by, icons, texts);
        let area = match (closed, opened) {
            (_, true) => self.sight.place,
            (true, false) => self.closed,
            (false, false) => return Vec::new(),
        };
        let texts = texts
            .iter()
            .filter(|text| text.intersection(&area).is_some());
        let mut over = names::within(icons, area);
        over.extend(texts);
        over
    }

    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// A window is behind the place it opens to.
    #[must_use]
    pub fn is_over_window(&self) -> bool {
        self.under.is_some()
    }

    /// It begins to open, in the tone it shows.
    pub fn opens(&mut self) {
        self.open = true;
        self.covered = 0;
    }

    /// The surface is at `surface` now, on its way open or at rest there.
    /// `Some` where it needs more glass than it has.
    pub fn covers(&mut self, by: &By, surface: Rect) -> Option<Look> {
        if !self.open {
            return None;
        }
        let needs = self.needs(by, surface)?;
        (needs.strength() > (self.look.guard, self.look.help)).then(|| self.takes(needs))
    }

    /// The glass it needs open at `surface`; `None` where that is what was
    /// last worked out.
    fn needs(&mut self, by: &By, surface: Rect) -> Option<Glass> {
        let tone = self.look.tone;
        let frosted = self.under.is_none() && !by.is_clear();
        // Only Frost depends on how much of the place it covers.
        let behind = frosted.then(|| self.sight.within(surface));
        let covered = behind.as_ref().map_or(usize::MAX, Vec::len);
        if covered <= self.covered {
            return None;
        }
        self.covered = covered;
        Some(match behind {
            Some(behind) => by.glass(tone, &behind),
            None if self.under.is_some() => by.glass(tone, &[]),
            None => {
                let seen = self.sight.all();
                let paper = known(self.bare.opened.as_ref()).unwrap_or(&seen);
                by.on_desktop(tone, paper, true)
            }
        })
    }

    /// Windows says something changed behind it while it is open, with
    /// `under` and `bare` there now. The same window in the same place: what
    /// it has holds. Another window gets the glass that reads over anything,
    /// and where none is left the desktop is seen through it again.
    pub fn changed(&mut self, by: &By, under: Option<Under>, bare: Bare) -> Option<Look> {
        if !self.open || under == self.under {
            return None;
        }
        self.under = under;
        self.again(by, bare)
    }

    /// The wallpaper is another one while it is open. Over a window that
    /// has all of `surface` nothing changed.
    pub fn repainted(&mut self, by: &By, surface: Rect, bare: Bare) -> Option<Look> {
        let hidden = self
            .under
            .is_some_and(|(_, frame)| frame.intersection(&surface) == Some(surface));
        if !self.open || hidden {
            return None;
        }
        self.again(by, bare)
    }

    /// What is behind it now can't be read off the screen through it.
    fn again(&mut self, by: &By, bare: Bare) -> Option<Look> {
        self.bare = bare;
        self.covered = usize::MAX;
        let tone = self.look.tone;
        let needs = if self.under.is_none() && by.is_clear() {
            let paper = known(self.bare.opened.as_ref()).unwrap_or(&[]);
            by.on_desktop(tone, paper, true)
        } else {
            by.glass(tone, &[])
        };
        (needs.strength() != (self.look.guard, self.look.help)).then(|| self.takes(needs))
    }

    fn takes(&mut self, glass: Glass) -> Look {
        self.look.guard = glass.guard;
        self.look.help = glass.help;
        self.worst = glass.worst;
        self.look
    }
}

/// The wallpaper's colours, where they are known.
fn known(paper: Option<&Vec<Linear>>) -> Option<&[Linear]> {
    paper.map(Vec::as_slice).filter(|cells| !cells.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glass::{DESKTOP_MOST, DESKTOP_OPEN_MOST};

    const AUTO: By = By {
        glass: GlassSettings {
            style: crate::glass::GlassStyle::Clear,
            tone: ToneChoice::Auto,
        },
        apps_dark: false,
        scene: "game",
    };
    /// Game's own wallpaper, about.
    const DARK_RED: [u8; 3] = [40, 10, 14];
    const PALE: [u8; 3] = [226, 222, 214];
    const CELL: u32 = 16;
    /// The pill, 200 wide, at 100% on a screen of 1920.
    const PILL: Rect = Rect {
        left: 860,
        top: 16,
        right: 1060,
        bottom: 60,
    };

    /// The place the pill opens to, in one colour, with `names` in light
    /// grey: rows of the desktop's icons' names, in pixels from its top.
    fn desktop(ground: [u8; 3], names: &[i32], hidden: Option<Rect>) -> Sight {
        let place = opens_to(PILL, 1.0);
        let side = i32::try_from(CELL).unwrap_or(16);
        let (across, down) = (place.width() / side, (place.height() + side - 1) / side);
        let cells = (0..down)
            .flat_map(|row| (0..across).map(move |column| (row, column)))
            .map(|(row, column)| {
                let name = names.iter().any(|top| top / side == row) && column % 5 > 1;
                Linear::from_rgb(if name { [206, 204, 205] } else { ground })
            })
            .collect();
        Sight::new(place, CELL, cells, hidden)
    }

    fn flat(colour: [u8; 3]) -> Vec<Linear> {
        vec![Linear::from_rgb(colour); 24]
    }

    /// How it was until KD-441: read afresh under the lower edge of the
    /// surface once it had opened, by the popups' rule.
    fn as_it_was(sight: &Sight, open: Rect) -> (Tone, u8) {
        let strip = Rect {
            top: open.bottom + 6,
            bottom: open.bottom + 22,
            ..open
        };
        let look = popup_look(
            AUTO.glass,
            &sight.within(strip),
            AUTO.apps_dark,
            NAME,
            AUTO.scene,
        )
        .look;
        (look.tone, look.guard.unwrap_or(0))
    }

    #[test]
    fn over_icons_on_a_dark_wallpaper_it_opens_in_the_tone_it_had() {
        // The owner's PC, 26 December: 5 of 13 openings ended light.
        let open = Rect {
            left: 760,
            right: 1160,
            bottom: 400,
            ..PILL
        };
        let sight = desktop(DARK_RED, &[90, 190, 290, 392], None);
        assert_eq!(as_it_was(&sight, open), (Tone::Light, 82));

        let mut kept = Kept::read(&AUTO, PILL, sight, None, bare(DARK_RED));
        let plain = Look {
            tone: Tone::Dark,
            guard: 0,
            help: 0,
        };
        assert_eq!(kept.look(), plain);
        kept.opens();
        assert_eq!(kept.covers(&AUTO, open), None);
        assert_eq!(kept.look(), plain);
    }

    #[test]
    fn an_icon_behind_it_is_covered_where_it_lies() {
        let icon = |top| {
            let place = Rect {
                left: 940,
                top,
                right: 1040,
                bottom: top + 100,
            };
            Placed {
                picture: place,
                name: place,
                whole: place,
            }
        };
        let desk = |by: &By, bare| Kept::read(by, PILL, desktop(DARK_RED, &[], None), None, bare);
        let kept = desk(&AUTO, bare(DARK_RED));
        let names = |icons: Option<&[Placed]>| {
            let Names { closed, opened } = kept.names(&AUTO, icons, &[]);
            (closed, opened)
        };
        assert_eq!(names(Some(&[icon(20)])), (true, true));
        assert_eq!(names(Some(&[icon(80)])), (false, true), "under the pill");
        assert_eq!(names(Some(&[icon(700)])), (false, false));
        assert_eq!(names(Some(&[])), (false, false));
        assert_eq!(names(None), (true, true), "Windows never said");
        let over = |icons: Option<&[Placed]>| kept.over(&AUTO, icons, &[]);
        assert_eq!(over(Some(&[icon(80), icon(700)])), [icon(80).name; 2]);
        assert_eq!(over(Some(&[icon(700)])), []);
        assert_eq!(over(None), [kept.sight.place]);

        // Over a window the desktop doesn't show; Frost doesn't let it.
        let icons = [icon(20)];
        let over = desk(&AUTO, Bare::default());
        assert_eq!(
            over.names(&AUTO, Some(&icons), &[icons[0].name]),
            Names::default()
        );
        let frost = By {
            glass: GlassSettings {
                style: GlassStyle::Frost,
                ..AUTO.glass
            },
            ..AUTO
        };
        let frosted = desk(&frost, bare(DARK_RED));
        assert_eq!(
            frosted.names(&frost, Some(&icons), &[icons[0].name]),
            Names::default()
        );
    }

    #[test]
    fn a_new_wallpaper_is_another_tone() {
        for (from, to, wanted) in [(PALE, DARK_RED, Tone::Dark), (DARK_RED, PALE, Tone::Light)] {
            let (was, now) = (flat(from), flat(to));
            assert_ne!(AUTO.tone(&was, &was, true), wanted);
            assert_eq!(AUTO.tone(&now, &now, true), wanted);
            assert_eq!(AUTO.guard(wanted, &now), 0);
        }
    }

    #[test]
    fn it_is_light_only_where_the_place_it_opens_to_is_light_too() {
        let (pale, dark) = (flat(PALE), flat(DARK_RED));
        for bare in [true, false] {
            assert_eq!(AUTO.tone(&pale, &pale, bare), Tone::Light);
            assert_eq!(AUTO.tone(&dark, &dark, bare), Tone::Dark);
            // A light sky over dark hills, a light title bar over a dark page.
            assert_eq!(AUTO.tone(&pale, &dark, bare), Tone::Dark);
            // A dark title bar over a white page.
            assert_eq!(AUTO.tone(&dark, &pale, bare), Tone::Dark);
        }
        // One dark picture in a light page doesn't turn it.
        let mut sheet = flat(PALE);
        sheet[3] = Linear::from_rgb(DARK_RED);
        assert_eq!(AUTO.tone(&pale, &sheet, false), Tone::Light);
    }

    #[test]
    fn a_tone_that_was_asked_for_stays() {
        let light = By {
            glass: GlassSettings {
                tone: ToneChoice::Light,
                ..AUTO.glass
            },
            ..AUTO
        };
        let dark = flat(DARK_RED);
        assert_eq!(light.tone(&dark, &dark, true), Tone::Light);
        assert!(light.guard(Tone::Light, &dark) >= 62);
    }

    #[test]
    fn what_cannot_be_seen_gets_the_most_glass_and_more_of_it_never_less() {
        for tone in [Tone::Light, Tone::Dark] {
            let unread = AUTO.guard(tone, &[]);
            let mut cells = Vec::new();
            let mut last = 0;
            for step in 0..=5_u8 {
                let grey = if tone.is_dark() {
                    step * 51
                } else {
                    255 - step * 51
                };
                cells.push(Linear::from_rgb([grey; 3]));
                let guard = AUTO.guard(tone, &cells);
                assert!(guard >= last && guard <= unread, "{tone:?} {grey}: {guard}");
                last = guard;
            }
            assert_eq!(last, unread);
        }
    }

    #[test]
    fn the_pill_in_the_way_is_not_read_as_what_is_behind_it() {
        // On the screen the pill itself is light: over the dark desktop it
        // must not be taken for it.
        let lit = |hidden| {
            let mut sight = desktop(DARK_RED, &[], None);
            for at in 0..sight.cells.len() {
                if sight.at(at).intersection(&PILL).is_some() {
                    sight.cells[at] = Some(Linear::from_rgb(PALE));
                }
            }
            let cells = sight.all();
            Sight::new(sight.place, CELL, cells, hidden)
        };
        let dark = Linear::from_rgb(DARK_RED);
        assert!(lit(None).behind(PILL).iter().any(|cell| *cell != dark));
        let around = lit(Some(hides(PILL, 1.0)));
        assert!(around.within(PILL).is_empty());
        let under = around.behind(PILL);
        assert!(!under.is_empty() && under.iter().all(|cell| *cell == dark));
        assert!(around.all().iter().all(|cell| *cell == dark));
    }

    #[test]
    fn the_place_it_opens_to_holds_every_size_at_every_scale() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let at = |dip: f64| px(dip, scale);
            let pill = |width: f64| Rect {
                left: at(960.0 - width / 2.0),
                top: at(16.0),
                right: at(960.0 + width / 2.0),
                bottom: at(16.0) + at(44.0),
            };
            let place = opens_to(pill(200.0), scale);
            // The panel at its tallest is within, to a pixel.
            assert!(place.left <= at(760.0) + 1 && place.right >= at(1160.0) - 1);
            assert!(place.bottom - place.top >= at(410.0));
            // A pill wider than the panel keeps its own width.
            let wide = opens_to(pill(440.0), scale);
            assert!(wide.left <= at(740.0) && wide.right >= at(1180.0));
            // The pill is closed, the smallest open level (64) is not.
            assert!(!is_open(at(16.0), at(16.0) + at(44.0) + 1, scale));
            assert!(is_open(at(16.0), at(16.0) + at(64.0) - 1, scale));
        }
    }

    fn bare(colour: [u8; 3]) -> Bare {
        Bare {
            closed: Some(flat(colour)),
            opened: Some(flat(colour)),
        }
    }

    /// The surface `tall` DIP high, as wide as the panel once it is open.
    fn surface(tall: i32) -> Rect {
        let wide = if tall > 44 { 200 } else { 100 };
        Rect {
            left: 960 - wide,
            right: 960 + wide,
            bottom: PILL.top + tall,
            ..PILL
        }
    }

    /// Opens to 410 and closes again, as the page draws it, and gives each
    /// look it had on the way.
    fn open_and_close(kept: &mut Kept) -> Vec<Look> {
        let mut looks = vec![kept.look()];
        kept.opens();
        let down = (44..=410).rev().step_by(17);
        for tall in (48..=410).step_by(11).chain([410]).chain(down) {
            looks.extend(kept.covers(&AUTO, surface(tall)));
        }
        looks
    }

    fn empty() -> Sight {
        Sight::new(opens_to(PILL, 1.0), CELL, Vec::new(), None)
    }

    const WINDOW: Under = (
        7,
        Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
    );

    #[test]
    fn ten_openings_over_the_icons_keep_the_tone_and_stay_clear() {
        let hidden = Some(hides(PILL, 1.0));
        for colour in [DARK_RED, PALE] {
            for _ in 0..10 {
                let sight = desktop(colour, &[20, 90, 190, 290, 392], hidden);
                let mut kept = Kept::read(&AUTO, PILL, sight, None, bare(colour));
                assert!(!kept.is_open());
                let looks = open_and_close(&mut kept);
                assert!(
                    looks.iter().all(|look| look.tone == kept.look().tone),
                    "{looks:?}"
                );
                assert!(looks[0].guard <= DESKTOP_MOST, "{looks:?}");
                assert!(kept.look().guard <= DESKTOP_OPEN_MOST, "{looks:?}");
                assert!(kept.is_open());
            }
        }
    }

    /// Whatever the wallpaper, in any tone: closed at most 30, open at most
    /// 60, and the same names or none (KD-443).
    #[test]
    fn on_any_wallpaper_it_is_clear() {
        let steps = [0, 64, 128, 192, 255];
        for choice in [ToneChoice::Auto, ToneChoice::Light, ToneChoice::Dark] {
            for style in [GlassStyle::Clear, GlassStyle::Prism] {
                let by = By {
                    glass: GlassSettings {
                        style,
                        tone: choice,
                    },
                    ..AUTO
                };
                for nth in 0..125 {
                    let colour = [steps[nth / 25], steps[nth / 5 % 5], steps[nth % 5]];
                    let mut mixed = flat(colour);
                    mixed.extend(flat(DARK_RED));
                    let paper = Bare {
                        closed: Some(mixed.clone()),
                        opened: Some(mixed),
                    };
                    let mut kept = Kept::read(&by, PILL, empty(), None, paper);
                    assert!(kept.look().guard <= DESKTOP_MOST, "{colour:?} {kept:?}");
                    kept.opens();
                    kept.covers(&by, surface(410));
                    assert!(
                        kept.look().guard <= DESKTOP_OPEN_MOST,
                        "{colour:?} {kept:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn open_over_a_window_its_words_do_not_read_through_it() {
        // KD-446: a white page with words under the open card had 62.
        for colour in [PALE, DARK_RED] {
            let sight = desktop(colour, &[], Some(hides(PILL, 1.0)));
            let mut kept = Kept::read(&AUTO, PILL, sight, Some(WINDOW), Bare::default());
            assert_eq!(kept.look().guard, 0);
            let looks = open_and_close(&mut kept);
            let last = looks[looks.len() - 1];
            assert_eq!(last.tone, looks[0].tone);
            assert_eq!(last.guard, AUTO.guard(last.tone, &[]));
            assert_eq!(looks.len(), 2, "all of it as it begins to open: {looks:?}");
        }
    }

    /// A window lower on the screen, under the place it opens to and not
    /// under the pill: closed it is on the desktop.
    #[test]
    fn a_window_under_the_pill_alone_counts_while_it_is_closed() {
        let sight = desktop(PALE, &[20], None);
        let paper = Bare {
            closed: Some(flat([90, 90, 90])),
            opened: None,
        };
        let mut kept = Kept::read(&AUTO, PILL, sight, Some(WINDOW), paper);
        assert!(kept.look().guard <= DESKTOP_MOST);
        kept.opens();
        let open = kept.covers(&AUTO, surface(410));
        assert_eq!(
            open.map(|look| look.guard),
            Some(AUTO.guard(kept.look().tone, &[]))
        );
    }

    #[test]
    fn what_comes_under_it_while_it_is_open_gets_glass_that_reads_over_anything() {
        let other: Under = (8, WINDOW.1);
        let read = |under: Option<Under>| {
            let sight = desktop(DARK_RED, &[], None);
            let paper = if under.is_some() {
                Bare::default()
            } else {
                bare(DARK_RED)
            };
            let mut kept = Kept::read(&AUTO, PILL, sight, under, paper);
            kept.opens();
            kept.covers(&AUTO, surface(410));
            kept
        };
        let most = AUTO.guard(Tone::Dark, &[]);
        let mut kept = read(None);
        assert_eq!(kept.look().guard, 0);
        assert_eq!(kept.changed(&AUTO, None, bare(DARK_RED)), None);
        let look = kept.changed(&AUTO, Some(WINDOW), Bare::default());
        assert_eq!(look.map(|look| look.guard), Some(most));
        // Another one: it has that glass already.
        assert_eq!(kept.changed(&AUTO, Some(other), Bare::default()), None);
        assert_eq!(kept.covers(&AUTO, surface(410)), None);
        // And clear again once it is gone.
        let look = kept.changed(&AUTO, None, bare(DARK_RED));
        assert_eq!(look.map(|look| look.guard), Some(0));

        // Another wallpaper: only where it can be seen behind it, and never
        // in another tone while it is open.
        assert_eq!(
            read(Some(WINDOW)).repainted(&AUTO, surface(410), Bare::default()),
            None
        );
        let grown = read(None).repainted(&AUTO, surface(410), bare(PALE));
        assert!(
            grown.is_some_and(
                |look| look.tone == Tone::Dark && (1..=DESKTOP_OPEN_MOST).contains(&look.guard)
            ),
            "{grown:?}"
        );

        // Closed, a change is for a new reading, not for more glass.
        let sight = desktop(DARK_RED, &[], None);
        let mut closed = Kept::read(&AUTO, PILL, sight, Some(WINDOW), Bare::default());
        assert_eq!(closed.changed(&AUTO, Some(other), Bare::default()), None);
        assert_eq!(closed.repainted(&AUTO, PILL, bare(PALE)), None);
        assert_eq!(closed.covers(&AUTO, surface(410)), None);
    }

    #[test]
    fn ten_scene_changes_with_nothing_else_moved_each_turn_it() {
        for scene in 0..10 {
            let (colour, dark) = if scene % 2 == 0 {
                (DARK_RED, true)
            } else {
                (PALE, false)
            };
            let mut kept = Kept::read(&AUTO, PILL, empty(), None, bare(colour));
            let known = kept.look();
            assert_eq!((known.tone.is_dark(), known.guard), (dark, 0));
            // It may open before the picture stands still.
            kept.opens();
            assert_eq!(kept.covers(&AUTO, surface(410)), None);
            // Read once it does: the same.
            let sight = desktop(colour, &[20], Some(hides(PILL, 1.0)));
            let read = Kept::read(&AUTO, PILL, sight, None, bare(colour));
            assert_eq!(read.look(), known);
        }
    }

    #[test]
    fn a_screen_that_cannot_be_read_is_a_plate_only_over_a_window() {
        let mut over = Kept::read(&AUTO, PILL, empty(), Some(WINDOW), Bare::default());
        assert_eq!(over.look().guard, AUTO.guard(over.look().tone, &[]));
        over.opens();
        assert_eq!(over.covers(&AUTO, surface(410)), None);

        let unknown = Bare {
            closed: Some(Vec::new()),
            opened: Some(Vec::new()),
        };
        let mut bare = Kept::read(&AUTO, PILL, empty(), None, unknown);
        assert_eq!(bare.look().guard, DESKTOP_MOST);
        bare.opens();
        bare.covers(&AUTO, surface(410));
        assert_eq!(bare.look().guard, DESKTOP_OPEN_MOST);
    }

    #[test]
    fn what_the_glass_may_not_give_a_text_gets_right_behind_it() {
        let light = By {
            glass: GlassSettings {
                tone: ToneChoice::Light,
                ..AUTO.glass
            },
            ..AUTO
        };
        let mut kept = Kept::read(&light, PILL, empty(), None, bare([16, 20, 24]));
        let closed = kept.look();
        assert_eq!((closed.tone, closed.guard), (Tone::Light, DESKTOP_MOST));
        assert!(closed.help > 0, "{closed:?}");
        // Open there may be more glass, so less help does.
        kept.opens();
        kept.covers(&light, surface(410));
        let open = kept.look();
        assert_eq!(open.guard, DESKTOP_OPEN_MOST);
        assert!(open.help < closed.help, "{closed:?} {open:?}");
        println!("light on black: {closed:?} {open:?}");
        // A window comes under it: glass that reads over anything, no help.
        let gone = kept.changed(&light, Some(WINDOW), Bare::default());
        assert!(gone.is_some_and(|look| look.help == 0 && look.guard > DESKTOP_OPEN_MOST));
    }

    /// The stopwatch of Design shots' picture of 26 December, whose name
    /// ran through "of 25 min, round 1".
    #[test]
    fn a_widgets_text_behind_it_is_covered_and_its_empty_glass_is_not() {
        use crate::glass::{Shows, Surface};
        use crate::widgets::{WidgetKind, WidgetSize};

        let kept = Kept::read(
            &AUTO,
            PILL,
            desktop(DARK_RED, &[], None),
            None,
            bare(DARK_RED),
        );
        let names = |left: i32, top: i32| {
            let (width, height) = WidgetSize::S.dip();
            let stopwatch = Surface {
                shows: Shows::Widget(WidgetKind::Stopwatch, WidgetSize::S),
                area: Rect {
                    left,
                    top,
                    right: left + width,
                    bottom: top + height,
                },
            };
            let Names { closed, opened } = kept.names(&AUTO, Some(&[]), &stopwatch.text_boxes());
            (closed, opened)
        };
        assert_eq!(names(940, 8), (true, true));
        // Its glass begins under the pill, its first line below it.
        let first = PILL.bottom - 4;
        assert_eq!(names(940, first), (false, true), "under the pill");
        assert_eq!(names(1500, 8), (false, false), "beside it");
    }

    /// Frost is as it was: read on all that lies there, more of it the
    /// further it opens.
    #[test]
    fn frost_only_gains_glass_as_it_opens() {
        let frost = By {
            glass: GlassSettings {
                style: GlassStyle::Frost,
                ..AUTO.glass
            },
            ..AUTO
        };
        let sight = desktop(DARK_RED, &[90, 190, 290, 392], None);
        let mut kept = Kept::read(&frost, PILL, sight, None, bare(DARK_RED));
        kept.opens();
        let grown: Vec<_> = (48..=410)
            .filter_map(|tall| kept.covers(&frost, surface(tall)))
            .collect();
        assert!(grown.windows(2).all(|two| two[0].guard < two[1].guard));
        assert!(grown.iter().all(|look| look.tone == Tone::Dark));
    }

    /// A window over the whole screen with the pill at rest on it, at 125%,
    /// as the screen is read: `colour` by the pixel's place.
    fn over_window(by: &By, pill: Rect, colour: impl Fn(i32, i32) -> [u8; 3]) -> Kept {
        seen_over(by, pill, true, colour)
    }

    /// The same, or while it isn't on the screen yet.
    fn seen_over(by: &By, pill: Rect, shown: bool, colour: impl Fn(i32, i32) -> [u8; 3]) -> Kept {
        const SCALE: f64 = 1.25;
        let hidden = shown.then(|| hides(pill, SCALE));
        let area = hidden.map_or(opens_to(pill, SCALE), |on| reads(pill, on, SCALE));
        let place = opens_to(pill, SCALE);
        let picture = |on: Rect| -> Vec<u8> {
            let rows = on.top..on.bottom;
            rows.flat_map(|y| (on.left..on.right).map(move |x| (x, y)))
                .flat_map(|(x, y)| {
                    let lies =
                        hidden.is_some_and(|on| on.left <= x && x < on.right && y < on.bottom);
                    let [red, green, blue] = if lies { [120; 3] } else { colour(x, y) };
                    [blue, green, red, 255]
                })
                .collect()
        };
        let size = |pixels: i32| u32::try_from(pixels).unwrap_or(0);
        let (there, across) = columns(&picture(area), area, place).unwrap_or_default();
        assert_eq!((&there, across), (&picture(place), size(place.width())));
        let cells = crate::tone::cells(&there, across, size(place.height()), 20);
        let sight = Sight::new(place, 20, cells, hidden).and_beside(beside(
            &picture(area),
            area,
            pill,
            hidden,
            SCALE,
        ));
        Kept::read(by, pill, sight, Some(WINDOW), Bare::default())
    }

    const LIGHT_BAR: [u8; 3] = [243, 243, 243];
    const DARK_PAGE: [u8; 3] = [24, 24, 28];
    /// The pill at 125%, with a song's title and a timer.
    const SONG: Rect = Rect {
        left: 780,
        top: 20,
        right: 1140,
        bottom: 75,
    };

    /// An app with light tabs over a dark page, or the other way round, and
    /// the edge anywhere behind the pill (KD-557): in every tone its texts
    /// read on both. On test Windows 16 of 30 lines had 1.5 to 1.
    #[test]
    fn over_a_windows_edge_its_texts_read_on_both_sides_of_it() {
        // One narrow, one wider than the place it opens to.
        let wide = Rect {
            left: 660,
            right: 1260,
            ..SONG
        };
        for pill in [SONG, wide] {
            for choice in [ToneChoice::Auto, ToneChoice::Light, ToneChoice::Dark] {
                for (above, below) in [(LIGHT_BAR, DARK_PAGE), (DARK_PAGE, LIGHT_BAR)] {
                    for edge in (SONG.top + 10..SONG.bottom - 10).step_by(5) {
                        let by = By {
                            glass: GlassSettings {
                                tone: choice,
                                ..AUTO.glass
                            },
                            ..AUTO
                        };
                        let kept =
                            over_window(&by, pill, |_, y| if y < edge { above } else { below });
                        let look = kept.look();
                        let both = [above, below].map(Linear::from_rgb);
                        let has = (look.tone, Some(look.guard));
                        let needs = pill_look(by.glass, has, &both, by.scene, 1.25);
                        assert!(look.guard > 0);
                        assert_eq!(needs.look.guard, has.1, "{choice:?} {above:?} {edge}");
                        assert!(look.guard <= 75, "no more than its lines take: {look:?}");
                        // The same before it shows, so that nothing pops.
                        if pill == SONG {
                            let first =
                                seen_over(
                                    &by,
                                    pill,
                                    false,
                                    |_, y| {
                                        if y < edge { above } else { below }
                                    },
                                );
                            assert_eq!(first.look(), look, "{choice:?} {above:?} {edge}");
                        }
                        assert!(kept.worst() >= 4.5, "{choice:?} {edge}: {kept:?}");
                        assert_eq!(choice.asked(false).unwrap_or(look.tone), look.tone);
                    }
                }
            }
        }
    }

    /// Nothing more over a window of one ground, whatever is written on it,
    /// nor once the edge has gone past the pill.
    #[test]
    fn a_window_without_an_edge_behind_it_gets_no_more_glass() {
        for (ground, ink) in [(LIGHT_BAR, DARK_PAGE), (DARK_PAGE, LIGHT_BAR)] {
            // Lines of words left of it, a button in the other colour right.
            let written = |x: i32, y: i32| {
                let word = x < 960 && y % 24 < 12 && x % 5 < 2;
                let button = (1150..1170).contains(&x) && (30..50).contains(&y);
                if word || button { ink } else { ground }
            };
            // As it was: the row under it alone.
            let today = |colour: &dyn Fn(i32, i32) -> [u8; 3]| {
                let kept = over_window(&AUTO, SONG, colour);
                let sight = kept.sight.clone().and_beside(Beside::default());
                let was = Kept::read(&AUTO, SONG, sight, Some(WINDOW), Bare::default());
                (was.look(), kept.look())
            };
            let (was, now) = today(&written);
            assert_eq!(was, now, "{ground:?}");
            let (was, now) = today(&|_, _| ground);
            assert_eq!((was, now.guard), (now, 0), "{ground:?}");
            let past = SONG.bottom + 60;
            let (was, now) = today(&|_, y| if y < past { ground } else { ink });
            assert_eq!(was, now, "{ground:?}, the edge is lower");
        }
    }
}
