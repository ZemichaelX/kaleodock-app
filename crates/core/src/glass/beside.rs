//! What is behind a dock that shows, read without taking the dock away
//! (KD-470).
//!
//! A dock that can lie over windows reads the screen at its place before it
//! comes in (KD-404). A window that comes behind it while it shows can't be
//! read that way: the dock itself is in the picture. So it is read where the
//! dock draws nothing of its own:
//!
//! - **Through its glass**, in the margin between its rim and its icons, on
//!   the side away from the screen's edge. What the glass there is made of
//!   is known, so the colour behind it can be worked out. A magnified icon
//!   reaches into the margin: its place takes what the words beside it stand
//!   on, never the colour of one line of pixels there, which may be a letter
//!   (KD-520).
//! - **Around the glass**, for words only: past both its ends, as high as
//!   the dock is, between it and the screen's edge, and just beyond its
//!   margin. The dock's shadow lies there, so no colour is taken from it.
//!
//! A window can end in the middle of the dock, so that its edge runs along
//! it, through every text of two lines (KD-524). The margin tells of the side
//! away from the screen's edge only. Beyond the window is what Windows says is
//! there: the wallpaper, taken from the picture of it. Another window there,
//! or one that begins in the middle of the dock, can't be told from the
//! margin.
//!
//! From both a picture of the place behind the glass is put together, and
//! the dock's own rule reads that one, as it does before a reveal. What it
//! can't find is a word that lies behind the middle of the dock with none
//! around it.
//!
//! Pixels in, pixels out; Windows is `kaleo_core::win::screen`'s.

use super::made::Made;
use super::readable::{Ground, Same, mixed};
use super::{Rect, Small, whole};
use crate::appbar::{Edge, to_px};

/// The rim and its highlight, in DIP: the margin is read from here on.
pub(super) const RIM: f64 = 3.0;
/// The margin's share of the dock's depth that is always free. The icons
/// begin at 14 percent, and a badge rises over its icon by some of that.
pub(super) const MARGIN: f64 = 0.1;
/// How far past the ends of the glass words are looked for, in DIP: from
/// where the shadow's edge can't be taken for one.
const PAST: (f64, f64) = (8.0, 136.0);
/// How far beyond the margin, away from the screen's edge, in DIP: two
/// lines of text.
const BEYOND: (f64, f64) = (12.0, 48.0);
/// The ground words stand on is the middle one of the colours this far to
/// both sides, in DIP: a line of letters in the margin is dense, and would
/// pass for a colour of its own.
pub(super) const LETTERS: f64 = 12.0;
/// What lies over a magnified icon is its name, in a window of its own: this
/// far to both sides of it, in DIP.
const NAME: f64 = 110.0;

/// So far to both sides of where they are said to be icons can be drawn while
/// they grow or go back, in DIP: about a slot. A big one pushes the others
/// along by less.
const ON_THE_WAY: f64 = 48.0;

/// How large the squares are that are held against the wallpaper, in DIP.
pub(super) const CELL: f64 = 8.0;
/// How much darker the dock's shadow makes what lies around it at most
/// (`--kd-shadow-drop`, Dark).
const SHADOW: f64 = 0.28;

/// The dock as it stands on the screen, in physical pixels.
#[derive(Clone, Debug)]
pub struct Shown {
    pub glass: Rect,
    pub edge: Edge,
    pub scale: f64,
    /// What its glass is made of now ([`super::Desk::dock_made`]).
    pub made: Made,
    /// The icons drawn bigger than at rest.
    pub raised: Vec<Rect>,
    /// A menu, previews or a panel of its own is open beside it.
    pub open: bool,
}

/// A copy of the screen: top-down BGRA of `area`.
#[derive(Clone, Copy, Debug)]
pub struct Shot<'a> {
    pub bgra: &'a [u8],
    pub area: Rect,
}

impl Shot<'_> {
    pub(super) fn at(&self, x: i32, y: i32) -> Option<[u8; 3]> {
        if !self.area.contains(x, y) {
            return None;
        }
        let row = usize::try_from(y - self.area.top).ok()?;
        let column = usize::try_from(x - self.area.left).ok()?;
        let width = usize::try_from(self.area.width()).ok()?;
        let at = (row * width + column) * 4;
        let pixel = self.bgra.get(at..at + 3)?;
        Some([pixel[2], pixel[1], pixel[0]])
    }
}

/// A stretch of the screen by its place along the dock and its depth: 0 is
/// the glass's side away from the screen's edge.
#[derive(Clone, Copy, Debug)]
struct Piece {
    along: (i32, i32),
    deep: (i32, i32),
}

/// What a place along the margin shows of what is behind the glass.
#[derive(Clone, Copy, Debug)]
enum Spot {
    /// The column of this number among the free ones.
    Free(usize),
    /// Something of the dock's own is there: this is the paper beside it.
    Taken([u8; 3]),
}

impl Shown {
    /// The same while its icons grow or go back: the screen is a step behind
    /// what the page says of them, so more is left out around them. Somebody
    /// who moves along the icons without a rest doesn't keep the dock from
    /// being read (KD-520). `None` where next to nothing of the glass is left.
    #[must_use]
    pub fn on_the_way(mut self) -> Option<Self> {
        let more = self.px(ON_THE_WAY);
        let side = self.on_its_side();
        for icon in &mut self.raised {
            if side {
                icon.top -= more;
                icon.bottom += more;
            } else {
                icon.left -= more;
                icon.right += more;
            }
        }
        (self.free().len() >= self.stretch()).then_some(self)
    }

    /// The places along the glass where nothing of the dock's own reaches
    /// into its margin.
    fn free(&self) -> Vec<i32> {
        let (long, deep) = self.size();
        // Its ends are round.
        let ends = deep / 2;
        let raised = self.raised(self.px(RIM));
        let free = |along: &i32| {
            (ends..long - ends).contains(along)
                && !raised.iter().any(|(from, to)| (*from..*to).contains(along))
        };
        (0..long).filter(free).collect()
    }

    /// So many places in a row tell what the letters there stand on.
    fn stretch(&self) -> usize {
        2 * usize::try_from(self.px(LETTERS)).unwrap_or(0) + 1
    }

    const fn on_its_side(&self) -> bool {
        matches!(self.edge, Edge::Left | Edge::Right)
    }

    /// How long and how deep the glass is.
    fn size(&self) -> (i32, i32) {
        if self.on_its_side() {
            (self.glass.height(), self.glass.width())
        } else {
            (self.glass.width(), self.glass.height())
        }
    }

    fn px(&self, dip: f64) -> i32 {
        to_px(dip, self.scale)
    }

    /// The pixel of the screen `along` the dock and `deep` into it.
    fn on_screen(&self, along: i32, deep: i32) -> (i32, i32) {
        let glass = &self.glass;
        match self.edge {
            Edge::Bottom => (glass.left + along, glass.top + deep),
            Edge::Top => (glass.left + along, glass.bottom - 1 - deep),
            Edge::Left => (glass.right - 1 - deep, glass.top + along),
            Edge::Right => (glass.left + deep, glass.top + along),
        }
    }

    /// What of the screen has to be copied.
    #[must_use]
    pub fn place(&self, monitor: Rect) -> Option<Rect> {
        let (past, beyond) = (self.px(PAST.1), self.px(BEYOND.1));
        let (across, down) = if self.on_its_side() {
            (beyond, past)
        } else {
            (past, beyond)
        };
        let grown = Rect {
            left: self.glass.left - across,
            top: self.glass.top - down,
            right: self.glass.right + across,
            bottom: self.glass.bottom + down,
        };
        grown.intersection(&monitor)
    }

    /// Where along the dock its icons are drawn bigger, `more` pixels to
    /// both sides with them.
    fn raised(&self, more: i32) -> Vec<(i32, i32)> {
        self.raised
            .iter()
            .map(|icon| {
                let (from, to) = if self.on_its_side() {
                    (icon.top - self.glass.top, icon.bottom - self.glass.top)
                } else {
                    (icon.left - self.glass.left, icon.right - self.glass.left)
                };
                (from - more, to + more)
            })
            .collect()
    }

    /// The colour behind each place along the glass, read through it: one
    /// row for each pixel the margin is deep. `None` where nothing of it is
    /// free.
    fn through(&self, shot: Shot<'_>) -> Option<Vec<Vec<[u8; 3]>>> {
        let (long, deep) = self.size();
        let from = self.px(RIM);
        let to = whole(f64::from(deep) * MARGIN).max(from + 2);
        let columns = self.free();
        let seen: Vec<Vec<[u8; 3]>> = (from..to)
            .map(|row| {
                let glass = self.made.at(self.edge, (f64::from(row) + 0.5) / self.scale);
                columns
                    .iter()
                    .map(|along| {
                        let (x, y) = self.on_screen(*along, row);
                        behind(shot.at(x, y)?, glass)
                    })
                    .collect()
            })
            .collect::<Option<_>>()?;
        // A stretch of free ones, from the one of number `from`; past other
        // big icons where there are too few between two.
        let many = self.stretch();
        let paper_at = |from: usize| {
            let from = from.min(columns.len().saturating_sub(many));
            let there = from..(from + many).min(columns.len());
            let rows = seen.iter().filter_map(|row| row.get(there.clone()));
            plain(rows.flatten().copied())
        };
        let mut beside = None;
        let places: Vec<Spot> = (0..long)
            .map(|along| {
                let next = columns.partition_point(|column| *column < along);
                if columns.get(next) == Some(&along) {
                    return Some(Spot::Free(next));
                }
                let after = columns.get(next).map_or(i32::MAX, |after| after - along);
                let before = next.checked_sub(1).and_then(|at| columns.get(at));
                let before = before.map_or(i32::MAX, |before| along - before);
                let from = if before <= after {
                    next.saturating_sub(many)
                } else {
                    next
                };
                // A whole stretch has the same ones beside it.
                if beside.is_none_or(|(known, _)| known != from) {
                    beside = Some((from, paper_at(from)?));
                }
                beside.map(|(_, colour)| Spot::Taken(colour))
            })
            .collect::<Option<_>>()?;
        seen.iter()
            .map(|row| {
                let colour = |place: &Spot| match place {
                    Spot::Free(at) => row.get(*at).copied(),
                    Spot::Taken(colour) => Some(*colour),
                };
                places.iter().map(colour).collect()
            })
            .collect()
    }

    /// Where words are looked for around the glass.
    fn around(&self) -> Vec<Piece> {
        let (long, deep) = self.size();
        let (near, far) = (self.px(PAST.0), self.px(PAST.1));
        let mut pieces = vec![
            Piece {
                along: (-far, -near),
                deep: (0, deep),
            },
            Piece {
                along: (long + near, long + far),
                deep: (0, deep),
            },
            // Up to the screen's edge, wherever that is.
            Piece {
                along: (deep / 2, long - deep / 2),
                deep: (deep + 1, deep + self.px(BEYOND.1)),
            },
        ];
        if !self.open {
            let beyond = (-self.px(BEYOND.1), -self.px(BEYOND.0));
            let mut names = self.raised(self.px(NAME));
            names.sort_unstable();
            let mut from = 0;
            for (start, end) in names.into_iter().chain([(long, long)]) {
                if start - from > self.px(PAST.0) {
                    pieces.push(Piece {
                        along: (from, start.min(long)),
                        deep: beyond,
                    });
                }
                from = from.max(end);
            }
        }
        pieces
    }

    /// `piece` as it is on the screen, as far as the window `under` the dock
    /// reaches: where that begins along the dock, and rows of pixels. `None`
    /// where it reaches none of it.
    fn cut(&self, piece: Piece, shot: Shot<'_>, under: Rect) -> Option<(i32, Vec<Vec<[u8; 3]>>)> {
        let seen = |along: i32, deep: i32| {
            let (x, y) = self.on_screen(along, deep);
            shot.at(x, y).filter(|_| under.contains(x, y))
        };
        let (from, to) = piece.along;
        let columns: Vec<i32> = (from..to)
            .filter(|along| (piece.deep.0..piece.deep.1).any(|deep| seen(*along, deep).is_some()))
            .collect();
        let rows: Vec<Vec<_>> = (piece.deep.0..piece.deep.1)
            .filter_map(|deep| columns.iter().map(|along| seen(*along, deep)).collect())
            .collect();
        let first = *columns.first()?;
        (!rows.is_empty()).then_some((first, rows))
    }

    /// The part of the glass `under` covers, as a piece of it.
    fn covered(&self, under: Rect) -> Option<Piece> {
        let glass = &self.glass;
        let there = under.intersection(glass)?;
        let across = (there.left - glass.left, there.right - glass.left);
        let down = (there.top - glass.top, there.bottom - glass.top);
        let turned = |(from, to): (i32, i32), of: i32| (of - to, of - from);
        Some(match self.edge {
            Edge::Bottom => Piece {
                along: across,
                deep: down,
            },
            Edge::Top => Piece {
                along: across,
                deep: turned(down, glass.height()),
            },
            Edge::Left => Piece {
                along: down,
                deep: turned(across, glass.width()),
            },
            Edge::Right => Piece {
                along: down,
                deep: across,
            },
        })
    }

    /// The part of the glass between the end of the window `under` it and the
    /// screen's edge, where the window's edge runs along the dock. What is
    /// there isn't what the margin shows. `None` where the window goes on to
    /// the end, but for a sliver nobody sees.
    fn past(&self, under: Rect) -> Option<Piece> {
        let (_, deep) = self.size();
        let covered = self.covered(under)?;
        let long = covered.along.1 - covered.along.0;
        (long >= self.px(CELL) && covered.deep.1 <= deep - self.px(CELL)).then_some(Piece {
            along: covered.along,
            deep: (covered.deep.1, deep),
        })
    }

    /// The same on the screen: whoever is asked what is there tells
    /// [`Shown::behind`].
    #[must_use]
    pub fn beyond(&self, under: Rect) -> Option<Rect> {
        self.past(under).map(|piece| self.rect(piece))
    }

    /// `piece` on the screen.
    fn rect(&self, piece: Piece) -> Rect {
        let one = self.on_screen(piece.along.0, piece.deep.0);
        let two = self.on_screen(piece.along.1 - 1, piece.deep.1 - 1);
        Rect {
            left: one.0.min(two.0),
            top: one.1.min(two.1),
            right: one.0.max(two.0) + 1,
            bottom: one.1.max(two.1) + 1,
        }
    }

    /// The window begins below the margin: its edge runs along the dock, and
    /// nothing of it shows where the glass is read.
    fn begins_past_the_margin(&self, under: Rect) -> bool {
        let (_, deep) = self.size();
        let margin = whole(f64::from(deep) * MARGIN).max(self.px(RIM) + 2);
        self.covered(under).is_some_and(|covered| {
            covered.along.1 - covered.along.0 >= self.px(CELL)
                && covered.deep.0 >= margin
                && covered.deep.0 <= deep - self.px(CELL)
        })
    }

    /// Lays the `wallpaper` over `rows` at `piece`, square by square.
    fn lay(&self, rows: &mut [Vec<[u8; 3]>], piece: Piece, wallpaper: &Ground) -> Option<()> {
        let side = self.px(CELL).max(1);
        let step = usize::try_from(side).ok()?;
        for deep in (piece.deep.0..piece.deep.1).step_by(step) {
            for along in (piece.along.0..piece.along.1).step_by(step) {
                let cell = Piece {
                    along: (along, (along + side).min(piece.along.1)),
                    deep: (deep, (deep + side).min(piece.deep.1)),
                };
                let colour = wallpaper.average_in(self.rect(cell))?;
                let range = |(from, to): (i32, i32)| {
                    Some(usize::try_from(from).ok()?..usize::try_from(to).ok()?)
                };
                for row in rows.get_mut(range(cell.deep)?)? {
                    row.get_mut(range(cell.along)?)?.fill(colour);
                }
            }
        }
        Some(())
    }

    /// What is behind the glass, with the window `under` there, from what
    /// `shot` shows through it and around it, and from the `wallpaper` where
    /// that window ends before the screen's edge and no other is there
    /// ([`Shown::beyond`]). `None` where it can't be told: nothing of the
    /// glass is free, nothing shows through it, or nobody knows what is
    /// beside the window.
    #[must_use]
    pub fn behind(
        &self,
        shot: Shot<'_>,
        under: Rect,
        wallpaper: Option<&Ground>,
    ) -> Option<Ground> {
        if self.begins_past_the_margin(under) {
            return None;
        }
        let past = self.past(under);
        let wallpaper = match past {
            Some(_) => Some(wallpaper?),
            None => None,
        };
        let through = self.through(shot).filter(|rows| !rows.is_empty())?;
        let (_, deep) = self.size();
        let paper = paper(&through, usize::try_from(self.px(LETTERS)).ok()?);
        let mut rows = vec![paper.clone(); usize::try_from(deep).ok()?];
        let mut bare = past.map(|_| rows.clone());
        if has_words(&through, self.scale) {
            write(&mut rows, &through, 0);
        }
        let around = self.around().into_iter();
        let words = around
            .filter_map(|piece| self.cut(piece, shot, under))
            .filter(|(_, rows)| has_words(rows, self.scale));
        for (along, words) in words {
            write(&mut rows, &words, along);
        }
        if let Some((piece, wallpaper)) = past.zip(wallpaper) {
            self.lay(&mut rows, piece, wallpaper)?;
            // One paper for each place along the dock says nothing here, and
            // a patch must not take the words' colour (KD-563).
            let bare = bare.as_mut()?;
            self.lay(bare, piece, wallpaper)?;
            return Some(self.ground(&rows).without_words(self.ground(bare)));
        }
        Some(self.ground(&rows).on_paper(&paper))
    }

    /// Whether `shot` shows only the `wallpaper` and the desktop's `icons`,
    /// through the glass and around it: the window `under` the dock is clear
    /// there (KD-496).
    #[must_use]
    pub fn only_wallpaper(
        &self,
        shot: Shot<'_>,
        under: Rect,
        wallpaper: &Ground,
        icons: &[Rect],
    ) -> bool {
        let (long, deep) = self.size();
        let from = self.px(RIM);
        let margin = Piece {
            along: (deep / 2, long - deep / 2),
            deep: (from, whole(f64::from(deep) * MARGIN).max(from + 2)),
        };
        let raised = self.raised(self.px(RIM));
        let through = |along: i32, deep: i32| {
            if raised
                .iter()
                .any(|(from, to)| (*from..*to).contains(&along))
            {
                return None;
            }
            let (x, y) = self.on_screen(along, deep);
            let glass = self
                .made
                .at(self.edge, (f64::from(deep) + 0.5) / self.scale);
            behind(shot.at(x, y)?, glass)
        };
        let beside = |along: i32, deep: i32| {
            let (x, y) = self.on_screen(along, deep);
            shot.at(x, y).filter(|_| under.contains(x, y))
        };
        self.is_wallpaper(margin, &through, wallpaper, icons, 0.0) == Some(true)
            && self.around().into_iter().all(|piece| {
                // One that isn't on the screen, or not in the window, says
                // nothing.
                self.is_wallpaper(piece, &beside, wallpaper, icons, SHADOW) != Some(false)
            })
    }

    /// Whether `piece`, with the colours `at` its pixels, is the `wallpaper`.
    /// `None` where nothing of it could be held against it.
    fn is_wallpaper(
        &self,
        piece: Piece,
        at: &dyn Fn(i32, i32) -> Option<[u8; 3]>,
        wallpaper: &Ground,
        icons: &[Rect],
        dim: f64,
    ) -> Option<bool> {
        let side = usize::try_from(self.px(CELL)).ok()?.max(1);
        let mut same = Same::default();
        let mut any = false;
        for along in (piece.along.0..piece.along.1).step_by(side) {
            for deep in (piece.deep.0..piece.deep.1).step_by(side) {
                let to = |from: i32, end: i32| (from + self.px(CELL)).min(end);
                let (last, floor) = (to(along, piece.along.1), to(deep, piece.deep.1));
                let colours: Option<Vec<_>> = (deep..floor)
                    .flat_map(|deep| (along..last).map(move |along| (along, deep)))
                    .map(|(along, deep)| at(along, deep))
                    .collect();
                let Some(seen) = colours.as_deref().and_then(mixed) else {
                    continue;
                };
                let (one, two) = (
                    self.on_screen(along, deep),
                    self.on_screen(last - 1, floor - 1),
                );
                let cell = Rect {
                    left: one.0.min(two.0),
                    top: one.1.min(two.1),
                    right: one.0.max(two.0) + 1,
                    bottom: one.1.max(two.1) + 1,
                };
                any = true;
                same.look(wallpaper, icons, cell, seen, dim);
            }
        }
        // All of it icons: nothing speaks against it.
        any.then(|| same.is_it() || same.is_empty())
    }

    fn ground(&self, rows: &[Vec<[u8; 3]>]) -> Ground {
        let mut bgra = Vec::with_capacity(rows.len() * rows.first().map_or(0, Vec::len) * 4);
        let (width, height) = (self.glass.width(), self.glass.height());
        for y in 0..height {
            for x in 0..width {
                let (along, deep) = match self.edge {
                    Edge::Bottom => (x, y),
                    Edge::Top => (x, height - 1 - y),
                    Edge::Left => (y, width - 1 - x),
                    Edge::Right => (y, x),
                };
                let row = usize::try_from(deep).ok().and_then(|at| rows.get(at));
                let pixel = row.zip(usize::try_from(along).ok());
                let [red, green, blue] = pixel
                    .and_then(|(row, at)| row.get(at).copied())
                    .unwrap_or_default();
                bgra.extend([blue, green, red, 255]);
            }
        }
        seen(&bgra, self.glass, self.scale)
    }
}

/// The ground of `rows` at each place along them, without what is written
/// on it, from the colours up to `near` pixels away. Where none of them has
/// the half of it, small bold letters stand close together, and they can be
/// more than what they stand on (KD-563): that is then what it is a little
/// further around, if any of it is there.
fn paper(rows: &[Vec<[u8; 3]>], near: usize) -> Vec<[u8; 3]> {
    let wide = along(rows, near * WIDER, |_, around| around.plain());
    along(rows, near, |at, around| {
        let own = around.plain().unwrap_or_default();
        let wide = wide.get(at).copied().flatten().unwrap_or(own);
        let letters = around.like(own) * 2 < around.many;
        if letters && around.like(wide) * 10 >= around.many {
            wide
        } else {
            own
        }
    })
}

/// How much further around: a word of Settings' own fits in twice.
const WIDER: usize = 4;

/// `each` place along `rows` with the colours up to `near` pixels away. The
/// next place has all but one column of these: that one goes and another
/// comes (KD-522).
fn along<T>(
    rows: &[Vec<[u8; 3]>],
    near: usize,
    mut each: impl FnMut(usize, &Counts) -> T,
) -> Vec<T> {
    let long = rows.first().map_or(0, Vec::len);
    let column = |at: usize| rows.iter().filter_map(move |row| row.get(at).copied());
    let mut around = Counts::default();
    (0..near.min(long)).for_each(|at| around.add(column(at)));
    (0..long)
        .map(|at| {
            around.add(column(at + near));
            if let Some(gone) = at.checked_sub(near + 1) {
                around.take(column(gone));
            }
            each(at, &around)
        })
        .collect()
}

/// What the letters in `colours` stand on: the middle one, by brightness, of
/// the half that lies closest together. Where lines are dense the middle one
/// of all is already the shade beside a letter.
pub(super) fn plain(colours: impl Iterator<Item = [u8; 3]>) -> Option<[u8; 3]> {
    let mut counts = Counts::default();
    counts.add(colours);
    counts.plain()
}

/// How many colours of each brightness are there, and of each tint of it with
/// their sum. A colour stays whole: red, green and blue counted apart made
/// one of a light page and a dark one that is in neither (KD-536).
struct Counts {
    of: [u32; 256],
    tints: Vec<[Tint; TINTS]>,
    many: u32,
}

#[derive(Clone, Copy, Default)]
struct Tint {
    many: u32,
    sums: [u32; 3],
}

/// Four steps of red by four of blue: with the brightness they say the green.
const TINTS: usize = 16;

/// So far from the middle one a colour is still the same paper, as a camera
/// or a compressed picture has it.
const GRAIN: usize = 2;
/// And so far is still the same where a page shades off a little.
const ALIKE: usize = 8;

fn brightness([red, green, blue]: [u8; 3]) -> usize {
    (2126 * usize::from(red) + 7152 * usize::from(green) + 722 * usize::from(blue)) / 10_000
}

fn tint([red, _, blue]: [u8; 3]) -> usize {
    usize::from(red / 64 * 4 + blue / 64)
}

impl Default for Counts {
    fn default() -> Self {
        Self {
            of: [0; 256],
            tints: vec![[Tint::default(); TINTS]; 256],
            many: 0,
        }
    }
}

impl Counts {
    fn add(&mut self, colours: impl Iterator<Item = [u8; 3]>) {
        for colour in colours {
            let at = brightness(colour);
            self.many += 1;
            self.of[at] += 1;
            let tint = &mut self.tints[at][tint(colour)];
            tint.many += 1;
            for (sum, value) in tint.sums.iter_mut().zip(colour) {
                *sum += u32::from(value);
            }
        }
    }

    /// Some that were added before.
    fn take(&mut self, colours: impl Iterator<Item = [u8; 3]>) {
        for colour in colours {
            let at = brightness(colour);
            self.many -= 1;
            self.of[at] -= 1;
            let tint = &mut self.tints[at][tint(colour)];
            tint.many -= 1;
            for (sum, value) in tint.sums.iter_mut().zip(colour) {
                *sum -= u32::from(value);
            }
        }
    }

    /// How many are about as bright as `colour`.
    fn like(&self, colour: [u8; 3]) -> u32 {
        let at = brightness(colour);
        self.of[at.saturating_sub(ALIKE)..=(at + ALIKE).min(255)]
            .iter()
            .sum()
    }

    /// See [`plain`].
    fn plain(&self) -> Option<[u8; 3]> {
        let half = self.many.div_ceil(2);
        if half == 0 {
            return None;
        }
        let from = self.closest(half);
        let middle = self.middle(from, half / 2);
        let alike = &self.tints[middle.saturating_sub(GRAIN).max(from)..=(middle + GRAIN).min(255)];
        // Two colours can be as bright as each other: the one there is more of.
        let tints = (0..TINTS).map(|at| {
            alike.iter().fold(Tint::default(), |all, tints| Tint {
                many: all.many + tints[at].many,
                sums: std::array::from_fn(|part| all.sums[part] + tints[at].sums[part]),
            })
        });
        let Tint { many, sums } = tints.max_by_key(|tint| tint.many)?;
        Some(sums.map(|sum| u8::try_from((sum + many / 2) / many.max(1)).unwrap_or(u8::MAX)))
    }

    /// Where those `half` of them begin that lie closest together; of two
    /// such halves the darker one.
    fn closest(&self, half: u32) -> usize {
        let mut best = (usize::MAX, 0);
        // `inside` of them are from `low` up to before `high`.
        let (mut high, mut inside) = (0, 0);
        'halves: for (low, here) in self.of.iter().enumerate() {
            while inside < half {
                let Some(more) = self.of.get(high) else {
                    break 'halves;
                };
                inside += more;
                high += 1;
            }
            if *here > 0 && high - low < best.0 {
                best = (high - low, low);
            }
            inside -= here;
        }
        best.1
    }

    /// The brightness with `after` of them before it, from `low` on.
    fn middle(&self, low: usize, after: u32) -> usize {
        let mut left = after;
        for (value, here) in self.of.iter().enumerate().skip(low) {
            if left < *here {
                return value;
            }
            left -= here;
        }
        255
    }
}

/// Lays `words` over the middle of `rows`, from `along` on, as far as they
/// fit in: past an end of the glass they come in to it.
fn write(rows: &mut [Vec<[u8; 3]>], words: &[Vec<[u8; 3]>], along: i32) {
    let skip = words.len().saturating_sub(rows.len()) / 2;
    let down = rows.len().saturating_sub(words.len()) / 2;
    for (row, words) in rows.iter_mut().skip(down).zip(words.iter().skip(skip)) {
        let last = row.len().saturating_sub(words.len());
        let from = usize::try_from(along).unwrap_or(0).min(last);
        for (pixel, word) in row.iter_mut().skip(from).zip(words) {
            *pixel = *word;
        }
    }
}

fn seen(bgra: &[u8], area: Rect, scale: f64) -> Ground {
    let pixels = Small {
        bgra,
        width: area.width().unsigned_abs(),
        height: area.height().unsigned_abs(),
    };
    Ground::seen(pixels, area, scale)
}

fn has_words(rows: &[Vec<[u8; 3]>], scale: f64) -> bool {
    let side = |length: usize| i32::try_from(length).unwrap_or(0);
    let area = Rect {
        left: 0,
        top: 0,
        right: side(rows.first().map_or(0, Vec::len)),
        bottom: side(rows.len()),
    };
    let bgra: Vec<u8> = rows
        .iter()
        .flatten()
        .flat_map(|[red, green, blue]| [*blue, *green, *red, 255])
        .collect();
    seen(&bgra, area, scale).has_words()
}

/// The colour that shows as `seen` through `glass`. `None` through a glass
/// that lets next to nothing through.
pub(super) fn behind(seen: [u8; 3], glass: [f64; 4]) -> Option<[u8; 3]> {
    let [red, green, blue, alpha] = glass;
    if alpha > 0.95 {
        return None;
    }
    let one = |seen: u8, glass: f64| {
        let behind = (f64::from(seen) - glass * 255.0 * alpha) / (1.0 - alpha);
        u8::try_from(whole(behind.clamp(0.0, 255.0))).unwrap_or(u8::MAX)
    };
    Some([one(seen[0], red), one(seen[1], green), one(seen[2], blue)])
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;
    use crate::glass::{
        Behind, Desk, GlassSettings, GlassStyle, PatchKind, PatchUnder, Shows, Surface, TextLook,
        ToneChoice, desk_look,
    };
    use crate::tone::{Fit, Linear, Placement, Tone};
    use crate::widgets::WidgetKind;

    const MONITOR: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    const DARK: [u8; 3] = [24, 24, 28];
    const LIGHT: [u8; 3] = [250, 250, 248];
    const EDGES: [Edge; 4] = [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right];

    fn glass(edge: Edge) -> Rect {
        let of = |left, top, right, bottom| Rect {
            left,
            top,
            right,
            bottom,
        };
        match edge {
            Edge::Bottom => of(460, 1010, 1460, 1072),
            Edge::Top => of(460, 8, 1460, 70),
            Edge::Left => of(8, 140, 70, 940),
            Edge::Right => of(1850, 140, 1912, 940),
        }
    }

    /// The desk over a wallpaper in one colour, as the tone thread has it.
    fn desk(wallpaper: [u8; 3], style: GlassStyle, tone: ToneChoice) -> Desk {
        let glass = GlassSettings { style, tone };
        let [red, green, blue] = wallpaper;
        let bgra = [blue, green, red, 255];
        Desk {
            glass,
            tone: desk_look(glass, Some(Linear::from_rgb(wallpaper)), false).tone,
            solid: false,
            ground: Some(seen(
                &bgra.repeat(16 * 9),
                Rect {
                    right: 16,
                    bottom: 9,
                    ..MONITOR
                },
                1.0,
            )),
            scene: "desktop",
        }
    }

    fn dock(edge: Edge) -> Surface {
        Surface {
            shows: Shows::Dock(vec![WidgetKind::NowPlaying], Some(320)),
            area: glass(edge),
        }
    }

    fn mix(under: [u8; 3], over: [u8; 3], alpha: f64) -> [u8; 3] {
        [0, 1, 2].map(|at| {
            let mixed = f64::from(under[at]) * (1.0 - alpha) + f64::from(over[at]) * alpha;
            u8::try_from(whole(mixed)).unwrap_or(u8::MAX)
        })
    }

    /// The screen with the dock on it, over what `window` shows: its shadow,
    /// its glass with the rim, its icons, and one of them magnified with its
    /// name beside it, as when the pointer is on the dock.
    fn screen(shown: &Shown, window: &dyn Fn(i32, i32) -> [u8; 3]) -> (Vec<u8>, Rect) {
        let area = shown.place(MONITOR).unwrap_or(MONITOR);
        let (long, deep) = shown.size();
        let mut bgra = Vec::new();
        for y in area.top..area.bottom {
            for x in area.left..area.right {
                let glass = shown.glass;
                let (along, down) = match shown.edge {
                    Edge::Bottom => (x - glass.left, y - glass.top),
                    Edge::Top => (x - glass.left, glass.bottom - 1 - y),
                    Edge::Left => (y - glass.top, glass.right - 1 - x),
                    Edge::Right => (y - glass.top, x - glass.left),
                };
                let there = window(x, y);
                let on_glass = (0..long).contains(&along) && (0..deep).contains(&down);
                let raised = shown.raised.iter().any(|icon| icon.contains(x, y));
                // The name of the biggest.
                let name = shown.raised.first().is_some_and(|icon| {
                    let from = match shown.edge {
                        Edge::Bottom | Edge::Top => icon.left - glass.left,
                        Edge::Left | Edge::Right => icon.top - glass.top,
                    };
                    (from - 20..from + 90).contains(&along) && (-60..-30).contains(&down)
                });
                let icon = (40..long - 40).contains(&along)
                    && (along - 40) % 52 < 44
                    && (9..53).contains(&down);
                let [red, green, blue] = if raised {
                    if (along + down) % 9 < 4 {
                        [240, 80, 20]
                    } else {
                        [20, 90, 230]
                    }
                } else if name {
                    if along % 7 < 2 { [20; 3] } else { [240; 3] }
                } else if on_glass && icon {
                    if (along + down) % 9 < 4 {
                        [250, 200, 40]
                    } else {
                        [20, 90, 230]
                    }
                } else if on_glass {
                    let [red, green, blue, alpha] =
                        shown.made.at(shown.edge, f64::from(down) + 0.5);
                    let made = [red, green, blue]
                        .map(|part| u8::try_from(whole(part * 255.0)).unwrap_or(u8::MAX));
                    let glass = mix(there, made, alpha);
                    let rim = down < 2 || down >= deep - 1;
                    if rim {
                        mix(glass, [255; 3], 0.5)
                    } else {
                        glass
                    }
                } else {
                    let away = (-down)
                        .max(down - deep)
                        .max(-along)
                        .max(along - long)
                        .max(0);
                    mix(
                        there,
                        [0; 3],
                        0.28 * (1.0 - f64::from(away) / 40.0).max(0.0),
                    )
                };
                bgra.extend([blue, green, red, 255]);
            }
        }
        (bgra, area)
    }

    fn shown(edge: Edge, made: Made) -> Shown {
        let glass = glass(edge);
        let raised = match edge {
            Edge::Bottom => (glass.left + 400, glass.top - 22, 70, 74),
            Edge::Top => (glass.left + 400, glass.bottom - 52, 70, 74),
            Edge::Left => (glass.right - 52, glass.top + 400, 74, 70),
            Edge::Right => (glass.left - 22, glass.top + 400, 74, 70),
        };
        let (left, top, width, height) = raised;
        Shown {
            glass,
            edge,
            scale: 1.0,
            made,
            raised: vec![Rect {
                left,
                top,
                right: left + width,
                bottom: top + height,
            }],
            open: false,
        }
    }

    /// The dock's look over `window`, read while the dock shows in `was`,
    /// and the one it would come in with.
    fn looks(
        desk: &Desk,
        edge: Edge,
        was: TextLook,
        under: Rect,
        beyond: Option<&Ground>,
        window: &dyn Fn(i32, i32) -> [u8; 3],
    ) -> (Option<TextLook>, TextLook) {
        let dock = dock(edge);
        let look = |ground| desk.dock_look(&Behind::Seen(ground, Some((1, under))), &dock, false);
        let while_shown = desk.dock_made(was, false).and_then(|made| {
            let shown = shown(edge, made);
            let (bgra, area) = screen(&shown, window);
            shown.behind(Shot { bgra: &bgra, area }, under, beyond)
        });
        let area = dock.area;
        let away: Vec<u8> = (area.top..area.bottom)
            .flat_map(|y| (area.left..area.right).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                let [red, green, blue] = window(x, y);
                [blue, green, red, 255]
            })
            .collect();
        (while_shown.map(look), look(seen(&away, area, 1.0)))
    }

    /// KD-470, the owner's PC: the dock shows over a light desktop and a
    /// dark window comes. It kept Light and took 72 percent more glass, a
    /// milky bar on black, until it was hidden and called back. Now it takes
    /// the look it would come in with, and so it does the other way round,
    /// on every edge and in every glass that shows what is behind it.
    #[test]
    fn a_window_that_comes_behind_the_dock_gives_it_the_look_of_a_reveal() {
        let cases = [(LIGHT, DARK, Tone::Dark), (DARK, LIGHT, Tone::Light)];
        for (wallpaper, window, tone) in cases {
            for style in [GlassStyle::Clear, GlassStyle::Prism, GlassStyle::Frost] {
                for edge in EDGES {
                    let desk = desk(wallpaper, style, ToneChoice::Auto);
                    let was = desk.look(&dock(edge));
                    assert_ne!(was.tone, tone, "the case shows nothing");
                    // As it was until now.
                    let unread = Behind::Wallpaper.after_change(Some((1, MONITOR)));
                    let milky = desk.dock_look(&unread, &dock(edge), false);
                    assert_eq!(milky.tone, was.tone);
                    assert!(milky.guard >= Some(55), "{milky:?}");

                    let (now, reveal) = looks(&desk, edge, was, MONITOR, None, &|_, _| window);
                    assert_eq!(now, Some(reveal), "{style:?} {edge:?}");
                    assert_eq!((reveal.tone, reveal.guard), (tone, None), "{style:?}");
                    // Read again, for one that draws late, it stays so.
                    let (now, _) = looks(&desk, edge, reveal, MONITOR, None, &|_, _| window);
                    assert_eq!(now, Some(reveal), "again, {style:?} {edge:?}");
                    // And out of the milky look too.
                    let (now, _) = looks(&desk, edge, milky, MONITOR, None, &|_, _| window);
                    assert_eq!(now, Some(reveal), "{style:?} {edge:?}");
                }
            }
        }
    }

    /// A tone the user picked stays, with the glass it needs there.
    #[test]
    fn a_picked_tone_stays_over_a_window_that_comes() {
        let desk = desk(LIGHT, GlassStyle::Clear, ToneChoice::Light);
        let was = desk.look(&dock(Edge::Bottom));
        let (now, reveal) = looks(&desk, Edge::Bottom, was, MONITOR, None, &|_, _| DARK);
        assert_eq!(now, Some(reveal));
        assert_eq!(reveal.tone, Tone::Light);
    }

    type Paper<'a> = &'a dyn Fn(i32, i32) -> [u8; 3];

    /// A wallpaper by its colour at each pixel, read finely as Windows' is.
    fn wallpaper(at: &dyn Fn(i32, i32) -> [u8; 3]) -> Ground {
        let read = |side: i32| -> Vec<u8> {
            (0..1080 / side)
                .flat_map(|y| (0..1920 / side).map(move |x| (x * side, y * side)))
                .flat_map(|(x, y)| {
                    let [red, green, blue] = at(x, y);
                    [blue, green, red, 255]
                })
                .collect()
        };
        let (small, fine) = (read(8), read(1));
        let picture = |bgra, width, height| Small {
            bgra,
            width,
            height,
        };
        let placement = Placement {
            width: 1920,
            height: 1080,
            fit: Fit::Fill,
            monitor: MONITOR,
            desktop: MONITOR,
        };
        Ground::new(
            Some(picture(&small, 240, 135)),
            Some(picture(&fine, 1920, 1080)),
            &placement,
            [0; 3],
            1.0,
        )
    }

    /// KD-496: a gadget that is clear where the dock lies comes while the
    /// dock shows. What is seen through the glass and around it is the
    /// wallpaper and an icon's name, so the desktop is bare, on every edge
    /// and in every glass that shows what is behind it. One that draws
    /// something there is a window.
    #[test]
    fn a_gadget_that_is_clear_at_the_dock_is_told_from_a_window() {
        let flat = |colour: [u8; 3]| move |_: i32, _: i32| colour;
        let soft = |x: i32, y: i32| {
            let part = |at: i32, of: i32| u8::try_from(at * 120 / of).unwrap_or(0);
            [60 + part(x, 1920), 80 + part(y, 1080), 150]
        };
        let city = |x: i32, y: i32| {
            if x % 14 < 8 && y % 18 < 11 {
                [238, 236, 230]
            } else {
                [18, 22, 30]
            }
        };
        let (light, dark) = (flat(LIGHT), flat(DARK));
        let papers: [(&str, Paper<'_>); 4] = [
            ("light", &light),
            ("dark", &dark),
            ("soft", &soft),
            ("a city's windows", &city),
        ];
        for (name, paper) in papers {
            let ground = wallpaper(paper);
            for style in [GlassStyle::Clear, GlassStyle::Prism] {
                for edge in EDGES {
                    let desk = Desk {
                        ground: Some(ground.clone()),
                        ..desk(paper(960, 1040), style, ToneChoice::Auto)
                    };
                    let look = desk.look(&dock(edge));
                    let Some(made) = desk.dock_made(look, false) else {
                        continue;
                    };
                    let shown = shown(edge, made);
                    let glass = glass(edge);
                    // An icon's name under the dock and past its edge.
                    let icon = Rect {
                        left: glass.left + 10,
                        right: glass.left + 100,
                        top: glass.top + 10,
                        bottom: glass.top + 60,
                    };
                    let with_name = |x: i32, y: i32| {
                        if icon.contains(x, y) && x % 5 < 2 {
                            [250; 3]
                        } else {
                            paper(x, y)
                        }
                    };
                    let only = |window: &dyn Fn(i32, i32) -> [u8; 3], icons: &[Rect]| {
                        let (bgra, area) = screen(&shown, window);
                        shown.only_wallpaper(Shot { bgra: &bgra, area }, MONITOR, &ground, icons)
                    };
                    let case = format!("{name} {style:?} {edge:?}");
                    assert!(only(&with_name, &[icon]), "{case}: a clear gadget");
                    // Of another colour than the wallpaper.
                    assert!(!only(&|_, _| [200, 60, 60], &[icon]), "{case}: a window");
                    let middle = [138, 137, 134];
                    assert!(!only(&|_, _| middle, &[icon]), "{case}: a grey window");
                    // Nothing but a line of words beside the dock. On a
                    // wallpaper as busy as words they can't be told apart.
                    let words = |x: i32, y: i32| {
                        let on_line = match edge {
                            Edge::Bottom => (glass.top - 40..glass.top - 26).contains(&y),
                            Edge::Top => (glass.bottom + 26..glass.bottom + 40).contains(&y),
                            Edge::Left => (glass.right + 14..glass.right + 46).contains(&x),
                            Edge::Right => (glass.left - 46..glass.left - 14).contains(&x),
                        };
                        if on_line && x % 9 < 4 && y % 20 < 14 {
                            [230, 30, 160]
                        } else {
                            paper(x, y)
                        }
                    };
                    assert!(
                        !only(&words, &[icon]) || name == "a city's windows",
                        "{case}: words"
                    );
                }
            }
        }
    }

    /// Words behind it still get their glass, wherever a line of them
    /// happens to lie, and where there is only one, a status bar's.
    #[test]
    fn words_behind_the_dock_still_get_their_glass() {
        for (wallpaper, paper, ink) in [(LIGHT, DARK, LIGHT), (DARK, LIGHT, DARK)] {
            let desk = desk(wallpaper, GlassStyle::Clear, ToneChoice::Auto);
            let was = desk.look(&dock(Edge::Bottom));
            let letter = |x: i32| x % 7 < 2;
            for step in 0..18 {
                let page = move |x: i32, y: i32| {
                    if (y + step) % 18 < 9 && letter(x) {
                        ink
                    } else {
                        paper
                    }
                };
                let (now, reveal) = looks(&desk, Edge::Bottom, was, MONITOR, None, &page);
                assert_eq!(now, Some(reveal), "a page, {step}");
                assert!(reveal.guard >= Some(55), "{reveal:?}");
            }
            for top in (1012..1062).step_by(5) {
                let bar = move |x: i32, y: i32| {
                    if (top..top + 9).contains(&y) && letter(x) {
                        ink
                    } else {
                        paper
                    }
                };
                let (now, reveal) = looks(&desk, Edge::Bottom, was, MONITOR, None, &bar);
                assert_eq!(
                    now.map(|look| look.tone),
                    Some(reveal.tone),
                    "a bar at {top}"
                );
                assert!(
                    now.and_then(|look| look.guard) >= Some(55),
                    "a bar at {top}"
                );
            }
        }
    }

    /// The icons as they stand with the pointer on the middle of the one of
    /// number `on`, the biggest first (`src/dock/magnify.ts`).
    fn under_the_pointer(edge: Edge, on: i32) -> Vec<Rect> {
        let glass = glass(edge);
        let mut moved = 0;
        let mut icons = Vec::new();
        for at in 0..16 {
            let more = match (at - on).abs() {
                0 => 15,
                1 => 10,
                2 => 2,
                _ => 0,
            };
            let from = 10 + at * 50 + moved - 2;
            let to = from + 44 + more + 4;
            moved += more;
            if more == 0 {
                continue;
            }
            let (near, far) = (8 + 44 + more, 8);
            icons.push(match edge {
                Edge::Bottom => Rect {
                    left: glass.left + from,
                    right: glass.left + to,
                    top: glass.bottom - near,
                    bottom: glass.bottom - far,
                },
                Edge::Top => Rect {
                    left: glass.left + from,
                    right: glass.left + to,
                    top: glass.top + far,
                    bottom: glass.top + near,
                },
                Edge::Left => Rect {
                    left: glass.left + far,
                    right: glass.left + near,
                    top: glass.top + from,
                    bottom: glass.top + to,
                },
                Edge::Right => Rect {
                    left: glass.right - near,
                    right: glass.right - far,
                    top: glass.top + from,
                    bottom: glass.top + to,
                },
            });
        }
        icons.sort_by_key(|icon| std::cmp::Reverse(icon.width().max(icon.height())));
        icons
    }

    /// A page of words. Windows draws a letter's left edge reddish and its
    /// right one bluish.
    fn page(paper: [u8; 3], ink: [u8; 3], step: i32) -> impl Fn(i32, i32) -> [u8; 3] {
        move |x: i32, y: i32| match ((x + y / 20 * 3 + step) % 9, y % 20 < 11) {
            (0, true) => [paper[0], ink[1], ink[2]],
            (1, true) => ink,
            (2, true) => [ink[0], ink[1], paper[2]],
            _ => paper,
        }
    }

    /// Counting gives what sorting gave, for each place, also at the ends
    /// and where the glass is shorter than a stretch (KD-522).
    #[test]
    fn the_paper_counted_is_the_paper_sorted() {
        let sorted = |mut there: Vec<[u8; 3]>| {
            there.sort_unstable_by_key(|colour| brightness(*colour));
            let half = there.len().div_ceil(2);
            let closest = there
                .windows(half)
                .min_by_key(|some| brightness(some[half - 1]) - brightness(some[0]))
                .unwrap();
            let least = brightness(closest[0]);
            let middle = brightness(closest[half / 2]);
            there.retain(|colour| {
                let at = brightness(*colour);
                at >= least && at.abs_diff(middle) <= GRAIN
            });
            let most = (0..TINTS)
                .max_by_key(|at| there.iter().filter(|there| tint(**there) == *at).count())
                .unwrap();
            there.retain(|colour| tint(*colour) == most);
            [0, 1, 2].map(|part| {
                let sum: usize = there.iter().map(|colour| usize::from(colour[part])).sum();
                u8::try_from((sum + there.len() / 2) / there.len()).unwrap()
            })
        };
        let mut seed = 520_u32;
        let mut next = |below: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % below
        };
        for (long, deep, near, values) in [
            (400, 4, 15, 256),
            (400, 4, 15, 3),
            (300, 10, 31, 40),
            (300, 1, 1, 256),
            (20, 4, 15, 256),
            (5, 4, 15, 2),
            (1, 1, 15, 256),
        ] {
            let mut value =
                || [(); 3].map(|()| u8::try_from(next(values) * 255 / (values - 1)).unwrap_or(0));
            let rows: Vec<Vec<[u8; 3]>> = (0..deep)
                .map(|_| (0..long).map(|_| value()).collect())
                .collect();
            let counted = along(&rows, near, |_, around| around.plain().unwrap());
            assert_eq!(counted.len(), long);
            for (at, counted) in counted.iter().enumerate() {
                let around = at.saturating_sub(near)..(at + near + 1).min(long);
                let there = rows.iter().flat_map(|row| &row[around.clone()]);
                let there = there.copied().collect();
                assert_eq!(*counted, sorted(there), "{long} {near} {values}: {at}");
            }
        }
        assert_eq!(plain(std::iter::empty()), None);
        assert!(paper(&[], 15).is_empty());
    }

    /// Settings' "Smart moments" as it stood in the margin (KD-563): bold and
    /// small, its letters fill more of the place than what they stand on, and
    /// the patches behind Start and search were grey on a nearly black bar.
    #[test]
    fn the_paper_under_bold_letters_is_not_their_colour() {
        const WORDS: [&str; 4] = [
            "+##+-....+##########+.+#####+.-#########+....###########+.-+#####-.###########+.+#####+.#######-+####++#",
            "-#####+..##+-+##+.+##.+#+--##.-##+..+##......###.+##+.+##.+##--##+.##+.+##+.+#+.##+.-##-+##--##+.+#+..##",
            "..++###+.+#+..##-.-##..-+++##.+##-..-##......+#+..##-.-##.+#+..+##.##-.-##-.+##-#######-##+..+#+.+##..##",
            "-+...-##-##+..##-.-##.+######.-##...-##......##+..##+.-##.##+..+##.##-.-##-.+##-#######-##+..+#+.+#+..-+",
        ];
        for turned in [false, true] {
            let colour = |sign: char| {
                let value = match sign {
                    '#' => 215,
                    '+' => 130,
                    '-' => 60,
                    _ => 14,
                };
                [if turned { 255 - value } else { value }; 3]
            };
            let rows: Vec<Vec<[u8; 3]>> = WORDS
                .iter()
                .map(|row| {
                    let around = || std::iter::repeat_n('.', 60);
                    around()
                        .chain(row.chars())
                        .chain(around())
                        .map(colour)
                        .collect()
                })
                .collect();
            let wrong: Vec<_> = paper(&rows, 15)
                .into_iter()
                .enumerate()
                .filter(|(_, paper)| *paper != colour('.'))
                .collect();
            assert!(wrong.is_empty(), "{turned}: {wrong:?}");
        }
    }

    /// A table's stripes and a chessboard, on the build of 27 December: the
    /// patches over them were pink, yellow, lilac and blue (KD-536).
    #[test]
    fn a_ground_that_is_half_and_half_is_one_of_the_two() {
        let mut seed = 536_u32;
        let mut next = |below: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % below
        };
        for (one, two) in [
            ([250, 250, 248], [28, 28, 32]),
            ([250, 250, 248], [10, 100, 220]),
            ([200, 60, 40], [10, 100, 220]),
        ] {
            for _ in 0..500 {
                let colours: Vec<[u8; 3]> = (0..400)
                    .map(|at| {
                        // Few pixels are off, in one part or another.
                        let base: [u8; 3] = if at < 200 { one } else { two };
                        base.map(|value| {
                            let off = if next(80) == 0 { next(5) } else { 2 };
                            value + u8::try_from(off).unwrap()
                        })
                    })
                    .collect();
                let ground = plain(colours.into_iter()).unwrap();
                let near = |colour: [u8; 3]| {
                    ground
                        .iter()
                        .zip(colour)
                        .all(|(is, was)| is.abs_diff(was + 2) <= 3)
                };
                assert!(near(one) || near(two), "{one:?} {two:?}: {ground:?}");
            }
        }
    }

    /// KD-520: over a page of words, with the pointer on one of the first
    /// icons, the patches behind Start and Search came in olive or dark blue
    /// on a grey bar. All that the big icons cover took the colour of one line
    /// of pixels beside them, and that was a letter's edge. Now each patch is
    /// what the bar is beside it, wherever the pointer is, in both tones, and
    /// tone and glass are the ones of a reveal.
    #[test]
    fn no_patch_takes_a_letters_colour_while_icons_are_magnified() {
        for (paper, ink) in [(LIGHT, DARK), (DARK, LIGHT)] {
            for tone in [ToneChoice::Dark, ToneChoice::Light] {
                for edge in EDGES {
                    let steps = if edge == Edge::Bottom { 3 } else { 1 };
                    for step in 0..steps {
                        let page = page(paper, ink, step);
                        patches_are_the_bar(paper, tone, edge, 0, &page);
                    }
                }
            }
        }
    }

    /// The pointer moves along the icons and never rests: they are read all
    /// the same, and what the screen shows a step behind isn't taken for what
    /// is behind the glass.
    #[test]
    fn icons_on_their_way_are_left_out_where_they_are_drawn() {
        for (paper, ink, tone) in [
            (LIGHT, DARK, ToneChoice::Dark),
            (DARK, LIGHT, ToneChoice::Light),
        ] {
            for edge in EDGES {
                for lag in [-40, 40] {
                    patches_are_the_bar(paper, tone, edge, lag, &page(paper, ink, 0));
                }
            }
        }
        let small = |right: i32| Shown {
            glass: Rect {
                right: 460 + right,
                ..glass(Edge::Bottom)
            },
            ..shown(
                Edge::Bottom,
                Made::new(GlassStyle::Clear, Tone::Dark, "desktop", [0; 4]),
            )
        };
        assert!(small(1000).on_the_way().is_some());
        assert!(small(500).on_the_way().is_some(), "the left half is free");
        let small = Shown {
            raised: under_the_pointer(Edge::Bottom, 1),
            ..small(320)
        };
        assert!(small.on_the_way().is_none(), "nothing is made up");
    }

    /// `lag`: the icons are drawn so far from where the page says.
    fn patches_are_the_bar(
        paper: [u8; 3],
        tone: ToneChoice,
        edge: Edge,
        lag: i32,
        page: &dyn Fn(i32, i32) -> [u8; 3],
    ) {
        let desk = desk(paper, GlassStyle::Clear, tone);
        let (area, dock) = (glass(edge), dock(edge));
        let unread = Behind::Unread((1, MONITOR));
        let was = desk.dock_look(&unread, &dock, false);
        let made = desk.dock_made(was, false);
        let side = matches!(edge, Edge::Left | Edge::Right);
        let texts = [(10, 54), (60, 104), (500, 640), (730, 780)].map(|(from, to)| {
            let text = if side {
                Rect {
                    top: area.top + from,
                    bottom: area.top + to,
                    left: area.left + 9,
                    right: area.right - 9,
                }
            } else {
                Rect {
                    left: area.left + from,
                    right: area.left + to,
                    top: area.top + 9,
                    bottom: area.bottom - 9,
                }
            };
            (text, PatchKind::Sign)
        });
        let mut looks = Vec::new();
        for on in [None, Some(0), Some(2), Some(7), Some(14)] {
            let Some(made) = made.clone() else {
                continue;
            };
            let shown = Shown {
                raised: on.map_or_else(Vec::new, |on| under_the_pointer(edge, on)),
                ..shown(edge, made)
            };
            let mut drawn = shown.clone();
            for icon in &mut drawn.raised {
                *icon = if side {
                    icon.offset(0, lag)
                } else {
                    icon.offset(lag, 0)
                };
            }
            let (bgra, place) = screen(&drawn, page);
            let shown = if lag == 0 {
                Some(shown)
            } else {
                shown.on_the_way()
            };
            let Some(shown) = shown else {
                continue;
            };
            let seen = shown.behind(
                Shot {
                    bgra: &bgra,
                    area: place,
                },
                MONITOR,
                None,
            );
            let behind = seen.map_or(unread.clone(), |seen| {
                Behind::Seen(seen, Some((1, MONITOR)))
            });
            let look = desk.dock_look(&behind, &dock, false);
            let under = PatchUnder {
                behind: &behind,
                windows: &[],
                now: None,
                pictured: false,
                icons: None,
                desktop: None,
            };
            let bar = look.guard.map(|guard| f64::from(guard) / 100.0);
            let guard = desk
                .dock_made(look, false)
                .map_or([0.0; 4], |made| made.at(Edge::Bottom, 30.0));
            let bar = [0, 1, 2].map(|at| {
                let share = bar.unwrap_or(guard[3]);
                guard[at] * 255.0 * share + f64::from(paper[at]) * (1.0 - share)
            });
            let light = |colour: [f64; 3]| 0.05 + crate::glass::readable::luminance(colour);
            for patch in desk.dock_patches(&dock, look, &under, (side, 1.0), &texts) {
                for colour in patch.map_or([[255, 0, 0]; 5], |patch| patch.colours) {
                    let case = format!(
                        "{paper:?} {tone:?} {edge:?} pointer {on:?}: {colour:?} on {bar:?}"
                    );
                    let (one, two) = (light(colour.map(f64::from)), light(bar));
                    assert!(one.max(two) <= 1.1 * one.min(two), "{case}");
                    let tint = |colour: [f64; 3]| {
                        colour.into_iter().fold(0.0, f64::max)
                            - colour.into_iter().fold(255.0, f64::min)
                    };
                    assert!(tint(colour.map(f64::from)) <= tint(bar) + 3.0, "{case}");
                }
            }
            looks.push(look);
        }
        assert_eq!(looks.len(), 5);
        assert!(looks.iter().all(|look| *look == looks[0]), "{looks:?}");
    }

    /// A window behind a part of the dock: its texts read over both parts.
    #[test]
    fn a_window_behind_a_part_of_the_dock_is_read_as_that() {
        let desk = desk(LIGHT, GlassStyle::Clear, ToneChoice::Auto);
        let was = desk.look(&dock(Edge::Bottom));
        for right in [700, 960, 1300] {
            let under = Rect { right, ..MONITOR };
            let window = move |x: i32, _: i32| if x < right { DARK } else { LIGHT };
            let (now, reveal) = looks(&desk, Edge::Bottom, was, under, None, &window);
            assert_eq!(now, Some(reveal), "up to {right}");
        }
    }

    /// The part of the screen a window covers that comes `deep` into the dock
    /// from the side away from the screen's edge.
    fn into(edge: Edge, deep: i32) -> Rect {
        let glass = glass(edge);
        match edge {
            Edge::Bottom => Rect {
                bottom: glass.top + deep,
                ..MONITOR
            },
            Edge::Top => Rect {
                top: glass.bottom - deep,
                ..MONITOR
            },
            Edge::Left => Rect {
                left: glass.right - deep,
                ..MONITOR
            },
            Edge::Right => Rect {
                right: glass.left + deep,
                ..MONITOR
            },
        }
    }

    /// A dock over a window that comes `deep` into it from the side away
    /// from the screen's edge, and past its end the wallpaper `beyond`.
    fn along_the_dock(
        (style, tone): (GlassStyle, ToneChoice),
        edge: Edge,
        (paper, window): ([u8; 3], [u8; 3]),
        deep: i32,
        beyond: &Ground,
    ) {
        let case = format!("{style:?} {tone:?}, {window:?} on {paper:?}, {edge:?}, {deep} px");
        let desk = desk(paper, style, tone);
        let (dock, frame) = (dock(edge), into(edge, deep));
        let there = move |x: i32, y: i32| if frame.contains(x, y) { window } else { paper };
        let was = desk.look(&dock);
        let (now, reveal) = looks(&desk, edge, was, frame, Some(beyond), &there);
        assert_eq!(now, Some(reveal), "{case}");

        let shown = desk.dock_made(was, false).map(|made| shown(edge, made));
        let seen = shown.as_ref().and_then(|shown| {
            let (bgra, area) = screen(shown, &there);
            shown.behind(Shot { bgra: &bgra, area }, frame, Some(beyond))
        });
        let behind = seen.map_or(Behind::Wallpaper, |seen| {
            Behind::Seen(seen, Some((1, frame)))
        });
        // Two lines of a tile stand 15 to 47 px into a dock of 62.
        let depths = [(14, deep - 2), (deep + 2, 48)];
        let lines: Vec<_> = depths
            .into_iter()
            .filter_map(|deep| {
                let along = (60, 160);
                let line = shown.as_ref()?.rect(Piece { along, deep });
                Some((line, PatchKind::Own))
            })
            .collect();
        let under = PatchUnder {
            behind: &behind,
            windows: &[],
            now: None,
            pictured: false,
            icons: None,
            desktop: None,
        };
        let side = matches!(edge, Edge::Left | Edge::Right);
        let patches = desk.dock_patches(&dock, reveal, &under, (side, 1.0), &lines);
        assert_eq!(patches.iter().flatten().count(), 2, "{case}");
        let ink = match reveal.tone {
            Tone::Light => crate::tokens::INK_LIGHT,
            Tone::Dark => crate::tokens::INK_DARK,
        };
        let made = desk.dock_made(reveal, false);
        let light = |colour: [f64; 3]| 0.05 + crate::glass::readable::luminance(colour);
        let apart = |one: f64, two: f64| one.max(two) / one.min(two);
        // Prism glows at one side, so the bar's colour goes by how deep it is.
        let middles = depths.map(|(from, to)| f64::from(from + to) / 2.0);
        for ((patch, under), at) in patches.iter().flatten().zip([window, paper]).zip(middles) {
            assert_eq!(patch.strength, 100, "{case}");
            let [red, green, blue, share] =
                made.as_ref().map_or([0.0; 4], |made| made.at(edge, at));
            let glass = [red, green, blue];
            let bar = [0, 1, 2]
                .map(|at| glass[at] * 255.0 * share + f64::from(under[at]) * (1.0 - share));
            for colour in patch.colours {
                let on = light(colour.map(f64::from));
                let reads = apart(on, light([ink[0], ink[1], ink[2]].map(f64::from)));
                assert!(reads >= 4.5, "{case}: {reads} on {colour:?}");
                let seen = apart(on, light(bar));
                assert!(seen <= 1.3, "{case}: {colour:?} is seen, {seen}");
            }
        }
    }

    /// KD Tester's picture of run 161009399685: a window ends in the middle
    /// of the dock, and one line of each text is over it and the other over
    /// the wallpaper. Both read, the patch behind each is the bar's own
    /// colour there, and the dock has the look it would have come in with.
    #[test]
    fn a_window_that_ends_along_the_dock_leaves_both_lines_readable() {
        for (paper, window) in [(LIGHT, DARK), (DARK, LIGHT)] {
            let beyond = wallpaper(&|_, _| paper);
            for edge in EDGES {
                for deep in [22, 32, 40] {
                    // In Prism too (lane 3's run 52083625423).
                    for style in [GlassStyle::Clear, GlassStyle::Prism] {
                        for tone in [ToneChoice::Auto, ToneChoice::Light, ToneChoice::Dark] {
                            let made = (style, tone);
                            along_the_dock(made, edge, (paper, window), deep, &beyond);
                        }
                    }
                }
            }
        }
    }

    /// KD-563, lane 3's pictures: a window whose lower edge is 40 px into the
    /// dock lies under its right half only, or under its left one, and has
    /// words. A sign over it stands on the colour the bar has there and not
    /// on the words' one; one over the bare wallpaper on nothing at all.
    #[test]
    fn a_window_under_a_part_of_the_dock_colours_no_sign_with_its_words() {
        for (paper, window, ink) in [(DARK, LIGHT, DARK), (LIGHT, DARK, LIGHT)] {
            let beyond = wallpaper(&|_, _| paper);
            for (from, to) in [(960, 1920), (0, 960)] {
                let frame = Rect {
                    left: from,
                    right: to,
                    ..into(Edge::Bottom, 40)
                };
                let there = move |x: i32, y: i32| {
                    if !frame.contains(x, y) {
                        paper
                    } else if x % 9 < 3 && y % 16 < 11 {
                        ink
                    } else {
                        window
                    }
                };
                let desk = desk(paper, GlassStyle::Clear, ToneChoice::Auto);
                let dock = dock(Edge::Bottom);
                let was = desk.look(&dock);
                // At rest.
                let shown = Shown {
                    raised: Vec::new(),
                    ..shown(Edge::Bottom, desk.dock_made(was, false).unwrap())
                };
                let (bgra, area) = screen(&shown, &there);
                let seen = shown
                    .behind(Shot { bgra: &bgra, area }, frame, Some(&beyond))
                    .unwrap();
                // The words above the window's part of the dock stay there, and
                // the bar takes no glass for them where none are.
                let bare = Rect {
                    left: if from > 0 { 460 } else { 1100 },
                    right: if from > 0 { 900 } else { 1460 },
                    ..glass(Edge::Bottom)
                };
                assert_eq!(seen.average_in(bare), Some(paper), "{from} to {to}");
                let behind = Behind::Seen(seen, Some((1, frame)));
                let look = desk.dock_look(&behind, &dock, false);
                let made = desk.dock_made(look, false).unwrap().at(Edge::Bottom, 30.0);
                let at = |left: i32| {
                    let text = Rect {
                        left,
                        top: 1019,
                        right: left + 44,
                        bottom: 1063,
                    };
                    (text, PatchKind::Sign)
                };
                let texts = [470, 520, 600, 1300, 1400].map(at);
                // Another one lies under all of it: each has its patch.
                for windows in [&[][..], &[MONITOR]] {
                    let under = PatchUnder {
                        behind: &behind,
                        windows,
                        now: None,
                        pictured: false,
                        icons: Some(&[]),
                        desktop: None,
                    };
                    let patches = desk.dock_patches(&dock, look, &under, (false, 1.0), &texts);
                    for ((text, _), patch) in texts.iter().zip(patches) {
                        let case = format!("{window:?} on {paper:?}, {from} to {to}, {text:?}");
                        let on_it = frame.intersection(text).is_some();
                        assert_eq!(patch.is_some(), on_it || !windows.is_empty(), "{case}");
                        let below = if on_it { window } else { paper };
                        let bar = [0, 1, 2].map(|at| {
                            made[at] * 255.0 * made[3] + f64::from(below[at]) * (1.0 - made[3])
                        });
                        let light =
                            |colour: [f64; 3]| 0.05 + crate::glass::readable::luminance(colour);
                        for colour in patch.iter().flat_map(|patch| patch.colours) {
                            let (one, two) = (light(colour.map(f64::from)), light(bar));
                            let apart = one.max(two) / one.min(two);
                            assert!(apart <= 1.3, "{case}: {colour:?} on {bar:?}, {apart}");
                        }
                    }
                }
            }
        }
    }

    /// What is beside a window whose edge runs along the dock isn't made up:
    /// another window past its end, or one that begins below the margin.
    #[test]
    fn what_is_beside_a_window_along_the_dock_is_not_made_up() {
        let paper = wallpaper(&|_, _| LIGHT);
        for edge in EDGES {
            let desk = desk(LIGHT, GlassStyle::Clear, ToneChoice::Auto);
            let made = desk.dock_made(desk.look(&dock(edge)), false);
            let shown = made.map(|made| shown(edge, made));
            let ask = |under: Rect, wallpaper: Option<&Ground>| {
                let there = |x, y| if under.contains(x, y) { DARK } else { LIGHT };
                shown.as_ref().is_some_and(|shown| {
                    let (bgra, area) = screen(shown, &there);
                    let shot = Shot { bgra: &bgra, area };
                    shown.behind(shot, under, wallpaper).is_some()
                })
            };
            let ends = into(edge, 32);
            assert!(ask(ends, Some(&paper)), "{edge:?}");
            assert!(!ask(ends, None), "{edge:?}");
            assert!(ask(into(edge, 60), None), "a sliver, {edge:?}");
            let rest = shown.as_ref().and_then(|shown| shown.beyond(ends));
            assert!(
                rest.is_some_and(|rest| rest.intersection(&ends).is_none()),
                "{edge:?}"
            );
            assert!(
                rest.is_some_and(|rest| !ask(rest, Some(&paper))),
                "{edge:?}"
            );
        }
    }

    /// Where no part of the glass is free, or nothing shows through it,
    /// nothing is made up.
    #[test]
    fn what_cannot_be_read_is_not_made_up() {
        let solid = |alpha| Made::new(GlassStyle::Clear, Tone::Dark, "desktop", [0, 0, 0, alpha]);
        let mut shown = shown(Edge::Bottom, solid(40));
        shown.raised = vec![shown.glass];
        let (bgra, area) = screen(&shown, &|_, _| DARK);
        assert_eq!(
            shown.behind(Shot { bgra: &bgra, area }, MONITOR, None),
            None
        );
        shown.raised = Vec::new();
        shown.made = solid(255);
        assert_eq!(
            shown.behind(Shot { bgra: &bgra, area }, MONITOR, None),
            None
        );
    }
}
