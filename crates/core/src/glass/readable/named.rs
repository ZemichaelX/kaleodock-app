//! What runs behind the words of the Island and of a widget on the bare
//! desktop (KD-570): the letters of an icon's name, a widget's text, or an
//! icon's picture a text wouldn't read on. Each has a patch behind the line
//! that lies on it, in the colour the glass shows at that place, so the name
//! is gone there and the patch isn't seen.
//!
//! - Where the letters really are is read off the screen before the Island
//!   shows ([`Written`]). An icon's place alone doesn't say it: it is a whole
//!   cell of the desktop with room for four lines, and an icon beside the
//!   Island gave it a solid shape over its bare wallpaper.
//! - An icon that came since, or a place nobody read, counts as a whole. So
//!   does one the screen showed nothing of: at a sign-in the Island may look
//!   before Explorer has drawn the icons (KD-579). So does each behind a
//!   widget, whose own glass is always over them.
//!
//! Boxes and a picture in, boxes and colours out; the page lays them behind
//! its lines (`src/glass/named.ts`).

use super::super::names::Placed;
use super::super::{GlassStyle, OVER_PICTURE};
use super::patch::{byte, fill_in, full, ink_on, shaded, toned};
use super::{
    Desk, GLYPH_CONTRAST, Ground, Surface, Text, TextLook, What, guard_at, in_scene, luminance,
    of_popup, over, reads_at,
};
use crate::appbar::{Rect, to_px};
use crate::tone::TEXT_CONTRAST;

/// The screen is looked at in cells this wide and high, in DIP: a letter and
/// what it stands on are in one, and a line of a name is a few of them high.
const CELL: (f64, f64) = (12.0, 4.0);
/// From this contrast in a cell on there is something in it to read: as much
/// as a name behind a text may have at most.
const STANDS_OUT: f64 = 1.3;
/// And so much more than the wallpaper itself has there: a busy one is no name.
const MORE_THAN_PAPER: f64 = 1.25;
/// A wallpaper as busy as this has room in it for a name nobody would tell
/// from it: light letters and their dark shadow have about as much.
const BUSY: f64 = 4.0;
/// One colour is told for a piece this wide and high at most, in DIP.
const PIECE: (f64, f64) = (40.0, 24.0);

/// Something behind a surface that a line of its words must not lie on bare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Named {
    /// In physical pixels of the screen.
    pub area: Rect,
    /// What the glass shows there without it.
    pub colour: [u8; 3],
    /// How much of that colour covers it, in percent.
    pub strength: u8,
    /// For a picture the darkest and the brightest the glass shows there
    /// without it: a text or a sign that reads on both needs nothing. `None`
    /// for a name, which every one needs covered.
    pub seen: Option<[[u8; 3]; 2]>,
}

/// What was written on the desktop where the Island opens to, by what the
/// screen showed there while the Island was not on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    area: Rect,
    /// The part of it that was bare desktop.
    bare: Rect,
    cell: (i32, i32),
    across: usize,
    /// Cell by cell: whether something in it can be read, and its colour, all
    /// of it taken together.
    cells: Vec<(bool, [u8; 3])>,
    /// Where that surely isn't the wallpaper's own: a busy one says nothing.
    drawn: Vec<Rect>,
    /// Where the icons were then, as far as it was known.
    icons: Option<Vec<Placed>>,
}

/// The darkest and the brightest colour of a place.
type Ends = [[u8; 3]; 2];

impl Written {
    /// `bgra`, top-down, is the screen at `area`, pixel by pixel, with the bare
    /// desktop at `bare`, and `paper` the wallpaper under it. `None` where
    /// there are fewer pixels than that.
    #[must_use]
    pub fn new(
        bgra: &[u8],
        paper: Option<&Ground>,
        (area, bare, scale): (Rect, Rect, f64),
        icons: Option<&[Placed]>,
    ) -> Option<Self> {
        let wide = usize::try_from(area.width()).ok()?;
        let high = usize::try_from(area.height()).ok()?;
        if wide == 0 || high == 0 || bgra.len() < wide * high * 4 {
            return None;
        }
        let cell = (to_px(CELL.0, scale).max(1), to_px(CELL.1, scale).max(1));
        let across = count(area.width(), cell.0);
        let down = count(area.height(), cell.1);
        let mut drawn = Vec::new();
        let cells = (0..down * across).map(|nth| {
            let at = cell_at(area, cell, (nth % across, nth / across));
            let paper = paper.and_then(|paper| on_paper(paper, at)).map(apart);
            let busy = paper.is_some_and(|paper| paper >= BUSY);
            let paper = paper.filter(|_| !busy);
            let (seen, all) = on_screen(bgra, wide, (area, at))?;
            let own = apart(seen);
            let more = paper.is_none_or(|paper| own >= paper * MORE_THAN_PAPER);
            let written = own >= STANDS_OUT && more;
            if written && !busy {
                drawn.push(at);
            }
            Some((written, all))
        });
        let cells = cells.collect::<Option<_>>()?;
        Some(Self {
            area,
            bare,
            cell,
            across,
            cells,
            drawn,
            icons: icons.map(<[Placed]>::to_vec),
        })
    }

    /// Whether it says something of all of `area`.
    #[must_use]
    pub fn covers(&self, area: Rect) -> bool {
        area.intersection(&self.bare) == Some(area)
    }

    /// Whether `icon` was there as it is now. Where they were wasn't known
    /// yet: then it was as it is told now, if anything of it was drawn.
    fn has(&self, icon: &Placed) -> bool {
        let known = self.icons.as_ref().is_none_or(|icons| icons.contains(icon));
        known && self.shows(icon.whole)
    }

    /// Whether anything was drawn on the wallpaper in `area`.
    fn shows(&self, area: Rect) -> bool {
        self.drawn.iter().any(|at| at.intersection(&area).is_some())
    }

    /// The cells in `area`, row by row.
    fn rows(&self, area: Rect) -> impl Iterator<Item = Vec<(Rect, bool, [u8; 3])>> + '_ {
        (0..self.cells.len() / self.across.max(1)).filter_map(move |y| {
            let row: Vec<_> = (0..self.across)
                .filter_map(|x| {
                    let at = cell_at(self.area, self.cell, (x, y)).intersection(&area)?;
                    let (written, all) = self.cells.get(y * self.across + x)?;
                    Some((at, *written, *all))
                })
                .collect();
            (!row.is_empty()).then_some(row)
        })
    }

    /// Where something is written in `area`: a box around each run of rows
    /// that have letters. What is in one of `pictures` is no letter.
    fn letters(&self, area: Rect, pictures: &[Rect]) -> Vec<Rect> {
        let mut found: Vec<Rect> = Vec::new();
        for row in self.rows(area) {
            let written = row.iter().filter(|(at, written, _)| {
                *written && !pictures.iter().any(|one| one.intersection(at).is_some())
            });
            let Some(line) = written.map(|(at, ..)| *at).reduce(around) else {
                continue;
            };
            match found.last_mut() {
                Some(last) if last.bottom >= line.top => *last = around(*last, line),
                _ => found.push(line),
            }
        }
        found
    }

    /// The letters of `icon`'s name in `area`. How large its picture is drawn
    /// isn't sure, so its lower edge may be where the name's place begins: what
    /// begins there and ends with the picture is no name.
    fn name(&self, icon: &Placed, area: Rect, icons: &[Placed]) -> Vec<Rect> {
        // The place it has when it is shown whole reaches over the next one's.
        let pictures: Vec<_> = icons
            .iter()
            .filter(|one| *one != icon)
            .filter_map(|one| one.picture.intersection(&area))
            .collect();
        let mut found = self.letters(area, &pictures);
        let ends = icon.picture.bottom.max(icon.name.top) + 2 * self.cell.1;
        found.retain(|run| run.top > icon.name.top || run.bottom > ends);
        found
    }

    /// The darkest and the brightest cell in `area`: a line a pixel wide
    /// around a picture makes no text hard to read.
    fn ends_in(&self, area: Rect) -> Option<Ends> {
        let mut seen: Vec<_> = self.rows(area).flatten().map(|(.., all)| all).collect();
        seen.sort_by_key(|colour| rough(*colour));
        Some([*seen.first()?, *seen.last()?])
    }
}

impl Desk {
    /// What the words of the Island lie on at `area`, the bare desktop, in
    /// `look`. `icons` are the desktop's, `None` where Windows never said
    /// where they are; `texts` those of the widgets on it.
    #[must_use]
    pub fn behind_words(
        &self,
        look: TextLook,
        (area, scale): (Rect, f64),
        icons: Option<&[Placed]>,
        texts: &[Rect],
        written: Option<&Written>,
    ) -> Vec<Named> {
        if self.solid || !matches!(self.glass.style, GlassStyle::Clear | GlassStyle::Prism) {
            return Vec::new();
        }
        let words = Words {
            desk: self,
            look,
            texts: in_scene(self.scene, of_popup("island")),
            plain: false,
        };
        words.lie_on((area, scale), icons, texts, written)
    }

    /// The same of the widget `surface`, which is on the desktop all the time:
    /// nobody saw what is under it, so an icon counts as Windows tells it, its
    /// name as large as it is written there and its picture as any may be.
    /// `pictured`: Frost draws its own picture of the wallpaper, and no name
    /// shows through that.
    #[must_use]
    pub fn behind_widget(
        &self,
        look: TextLook,
        surface: &Surface,
        pictured: bool,
        icons: Option<&[Placed]>,
    ) -> Vec<Named> {
        if !self.shows_through(pictured) {
            return Vec::new();
        }
        let scale = self.ground.as_ref().map_or(1.0, |ground| ground.scale);
        let words = Words {
            desk: self,
            look,
            texts: surface.shows.texts(self.scene),
            plain: true,
        };
        words.lie_on((surface.area, scale), icons, &[], None)
    }
}

/// The words of a surface, on its glass.
struct Words<'a> {
    desk: &'a Desk,
    look: TextLook,
    texts: Vec<Text>,
    /// A picture's patch in the glass's own colour whatever the texts need,
    /// and the page makes it as strong as each line does (`named.ts`): made
    /// nearer to the guard's colour it was a pale spot around the picture.
    plain: bool,
}

impl Words<'_> {
    fn lie_on(
        &self,
        (area, scale): (Rect, f64),
        icons: Option<&[Placed]>,
        texts: &[Rect],
        written: Option<&Written>,
    ) -> Vec<Named> {
        let Some(icons) = icons else {
            // Then any letters there may be a name's.
            let seen = written.filter(|seen| seen.covers(area) && seen.shows(area));
            let letters = seen.map_or_else(|| vec![area], |seen| seen.letters(area, &[]));
            return letters
                .into_iter()
                .flat_map(|at| self.over(at, scale))
                .collect();
        };
        let mut found: Vec<_> = texts
            .iter()
            .filter_map(|text| text.intersection(&area))
            .flat_map(|text| self.over(text, scale))
            .collect();
        for icon in icons {
            let seen = |at: Rect| written.filter(|seen| seen.has(icon) && seen.covers(at));
            if let Some(name) = icon.name.intersection(&area) {
                let letters =
                    seen(name).map_or_else(|| vec![name], |seen| seen.name(icon, name, icons));
                found.extend(letters.into_iter().flat_map(|at| self.over(at, scale)));
            }
            if let Some(picture) = icon.picture.intersection(&area) {
                let seen = seen(picture);
                found.extend(pieces(picture, scale).filter_map(|at| self.over_picture(at, seen)));
            }
        }
        found
    }

    /// Whether the texts read on `colour`, in the inks they have there. What
    /// helps them where their glass isn't enough lies on it.
    fn read(&self, colour: [f64; 3]) -> bool {
        self.reads(
            colour,
            if self.look.help > 0 {
                What::InFullInk
            } else {
                What::Texts
            },
        )
    }

    /// The same of the signs and the marks in the accent.
    fn read_signs(&self, colour: [f64; 3]) -> bool {
        ink_on(self.look.tone, colour) >= GLYPH_CONTRAST && self.reads(colour, What::All)
    }

    fn reads(&self, colour: [f64; 3], what: What) -> bool {
        reads_at(
            [0; 4],
            self.look.tone,
            over(guard_at(self.look.tone, self.look.help), colour).map(byte),
            &self.texts,
            what,
            TEXT_CONTRAST,
        )
    }

    /// The glass over `seen`.
    fn glass(&self, seen: [f64; 3]) -> [f64; 3] {
        over(fill_in(self.desk.glass.style, self.look), seen)
    }

    /// What the glass shows at `at`, the wallpaper alone behind it.
    fn bare(&self, at: Rect) -> [f64; 3] {
        let paper = self.desk.ground.as_ref();
        let Some(paper) = paper.and_then(|paper| paper.average_in(at)) else {
            return full(self.look.tone);
        };
        self.glass(paper.map(f64::from))
    }

    /// All of `area` covered, whatever is written there.
    fn over(&self, area: Rect, scale: f64) -> impl Iterator<Item = Named> + '_ {
        pieces(area, scale).map(|area| Named {
            area,
            colour: toned(self.bare(area), self.look.tone, |colour| {
                self.read(colour.map(f64::from))
            }),
            strength: 100,
            seen: None,
        })
    }

    /// `area` of an icon's picture, where the texts wouldn't read on it.
    fn over_picture(&self, area: Rect, written: Option<&Written>) -> Option<Named> {
        let seen = written.and_then(|seen| seen.ends_in(area));
        let glass = seen
            .unwrap_or([[0; 3], [255; 3]])
            .map(|seen| self.glass(seen.map(f64::from)));
        let bare = self.bare(area);
        let texts = !glass.iter().all(|on| self.read(*on));
        // A mark that is too faint on the glass alone is no picture's fault.
        let marks = self.read_signs(bare);
        let signs = marks && !glass.iter().all(|on| self.read_signs(*on));
        if !texts && !signs {
            return None;
        }
        let colour = toned(bare, self.look.tone, |colour| {
            let patch = shaded(colour, OVER_PICTURE);
            let mut patched = glass.iter().map(|on| over(patch, *on));
            self.plain
                || patched.all(|on| (!texts || self.read(on)) && (!signs || self.read_signs(on)))
        });
        Some(Named {
            area,
            colour,
            strength: OVER_PICTURE,
            seen: Some(glass.map(|on| on.map(byte))),
        })
    }
}

/// The darkest and the brightest of `paper` in `area`; `None` beside it.
fn on_paper(paper: &Ground, area: Rect) -> Option<Ends> {
    let looks = paper.all_in(area);
    Some([*looks.first()?, *looks.last()?])
}

/// The same of the screen at `at`, read at `area` in rows `wide` pixels long,
/// and its colour all in all.
fn on_screen(bgra: &[u8], wide: usize, (area, at): (Rect, Rect)) -> Option<(Ends, [u8; 3])> {
    let from = |place: i32, edge: i32| usize::try_from(place - edge).ok();
    let (left, right) = (from(at.left, area.left)?, from(at.right, area.left)?);
    let mut found: Option<([u8; 3], u32, [u8; 3], u32)> = None;
    let mut sum = [0_u32; 4];
    for y in from(at.top, area.top)?..from(at.bottom, area.top)? {
        for pixel in bgra
            .get((y * wide + left) * 4..(y * wide + right) * 4)?
            .chunks_exact(4)
        {
            let [blue, green, red, _] = *pixel else {
                continue;
            };
            let colour = [red, green, blue];
            let own = rough(colour);
            for (sum, part) in sum.iter_mut().zip([red, green, blue, 1]) {
                *sum += u32::from(part);
            }
            found = Some(match found {
                None => (colour, own, colour, own),
                Some((dark, least, bright, most)) => {
                    let (dark, least) = if own < least {
                        (colour, own)
                    } else {
                        (dark, least)
                    };
                    let (bright, most) = if own > most {
                        (colour, own)
                    } else {
                        (bright, most)
                    };
                    (dark, least, bright, most)
                }
            });
        }
    }
    let [red, green, blue, pixels] = sum;
    let all = [red, green, blue].map(|part| u8::try_from(part / pixels.max(1)).unwrap_or(u8::MAX));
    found.map(|(dark, _, bright, _)| ([dark, bright], all))
}

/// About how light it is: enough to sort a quarter of a million pixels.
fn rough([red, green, blue]: [u8; 3]) -> u32 {
    2 * u32::from(red) + 7 * u32::from(green) + u32::from(blue)
}

/// The contrast between the two.
fn apart([dark, bright]: Ends) -> f64 {
    let light = |colour: [u8; 3]| luminance(colour.map(f64::from)) + 0.05;
    light(bright) / light(dark)
}

fn around(one: Rect, other: Rect) -> Rect {
    Rect {
        left: one.left.min(other.left),
        top: one.top.min(other.top),
        right: one.right.max(other.right),
        bottom: one.bottom.max(other.bottom),
    }
}

/// How many steps of `step` it takes to get past `length`.
fn count(length: i32, step: i32) -> usize {
    usize::try_from((length.max(0) + step - 1) / step).unwrap_or(0)
}

/// The cell `x`, `y` of `area` in cells of that size, cut where it ends.
fn cell_at(area: Rect, (wide, high): (i32, i32), (x, y): (usize, usize)) -> Rect {
    let steps = |nth: usize| i32::try_from(nth).unwrap_or(i32::MAX);
    let left = area.left.saturating_add(steps(x).saturating_mul(wide));
    let top = area.top.saturating_add(steps(y).saturating_mul(high));
    Rect {
        left,
        top,
        right: left.saturating_add(wide).min(area.right),
        bottom: top.saturating_add(high).min(area.bottom),
    }
}

fn pieces(area: Rect, scale: f64) -> impl Iterator<Item = Rect> {
    let size = (to_px(PIECE.0, scale).max(1), to_px(PIECE.1, scale).max(1));
    let (across, down) = (count(area.width(), size.0), count(area.height(), size.1));
    (0..across * down).map(move |nth| cell_at(area, size, (nth % across, nth / across)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glass::names::{Cells, Label};
    use crate::glass::{GlassSettings, Small, ToneChoice};
    use crate::tone::{Fit, Placement, Tone};

    /// The place the Island opens to at 100%, on a screen of 1920.
    const PLACE: Rect = rect(760, 16, 1160, 440);
    const CELLS: Cells = Cells {
        spacing: (100, 100),
        icon: (48, 48),
        line: 16,
    };
    const SCREEN: Rect = rect(0, 0, 1920, 1080);
    const PALE: [u8; 3] = [226, 222, 214];
    const NIGHT: [u8; 3] = [24, 30, 52];

    const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    /// The place in one colour, with something drawn in its boxes.
    fn drawn(ground: [u8; 3], boxes: &[(Rect, [u8; 3])]) -> Vec<u8> {
        let mut bgra = Vec::new();
        for y in PLACE.top..PLACE.bottom {
            for x in PLACE.left..PLACE.right {
                let here = |at: &Rect| {
                    (at.left..at.right).contains(&x) && (at.top..at.bottom).contains(&y)
                };
                let on = boxes.iter().rfind(|(at, _)| here(at));
                let [red, green, blue] = on.map_or(ground, |(_, colour)| *colour);
                bgra.extend([blue, green, red, 255]);
            }
        }
        bgra
    }

    /// A line of a name as Windows draws it: light strokes, each with its
    /// shadow.
    fn name(at: Rect) -> Vec<(Rect, [u8; 3])> {
        let stroke = |left| rect(left, at.top, left + 1, at.bottom);
        (at.left..at.right)
            .step_by(4)
            .flat_map(|left| [(stroke(left), [250; 3]), (stroke(left + 1), [90; 3])])
            .collect()
    }

    fn desk(ground: [u8; 3], tone: ToneChoice) -> Desk {
        let [red, green, blue] = ground;
        let bgra = [blue, green, red, 255].repeat(64 * 36);
        let small = Small {
            bgra: &bgra,
            width: 64,
            height: 36,
        };
        let placement = Placement {
            width: 1920,
            height: 1080,
            fit: Fit::Stretch,
            monitor: SCREEN,
            desktop: SCREEN,
        };
        Desk {
            glass: GlassSettings {
                style: GlassStyle::Clear,
                tone,
            },
            tone: Tone::Light,
            solid: false,
            ground: Some(Ground::new(
                Some(small),
                Some(small),
                &placement,
                ground,
                1.0,
            )),
            scene: "game",
        }
    }

    const fn look(tone: Tone) -> TextLook {
        TextLook {
            tone,
            guard: None,
            help: 0,
        }
    }

    fn overlaps(found: &[Named], area: Rect) -> bool {
        found
            .iter()
            .any(|one| one.area.intersection(&area).is_some())
    }

    #[test]
    fn only_where_a_name_has_letters_is_anything_covered() {
        // The icon's place reaches over the whole pill. Its name is one short
        // line under it, and the pill has nothing but wallpaper behind it.
        let icon = CELLS.placed(840, 8, None);
        let letters = rect(842, 62, 886, 72);
        for (ground, tone) in [(PALE, Tone::Light), (NIGHT, Tone::Dark)] {
            let desk = desk(ground, ToneChoice::Auto);
            let bgra = drawn(ground, &name(letters));
            let at = (PLACE, 1.0);
            let written = Written::new(
                &bgra,
                desk.ground.as_ref(),
                (PLACE, PLACE, 1.0),
                Some(&[icon]),
            );
            assert!(written.is_some());
            let found = desk.behind_words(look(tone), at, Some(&[icon]), &[], written.as_ref());
            assert!(overlaps(&found, letters), "{ground:?}");
            assert!(!overlaps(&found, rect(760, 80, 1160, 440)), "no name there");
            assert!(!overlaps(&found, rect(900, 16, 1160, 440)), "nor beside it");
            // In the colour the glass has there: nothing is seen of it.
            let glass = over(
                fill_in(GlassStyle::Clear, look(tone)),
                ground.map(f64::from),
            );
            for one in found.iter().filter(|one| one.strength == 100) {
                let off = |at: usize| (f64::from(one.colour[at]) - glass[at]).abs();
                assert!(
                    [0, 1, 2].into_iter().all(|at| off(at) < 3.0),
                    "{one:?} {glass:?}"
                );
            }
        }
    }

    #[test]
    fn the_next_icon_s_picture_is_no_name() {
        // A name has room down to there, for when it is shown whole.
        let icons = [CELLS.placed(840, 8, None), CELLS.placed(840, 108, None)];
        let picture = rect(842, 110, 886, 154);
        let desk = desk(NIGHT, ToneChoice::Auto);
        let boxes = [
            name(rect(842, 62, 886, 72)),
            vec![(picture, [255, 220, 130])],
        ]
        .concat();
        let written = Written::new(
            &drawn(NIGHT, &boxes),
            desk.ground.as_ref(),
            (PLACE, PLACE, 1.0),
            Some(&icons),
        );
        let at = (PLACE, 1.0);
        let found = desk.behind_words(look(Tone::Dark), at, Some(&icons), &[], written.as_ref());
        let (names, pictures): (Vec<_>, Vec<_>) =
            found.into_iter().partition(|one| one.seen.is_none());
        assert!(overlaps(&names, rect(842, 62, 886, 72)));
        assert!(!overlaps(&names, picture));
        assert!(overlaps(&pictures, picture));
    }

    /// KD-579: the look came before Explorer had drawn the icons.
    #[test]
    fn an_icon_not_drawn_yet_counts_as_a_whole() {
        let label = Label {
            width: 44,
            height: 16,
        };
        let icon = CELLS.placed(840, 20, Some(label));
        for (ground, tone) in [(PALE, Tone::Light), (NIGHT, Tone::Dark)] {
            let desk = desk(ground, ToneChoice::Auto);
            let paper = desk.ground.as_ref();
            let words = |icons: &[Placed], written: Option<&Written>| {
                desk.behind_words(look(tone), (PLACE, 1.0), Some(icons), &[], written)
            };
            let unseen = words(&[icon], None);
            assert!(overlaps(&unseen, rect(842, 74, 886, 84)), "its name");
            assert!(unseen.iter().any(|one| one.seen.is_some()), "its picture");
            assert!(!overlaps(&unseen, rect(900, 16, 1160, 440)), "nor more");
            // Where it is was known by then, or not.
            for known in [None, Some(&[icon][..])] {
                let bare = Written::new(&drawn(ground, &[]), paper, (PLACE, PLACE, 1.0), known);
                assert!(bare.is_some());
                let found = words(&[icon], bare.as_ref());
                assert_eq!(found, unseen, "{ground:?} {known:?}");
                // And Windows never says where they are.
                let nowhere =
                    |written| desk.behind_words(look(tone), (PLACE, 1.0), None, &[], written);
                assert_eq!(nowhere(bare.as_ref()), nowhere(None));
            }
        }
    }

    #[test]
    fn an_icon_nobody_saw_there_counts_as_a_whole() {
        let desk = desk(NIGHT, ToneChoice::Auto);
        let icon = CELLS.placed(840, 8, None);
        let at = (PLACE, 1.0);
        let whole = desk.behind_words(look(Tone::Dark), at, Some(&[icon]), &[], None);
        assert!(overlaps(&whole, rect(820, 100, 830, 110)));
        assert!(!overlaps(&whole, rect(940, 16, 1160, 440)));

        // It was dragged there since: what was read is of another place.
        let old = CELLS.placed(1040, 8, None);
        let written = Written::new(&drawn(NIGHT, &[]), None, (PLACE, PLACE, 1.0), Some(&[old]));
        let moved = desk.behind_words(look(Tone::Dark), at, Some(&[icon]), &[], written.as_ref());
        assert_eq!(moved, whole);
        // And Windows never said where they are.
        let silent = desk.behind_words(look(Tone::Dark), at, None, &[], None);
        assert!(overlaps(&silent, rect(1100, 400, 1110, 410)));
        assert_eq!(
            desk.behind_words(look(Tone::Dark), at, Some(&[]), &[], None),
            []
        );
    }

    #[test]
    fn a_picture_is_covered_only_where_a_text_would_not_read_on_it() {
        let icon = CELLS.placed(840, 20, None);
        let on = |ground: [u8; 3], tone, picture: [u8; 3]| {
            let desk = desk(ground, ToneChoice::Auto);
            let mut boxes = name(rect(842, 74, 886, 84));
            boxes.push((rect(840, 20, 888, 68), picture));
            let art = drawn(ground, &boxes);
            let at = (PLACE, 1.0);
            let written = Written::new(
                &art,
                desk.ground.as_ref(),
                (PLACE, PLACE, 1.0),
                Some(&[icon]),
            );
            let mut found = desk.behind_words(look(tone), at, Some(&[icon]), &[], written.as_ref());
            found.retain(|one| one.seen.is_some());
            found
        };
        // A dark one behind light ink, a pale one behind dark ink.
        assert_eq!(on(NIGHT, Tone::Dark, [20, 40, 90]), []);
        for one in on(PALE, Tone::Light, [255, 220, 130]) {
            let seen = one.seen.unwrap_or_default();
            assert!(
                seen.iter()
                    .all(|on| ink_on(Tone::Light, on.map(f64::from)) >= TEXT_CONTRAST)
            );
        }
        // And the other way round: so much of the glass's colour that it reads.
        for (ground, tone, picture) in [
            (NIGHT, Tone::Dark, [255, 220, 130]),
            (PALE, Tone::Light, [20, 40, 90]),
        ] {
            let found = on(ground, tone, picture);
            let mut seen = found.iter().filter_map(|one| one.seen).flatten();
            assert!(seen.any(|on| ink_on(tone, on.map(f64::from)) < GLYPH_CONTRAST));
            for one in found {
                assert_eq!(one.strength, OVER_PICTURE);
                let glass = over(
                    fill_in(GlassStyle::Clear, look(tone)),
                    picture.map(f64::from),
                );
                let patched = over(shaded(one.colour, OVER_PICTURE), glass);
                assert!(ink_on(tone, patched) >= TEXT_CONTRAST, "{one:?}");
            }
        }
    }

    #[test]
    fn a_picture_behind_a_widget_has_the_glass_s_own_colour() {
        use crate::glass::readable::{Shows, Surface};
        use crate::widgets::{WidgetKind, WidgetSize};
        let widget = Surface {
            shows: Shows::Widget(WidgetKind::Month, WidgetSize::L),
            area: PLACE,
        };
        for (ground, tone) in [(PALE, Tone::Light), (NIGHT, Tone::Dark)] {
            let desk = desk(ground, ToneChoice::Auto);
            let icon = CELLS.placed(840, 20, None);
            let found = desk.behind_widget(look(tone), &widget, false, Some(&[icon]));
            let own = desk.behind_widget(look(tone), &widget, false, None);
            let own = own.first().map(|one| one.colour);
            let pictures: Vec<_> = found.iter().filter(|one| one.seen.is_some()).collect();
            assert!(!pictures.is_empty());
            for one in pictures {
                assert_eq!(Some(one.colour), own, "{tone:?}");
            }
        }
    }

    #[test]
    fn a_widget_s_text_counts_as_a_name_does() {
        let desk = desk(PALE, ToneChoice::Auto);
        let text = rect(900, 30, 960, 44);
        let found = desk.behind_words(look(Tone::Light), (PLACE, 1.0), Some(&[]), &[text], None);
        assert!(overlaps(&found, text));
        let frost = Desk {
            glass: GlassSettings {
                style: GlassStyle::Frost,
                ..desk.glass
            },
            ..desk
        };
        let at = (PLACE, 1.0);
        assert_eq!(
            frost.behind_words(look(Tone::Light), at, Some(&[]), &[text], None),
            []
        );
    }
}
