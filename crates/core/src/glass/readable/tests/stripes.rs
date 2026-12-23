//! Pictures whose stripes average out to a grey the text would read on.

use std::collections::HashSet;

use super::*;

const DARK: [u8; 3] = [18, 22, 30];
const LIGHT: [u8; 3] = [238, 236, 230];

type Pattern = Box<dyn Fn(i32, i32) -> [u8; 3]>;

/// Blinds, bars, a city's windows at night, and big letters' strokes, as the
/// screen shows them.
fn patterns() -> Vec<(String, Pattern)> {
    let either = |light: bool| if light { LIGHT } else { DARK };
    let mut all: Vec<(String, Pattern)> = Vec::new();
    for period in [8, 16, 24] {
        let half = period / 2;
        let blinds = move |_, y: i32| either(y % period < half);
        let bars = move |x: i32, _| either(x % period < half);
        all.push((format!("blinds {period}"), Box::new(blinds)));
        all.push((format!("bars {period}"), Box::new(bars)));
    }
    let windows = move |x: i32, y: i32| either(x % 14 < 8 && y % 18 < 11);
    let slanted = move |x: i32, y: i32| either((x + y / 2) % 46 < 14);
    let thin = move |_, y: i32| either(y % 16 < 2);
    all.push(("a city's windows".into(), Box::new(windows)));
    all.push(("letters' strokes".into(), Box::new(slanted)));
    all.push(("thin lines".into(), Box::new(thin)));
    all
}

/// `at` as Windows reads it at 960 by 540: averaged down.
fn read(at: &Pattern) -> Vec<u8> {
    let pixels = (0..540).flat_map(|y| (0..960).map(move |x| (x * 2, y * 2)));
    pixels
        .flat_map(|(x, y)| {
            let four = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
            let [red, green, blue] = [0, 1, 2].map(|channel| {
                let sum: u32 = four.iter().map(|colour| u32::from(colour[channel])).sum();
                u8::try_from(sum / 4).unwrap_or(u8::MAX)
            });
            [blue, green, red, 255]
        })
        .collect()
}

/// `fine` read small, at 240 by 135.
fn smaller(fine: &[u8]) -> Vec<u8> {
    let mut bgra = Vec::new();
    for (row, column) in (0..135).flat_map(|row| (0..240).map(move |column| (row, column))) {
        for channel in 0..4 {
            let sixteen = (0..4).flat_map(|y| (0..4).map(move |x| (x, y)));
            let sum: u32 = sixteen
                .map(|(x, y)| fine[((row * 4 + y) * 960 + column * 4 + x) * 4 + channel])
                .map(u32::from)
                .sum();
            bgra.push(u8::try_from(sum / 16).unwrap_or(u8::MAX));
        }
    }
    bgra
}

const PLACED: Placement = Placement {
    width: 1920,
    height: 1080,
    fit: Fit::Fill,
    monitor: MONITOR,
    desktop: MONITOR,
};

fn ground(at: &Pattern) -> Ground {
    let fine = read(at);
    let small = smaller(&fine);
    let picture = |bgra, width, height| Small {
        bgra,
        width,
        height,
    };
    Ground::new(
        Some(picture(&small, 240, 135)),
        Some(picture(&fine, 960, 540)),
        &PLACED,
        [0; 3],
        1.0,
    )
}

/// A handful of every size, all over the screen, and the dock with none, all
/// and one of them.
fn surfaces() -> Vec<Surface> {
    let widgets = apart(widgets()).into_iter().step_by(17);
    widgets.chain(docks().into_iter().take(3)).collect()
}

/// The least contrast any line of `surface` has on any pixel under it.
fn faintest_line(at: &Pattern, glass: GlassSettings, surface: &Surface, look: TextLook) -> f64 {
    let fill = look.guard.map_or_else(
        || fill_of(glass.style.fills(), look.tone),
        |percent| guard_at(look.tone, percent),
    );
    let mut least = f64::INFINITY;
    for (nths, line) in surface.lines(1.0) {
        let pixels =
            (line.top..line.bottom).flat_map(|y| (line.left..line.right).map(move |x| (x, y)));
        let colours: HashSet<_> = pixels.map(|(x, y)| at(x, y)).collect();
        for colour in colours {
            let under = over(fill, colour.map(f64::from));
            for text in in_scene("desktop", &nths) {
                let pair = if look.tone.is_dark() {
                    text.dark
                } else {
                    text.light
                };
                least = least.min(contrast(pair, under));
            }
        }
    }
    least
}

/// The look as it was judged by the average alone.
fn by_average(desk: &Desk, surface: &Surface) -> TextLook {
    let cells = desk.ground.as_ref().map(|at| at.behind(surface.area));
    text_look(
        desk.glass,
        desk.tone,
        &cells.unwrap_or_default(),
        &surface.shows.texts(desk.scene),
    )
}

#[test]
fn every_line_reads_on_fine_stripes_in_clear_and_prism() {
    let surfaces = surfaces();
    for (name, at) in patterns() {
        let ground = ground(&at);
        for style in [GlassStyle::Clear, GlassStyle::Prism] {
            for choice in [ToneChoice::Auto, ToneChoice::Light, ToneChoice::Dark] {
                let desk = desk(&ground, style, choice, "desktop");
                let mut lost = 0;
                for surface in &surfaces {
                    let look = desk.look(surface);
                    let least = faintest_line(&at, desk.glass, surface, look);
                    assert!(
                        least >= TEXT_CONTRAST,
                        "{name} {style:?} {choice:?} {surface:?} {look:?}: {least}"
                    );
                    let before = by_average(&desk, surface);
                    lost += usize::from(
                        faintest_line(&at, desk.glass, surface, before) < TEXT_CONTRAST,
                    );
                }
                // The average alone lost many on Auto. A tone asked for has
                // guard already, and on some that is enough.
                assert!(
                    choice != ToneChoice::Auto || lost * 3 > surfaces.len(),
                    "{name} {style:?}: {lost}"
                );
            }
        }
    }
}

#[test]
fn a_look_only_changes_where_a_line_could_not_be_read() {
    // Soft hills, a hard edge, and a small bright sign on a dark wall.
    let hills: Pattern = Box::new(|x, y| {
        let height = (f64::from(x) / 170.0).sin() * 60.0 + f64::from(y);
        let value = u8::try_from(whole((height / 5.0).clamp(0.0, 255.0))).unwrap_or(u8::MAX);
        [value, value.saturating_add(12), value.saturating_add(30)]
    });
    let edge: Pattern = Box::new(|x, _| if x < 990 { DARK } else { LIGHT });
    let sign: Pattern = Box::new(|x, y| {
        let lit = (400..460).contains(&x) && (60..80).contains(&y);
        if lit { LIGHT } else { DARK }
    });
    let surfaces = surfaces();
    for at in [hills, edge, sign] {
        let ground = ground(&at);
        for style in [GlassStyle::Clear, GlassStyle::Prism] {
            let desk = desk(&ground, style, ToneChoice::Auto, "desktop");
            for surface in &surfaces {
                let (before, look) = (by_average(&desk, surface), desk.look(surface));
                let least = faintest_line(&at, desk.glass, surface, before);
                assert!(
                    look == before || least < TEXT_CONTRAST,
                    "{surface:?}: {before:?} to {look:?}, {least}"
                );
            }
        }
    }
}

#[test]
fn plain_wallpapers_keep_the_look_their_average_gives() {
    for (name, value) in [("bright", 255), ("black", 0), ("mid grey", 128)] {
        let at: Pattern = Box::new(move |_, _| [value; 3]);
        let ground = ground(&at);
        for style in [GlassStyle::Clear, GlassStyle::Prism] {
            let desk = desk(&ground, style, ToneChoice::Auto, "desktop");
            for surface in &surfaces() {
                assert_eq!(desk.look(surface), by_average(&desk, surface), "{name}");
            }
        }
    }
}

#[test]
fn frost_and_a_picture_read_small_go_by_the_average() {
    let (_, at) = patterns().swap_remove(2);
    let ground = ground(&at);
    let unread = Ground {
        fine: None,
        ..ground.clone()
    };
    let frost = desk(&ground, GlassStyle::Frost, ToneChoice::Auto, "desktop");
    let clear = desk(&unread, GlassStyle::Clear, ToneChoice::Auto, "desktop");
    for surface in &surfaces() {
        assert_eq!(frost.look(surface), by_average(&frost, surface));
        assert_eq!(clear.look(surface), by_average(&clear, surface));
    }
}

#[test]
fn a_picture_is_read_at_a_pixel_for_every_2_dip_it_is_shown_at() {
    let screen = |width, height| Rect {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    let sized = |picture: (u32, u32), on: Rect, fit, scale| {
        let placement = Placement {
            width: picture.0,
            height: picture.1,
            fit,
            monitor: on,
            desktop: on,
        };
        fine_size(&placement, scale)
    };
    let (hd, uhd) = (screen(1920, 1080), screen(3840, 2160));
    assert_eq!(sized((3840, 2160), hd, Fit::Fill, 1.0), (960, 540));
    assert_eq!(sized((3840, 2160), uhd, Fit::Fill, 2.0), (960, 540));
    // Wider than the screen: what hangs over is read as finely.
    assert_eq!(sized((4000, 1000), hd, Fit::Fill, 1.0), (2048, 540));
    // Never more than the picture has.
    assert_eq!(sized((640, 360), uhd, Fit::Fill, 1.0), (640, 360));
    assert_eq!(sized((1, 1), hd, Fit::Stretch, 1.0), (1, 1));
}

#[test]
fn a_line_is_judged_by_all_of_itself_and_nothing_beside_it() {
    // One light band, 40 px high from y = 401.
    let at: Pattern = Box::new(|_, y| if (401..441).contains(&y) { LIGHT } else { DARK });
    let ground = ground(&at);
    let seen = |top, bottom| {
        let line = Rect {
            left: 100,
            top,
            right: 260,
            bottom,
        };
        ground.ends_behind(line).unwrap_or_default()
    };
    assert_eq!(seen(386, 400), [DARK]);
    assert_eq!(seen(402, 440), [LIGHT]);
    // Its last 4 px reach in.
    assert_eq!(seen(392, 406), [DARK, LIGHT]);
    // Off the screen: the nearest there is.
    assert_eq!(seen(-60, -40), [DARK]);
}

#[test]
fn patches_cover_a_line_from_end_to_end() {
    let starts = |looks| {
        patches(looks)
            .into_iter()
            .map(|patch| (patch.start, patch.end))
    };
    assert!(starts(0..4).eq([(0, 4)]));
    assert!(starts(3..5).eq([(3, 5)]));
    assert!(starts(10..17).eq([(10, 14), (13, 17)]));
    assert!(starts(0..12).eq([(0, 4), (4, 8), (8, 12)]));
}

#[test]
fn a_tiled_and_a_centred_picture_are_looked_at_where_they_are_shown() {
    // 200 by 100: its left half is light.
    let bgra: Vec<u8> = (0..100)
        .flat_map(|_| 0..200)
        .flat_map(|x| {
            let [red, green, blue] = if x < 100 { LIGHT } else { DARK };
            [blue, green, red, 255]
        })
        .collect();
    let small = Small {
        bgra: &bgra,
        width: 200,
        height: 100,
    };
    let seen = |fit, left: i32, top: i32| {
        let placement = Placement {
            width: 200,
            height: 100,
            fit,
            ..PLACED
        };
        let ground = Ground::new(Some(small), Some(small), &placement, [90; 3], 1.0);
        let line = Rect {
            left,
            top,
            right: left + 60,
            bottom: top + 14,
        };
        ground.ends_behind(line).unwrap_or_default()
    };
    assert_eq!(seen(Fit::Tile, 420, 730), [LIGHT]);
    assert_eq!(seen(Fit::Tile, 520, 730), [DARK]);
    assert_eq!(seen(Fit::Center, 20, 20), [[90; 3]]);
    assert_eq!(seen(Fit::Center, 880, 530), [LIGHT]);
    assert_eq!(seen(Fit::Center, 980, 530), [DARK]);
}
