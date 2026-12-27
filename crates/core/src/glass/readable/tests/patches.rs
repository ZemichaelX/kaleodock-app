//! What stands right behind the dock's texts (KD-479, KD-499).

use super::*;
use crate::glass::names::{Known, Placed};
use crate::glass::readable::patch::{Asks, Kind, OVER_PICTURE, Patch, Under as Now, right_behind};

/// The search sign, a widget, the sound and the clock, as they stand in
/// [`DOCK`]'s row.
fn texts() -> [Rect; 4] {
    [(300, 344), (900, 1040), (1500, 1650), (1660, 1780)].map(|(left, right)| Rect {
        left,
        top: DOCK.top + 11,
        right,
        bottom: DOCK.bottom - 11,
    })
}

/// An icon whose name lies at `name`, its picture right above.
fn icon(name: Rect) -> Placed {
    Placed {
        picture: Rect {
            top: name.top - 48,
            bottom: name.top - 4,
            ..name
        },
        name,
        whole: Rect {
            top: name.top - 48,
            ..name
        },
    }
}

fn within(text: Rect) -> Rect {
    Rect {
        left: text.left + 5,
        right: text.left + 35,
        top: text.top + 10,
        bottom: text.bottom - 10,
    }
}

struct Case {
    ground: Ground,
    style: GlassStyle,
    tone: ToneChoice,
    side: bool,
}

impl Case {
    fn over(&self, behind: &Behind, icons: Option<&[Placed]>) -> Vec<Option<Patch>> {
        self.over_now(behind, None, icons)
    }

    fn over_now(
        &self,
        behind: &Behind,
        now: Option<&Ground>,
        icons: Option<&[Placed]>,
    ) -> Vec<Option<Patch>> {
        self.over_seen(behind, now, icons, None)
    }

    fn over_seen(
        &self,
        behind: &Behind,
        now: Option<&Ground>,
        icons: Option<&[Placed]>,
        desktop: Option<&Ground>,
    ) -> Vec<Option<Patch>> {
        let [search, song, sound, clock] = texts();
        let texts = [
            (search, Kind::Sign),
            (song, Kind::Widget),
            (sound, Kind::Sign),
            (clock, Kind::Own),
        ];
        self.over_texts(behind, now, icons, desktop, &texts)
    }

    fn over_texts(
        &self,
        behind: &Behind,
        now: Option<&Ground>,
        icons: Option<&[Placed]>,
        desktop: Option<&Ground>,
        texts: &[(Rect, Kind)],
    ) -> Vec<Option<Patch>> {
        let desk = desk(&self.ground, self.style, self.tone, "desktop");
        let dock = Surface {
            shows: Shows::Dock(vec![WidgetKind::Weather], None),
            area: DOCK,
        };
        let under = Now {
            behind,
            windows: &[],
            now,
            pictured: self.style == GlassStyle::Frost,
            icons,
            desktop,
        };
        let look = desk.dock_look(behind, &dock, under.pictured);
        desk.dock_patches(&dock, look, &under, (self.side, 1.0), texts)
    }
}

fn clear() -> Case {
    Case {
        ground: wallpaper(|x, _| [if x < 0.5 { 20 } else { 70 }, 40, 60]),
        style: GlassStyle::Clear,
        tone: ToneChoice::Dark,
        side: false,
    }
}

/// How much denser each one's tile is.
fn tiles(patches: &[Option<Patch>]) -> Vec<Option<u8>> {
    let tile = |patch: &Option<Patch>| patch.and_then(|patch| patch.tile);
    patches.iter().map(tile).collect()
}

fn strengths(patches: &[Option<Patch>]) -> Vec<u8> {
    let strength = |patch: &Option<Patch>| patch.map_or(0, |patch| patch.strength);
    patches.iter().map(strength).collect()
}

/// The screen at the dock's place, as it was read.
fn shown(colour: impl Fn(i32, i32) -> [u8; 3]) -> Ground {
    let (width, height) = (DOCK.width(), DOCK.height());
    let bgra: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let [red, green, blue] = colour(x, y);
            [blue, green, red, 255]
        })
        .collect();
    let size = |side| u32::try_from(side).unwrap_or(0);
    let small = Small {
        bgra: &bgra,
        width: size(width),
        height: size(height),
    };
    Ground::seen(small, DOCK, 1.0)
}

/// A window's page: rows of dark words on `paper`.
fn page(paper: impl Fn(i32) -> [u8; 3]) -> Ground {
    shown(|x, y| {
        let word = y % 20 < 10 && x % 7 < 2;
        if word { [20; 3] } else { paper(x) }
    })
}

const WINDOW: Under = (0x50, MONITOR);

#[test]
fn over_a_window_every_text_has_one_and_none_once_it_is_gone() {
    let case = clear();
    let all = vec![100; 4];
    let seen = Behind::Seen(page(|_| [240; 3]), Some(WINDOW));
    assert_eq!(strengths(&case.over(&seen, Some(&[]))), all);
    let beside = [icon(within(texts()[3]))];
    assert_eq!(strengths(&case.over(&seen, Some(&beside))), all);
    let unread = Behind::Unread(WINDOW);
    assert_eq!(strengths(&case.over(&unread, Some(&[]))), all);
    // It closed, was minimised or moved away, or Win+D.
    let gone = seen.after_change(None);
    assert_eq!(strengths(&case.over(&gone, Some(&[]))), [0; 4]);
}

/// The core chat for the owner, KD-563: "a sign gets a patch only where
/// something lies right behind that sign".
#[test]
fn a_text_beside_the_window_has_none_but_over_a_name() {
    let clear = clear();
    let [search, song, sound, clock] = texts();
    let right = Rect {
        left: i32::midpoint(song.right, sound.left),
        ..DOCK
    };
    let behind = Behind::Seen(shown(|_, _| [30, 40, 60]), Some((1, right)));
    let at = |icons: &[Placed], windows: &[Rect]| {
        let desk = desk(&clear.ground, clear.style, clear.tone, "desktop");
        let dock = Surface {
            shows: Shows::Dock(vec![WidgetKind::Weather], None),
            area: DOCK,
        };
        let under = Now {
            behind: &behind,
            windows,
            now: None,
            pictured: false,
            icons: Some(icons),
            desktop: None,
        };
        let look = desk.dock_look(&behind, &dock, false);
        let texts = [search, song, sound, clock].map(|text| (text, Kind::Sign));
        strengths(&desk.dock_patches(&dock, look, &under, (false, 1.0), &texts))
    };
    assert_eq!(at(&[], &[]), [0, 0, 100, 100]);
    assert_eq!(at(&[icon(within(search))], &[]), [100, 0, 100, 100]);
    // Another window shows beside it.
    let left = Rect {
        right: search.right,
        ..DOCK
    };
    assert_eq!(at(&[], &[right, left]), [100, 0, 100, 100]);
}

/// A gadget that is clear at the dock's place (KD-496) is the bare desktop
/// for the patches as well: none where nothing lies, one on a name.
#[test]
fn over_a_clear_gadget_it_is_as_on_the_bare_desktop() {
    let case = clear();
    let gadget = Behind::Clear(WINDOW);
    assert_eq!(strengths(&case.over(&gadget, Some(&[]))), [0; 4]);
    let name = [icon(within(texts()[3]))];
    let on_it = case.over(&gadget, Some(&name));
    assert_eq!(strengths(&on_it), [0, 0, 0, 100]);
    assert_eq!(on_it, case.over(&Behind::Wallpaper, Some(&name)));
}

#[test]
fn on_the_bare_desktop_only_a_text_on_an_icon_has_one() {
    let case = clear();
    let bare = Behind::Wallpaper;
    let over = |icons: &[Placed]| strengths(&case.over(&bare, Some(icons)));
    let names: Vec<_> = texts().map(|text| icon(within(text))).to_vec();
    assert_eq!(over(&[]), [0; 4]);
    assert_eq!(over(&names[3..]), [0, 0, 0, 100], "a name under the clock");
    assert_eq!(
        over(&names[..1]),
        [100, 0, 0, 0],
        "one under search (KD-499)"
    );
    // Icons beside the texts, above the dock and under an app's own icon.
    let free = Rect {
        left: 500,
        right: 560,
        ..within(texts()[0])
    };
    let above = free.offset(400, -200);
    assert_eq!(over(&[icon(free), icon(above)]), [0; 4]);
    // The picture alone.
    let [sound, ..] = [texts()[2]];
    let picture = Placed {
        picture: within(sound),
        name: within(sound).offset(0, 200),
        whole: within(sound),
    };
    assert_eq!(over(&[picture]), [0, 0, OVER_PICTURE, 0]);
    let said = case.over(&bare, None);
    assert_eq!(strengths(&said), [100; 4], "Windows doesn't say where");
    let mut known = Known::default();
    let asked = case.over(&bare, known.placed());
    assert_eq!(strengths(&asked), [0; 4], "it hasn't answered yet");
    assert!(known.hear(Some(names)));
    assert_eq!(strengths(&case.over(&bare, known.placed())), [100; 4]);
}

#[test]
fn glass_nothing_shows_through_has_none() {
    for style in [GlassStyle::Solid, GlassStyle::Frost] {
        let case = Case { style, ..clear() };
        for behind in [Behind::Wallpaper, Behind::Unread(WINDOW)] {
            assert_eq!(strengths(&case.over(&behind, None)), [0; 4], "{style:?}");
        }
    }
}

/// A patch is what the bar shows there, so nobody sees it: here on a
/// wallpaper dark at the left and lighter at the right.
#[test]
fn it_has_the_colour_the_bar_has_at_that_place() {
    let case = clear();
    let patches: Vec<Patch> = case
        .over(&Behind::Wallpaper, None)
        .into_iter()
        .flatten()
        .collect();
    assert_eq!(patches.len(), 4, "nobody knows where the icons are");
    let looks = desk(&case.ground, case.style, case.tone, "desktop");
    let dock = Surface {
        shows: Shows::Dock(vec![WidgetKind::Weather], None),
        area: DOCK,
    };
    let look = looks.dock_look(&Behind::Wallpaper, &dock, false);
    let fill = look.guard.map_or_else(
        || fill_of(case.style.fills(), look.tone),
        |guard| guard_at(look.tone, guard),
    );
    for (patch, red) in [(patches[0], 20.0), (patches[3], 70.0)] {
        let bar = luminance(over(fill, [red, 40.0, 60.0]));
        for colour in patch.colours {
            let patch = luminance(colour.map(f64::from));
            let apart = (patch.max(bar) + 0.05) / (patch.min(bar) + 0.05);
            assert!(apart <= 1.3, "{apart:.2} beside the bar");
        }
    }
}

/// Whatever the wallpaper, the glass and the tone, a text in full ink reads
/// on its patch, over a picture as well as over a name.
#[test]
fn every_text_reads_on_its_patch() {
    for (name, ground) in wallpapers() {
        for style in [GlassStyle::Clear, GlassStyle::Prism] {
            for tone in [ToneChoice::Light, ToneChoice::Dark] {
                let case = Case {
                    ground: ground.clone(),
                    style,
                    tone,
                    side: false,
                };
                let ink: [u8; 3] = match tone {
                    ToneChoice::Light => [0x16, 0x18, 0x1b],
                    _ => [0xf4, 0xf1, 0xea],
                };
                let least = |colours: &[[f64; 3]]| {
                    let on = |colour: &[f64; 3]| contrast(flat(ink, [0; 4]), *colour);
                    colours.iter().map(on).fold(f64::INFINITY, f64::min)
                };
                // As it stands, or on the tile that lies over it.
                let tiled = |patch: &Patch, colour: [f64; 3]| match patch.tile {
                    Some(tile) => {
                        let tone = if tone == ToneChoice::Light {
                            Tone::Light
                        } else {
                            Tone::Dark
                        };
                        let glass = fill_of(style.fills(), tone);
                        over(guard_at(tone, tile), over(glass, colour))
                    }
                    None => colour,
                };
                for patch in case.over(&Behind::Wallpaper, None).into_iter().flatten() {
                    let on = patch
                        .colours
                        .map(|colour| tiled(&patch, colour.map(f64::from)));
                    let needs = if patch.tile.is_some() { 4.5 } else { 5.9 };
                    let read = least(&on);
                    assert!(read >= needs, "{name}, {style:?}, {tone:?}: {read:.2}");
                }
                let pictures = texts().map(|text| Placed {
                    picture: text,
                    name: text.offset(0, 200),
                    whole: text,
                });
                let desk = desk(&case.ground, style, tone, "desktop");
                let look = desk.look(&Surface {
                    shows: Shows::Dock(vec![WidgetKind::Weather], None),
                    area: DOCK,
                });
                let fill = look.guard.map_or_else(
                    || fill_of(style.fills(), look.tone),
                    |guard| guard_at(look.tone, guard),
                );
                let patches = case.over(&Behind::Wallpaper, Some(&pictures));
                for patch in patches.into_iter().flatten() {
                    for picture in [0.0, 255.0] {
                        let bar = over(fill, [picture; 3]);
                        let on = patch.colours.map(|[red, green, blue]| {
                            tiled(&patch, over([red, green, blue, 153], bar))
                        });
                        let read = least(&on);
                        assert!(
                            read >= 4.4,
                            "{name}, {style:?}, {tone:?}: {read:.2} on {picture}"
                        );
                    }
                }
            }
        }
    }
}

/// The bare desktop as the screen shows it at the dock's place: `picture`
/// between the text's edges and `paper` beside.
fn desktop(paper: [u8; 3], picture: [u8; 3]) -> Ground {
    shown(|x, _| {
        let on = |text: Rect| (within(text).left..within(text).right).contains(&(DOCK.left + x));
        if texts().into_iter().any(on) {
            picture
        } else {
            paper
        }
    })
}

/// A picture right behind each text, and its name below the screen.
fn pictures() -> [Placed; 4] {
    texts().map(|text| Placed {
        picture: within(text),
        name: within(text).offset(0, 200),
        whole: within(text),
    })
}

const FOLDER: [u8; 3] = [240, 190, 80];

/// An icon's picture asks for a patch only where the text on it would be too
/// faint without one (KD-479): the bar stays as clear as it can.
#[test]
fn over_a_picture_only_a_text_that_would_not_read_has_one() {
    let over = |tone: ToneChoice, picture: [u8; 3], icons: &[Placed]| {
        let paper = match tone {
            ToneChoice::Dark => [24, 28, 44],
            _ => [220, 228, 230],
        };
        let case = Case {
            ground: wallpaper(move |_, _| paper),
            tone,
            ..clear()
        };
        let desktop = desktop(paper, picture);
        let bare = Behind::Seen(desktop.clone(), None);
        strengths(&case.over_seen(&bare, None, Some(icons), Some(&desktop)))
    };
    let (light, dark) = (ToneChoice::Light, ToneChoice::Dark);
    let (pale, black) = ([250; 3], [16, 18, 22]);
    assert_eq!(over(light, FOLDER, &pictures()), [0; 4], "a yellow folder");
    assert_eq!(over(light, pale, &pictures()), [0; 4]);
    assert_eq!(over(dark, black, &pictures()), [0; 4]);
    assert_eq!(over(dark, FOLDER, &pictures()), [OVER_PICTURE; 4]);
    assert_eq!(over(dark, pale, &pictures()), [OVER_PICTURE; 4]);
    assert_eq!(over(light, black, &pictures()), [OVER_PICTURE; 4]);
    // A name there too: the whole patch, whatever the picture is.
    let [_, _, sound, _] = pictures();
    let named = icon(within(texts()[2]));
    assert_eq!(over(light, FOLDER, &[sound, named]), [0, 0, 100, 0]);
    // The last known of another place tells nothing here, and nobody knows:
    // to read comes first.
    let elsewhere = Ground {
        monitor: DOCK.offset(0, -300),
        ..desktop([220, 228, 230], FOLDER)
    };
    let case = Case {
        ground: wallpaper(|_, _| [220, 228, 230]),
        tone: light,
        ..clear()
    };
    for known in [Some(&elsewhere), None] {
        let icons = pictures();
        let over = case.over_seen(&Behind::Wallpaper, None, Some(&icons), known);
        assert_eq!(strengths(&over), [OVER_PICTURE; 4]);
    }
}

/// Start's own logo is a picture: it stands out from another one, and not
/// from words.
#[test]
fn start_has_one_over_a_name_and_over_a_window_only() {
    let case = clear();
    let start = [(texts()[0], Kind::Start)];
    let over = |behind: &Behind, icon: Placed| {
        strengths(&case.over_texts(behind, None, Some(&[icon]), None, &start))
    };
    let [picture, ..] = pictures();
    let named = icon(within(texts()[0]));
    assert_eq!(over(&Behind::Wallpaper, picture), [0]);
    assert_eq!(over(&Behind::Wallpaper, named), [100]);
    assert_eq!(over(&Behind::Unread(WINDOW), picture), [100]);
}

/// It has no letters that need more: its patch is what the bar shows there,
/// also where the picked tone goes against what is behind (KD-530: a dark
/// square as deep as the dock, beside search's round tile).
#[test]
fn starts_own_one_is_never_seen() {
    let start = [(texts()[0], Kind::Start)];
    let named = [icon(within(texts()[0]))];
    for (paper, tone, is) in [
        (LIGHT, ToneChoice::Dark, Tone::Dark),
        (DARK, ToneChoice::Light, Tone::Light),
    ] {
        let case = picked(paper, tone);
        let window = Behind::Seen(shown(|_, _| paper), Some(WINDOW));
        for behind in [&Behind::Wallpaper, &window] {
            let patches = case.over_texts(behind, None, Some(&named), None, &start);
            let dock = Surface {
                shows: Shows::Dock(vec![WidgetKind::Weather], None),
                area: DOCK,
            };
            let look =
                desk(&case.ground, case.style, tone, "desktop").dock_look(behind, &dock, false);
            assert_eq!(look.tone, is);
            let fill = look.guard.map_or_else(
                || fill_of(case.style.fills(), is),
                |guard| guard_at(is, guard),
            );
            let bar = over(fill, paper.map(f64::from));
            let colours = patches[0].map(|patch| patch.colours);
            assert!(colours.is_some());
            for (colour, bar) in colours.iter().flatten().flat_map(|one| one.iter().zip(bar)) {
                assert!(
                    (f64::from(*colour) - bar).abs() <= 1.0,
                    "{colours:?}, {bar}"
                );
            }
        }
    }
}

/// Long names, of one word or of three lines, anywhere behind the dock: the
/// patch that covers their lines never leaves the glass.
#[test]
fn it_never_leaves_the_glass() {
    for side in [false, true] {
        let case = Case { side, ..clear() };
        for (top, height, wide) in (-70..70).flat_map(|top| [(top, 48, 0), (top, 16, 60)]) {
            let on = within(texts()[3]);
            let name = Rect {
                left: on.left - wide,
                top: DOCK.top + top,
                right: on.right + wide,
                bottom: DOCK.top + top + height,
            };
            let patches = case.over(&Behind::Wallpaper, Some(&[icon(name)]));
            for (patch, text) in patches.iter().zip(texts()) {
                let Some(patch) = patch else { continue };
                assert!(patch.up >= 0 && text.top - patch.up >= DOCK.top + 2);
                assert!(patch.down >= 0 && text.bottom + patch.down <= DOCK.bottom - 2);
            }
        }
    }
}

/// A name's line isn't cut through its letters: the patch goes on over it as
/// far as the bar does (KD-479).
#[test]
fn it_reaches_over_a_name_that_the_text_would_cut() {
    let mut case = clear();
    let [search, ..] = texts();
    let reach = |case: &Case, top: i32, bottom: i32| {
        let name = Rect {
            top,
            bottom,
            ..within(search)
        };
        let patches = case.over(&Behind::Wallpaper, Some(&[icon(name)]));
        patches[0].map(|patch| (patch.up, patch.down))
    };
    let low = search.bottom - 6;
    assert_eq!(reach(&case, low, low + 10), Some((0, 7)));
    assert_eq!(
        reach(&case, low, low + 40),
        Some((0, 9)),
        "to the bar's rim, or the last of its letters stay to be seen (KD-484)"
    );
    assert_eq!(reach(&case, low, low + 8), Some((0, 5)));
    assert_eq!(reach(&case, search.top - 4, search.top + 10), Some((7, 0)));
    assert_eq!(reach(&case, search.top + 8, low), Some((0, 0)));
    // On a side dock the next text begins there.
    case.side = true;
    assert_eq!(reach(&case, low, low + 40), Some((0, 5)));
}

/// The user scrolls the window behind the dock from a light page to a dark
/// one. The patches take the colour that is there now, and the dock keeps
/// its look.
#[test]
fn over_a_window_that_scrolled_the_colour_follows() {
    let case = clear();
    let seen = Behind::Seen(page(|_| [240; 3]), Some(WINDOW));
    let first = case.over(&seen, Some(&[]));
    // Other words of the same page: nothing changes.
    let same = case.over_now(&seen, Some(&page(|_| [240; 3])), Some(&[]));
    assert_eq!(first, same);
    let dark = page(|_| [30, 30, 90]);
    let now = case.over_now(&seen, Some(&dark), Some(&[]));
    assert_eq!(strengths(&now), [100; 4]);
    let blue = |patches: &[Option<Patch>]| {
        patches[0].map(|patch| i32::from(patch.colours[0][2]) - i32::from(patch.colours[0][0]))
    };
    assert!(blue(&now) > blue(&first), "{now:?}");
    // No window there any more: what was read of it counts for nothing.
    let gone = case.over_now(&Behind::Wallpaper, Some(&dark), Some(&[]));
    assert_eq!(strengths(&gone), [0; 4]);
}

/// Clear on a flat wallpaper of `paper`, `tone` picked.
fn picked(paper: [u8; 3], tone: ToneChoice) -> Case {
    Case {
        ground: wallpaper(move |_, _| paper),
        tone,
        ..clear()
    }
}

const LIGHT: [u8; 3] = [0xdc, 0xe4, 0xe6];
const DARK: [u8; 3] = [0x1b, 0x23, 0x38];

#[test]
fn on_bare_glass_a_text_has_one_where_the_picked_tone_leaves_it_too_faint() {
    for (paper, tone, reads) in [
        (LIGHT, ToneChoice::Dark, false),
        (DARK, ToneChoice::Light, false),
        (DARK, ToneChoice::Dark, true),
        (LIGHT, ToneChoice::Light, true),
        // On Auto the dock goes with a wallpaper of one kind.
        (LIGHT, ToneChoice::Auto, true),
        (DARK, ToneChoice::Auto, true),
    ] {
        let patches = picked(paper, tone).over(&Behind::Wallpaper, Some(&[]));
        for (nth, patch) in patches.iter().enumerate() {
            assert_eq!(patch.is_none(), reads, "{tone:?} on {paper:?}, text {nth}");
        }
        if !reads {
            // One look: signs, the clock and a widget, each on a tile, and
            // none a thick one.
            let tiles = tiles(&patches);
            assert!(tiles.iter().all(|one| *one == tiles[0]), "{tiles:?}");
            assert!(tiles[0].is_some_and(|tile| (1..60).contains(&tile)));
            // Nothing lies behind, so nothing is covered.
            assert_eq!(strengths(&patches), [0; 4]);
        }
    }
}

#[test]
fn on_bare_glass_only_the_text_that_does_not_read_has_one() {
    // Dark at search and at the song, light from the sound on.
    let case = Case {
        ground: wallpaper(|x, _| if x < 0.6 { DARK } else { LIGHT }),
        ..clear()
    };
    let bare = case.over(&Behind::Wallpaper, Some(&[]));
    assert_eq!(
        bare.iter().map(Option::is_some).collect::<Vec<_>>(),
        [false, false, true, true]
    );
    // A name under the search sign, which reads: a whole patch there and no
    // tile, and the others as they were.
    let named = case.over(&Behind::Wallpaper, Some(&[icon(within(texts()[0]))]));
    assert_eq!((strengths(&named)[0], tiles(&named)[0]), (100, None));
    assert_eq!(named[1..], bare[1..]);
}

/// A wallpaper that is light and dark at once: whatever tone Auto takes, some
/// texts are on the wrong half, and those have one as in a tone picked by
/// hand (KD-484: they had the shade alone, and measured 2.6).
#[test]
fn on_auto_a_text_on_the_wrong_half_has_one_too() {
    for (left, right) in [(DARK, LIGHT), (LIGHT, DARK)] {
        let on = |tone| Case {
            ground: wallpaper(move |x, _| if x < 0.6 { left } else { right }),
            tone,
            ..clear()
        };
        let auto = on(ToneChoice::Auto).over(&Behind::Wallpaper, Some(&[]));
        let some = auto.iter().flatten().count();
        assert!((1..auto.len()).contains(&some), "{auto:?}");
        assert!(
            [ToneChoice::Light, ToneChoice::Dark]
                .into_iter()
                .any(|picked| on(picked).over(&Behind::Wallpaper, Some(&[])) == auto),
            "{auto:?}"
        );
    }
}

#[test]
fn a_name_under_a_tile_is_covered_in_the_bars_own_colour() {
    // So its patch can't be told from the tile it lies in.
    let case = picked(LIGHT, ToneChoice::Dark);
    let clock = texts()[3];
    let named = case.over(&Behind::Wallpaper, Some(&[icon(within(clock))]));
    assert_eq!(strengths(&named), [0, 0, 0, 100]);
    assert!(tiles(&named)[3].is_some() && tiles(&named)[3] == tiles(&named)[0]);
    let bar = over(guard_at(Tone::Dark, DESKTOP_MOST), LIGHT.map(f64::from));
    for colour in named[3].map(|patch| patch.colours).into_iter().flatten() {
        for (is, was) in colour.into_iter().zip(bar) {
            assert!((f64::from(is) - was).abs() <= 2.0, "{colour:?} on {bar:?}");
        }
    }
    // A window behind the dock covers all of it: no tiles then.
    let window = Behind::Unread(WINDOW);
    assert!(
        tiles(&case.over(&window, Some(&[])))
            .iter()
            .all(Option::is_none)
    );
}

/// On test Windows (27 December, 125 %) a dark letter on a light tile had
/// 0.81 of the contrast worked out, a light one on a dark tile 0.89: with the
/// same margin for both the date had 4.2 to 1 in Light. The language's second
/// line had 3.7, thinner than the date by a weight step, which is a tenth of
/// what it comes out with; it is as heavy as the date now (KD-533).
#[test]
fn a_dark_letter_has_more_right_behind_it_than_a_light_one() {
    for (tone, choice, paper, ink, comes_out) in [
        (Tone::Light, ToneChoice::Light, DARK, INK_LIGHT, 0.81),
        (Tone::Light, ToneChoice::Light, DARK, INK_LIGHT, 0.785),
        (Tone::Dark, ToneChoice::Dark, LIGHT, INK_DARK, 0.89),
    ] {
        let glass = GlassSettings {
            style: GlassStyle::Clear,
            tone: choice,
        };
        let look = TextLook {
            tone,
            guard: Some(DESKTOP_MOST),
            help: 40,
        };
        let percent = right_behind(glass, look, &[paper], Asks::Sign, 1.25).unwrap_or(0);
        let bar = over(guard_at(tone, DESKTOP_MOST), paper.map(f64::from));
        let pair = Pair {
            ink,
            ground: [0; 4],
        };
        let on = contrast(pair, over(guard_at(tone, percent), bar)) * comes_out;
        assert!(
            (GLYPH_CONTRAST..GLYPH_CONTRAST * 1.17).contains(&on),
            "{tone:?}: {on:.2}"
        );
    }
}

#[test]
fn what_is_right_behind_is_enough_and_no_more_than_that() {
    let glass = GlassSettings {
        style: GlassStyle::Clear,
        tone: ToneChoice::Dark,
    };
    let look = TextLook {
        tone: Tone::Dark,
        guard: Some(DESKTOP_MOST),
        help: 40,
    };
    for (asks, least) in [(Asks::Sign, GLYPH_CONTRAST), (Asks::Texts(&[]), 0.0)] {
        let needs = right_behind(glass, look, &[LIGHT], asks, 1.25);
        if least == 0.0 {
            // Nothing there to read.
            assert_eq!(needs, None);
            continue;
        }
        let percent = needs.unwrap_or(0);
        let on = |percent: u8| {
            let bar = over(guard_at(Tone::Dark, DESKTOP_MOST), LIGHT.map(f64::from));
            let ink = Pair {
                ink: INK_DARK,
                ground: [0; 4],
            };
            contrast(ink, over(guard_at(Tone::Dark, percent), bar))
        };
        assert!(on(percent) >= least * 1.1 && on(percent - 2) < least * 1.15);
    }
    // Where nobody knows what lies there it has to do on anything.
    let sign = |seen: &[[u8; 3]], drawn| right_behind(glass, look, seen, Asks::Sign, drawn);
    let known = sign(&[LIGHT], 1.25);
    assert!(sign(&[], 1.25) > known);
    // Both ends of what is there count.
    assert_eq!(sign(&[DARK, LIGHT], 1.25), known);
    // The fewer pixels a stroke has, the more: the S dock, a screen at 100%.
    assert!(sign(&[LIGHT], 0.77) > sign(&[LIGHT], 1.0) && sign(&[LIGHT], 1.0) > known);
    assert_eq!(sign(&[LIGHT], 2.0), known);
}
