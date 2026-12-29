//! Whether Windows' blur behind a popup is what is behind it, or black
//! (KD-343).
//!
//! On some PCs Windows hands the glass a black picture in place of the
//! blurred one, with nothing said: the adapter draws blurs, transparency
//! effects are on, every call succeeds. A Light card is then dark text on
//! near-black. The only one who can tell is the screen, so a popup at rest is
//! read once more and held against what was behind it before it showed.

use super::{Fills, GlassStyle, Ground, whole};
use crate::appbar::Rect;
use crate::tokens::{GLASS_CLEAR_DARK, GLASS_CLEAR_LIGHT, GLASS_GUARD_DARK, GLASS_GUARD_LIGHT};
use crate::tone::Linear;

/// What the screen says about the blur behind one popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blur {
    /// What was behind the popup shows through it.
    Real,
    /// The popup's fill lies over black, where it wasn't black behind.
    Black,
    /// Nothing to go by: near black behind it, or too little bare glass.
    Unsure,
}

/// Of all cells, the percentage that decides, and how many it takes at the
/// least. Of the Control Center 31 percent is bare glass, the rest its tiles.
const SHARE: usize = 20;
const LEAST: usize = 6;
/// A real blur leaves next to no cell that is the fill over black, in percent.
const STRAY: usize = 10;
/// How near a cell is to the fill over black to be it, in 8 bits a channel.
const SAME: f64 = 4.0;
/// How far the fill over what was behind has to be from the fill over black
/// for a cell to tell the two apart.
const APART: f64 = 12.0;
/// The same two under a cover as thick as Settings' and the license window's,
/// of which a seventh shows through: a dark blur is nearer to a black one
/// there, so it takes more to call it black.
const THICK: u8 = 200;
const SAME_THICK: f64 = 2.0;
const APART_THICK: f64 = 20.0;

/// How near is the same and how far is another, for a card of `fill`.
fn limits(fill: [u8; 4]) -> (f64, f64) {
    if fill[3] >= THICK {
        (SAME_THICK, APART_THICK)
    } else {
        (SAME, APART)
    }
}

/// The verdict on a card of `fill`, from cells of the screen as they were
/// before it showed and as they are now, one after the other.
#[must_use]
pub fn judge(fill: [u8; 4], cells: &[(Linear, Linear)]) -> Blur {
    let on_black = over(fill, [0.0; 3]);
    let (same, apart) = limits(fill);
    let (mut black, mut lit) = (0, 0);
    for (behind, now) in cells {
        let real = over(fill, behind.to_rgb().map(f64::from));
        if furthest(real, on_black) <= apart {
            continue;
        }
        let now = now.to_rgb().map(f64::from);
        if furthest(now, on_black) <= same {
            black += 1;
        } else if share_of(now, on_black, real) >= 0.5 {
            lit += 1;
        }
    }
    let share = |count: usize, percent: usize| count * 100 >= cells.len() * percent;
    let decides = |count: usize| count >= LEAST && share(count, SHARE);
    if decides(black) {
        Blur::Black
    } else if decides(lit) && !share(black, STRAY) {
        Blur::Real
    } else {
        Blur::Unsure
    }
}

/// Whether the screen `around` a card of `fill` is near black, so nothing
/// behind the card may be anything else by now: a video that faded out, a
/// screen that is going off. Then what its glass shows says nothing. Also with
/// nothing read.
#[must_use]
pub fn dark_around(fill: [u8; 4], around: &[Linear]) -> bool {
    let on_black = over(fill, [0.0; 3]);
    let (_, apart) = limits(fill);
    let near =
        |cell: &&Linear| furthest(over(fill, cell.to_rgb().map(f64::from)), on_black) <= apart;
    around.iter().filter(near).count() * 2 >= around.len()
}

/// Whether the blur behind the dock at `area` is black: nothing at all shows
/// through its glass `now`, where the window that `was` there has light
/// places. In so many pieces along the dock; the black Windows hands over is
/// all black, which hardly any window is.
#[must_use]
pub fn black_behind(was: &Ground, now: &Ground, area: Rect) -> bool {
    const PIECES: i32 = 8;
    const LIT: u8 = 90;
    const NOTHING: u8 = 8;
    let side = area.height() > area.width();
    let piece = |at: i32| {
        let along = |from: i32, to: i32, at: i32| from + (to - from) * at / PIECES;
        if side {
            Rect {
                top: along(area.top, area.bottom, at),
                bottom: along(area.top, area.bottom, at + 1),
                ..area
            }
        } else {
            Rect {
                left: along(area.left, area.right, at),
                right: along(area.left, area.right, at + 1),
                ..area
            }
        }
    };
    let brightest = |ground: &Ground, at: i32| {
        let mixed = ground.mixed_as_drawn(piece(at));
        mixed.and_then(|mixed| mixed.into_iter().max())
    };
    let lit = (0..PIECES).any(|at| brightest(was, at).is_some_and(|most| most >= LIT));
    let nothing = (0..PIECES).all(|at| brightest(now, at).is_some_and(|most| most <= NOTHING));
    lit && nothing
}

/// The strips above, below, left and right of `card`, `wide` across, as far
/// as they are on `screen`.
#[must_use]
pub fn strips(card: Rect, wide: i32, screen: Rect) -> Vec<Rect> {
    let strip = |left: i32, top: i32, right: i32, bottom: i32| Rect {
        left: left.max(screen.left),
        top: top.max(screen.top),
        right: right.min(screen.right),
        bottom: bottom.min(screen.bottom),
    };
    [
        strip(card.left, card.top - wide, card.right, card.top),
        strip(card.left, card.bottom, card.right, card.bottom + wide),
        strip(card.left - wide, card.top, card.left, card.bottom),
        strip(card.right, card.top, card.right + wide, card.bottom),
    ]
    .into_iter()
    .filter(|strip| strip.width() > 0 && strip.height() > 0)
    .collect()
}

/// Pairs the cells read of `area` (in rows of `cell` pixels, `tone::cells`)
/// before and now, only those that lie within `card` as a whole.
#[must_use]
pub fn within(
    area: Rect,
    cell: i32,
    card: Rect,
    before: &[Linear],
    now: &[Linear],
) -> Vec<(Linear, Linear)> {
    beside(area, cell, card, &[], before, now)
}

/// As [`within`], without the cells any of `pictures` lies over: other
/// windows' pictures on the card say nothing about its glass (KD-398).
#[must_use]
pub fn beside(
    area: Rect,
    cell: i32,
    card: Rect,
    pictures: &[Rect],
    before: &[Linear],
    now: &[Linear],
) -> Vec<(Linear, Linear)> {
    if cell <= 0 || before.len() != now.len() {
        return Vec::new();
    }
    let tops = (area.top..area.bottom).step_by(usize::try_from(cell).unwrap_or(1));
    let boxes = tops.flat_map(|top| {
        (area.left..area.right)
            .step_by(usize::try_from(cell).unwrap_or(1))
            .map(move |left| (left, top))
    });
    let clear = |(left, top): (i32, i32)| {
        left >= card.left
            && top >= card.top
            && left + cell <= card.right
            && top + cell <= card.bottom
            && !pictures.iter().any(|picture| {
                left < picture.right
                    && left + cell > picture.left
                    && top < picture.bottom
                    && top + cell > picture.top
            })
    };
    boxes
        .zip(before.iter().zip(now))
        .filter(|(at, _)| clear(*at))
        .map(|(_, (before, now))| (*before, *now))
        .collect()
}

/// What a popup is drawn in: `guard` percent of glass/guard's colour, or its
/// style's own fill with none.
#[must_use]
pub fn popup_fill(style: GlassStyle, dark: bool, guard: u8) -> [u8; 4] {
    let of = |fills: Fills| if dark { fills.dark } else { fills.light };
    if guard == 0 {
        return of(style.fills());
    }
    let [red, green, blue, _] = if dark {
        GLASS_GUARD_DARK
    } else {
        GLASS_GUARD_LIGHT
    };
    let alpha = whole(f64::from(guard.min(100)) * 2.55);
    [red, green, blue, u8::try_from(alpha).unwrap_or(u8::MAX)]
}

/// What Settings and the license window are drawn in: 85% of glass/guard's
/// colour (83% in Dark) over Clear (`settings.css`, `license.css`).
#[must_use]
pub fn window_fill(dark: bool) -> [u8; 4] {
    let ([red, green, blue, _], [.., clear], cover) = if dark {
        (GLASS_GUARD_DARK, GLASS_CLEAR_DARK, 0.83)
    } else {
        (GLASS_GUARD_LIGHT, GLASS_CLEAR_LIGHT, 0.85)
    };
    let through = (1.0 - cover) * (1.0 - f64::from(clear) / 255.0);
    let alpha = whole(255.0 * (1.0 - through));
    [red, green, blue, u8::try_from(alpha).unwrap_or(u8::MAX)]
}

/// `fill` over an opaque `under`, blended in sRGB as the web view does.
fn over(fill: [u8; 4], under: [f64; 3]) -> [f64; 3] {
    let alpha = f64::from(fill[3]) / 255.0;
    [0, 1, 2].map(|at| f64::from(fill[at]) * alpha + under[at] * (1.0 - alpha))
}

/// The channel they differ most in, by how much.
fn furthest(one: [f64; 3], other: [f64; 3]) -> f64 {
    let apart = [0, 1, 2].map(|at: usize| (one[at] - other[at]).abs());
    apart.into_iter().fold(0.0, f64::max)
}

/// How far `at` is on the way `from` one colour `to` another: 0 to 1 and on.
fn share_of(at: [f64; 3], from: [f64; 3], to: [f64; 3]) -> f64 {
    let along = |colour: [f64; 3]| -> f64 {
        (0..3)
            .map(|channel| (colour[channel] - from[channel]) * (to[channel] - from[channel]))
            .sum()
    };
    along(at) / along(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIGHT_62: [u8; 4] = GLASS_GUARD_LIGHT;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    fn cell(rgb: [u8; 3]) -> Linear {
        Linear::from_rgb(rgb)
    }

    /// `fill` over `under`, as the screen would read it back.
    fn painted(fill: [u8; 4], under: [u8; 3]) -> Linear {
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        cell(over(fill, under.map(f64::from)).map(|c| c.round() as u8))
    }

    /// Kaleo's Alt+Tab with four windows at 100%, cards and all: what is
    /// behind it, its glass now, and the windows' pictures.
    fn switcher(behind: [u8; 3], glass: Linear, picture: [u8; 3]) -> Vec<(Linear, Linear)> {
        let area = rect(0, 0, 944, 288);
        let card = rect(0, 24, 944, 249);
        let pictures: Vec<Rect> = (0..4)
            .map(|at| rect(24 + 228 * at, 76, 224 + 228 * at, 200))
            .collect();
        let (mut before, mut now) = (Vec::new(), Vec::new());
        for top in (0..288).step_by(16) {
            for left in (0..944).step_by(16) {
                let on = |spot: &Rect| {
                    left + 16 > spot.left
                        && left < spot.right
                        && top + 16 > spot.top
                        && top < spot.bottom
                };
                before.push(cell(behind));
                now.push(if pictures.iter().any(on) {
                    cell(picture)
                } else {
                    glass
                });
            }
        }
        beside(area, 16, card, &pictures, &before, &now)
    }

    /// What the switcher shows of other windows never decides, a dark
    /// terminal on a real blur or a bright page on a black one (KD-398).
    #[test]
    fn the_switchers_glass_is_judged_beside_its_pictures() {
        for dark in [false, true] {
            let guard = if dark { 71 } else { 0 };
            let fill = popup_fill(GlassStyle::Clear, dark, guard);
            let behind = [250; 3];
            let on_black = painted(fill, [0; 3]);
            let real = painted(fill, behind);
            for picture in [[0; 3], on_black.to_rgb(), [250; 3]] {
                assert_eq!(
                    judge(fill, &switcher(behind, on_black, picture)),
                    Blur::Black
                );
                assert_eq!(judge(fill, &switcher(behind, real, picture)), Blur::Real);
            }
        }
    }

    /// Looked at before Windows has drawn it, the page behind is still
    /// there: that is never taken for a black blur.
    #[test]
    fn a_card_that_isnt_drawn_yet_is_not_black() {
        let fill = popup_fill(GlassStyle::Clear, false, 0);
        for behind in [[250; 3], [90; 3], [0; 3]] {
            let seen = switcher(behind, cell(behind), behind);
            assert_ne!(judge(fill, &seen), Blur::Black, "{behind:?}");
        }
    }

    /// `bare` cells of `now` and the rest text or tiles.
    fn card(behind: [u8; 3], now: Linear, bare: usize) -> Vec<(Linear, Linear)> {
        (0..100)
            .map(|at| {
                let shown = if at < bare { now } else { cell([120, 60, 200]) };
                (cell(behind), shown)
            })
            .collect()
    }

    #[test]
    fn the_owners_menu_and_license_window_are_black() {
        // Read off the owner's screen: the menu over the green Stream
        // wallpaper and over pale Focus, and Clear over black.
        let menu = cell([0x9C, 0x9B, 0x99]);
        for behind in [[96, 150, 104], [226, 222, 212]] {
            assert_eq!(judge(LIGHT_62, &card(behind, menu, 60)), Blur::Black);
        }
        let clear = popup_fill(GlassStyle::Clear, false, 0);
        let license = cell([0x19, 0x19, 0x19]);
        assert_eq!(judge(clear, &card([200; 3], license, 60)), Blur::Black);
    }

    #[test]
    fn what_shows_through_is_real_in_every_style_and_tone() {
        for style in [GlassStyle::Clear, GlassStyle::Prism, GlassStyle::Frost] {
            for dark in [false, true] {
                for guard in [0, 62, 80] {
                    let fill = popup_fill(style, dark, guard);
                    let behind = [180, 200, 210];
                    let real = card(behind, painted(fill, behind), 60);
                    assert_eq!(judge(fill, &real), Blur::Real, "{style:?} {dark} {guard}");
                    let black = card(behind, painted(fill, [0; 3]), 60);
                    assert_eq!(judge(fill, &black), Blur::Black, "{style:?} {dark} {guard}");
                }
            }
        }
    }

    #[test]
    fn a_blur_that_spreads_light_and_dark_is_real() {
        // Stripes behind: each cell is one or the other, the blur is their mean.
        let fill = popup_fill(GlassStyle::Clear, false, 0);
        let mean = painted(fill, [120; 3]);
        let cells: Vec<_> = (0..100)
            .map(|at| (cell(if at % 2 == 0 { [20; 3] } else { [220; 3] }), mean))
            .collect();
        assert_ne!(judge(fill, &cells), Blur::Black);
    }

    /// The grey Settings was drawn in on a machine whose blur is black, read
    /// off its picture (Design shots job 160187519930, KD-371).
    #[test]
    fn a_grey_settings_window_is_over_black() {
        let light = window_fill(false);
        for grey in [[0xD9, 0xD8, 0xD6], [0xDA, 0xD9, 0xD6]] {
            assert_eq!(judge(light, &card([255; 3], cell(grey), 60)), Blur::Black);
        }
        for dark in [false, true] {
            let fill = window_fill(dark);
            for behind in [[255; 3], [180, 200, 210]] {
                let real = card(behind, painted(fill, behind), 60);
                assert_eq!(judge(fill, &real), Blur::Real, "{dark} {behind:?}");
                let black = card(behind, painted(fill, [0; 3]), 60);
                assert_eq!(judge(fill, &black), Blur::Black, "{dark} {behind:?}");
            }
        }
    }

    /// So little shows through that window that light spots in a dark
    /// picture, blurred, come near to black.
    #[test]
    fn a_dark_blur_behind_a_thick_cover_is_not_black() {
        for dark in [false, true] {
            let fill = window_fill(dark);
            let dim = painted(fill, [30; 3]);
            assert_ne!(judge(fill, &card([220; 3], dim, 60)), Blur::Black, "{dark}");
        }
    }

    #[test]
    fn near_black_behind_gives_no_verdict() {
        for behind in [0, 6, 12] {
            let black = painted(LIGHT_62, [0; 3]);
            assert_eq!(judge(LIGHT_62, &card([behind; 3], black, 90)), Blur::Unsure);
        }
    }

    #[test]
    fn twenty_percent_of_the_cells_decide() {
        let black = painted(LIGHT_62, [0; 3]);
        // The Control Center has 31 percent of bare glass.
        assert_eq!(judge(LIGHT_62, &card([200; 3], black, 31)), Blur::Black);
        assert_eq!(judge(LIGHT_62, &card([200; 3], black, 20)), Blur::Black);
        // A card full of tiles over black isn't called real for them.
        let tiles = |bare| -> Vec<_> {
            let tile = cell([235; 3]);
            (0..100)
                .map(|at| (cell([200; 3]), if at < bare { black } else { tile }))
                .collect()
        };
        assert_eq!(judge(LIGHT_62, &tiles(19)), Blur::Unsure);
        assert_eq!(judge(LIGHT_62, &tiles(10)), Blur::Unsure);
    }

    #[test]
    fn a_screen_gone_black_around_the_card_says_nothing() {
        let bright = cell([200; 3]);
        assert!(dark_around(LIGHT_62, &[cell([0; 3]); 8]));
        assert!(dark_around(LIGHT_62, &[cell([20; 3]); 8]));
        assert!(dark_around(LIGHT_62, &[]));
        assert!(!dark_around(LIGHT_62, &[bright; 8]));
        let dock_below = [bright, bright, bright, cell([0; 3])];
        assert!(!dark_around(LIGHT_62, &dock_below));
    }

    #[test]
    fn the_strips_around_a_card_stay_on_the_screen() {
        let screen = rect(0, 0, 1000, 800);
        assert_eq!(
            strips(rect(0, 100, 200, 300), 32, screen),
            [
                rect(0, 68, 200, 100),
                rect(0, 300, 200, 332),
                rect(200, 100, 232, 300),
            ]
        );
        assert!(strips(screen, 32, screen).is_empty());
    }

    #[test]
    fn it_takes_six_cells() {
        let black = painted(LIGHT_62, [0; 3]);
        let of = |count: usize| vec![(cell([200; 3]), black); count];
        assert_eq!(judge(LIGHT_62, &of(6)), Blur::Black);
        assert_eq!(judge(LIGHT_62, &of(5)), Blur::Unsure);
        assert_eq!(judge(LIGHT_62, &[]), Blur::Unsure);
    }

    #[test]
    fn four_and_twelve_are_the_limits() {
        // An opaque step at a time: fill none, so a cell is what is behind.
        let none = [0, 0, 0, 0];
        let all = |behind: u8, now: u8| vec![(cell([behind; 3]), cell([now; 3])); 20];
        assert_eq!(judge(none, &all(13, 4)), Blur::Black);
        assert_eq!(judge(none, &all(13, 5)), Blur::Unsure);
        assert_eq!(judge(none, &all(12, 4)), Blur::Unsure);
    }

    #[test]
    fn only_cells_within_the_card_count() {
        // 10 by 4 cells were read; the card starts within the first row and
        // the first column, and ends with the last ones.
        let area = rect(100, 100, 260, 164);
        let before: Vec<_> = (0..40).map(|at| cell([at; 3])).collect();
        let now = before.clone();
        let kept = within(area, 16, rect(101, 101, 260, 164), &before, &now);
        let at: Vec<u8> = kept.iter().map(|(cell, _)| cell.to_rgb()[0]).collect();
        let rows = [11..20, 21..30, 31..40];
        assert_eq!(at, rows.into_iter().flatten().collect::<Vec<u8>>());
        // Another count than before: nothing to hold against each other.
        assert!(within(area, 16, area, &before, &now[1..]).is_empty());
    }

    #[test]
    fn a_popups_fill_is_what_its_page_draws() {
        assert_eq!(popup_fill(GlassStyle::Clear, false, 0), Fills::CLEAR.light);
        assert_eq!(popup_fill(GlassStyle::Frost, true, 62)[3], 158);
        assert_eq!(popup_fill(GlassStyle::Clear, false, 100)[3], 255);
    }
}
