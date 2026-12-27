//! How Kaleo's Alt+Tab lays its windows out (KD-418): one height for every
//! picture, each as wide as its window's own shape asks, in centred rows on
//! a card that is as wide as they need and the screen allows. Pure logic, in
//! DIP; the page (src/switcher/Switcher.css) draws with the same sizes.

use std::ops::Range;

/// Left free on each side of the card.
const SIDE: f64 = 48.0;
/// The widest the card gets, however wide the screen.
const WIDEST: f64 = 1680.0;
/// Of the work area's height, the most the card takes.
const TALLEST: f64 = 0.8;
/// The card's padding, its rim included, and the room between two windows.
const PADDING: f64 = 16.0;
const GAP: f64 = 12.0;
/// Round a picture in its own small card: 8 on every side, and the line with
/// the app's icon and the title, 20 high with 8 under it.
const INSET: f64 = 8.0;
const HEAD: f64 = 28.0;
/// The narrowest small card: its title still says something.
const NARROWEST: f64 = 148.0;
/// The widest a picture gets for its height: a wider window's is lower than
/// the others, and stands in the middle. A narrow window needs no such
/// limit, since [`NARROWEST`] is wider than its picture.
const WIDEST_SHAPE: f64 = 2.0;
/// The shape of the box for a window without a picture.
const PLAIN_SHAPE: f64 = 1.6;
/// The pictures' height for one row, for two and for three. More than three
/// rows scroll.
const HEIGHTS: [f64; 3] = [168.0, 140.0, 116.0];
/// Over the rows while filtering, and under them while some are out of view.
const FIELD: f64 = 40.0 + 14.0;
const NOTE: f64 = 14.0 + 14.0;
/// The card while something is typed: the field and "No windows match" fit.
const FILTERING: f64 = 440.0;

/// What the screen has for the card, in DIP: its work area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    pub width: f64,
    pub height: f64,
}

/// A window's own size in DIP, or `None` when it has no picture (it is
/// minimised).
pub type Size = Option<(f64, f64)>;

/// The windows of the switcher in their rows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rows {
    /// The pictures' height.
    pub picture: f64,
    /// Each picture's own width and height, in the windows' order: whole,
    /// and never larger than the window.
    pub pictures: Vec<(f64, f64)>,
    /// Which windows each row has.
    pub rows: Vec<Range<usize>>,
    /// How many rows show at once.
    pub visible: usize,
    /// The card's own size.
    pub width: f64,
    pub height: f64,
}

impl Room {
    /// The widest the card gets here.
    fn widest(self) -> f64 {
        (self.width - 2.0 * SIDE).clamp(NARROWEST + 2.0 * PADDING, WIDEST)
    }

    /// The pictures' height for these `windows`: the largest at which they all fit in the
    /// rows that go with it. Chosen once, when the switcher opens.
    #[must_use]
    pub fn picture(self, windows: &[Size]) -> f64 {
        let fits = |&(rows, &picture): &(usize, &f64)| {
            let pictures = pictures(windows, picture);
            broken(&pictures, self.widest()).len() <= rows
                && card_height(rows, picture, 0.0) <= self.height * TALLEST
        };
        (1..)
            .zip(&HEIGHTS)
            .find(fits)
            .map_or(HEIGHTS[2], |(_, &picture)| picture)
    }

    /// These `windows` in rows, with pictures `picture` high.
    /// `least` is the card's width so far, which it keeps while it is open:
    /// a letter typed doesn't make it narrower.
    #[must_use]
    pub fn rows(self, windows: &[Size], picture: f64, filtering: bool, least: f64) -> Rows {
        let pictures = pictures(windows, picture);
        let rows = broken(&pictures, self.widest());
        let field = if filtering { FIELD } else { 0.0 };
        let fits =
            |rows: usize, extra: f64| card_height(rows, picture, extra) <= self.height * TALLEST;
        let wanted = rows.len().clamp(1, HEIGHTS.len());
        let visible = if wanted == rows.len().max(1) && fits(wanted, field) {
            wanted
        } else {
            (1..=wanted)
                .rev()
                .find(|&rows| fits(rows, field + NOTE))
                .unwrap_or(1)
        };
        let note = if visible < rows.len() { NOTE } else { 0.0 };
        let widest = rows
            .iter()
            .map(|row| row_width(&pictures[row.clone()]))
            .fold(0.0, f64::max);
        let least = if filtering {
            least.max(FILTERING)
        } else {
            least
        };
        Rows {
            width: (widest + 2.0 * PADDING).max(least).min(self.widest()),
            height: card_height(visible, picture, field + note),
            picture,
            pictures,
            rows,
            visible,
        }
    }

    /// The most room the card takes for these `windows`, whatever is typed:
    /// what is behind that is what its texts have to be read on.
    #[must_use]
    pub fn most(self, windows: &[Size]) -> (f64, f64) {
        let picture = self.picture(windows);
        let opened = self.rows(windows, picture, false, 0.0);
        let typed = self.rows(windows, picture, true, opened.width);
        (typed.width, typed.height.max(opened.height))
    }
}

impl Rows {
    /// The row window `at` is in.
    #[must_use]
    pub fn row_of(&self, at: usize) -> usize {
        self.rows
            .iter()
            .position(|row| row.contains(&at))
            .unwrap_or(0)
    }

    /// The first row in view so that window `at` is, from `first`: it moves
    /// only as far as that needs.
    #[must_use]
    pub fn first(&self, at: usize, first: usize) -> usize {
        let row = self.row_of(at);
        let last = self.rows.len().saturating_sub(self.visible);
        first
            .clamp((row + 1).saturating_sub(self.visible), row)
            .min(last)
    }

    /// The window over (`up`) or under window `at`: the one whose middle is
    /// nearest, round from the last row to the first. In a single row it is
    /// `at` itself.
    #[must_use]
    pub fn beside(&self, at: usize, up: bool) -> usize {
        let count = self.rows.len();
        if count < 2 {
            return at;
        }
        let row = self.row_of(at);
        let to = if up { row + count - 1 } else { row + 1 } % count;
        let from = self.middle(row, at);
        self.rows[to]
            .clone()
            .min_by(|&a, &b| {
                let far = |at| (self.middle(to, at) - from).abs();
                far(a).total_cmp(&far(b))
            })
            .unwrap_or(at)
    }

    /// The middle of window `at` in `row`, from the middle of the card.
    fn middle(&self, row: usize, at: usize) -> f64 {
        let row = self.rows[row].clone();
        let before = &self.pictures[row.start..at];
        let left: f64 = before.iter().map(|&each| card_width(each) + GAP).sum();
        left + card_width(self.pictures[at]) / 2.0 - row_width(&self.pictures[row]) / 2.0
    }
}

/// Each window's picture at `picture` high at most, in whole DIP.
fn pictures(windows: &[Size], picture: f64) -> Vec<(f64, f64)> {
    let known = |(width, height): &(f64, f64)| {
        width.is_finite() && height.is_finite() && *width > 0.0 && *height > 0.0
    };
    windows
        .iter()
        .map(|window| {
            let Some((width, height)) = window.filter(known) else {
                return ((picture * PLAIN_SHAPE).round(), picture);
            };
            let scale = (picture / height)
                .min(picture * WIDEST_SHAPE / width)
                .min(1.0);
            let whole = |size: f64| (size * scale).round().max(1.0);
            (whole(width), whole(height))
        })
        .collect()
}

/// The small card round a picture.
fn card_width((width, _): (f64, f64)) -> f64 {
    (width + 2.0 * INSET).max(NARROWEST)
}

fn row_width(pictures: &[(f64, f64)]) -> f64 {
    let cards: f64 = pictures.iter().map(|&each| card_width(each) + GAP).sum();
    (cards - GAP).max(0.0)
}

/// Where the rows break: each takes as many windows as `widest` has room for.
fn broken(pictures: &[(f64, f64)], widest: f64) -> Vec<Range<usize>> {
    let room = widest - 2.0 * PADDING;
    let mut rows: Vec<Range<usize>> = Vec::new();
    for at in 0..pictures.len() {
        match rows.last_mut() {
            Some(row) if row_width(&pictures[row.start..=at]) <= room => row.end = at + 1,
            _ => rows.push(at..at + 1),
        }
    }
    rows
}

/// The card with `rows` rows of pictures `picture` high and `extra` over and
/// under them.
fn card_height(rows: usize, picture: f64, extra: f64) -> f64 {
    let rows = f64::from(u32::try_from(rows).unwrap_or(u32::MAX));
    2.0 * PADDING + extra + rows * (picture + HEAD + 2.0 * INSET + GAP) - GAP
}

#[cfg(test)]
// Whole DIP throughout, and a row's windows are a range.
#[allow(clippy::float_cmp, clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    /// 1536 x 960 at 125%, the dock's room taken.
    const LAPTOP: Room = Room {
        width: 1536.0,
        height: 864.0,
    };

    fn laid(room: Room, windows: &[Size]) -> Rows {
        room.rows(windows, room.picture(windows), false, 0.0)
    }

    fn wide(count: usize) -> Vec<Size> {
        vec![Some((1600.0, 1000.0)); count]
    }

    #[test]
    fn few_windows_get_a_card_that_hugs_them() {
        let one = laid(LAPTOP, &wide(1));
        assert_eq!((one.picture, one.pictures[0]), (168.0, (269.0, 168.0)));
        assert_eq!((one.width, one.height), (269.0 + 16.0 + 32.0, 244.0));
        let two = laid(LAPTOP, &wide(2));
        assert_eq!(two.width, 2.0 * 285.0 + 12.0 + 32.0);
        assert_eq!(two.rows, [0..2]);
    }

    #[test]
    fn it_grows_sideways_first_then_the_pictures_get_smaller() {
        for (windows, picture, rows) in [
            (4, 168.0, 1),
            (5, 140.0, 1),
            (10, 140.0, 2),
            (11, 116.0, 2),
            (18, 116.0, 3),
        ] {
            let laid = laid(LAPTOP, &wide(windows));
            assert_eq!(
                (laid.picture, laid.rows.len()),
                (picture, rows),
                "{windows}"
            );
            assert_eq!(laid.visible, rows, "{windows}");
            assert!(laid.width <= 1536.0 - 96.0, "{windows}");
        }
        let wall = Room {
            width: 2560.0,
            height: 1300.0,
        };
        assert!(laid(wall, &wide(19)).width <= 1680.0);
    }

    #[test]
    fn it_never_takes_more_than_its_part_of_the_screen() {
        for (width, height) in [
            (1280.0, 640.0),
            (1536.0, 864.0),
            (1920.0, 1000.0),
            (2560.0, 1360.0),
            (700.0, 400.0),
        ] {
            let room = Room { width, height };
            for windows in [1, 2, 5, 9, 19, 60] {
                let opened = laid(room, &wide(windows));
                for filtering in [false, true] {
                    let card = room.rows(&wide(windows), opened.picture, filtering, opened.width);
                    assert!(card.height <= height * 0.8, "{width} {windows} {filtering}");
                    assert!(
                        card.width <= (width - 96.0).min(1680.0),
                        "{width} {windows}"
                    );
                    assert!(card.visible >= 1 && card.visible <= 3);
                    let most = room.most(&wide(windows));
                    assert!(card.width <= most.0 && card.height <= most.1);
                }
            }
        }
    }

    #[test]
    fn a_picture_has_its_windows_shape() {
        let laid = laid(
            LAPTOP,
            &[
                Some((414.0, 900.0)),
                Some((3440.0, 1000.0)),
                None,
                Some((1000.0, 1000.0)),
                Some((f64::NAN, 100.0)),
                Some((200.0, 90.0)),
            ],
        );
        // One height, but for the one too wide for it and for a window that
        // is smaller than the others' pictures.
        assert_eq!(
            laid.pictures,
            [
                (64.0, 140.0),
                (280.0, 81.0),
                (224.0, 140.0),
                (140.0, 140.0),
                (224.0, 140.0),
                (200.0, 90.0),
            ]
        );
        // The phone's small card is as wide as its title needs.
        assert_eq!(card_width(laid.pictures[0]), 148.0);
        assert_eq!(laid.rows.len(), 1);
    }

    #[test]
    fn what_is_typed_changes_neither_the_pictures_nor_the_width() {
        let opened = laid(LAPTOP, &wide(9));
        let typed = LAPTOP.rows(&wide(2), opened.picture, true, opened.width);
        assert_eq!((typed.picture, typed.width), (opened.picture, opened.width));
        assert_eq!(typed.rows, [0..2]);
        // Room for the field, however narrow it opened.
        let narrow = laid(LAPTOP, &wide(1));
        assert_eq!(LAPTOP.rows(&[], 168.0, true, narrow.width).width, 440.0);
    }

    #[test]
    fn rows_scroll_only_as_far_as_the_chosen_window_needs() {
        let many = laid(LAPTOP, &wide(40));
        assert_eq!((many.rows.len(), many.visible), (7, 3));
        let row = |row: usize| many.rows[row].start;
        assert_eq!(many.first(row(0), 0), 0);
        assert_eq!(many.first(row(2), 0), 0);
        assert_eq!(many.first(row(3), 0), 1);
        assert_eq!(many.first(row(2), 1), 1);
        assert_eq!(many.first(row(0), 1), 0);
        assert_eq!(many.first(row(6), 0), 4);
        // Fewer rows than were scrolled past.
        assert_eq!(laid(LAPTOP, &wide(4)).first(0, 4), 0);
    }

    #[test]
    fn up_and_down_go_to_the_nearest_window() {
        // Six over six over one, each row centred.
        let rows = laid(LAPTOP, &wide(13));
        assert_eq!(rows.rows, [0..6, 6..12, 12..13]);
        assert_eq!(rows.beside(1, false), 7);
        assert_eq!(rows.beside(7, true), 1);
        for at in 6..12 {
            assert_eq!(rows.beside(at, false), 12);
        }
        assert!([2, 3].contains(&rows.beside(12, false)));
        assert!([8, 9].contains(&rows.beside(12, true)));
        assert_eq!(rows.beside(1, true), 12);
        // One row: there is nothing over or under it.
        assert_eq!(laid(LAPTOP, &wide(3)).beside(1, false), 1);
    }

    #[test]
    fn nothing_open_is_laid_out_too() {
        let none = LAPTOP.rows(&[], 168.0, false, 0.0);
        assert_eq!((none.visible, none.rows.len()), (1, 0));
        assert_eq!((none.first(0, 0), none.beside(0, true)), (0, 0));
    }
}
