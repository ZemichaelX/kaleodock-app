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
//!   reaches into the margin: its place takes the colour beside it.
//! - **Around the glass**, for words only: past both its ends, as high as
//!   the dock is, between it and the screen's edge, and just beyond its
//!   margin. The dock's shadow lies there, so no colour is taken from it.
//!
//! From both a picture of the place behind the glass is put together, and
//! the dock's own rule reads that one, as it does before a reveal. What it
//! can't find is a word that lies behind the middle of the dock with none
//! around it.
//!
//! Pixels in, pixels out; Windows is `kaleo_core::win::screen`'s.

use super::made::Made;
use super::readable::Ground;
use super::{Rect, Small, whole};
use crate::appbar::{Edge, to_px};

/// The rim and its highlight, in DIP: the margin is read from here on.
const RIM: f64 = 3.0;
/// The margin's share of the dock's depth that is always free. The icons
/// begin at 14 percent, and a badge rises over its icon by some of that.
const MARGIN: f64 = 0.1;
/// How far past the ends of the glass words are looked for, in DIP: from
/// where the shadow's edge can't be taken for one.
const PAST: (f64, f64) = (8.0, 136.0);
/// How far beyond the margin, away from the screen's edge, in DIP: two
/// lines of text.
const BEYOND: (f64, f64) = (12.0, 48.0);
/// The ground words stand on is the middle one of the colours this far to
/// both sides, in DIP: a line of letters in the margin is dense, and would
/// pass for a colour of its own.
const LETTERS: f64 = 12.0;
/// What lies over a magnified icon is its name, in a window of its own: this
/// far to both sides of it, in DIP.
const NAME: f64 = 110.0;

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
    fn at(&self, x: i32, y: i32) -> Option<[u8; 3]> {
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

impl Shown {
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
        // Its ends are round.
        let ends = deep / 2;
        let raised = self.raised(self.px(RIM));
        let free = |along: &i32| {
            (ends..long - ends).contains(along)
                && !raised.iter().any(|(from, to)| (*from..*to).contains(along))
        };
        let columns: Vec<i32> = (0..long).filter(free).collect();
        let nearest = |along: i32| {
            let next = columns.partition_point(|column| *column < along);
            let after = columns.get(next);
            let before = next.checked_sub(1).and_then(|at| columns.get(at));
            match (before, after) {
                (Some(before), Some(after)) if along - before <= after - along => Some(*before),
                (_, Some(after)) => Some(*after),
                (before, None) => before.copied(),
            }
        };
        (from..to)
            .map(|row| {
                let glass = self.made.at(self.edge, (f64::from(row) + 0.5) / self.scale);
                (0..long)
                    .map(|along| {
                        let (x, y) = self.on_screen(nearest(along)?, row);
                        behind(shot.at(x, y)?, glass)
                    })
                    .collect()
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
    /// reaches: rows of pixels, `None` where it reaches none of it.
    fn cut(&self, piece: Piece, shot: Shot<'_>, under: Rect) -> Option<Vec<Vec<[u8; 3]>>> {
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
        (!columns.is_empty() && !rows.is_empty()).then_some(rows)
    }

    /// What is behind the glass, with the window `under` there, from what
    /// `shot` shows through it and around it. `None` where that can't be
    /// told: nothing of the glass is free, or nothing shows through it.
    #[must_use]
    pub fn behind(&self, shot: Shot<'_>, under: Rect) -> Option<Ground> {
        let through = self.through(shot).filter(|rows| !rows.is_empty())?;
        let (_, deep) = self.size();
        let paper = paper(&through, usize::try_from(self.px(LETTERS)).ok()?);
        let mut rows = vec![paper; usize::try_from(deep).ok()?];
        if has_words(&through, self.scale) {
            write(&mut rows, &through, 0);
        }
        let around = self.around().into_iter();
        let words = around
            .filter_map(|piece| Some((piece, self.cut(piece, shot, under)?)))
            .filter(|(_, rows)| has_words(rows, self.scale));
        for (piece, words) in words {
            write(&mut rows, &words, piece.along.0);
        }
        Some(self.ground(&rows))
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
/// on it: the middle one of the colours up to `near` pixels away.
fn paper(rows: &[Vec<[u8; 3]>], near: usize) -> Vec<[u8; 3]> {
    let long = rows.first().map_or(0, Vec::len);
    (0..long)
        .map(|at| {
            let around = at.saturating_sub(near)..(at + near + 1).min(long);
            [0, 1, 2].map(|part| {
                let mut there: Vec<u8> = rows
                    .iter()
                    .flat_map(|row| row.get(around.clone()).unwrap_or_default())
                    .map(|colour| colour[part])
                    .collect();
                let middle = there.len() / 2;
                if there.is_empty() {
                    0
                } else {
                    *there.select_nth_unstable(middle).1
                }
            })
        })
        .collect()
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
fn behind(seen: [u8; 3], glass: [f64; 4]) -> Option<[u8; 3]> {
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
mod tests {
    use super::*;
    use crate::glass::{
        Behind, Desk, GlassSettings, GlassStyle, Shows, Surface, TextLook, ToneChoice, desk_look,
    };
    use crate::tone::{Linear, Tone};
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
                let raised = (400..470).contains(&along) && (-22..52).contains(&down);
                let name = (380..490).contains(&along) && (-60..-30).contains(&down);
                let icon = (40..long - 40).contains(&along)
                    && (along - 40) % 52 < 44
                    && (9..53).contains(&down);
                let [red, green, blue] = if raised && !shown.raised.is_empty() {
                    if (along + down) % 9 < 4 {
                        [240, 80, 20]
                    } else {
                        [20, 90, 230]
                    }
                } else if name && !shown.raised.is_empty() {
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
        window: &dyn Fn(i32, i32) -> [u8; 3],
    ) -> (Option<TextLook>, TextLook) {
        let dock = dock(edge);
        let look = |ground| desk.dock_look(&Behind::Seen(ground, Some((1, under))), &dock, false);
        let while_shown = desk.dock_made(was, false).and_then(|made| {
            let shown = shown(edge, made);
            let (bgra, area) = screen(&shown, window);
            shown.behind(Shot { bgra: &bgra, area }, under)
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

                    let (now, reveal) = looks(&desk, edge, was, MONITOR, &|_, _| window);
                    assert_eq!(now, Some(reveal), "{style:?} {edge:?}");
                    assert_eq!((reveal.tone, reveal.guard), (tone, None), "{style:?}");
                    // Read again, for one that draws late, it stays so.
                    let (now, _) = looks(&desk, edge, reveal, MONITOR, &|_, _| window);
                    assert_eq!(now, Some(reveal), "again, {style:?} {edge:?}");
                    // And out of the milky look too.
                    let (now, _) = looks(&desk, edge, milky, MONITOR, &|_, _| window);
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
        let (now, reveal) = looks(&desk, Edge::Bottom, was, MONITOR, &|_, _| DARK);
        assert_eq!(now, Some(reveal));
        assert_eq!(reveal.tone, Tone::Light);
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
                let (now, reveal) = looks(&desk, Edge::Bottom, was, MONITOR, &page);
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
                let (now, reveal) = looks(&desk, Edge::Bottom, was, MONITOR, &bar);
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

    /// A window behind a part of the dock: its texts read over both parts.
    #[test]
    fn a_window_behind_a_part_of_the_dock_is_read_as_that() {
        let desk = desk(LIGHT, GlassStyle::Clear, ToneChoice::Auto);
        let was = desk.look(&dock(Edge::Bottom));
        for right in [700, 960, 1300] {
            let under = Rect { right, ..MONITOR };
            let window = move |x: i32, _: i32| if x < right { DARK } else { LIGHT };
            let (now, reveal) = looks(&desk, Edge::Bottom, was, under, &window);
            assert_eq!(now, Some(reveal), "up to {right}");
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
        assert_eq!(shown.behind(Shot { bgra: &bgra, area }, MONITOR), None);
        shown.raised = Vec::new();
        shown.made = solid(255);
        assert_eq!(shown.behind(Shot { bgra: &bgra, area }, MONITOR), None);
    }
}
