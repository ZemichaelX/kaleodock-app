//! What stands right behind the dock's texts (KD-479, KD-499).

use super::*;
use crate::glass::names::{Known, Placed};
use crate::glass::readable::patch::{OVER_PICTURE, Patch, Under as Now};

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
        let desk = desk(&self.ground, self.style, self.tone, "desktop");
        let dock = Surface {
            shows: Shows::Dock(vec![WidgetKind::Weather], None),
            area: DOCK,
        };
        let under = Now {
            behind,
            now,
            pictured: self.style == GlassStyle::Frost,
            icons,
        };
        let look = desk.dock_look(behind, &dock, under.pictured);
        desk.dock_patches(&dock, look, &under, (self.side, 1.0), &texts())
    }
}

fn clear() -> Case {
    Case {
        ground: wallpaper(|x, _| [if x < 0.5 { 40 } else { 200 }, 90, 120]),
        style: GlassStyle::Clear,
        tone: ToneChoice::Dark,
        side: false,
    }
}

fn strengths(patches: &[Option<Patch>]) -> Vec<u8> {
    let strength = |patch: &Option<Patch>| patch.map_or(0, |patch| patch.strength);
    patches.iter().map(strength).collect()
}

/// A window's page: rows of dark words on `paper`, as the screen shows it at
/// the dock's place.
fn page(paper: impl Fn(i32) -> [u8; 3]) -> Ground {
    let (width, height) = (DOCK.width(), DOCK.height());
    let bgra: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let word = y % 20 < 10 && x % 7 < 2;
            let [red, green, blue] = if word { [20; 3] } else { paper(x) };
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
    for (patch, red) in [(patches[0], 40.0), (patches[3], 200.0)] {
        let bar = luminance(over(fill, [red, 90.0, 120.0]));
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
                for patch in case.over(&Behind::Wallpaper, None).into_iter().flatten() {
                    let read = least(&patch.colours.map(|colour| colour.map(f64::from)));
                    assert!(read >= 5.9, "{name}, {style:?}, {tone:?}: {read:.2}");
                }
                let pictures = texts().map(|text| Placed {
                    picture: text,
                    name: text.offset(0, 200),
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
                        let on = patch
                            .colours
                            .map(|[red, green, blue]| over([red, green, blue, 153], bar));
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
        Some((0, 7)),
        "to the bar's rim"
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
