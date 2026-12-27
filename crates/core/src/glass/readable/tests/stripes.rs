//! Pictures whose stripes average out to a grey the text would read on.

use super::*;

const DARK: [u8; 3] = [18, 22, 30];
const LIGHT: [u8; 3] = [238, 236, 230];

type Pattern = Box<dyn Fn(i32, i32) -> [u8; 3] + Send + Sync>;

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

/// Traces of 1 to 3 px, or solder points, thrown on a dark board: every 64
/// px others, as chance has it.
fn boards() -> Vec<(String, Pattern)> {
    let chance = |one: i32, two: i32, nth: i32| {
        let mixed = [one, two, nth]
            .iter()
            .fold(2_166_136_261_u32, |mixed, part| {
                (mixed ^ part.cast_unsigned()).wrapping_mul(16_777_619)
            });
        ((mixed ^ (mixed >> 13)).wrapping_mul(0x5BD1_E995) >> 12).cast_signed()
    };
    let lit = |bright: i32| {
        let value = u8::try_from(150 + bright % 100).unwrap_or(u8::MAX);
        [value, value, value.saturating_sub(12)]
    };
    let mut all: Vec<(String, Pattern)> = Vec::new();
    for many in [2, 4, 7] {
        let traces = move |x: i32, y: i32| {
            let (left, top) = (x.div_euclid(64), y.div_euclid(64));
            let (x, y) = (x.rem_euclid(64), y.rem_euclid(64));
            let on = (0..many).find(|nth| {
                let of = |what: i32| chance(left, top, nth * 8 + what);
                let (at, from, long) = (of(0) % 61, of(1) % 40, 12 + of(2) % 50);
                let (along, across) = if of(3) % 2 == 0 { (x, y) } else { (y, x) };
                (at..at + 1 + of(4) % 3).contains(&across) && (from..from + long).contains(&along)
            });
            on.map_or(DARK, |nth| lit(chance(left, top, nth * 8 + 5)))
        };
        all.push((format!("{many} traces"), Box::new(traces)));
    }
    for share in [6, 9, 14] {
        let points = move |x: i32, y: i32| {
            let on = chance(x.div_euclid(2), y.div_euclid(3), 77);
            if on % 100 < share {
                lit(on / 100)
            } else {
                DARK
            }
        };
        all.push((format!("{share}% points"), Box::new(points)));
    }
    all
}

/// `at` as Windows reads it, a pixel for each DIP.
fn read(at: &Pattern) -> Vec<u8> {
    let pixels = (0..1080).flat_map(|y| (0..1920).map(move |x| (x, y)));
    pixels
        .flat_map(|(x, y)| {
            let [red, green, blue] = at(x, y);
            [blue, green, red, 255]
        })
        .collect()
}

/// `fine` read small, at 240 by 135: averaged down.
fn smaller(fine: &[u8]) -> Vec<u8> {
    let mut bgra = Vec::new();
    for (row, column) in (0..135).flat_map(|row| (0..240).map(move |column| (row, column))) {
        for channel in 0..4 {
            let square = (0..8).flat_map(|y| (0..8).map(move |x| (x, y)));
            let sum: u32 = square
                .map(|(x, y)| fine[((row * 8 + y) * 1920 + column * 8 + x) * 4 + channel])
                .map(u32::from)
                .sum();
            bgra.push(u8::try_from(sum / 64).unwrap_or(u8::MAX));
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
        Some(picture(&fine, 1920, 1080)),
        &PLACED,
        [0; 3],
        1.0,
    )
}

/// A handful of every size, all over the screen, and the dock with none, all
/// and one of them.
fn surfaces(every: usize) -> Vec<Surface> {
    let widgets = apart(widgets()).into_iter().step_by(every);
    widgets.chain(docks().into_iter().take(3)).collect()
}

/// The share of the contrast it needs that the least readable line of
/// `surface` has, judged as the tester does: by how bright each pixel under it
/// is on the screen, through the glass. The middle needs 4.5:1, the 5th and
/// the 95th percentile 3:1; a mark in the accent 3:1 at all three.
///
/// On the desktop (KD-443) a mark asks for no glass, and a line whose surface
/// has all it may have there is not judged.
fn faintest_line(at: &Pattern, glass: GlassSettings, surface: &Surface, look: TextLook) -> f64 {
    assert!(look.guard.is_none_or(|guard| guard <= DESKTOP_MOST));
    if look.guard == Some(DESKTOP_MOST) {
        return f64::INFINITY;
    }
    let fill = look.guard.map_or_else(
        || fill_of(glass.style.fills(), look.tone),
        |percent| guard_at(look.tone, percent),
    );
    let mut least = f64::INFINITY;
    for (nths, line) in surface.lines(1.0) {
        let mut pixels: Vec<_> = (line.top..line.bottom)
            .flat_map(|y| (line.left..line.right).map(move |x| (x, y)))
            .map(|(x, y)| over(fill, at(x, y).map(f64::from)))
            .map(|under| (luminance(under), under))
            .collect();
        pixels.sort_by(|one, two| one.0.total_cmp(&two.0));
        let (end, middle) = (pixels.len() / 20, pixels.len() / 2);
        let light = pixels.len() - 1 - end;
        for (nth, needs) in [(end, 3.0), (middle, 4.5), (light, 3.0)] {
            let texts = in_scene("desktop", &nths);
            for text in texts.into_iter().filter(|text| !text.mark) {
                let pair = if look.tone.is_dark() {
                    text.dark
                } else {
                    text.light
                };
                let lost = text.as_drawn(look.tone, What::Texts, patch::fainter(look.tone, DRAWN));
                least = least.min(contrast(pair, pixels[nth].1) / text.needs(needs * lost));
            }
        }
    }
    least
}

/// The look there would be without a guard, in the desk's own tone.
fn bare(desk: &Desk) -> TextLook {
    TextLook {
        tone: desk.tone,
        guard: None,
        help: 0,
    }
}

#[test]
fn every_line_reads_on_fine_stripes_in_clear_and_prism() {
    stripes_read(61);
}

#[test]
#[ignore = "takes minutes: the full set, for once a night"]
fn full_every_line_reads_on_fine_stripes() {
    stripes_read(5);
}

fn stripes_read(every: usize) {
    std::thread::scope(|scope| {
        for (name, at) in patterns().into_iter().chain(boards()) {
            scope.spawn(move || every_line_reads_on(&name, &at, every));
        }
    });
}

fn every_line_reads_on(name: &str, at: &Pattern, every: usize) {
    let surfaces = surfaces(every);
    let ground = ground(at);
    for style in [GlassStyle::Clear, GlassStyle::Prism] {
        for choice in [ToneChoice::Auto, ToneChoice::Light, ToneChoice::Dark] {
            let desk = desk(&ground, style, choice, "desktop");
            for surface in &surfaces {
                let look = desk.look(surface);
                let least = faintest_line(at, desk.glass, surface, look);
                assert!(
                    least >= 1.0,
                    "{name} {style:?} {choice:?} {surface:?} {look:?}: {least}"
                );
            }
        }
    }
}

/// Soft hills, a hard edge, and a small bright sign on a dark wall.
fn scenery() -> [Pattern; 3] {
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
    [hills, edge, sign]
}

#[test]
fn a_surface_that_reads_as_it_is_is_left_alone() {
    let surfaces = surfaces(61);
    for at in scenery() {
        let ground = ground(&at);
        for style in [GlassStyle::Clear, GlassStyle::Prism] {
            let desk = desk(&ground, style, ToneChoice::Auto, "desktop");
            for surface in &surfaces {
                let look = desk.look(surface);
                let least = faintest_line(&at, desk.glass, surface, bare(&desk));
                assert!(
                    look == bare(&desk) || least < 1.0,
                    "{surface:?}: {look:?}, {least}"
                );
            }
        }
    }
}

/// A bright sign smaller than a twentieth of the line is a speck.
#[test]
fn a_speck_needs_no_guard_and_a_stripe_does() {
    let surface = Surface {
        shows: Shows::Dock(Vec::new(), None),
        area: DOCK,
    };
    let look = |wide: i32, high: i32| {
        let at: Pattern = Box::new(move |x, y| {
            let lit = x % 48 < wide && y % 16 < high;
            if lit { LIGHT } else { DARK }
        });
        let desk = desk(&ground(&at), GlassStyle::Clear, ToneChoice::Dark, "desktop");
        desk.look(&surface).guard
    };
    assert_eq!(look(0, 0), None);
    assert_eq!(look(2, 4), None);
    assert!(look(6, 16).is_some());
}

#[test]
fn frost_and_a_picture_read_small_go_by_the_average() {
    let (_, at) = patterns().swap_remove(2);
    let ground = ground(&at);
    let unread = Ground {
        fine: None,
        ..ground.clone()
    };
    let line = Rect {
        left: 96,
        top: 96,
        right: 256,
        bottom: 128,
    };
    let [dark, .., light] = ground.behind_line(line, false);
    assert_eq!((dark, light), (DARK, LIGHT));
    let [dark, .., light] = ground.behind_line(line, true);
    assert!(light[0] - dark[0] < 40, "{dark:?} {light:?}");
    assert_eq!(
        unread.behind_line(line, false),
        ground.behind_line(line, true)
    );
    // The style decides which.
    let frost = desk(&ground, GlassStyle::Frost, ToneChoice::Auto, "desktop");
    let small = desk(&unread, GlassStyle::Frost, ToneChoice::Auto, "desktop");
    for surface in &surfaces(61) {
        assert_eq!(frost.look(surface), small.look(surface));
    }
}

#[test]
fn a_picture_is_read_at_a_pixel_for_every_dip_it_is_shown_at() {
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
    assert_eq!(sized((3840, 2160), hd, Fit::Fill, 1.0), (1920, 1080));
    assert_eq!(sized((3840, 2160), uhd, Fit::Fill, 2.0), (1920, 1080));
    // Wider than the screen: what hangs over is read as finely.
    assert_eq!(sized((4000, 1000), hd, Fit::Fill, 1.0), (3840, 1000));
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
        ground.behind_line(line, false)
    };
    assert_eq!(seen(386, 400), [DARK; 4]);
    assert_eq!(seen(402, 440), [LIGHT; 4]);
    // Its last 3 px reach in.
    assert_eq!(seen(390, 404), [DARK, DARK, DARK, LIGHT]);
    // Off the screen: the nearest there is.
    assert_eq!(seen(-60, -40), [DARK; 4]);
}

#[test]
fn where_a_line_is_not_known_every_place_counts() {
    assert_eq!(parts(0, 48, 48), [(0, 48)]);
    assert_eq!(parts(10, 40, 48), [(10, 40)]);
    assert_eq!(parts(0, 100, 48), [(0, 48), (48, 96), (52, 100)]);
    // Light under one tile of a long dock.
    let at: Pattern = Box::new(|x, _| if (900..948).contains(&x) { LIGHT } else { DARK });
    let surface = Surface {
        shows: Shows::Dock(vec![WidgetKind::Weather], None),
        area: DOCK,
    };
    let desk = desk(&ground(&at), GlassStyle::Clear, ToneChoice::Dark, "desktop");
    assert!(desk.look(&surface).guard.is_some());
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
        ground.behind_line(line, false)
    };
    assert_eq!(seen(Fit::Tile, 420, 730), [LIGHT; 4]);
    assert_eq!(seen(Fit::Tile, 520, 730), [DARK; 4]);
    assert_eq!(seen(Fit::Center, 20, 20), [[90; 3]; 4]);
    assert_eq!(seen(Fit::Center, 880, 530), [LIGHT; 4]);
    assert_eq!(seen(Fit::Center, 980, 530), [DARK; 4]);
}

const GADGET: Under = (
    0x90,
    Rect {
        top: 900,
        bottom: 1060,
        ..DOCK
    },
);
/// One of the desktop's icons, with its name behind the dock.
const ICON: Rect = Rect {
    left: DOCK.left + 300,
    right: DOCK.left + 390,
    ..DOCK
};

/// What the screen shows at the dock's place over the wallpaper `at`, read
/// in colours a little off, with ICON's name, and `extra` over all of it.
fn screen(at: &Pattern, extra: impl Fn(i32, i32) -> Option<[u8; 3]>) -> Ground {
    screen_by_pixel(|x, y| {
        let along = |part: u32| i32::try_from(part).unwrap_or(0);
        let (x, y) = (DOCK.left + along(x), DOCK.top + along(y));
        let letter = (ICON.left..ICON.right).contains(&x) && x % 5 < 2;
        extra(x, y).unwrap_or_else(|| {
            if letter {
                [250; 3]
            } else {
                at(x, y).map(|part| part.saturating_add(3))
            }
        })
    })
}

/// A gadget or a helper that is clear where the dock lies (KD-496): what the
/// screen shows there is the wallpaper and an icon's name, so the desktop is
/// bare and Clear stays clear.
#[test]
fn a_window_that_is_clear_at_the_dock_is_none() {
    for (name, at) in patterns().into_iter().chain(boards()) {
        let ground = ground(&at);
        let desk = desk(&ground, GlassStyle::Clear, ToneChoice::Auto, "desktop");
        let dock = docks().remove(0);
        let bare = Behind::Seen(screen(&at, |_, _| None), Some(GADGET));
        let clear = desk.seen_through(bare.clone(), Some(&[ICON]));
        assert!(clear == Behind::Clear(GADGET), "{name}: it is a window");
        assert_eq!(desk.dock_look(&clear, &dock, false), desk.look(&dock));
        let guard = |behind: &Behind| guard_of(desk.dock_look(behind, &dock, false));
        assert!(guard(&clear) <= DESKTOP_MOST, "{name}");
        assert!(guard(&bare) > DESKTOP_MOST, "{name}: as it was");
        // One that draws something there is a window, however little.
        let bar = |x, _| (x > DOCK.right - 60).then_some([120, 40, 160]);
        let flat = |colour: [u8; 3]| screen(&at, move |_, _| Some(colour));
        let greys = [flat([60, 62, 68]), flat([128; 3]), flat([170, 168, 160])];
        for grey in greys {
            let window = Behind::Seen(grey, Some(GADGET));
            let still = desk.seen_through(window.clone(), Some(&[ICON]));
            assert!(still == window, "{name}: a flat window");
        }
        let window = Behind::Seen(screen(&at, bar), Some(GADGET));
        let still = desk.seen_through(window.clone(), Some(&[ICON]));
        assert!(still == window, "{name}: nobody sees it");
        // Nobody knows where the icons are, or what the wallpaper is.
        assert!(desk.seen_through(bare.clone(), None) == bare, "{name}");
        let unread = Desk {
            ground: None,
            ..desk.clone()
        };
        let still = unread.seen_through(bare.clone(), Some(&[ICON]));
        assert!(still == bare, "{name}");
    }
}

/// Words on nothing are a window too, on any wallpaper that isn't as busy as
/// they are.
#[test]
fn words_on_a_clear_window_are_seen() {
    for paper in [[238, 236, 230], [18, 22, 30], [120, 130, 140]] {
        let at: Pattern = Box::new(move |x, _| paper.map(|part| part - u8::from(x % 200 < 100)));
        let ground = ground(&at);
        let desk = desk(&ground, GlassStyle::Clear, ToneChoice::Auto, "desktop");
        for ink in [[250; 3], [20; 3], [250, 30, 30]] {
            let words = |x, y| (x % 9 < 3 && (y - DOCK.top) % 20 < 12).then_some(ink);
            let seen = Behind::Seen(screen(&at, words), Some(GADGET));
            let window = desk.seen_through(seen.clone(), Some(&[ICON])) == seen;
            // Light words on a light wallpaper: nobody sees those either.
            let apart = (0..3).any(|part: usize| ink[part].abs_diff(paper[part]) > 90);
            assert!(window || !apart, "{ink:?} on {paper:?}");
        }
    }
}

/// It stays none while nothing changes there: Windows' next word is about
/// the same window.
#[test]
fn a_clear_window_stays_clear_until_it_moves_or_goes() {
    let clear = Behind::Clear(GADGET);
    assert_eq!(clear.under(), Some(GADGET));
    assert_eq!(clear.clone().after_change(Some(GADGET)), clear);
    assert_eq!(clear.clone().after_change(None), Behind::Wallpaper);
    let moved = (GADGET.0, DOCK);
    let now = clear.clone().after_change(Some(moved));
    assert_eq!(now, Behind::Unread(moved));
    assert_eq!(clear.clone().after_wallpaper(DOCK), clear);
}
