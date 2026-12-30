mod auto;
mod blurred;
mod clear;
mod inks;
mod names;
mod patches;
mod popups;
mod stripes;

use super::*;
use crate::glass::Small;
use crate::glass::texts::{ALL, of_listed};
use crate::scenes::{DESKTOP_MODE, SceneId};
use crate::tone::{Fit, Placement};

const STYLES: [GlassStyle; 4] = [
    GlassStyle::Clear,
    GlassStyle::Prism,
    GlassStyle::Frost,
    GlassStyle::Solid,
];
const SIZES: [WidgetSize; 3] = [WidgetSize::S, WidgetSize::M, WidgetSize::L];
const MONITOR: Rect = Rect {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1080,
};

/// A wallpaper of 192 by 108, by its colour at each point (0 to 1), and never
/// read finely: that is `stripes`.
fn wallpaper(at: impl Fn(f64, f64) -> [u8; 3]) -> Ground {
    let bgra: Vec<u8> = (0..108)
        .flat_map(|y| (0..192).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let [red, green, blue] = at(f64::from(x) / 192.0, f64::from(y) / 108.0);
            [blue, green, red, 255]
        })
        .collect();
    let placement = Placement {
        width: 1920,
        height: 1080,
        fit: Fit::Fill,
        monitor: MONITOR,
        desktop: MONITOR,
    };
    let small = Small {
        bgra: &bgra,
        width: 192,
        height: 108,
    };
    Ground::new(Some(small), None, &placement, [0; 3], 1.0)
}

/// The tester's five, by name.
fn wallpapers() -> Vec<(&'static str, Ground)> {
    vec![
        ("bright", wallpaper(|_, _| [255; 3])),
        ("black", wallpaper(|_, _| [0; 3])),
        ("mid grey", wallpaper(|_, _| [128; 3])),
        (
            "sky over ground",
            wallpaper(|_, y| {
                if y < 0.6 {
                    [176, 212, 240]
                } else {
                    [30, 32, 24]
                }
            }),
        ),
        (
            "half and half",
            wallpaper(|x, _| if x < 0.5 { [0; 3] } else { [255; 3] }),
        ),
    ]
}

fn colour_behind(ground: &Ground, area: Rect) -> crate::tone::Linear {
    let cells: Vec<_> = ground.grid.under(ground.monitor, area).collect();
    let count = f64::from(u32::try_from(cells.len()).unwrap_or(1));
    let mut sum = [0.0; 3];
    for cell in cells {
        let crate::tone::Linear(linear) = crate::tone::Linear::from_rgb(cell);
        for at in 0..3 {
            sum[at] += linear[at] / count;
        }
    }
    crate::tone::Linear(sum)
}

const DOCK: Rect = Rect {
    left: 200,
    top: 1008,
    right: 1720,
    bottom: 1072,
};

/// The desk as the tone thread makes it.
fn desk(ground: &Ground, style: GlassStyle, tone: ToneChoice, scene: &'static str) -> Desk {
    let glass = GlassSettings { style, tone };
    let behind = colour_behind(ground, DOCK);
    Desk {
        glass,
        tone: crate::glass::desk_look(glass, Some(behind), false).tone,
        solid: style == GlassStyle::Solid,
        ground: Some(ground.clone()),
        scene,
    }
}

/// Places all over the screen, across its edges between light and dark too.
fn places(size: WidgetSize) -> Vec<Rect> {
    let (width, height) = size.dip();
    let corner = |x: i32, y: i32| Rect {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    };
    vec![
        corner(16, 16),
        corner(880, 16),
        corner(1920 - width - 16, 16),
        corner(16, 560),
        corner(880, 560),
        corner(1400, 640),
    ]
}

/// The share of the contrast it needs that the least readable line has, with
/// the contrast worked out apart from the rule: on the style's fill or as much
/// guard as the look says. 4.5:1 in a line's middle, 3:1 at its ends; a mark
/// in the accent 3:1 everywhere (KD-324).
fn faintest(desk: &Desk, surface: &Surface, look: TextLook) -> f64 {
    faintest_with(desk, surface, look, true)
}

/// On the desktop a surface in Clear or Prism is clear before anything else
/// (KD-443): its texts read, or it has all the glass it may have there. The
/// marks in the accent ask for none.
fn did_what_it_may(desk: &Desk, surface: &Surface, look: TextLook) -> f64 {
    if !matches!(desk.glass.style, GlassStyle::Clear | GlassStyle::Prism) {
        return faintest(desk, surface, look);
    }
    assert!(look.guard.is_none_or(|guard| guard <= DESKTOP_MOST));
    if look.guard == Some(DESKTOP_MOST) {
        return f64::INFINITY;
    }
    faintest_with(desk, surface, look, false)
}

fn faintest_with(desk: &Desk, surface: &Surface, look: TextLook, marks: bool) -> f64 {
    if desk.solid {
        // Nothing shows through: glass/solid is opaque.
        return f64::INFINITY;
    }
    let dark = look.tone.is_dark();
    let own = desk.glass.style.fills();
    let own = if dark { own.dark } else { own.light };
    let page = if dark {
        [14.0, 16.0, 20.0]
    } else {
        [251.0, 250.0, 247.0]
    };
    let share = look.guard.map_or(f64::from(own[3]) / 255.0, |percent| {
        f64::from(percent) / 100.0
    });
    let mix = |top: [f64; 3], share: f64, under: [f64; 3]| {
        [0, 1, 2].map(|at| top[at] * share + under[at] * (1.0 - share))
    };
    let light = |colour: [f64; 3]| {
        let [r, g, b] = colour.map(|c| {
            let c = c.round() / 255.0;
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055_f64).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let paint = |[r, g, b, a]: [u8; 4], under| {
        mix(
            [f64::from(r), f64::from(g), f64::from(b)],
            f64::from(a) / 255.0,
            under,
        )
    };
    let Some(ground) = &desk.ground else {
        return 0.0;
    };
    let mut least = f64::INFINITY;
    for (nths, line) in surface.lines(1.0) {
        let on = ground.behind_line(line, desk.glass.style == GlassStyle::Frost);
        for (cell, needs) in on.into_iter().zip([3.0, 4.5, 4.5, 3.0]) {
            let glass = mix(page, share, cell.map(f64::from));
            let texts = in_scene(desk.scene, &nths);
            for text in texts.into_iter().filter(|text| marks || !text.mark) {
                let pair = if dark { text.dark } else { text.light };
                let under = paint(pair.ground, glass);
                let (one, two) = (light(paint(pair.ink, under)), light(under));
                least =
                    least.min((one.max(two) + 0.05) / (one.min(two) + 0.05) / text.needs(needs));
            }
        }
    }
    least
}

fn widgets() -> Vec<Surface> {
    WidgetKind::ALL
        .into_iter()
        .flat_map(|kind| SIZES.map(|size| (kind, size)))
        .flat_map(|(kind, size)| {
            places(size).into_iter().map(move |area| Surface {
                shows: Shows::Widget(kind, size),
                area,
            })
        })
        .collect()
}

fn docks() -> Vec<Surface> {
    let of = |kinds| Surface {
        shows: Shows::Dock(kinds, None),
        area: DOCK,
    };
    let mut docks = vec![of(Vec::new()), of(WidgetKind::ALL.to_vec())];
    docks.extend(WidgetKind::ALL.map(|kind| of(vec![kind])));
    docks
}

/// Each place with its own lines once: some widgets have the same.
fn apart(surfaces: Vec<Surface>) -> Vec<Surface> {
    let mut seen = std::collections::HashSet::new();
    surfaces
        .into_iter()
        .filter(|surface| {
            let lines = surface.lines(1.0).into_iter();
            let lines = lines.map(|(nths, at)| (nths, [at.left, at.top, at.right, at.bottom]));
            seen.insert(lines.collect::<Vec<_>>())
        })
        .collect()
}

/// How many surfaces have a line that can't be read, of how many, and the
/// share of what it needs that the worst has.
struct Found {
    under: usize,
    of: usize,
    worst: (f64, String),
}

/// Every one of `surfaces`, in every style and tone, in `scene`.
fn look_over(ground: &Ground, name: &str, scene: &'static str, surfaces: &[Surface]) -> Found {
    let mut found = Found {
        under: 0,
        of: 0,
        worst: (f64::INFINITY, String::new()),
    };
    for style in STYLES {
        for tone in [ToneChoice::Auto, ToneChoice::Light, ToneChoice::Dark] {
            let desk = desk(ground, style, tone, scene);
            for surface in surfaces {
                let look = desk.look(surface);
                let ratio = did_what_it_may(&desk, surface, look);
                found.of += 1;
                found.under += usize::from(ratio < 1.0);
                if ratio < found.worst.0 {
                    let case =
                        format!("{name}, {style:?}, {tone:?}, {scene}: {surface:?} {look:?}");
                    found.worst = (ratio, case);
                }
            }
        }
    }
    found
}

/// KD-049 and KD-054: every widget in every size and the dock with each of
/// them, in every style, tone and Scene, over the tester's wallpapers.
/// Each widget and size in one or two of the six places, by turns; and in the
/// other Scenes, which are other accents on the same lines, a part of those.
#[test]
fn every_text_of_every_widget_reads_on_every_wallpaper() {
    every_text_reads(5, 7);
}

#[test]
#[ignore = "takes minutes: the full set, for once a night"]
fn full_every_text_reads_in_every_place_and_scene() {
    every_text_reads(1, 1);
}

fn every_text_reads(places: usize, scenes: usize) {
    let widgets = widgets().into_iter().step_by(places);
    let surfaces = apart(widgets.chain(docks()).collect());
    let some: Vec<_> = surfaces.iter().step_by(scenes).cloned().collect();
    let wallpapers = wallpapers();
    let found: Vec<Found> = std::thread::scope(|scope| {
        let scenes = SCENES.map(|scene| {
            let surfaces = if scene == "desktop" { &surfaces } else { &some };
            let wallpapers = &wallpapers;
            scope.spawn(move || {
                let over = wallpapers.iter();
                over.map(|(name, ground)| look_over(ground, name, scene, surfaces))
                    .collect::<Vec<_>>()
            })
        });
        let looked = scenes.into_iter().map(std::thread::ScopedJoinHandle::join);
        looked.flat_map(Result::unwrap_or_default).collect()
    });
    let of: usize = found.iter().map(|found| found.of).sum();
    let looked = surfaces.len() + (SCENES.len() - 1) * some.len();
    assert_eq!(of, wallpapers.len() * 12 * looked);
    let under: usize = found.iter().map(|found| found.under).sum();
    let worst = found
        .into_iter()
        .map(|found| found.worst)
        .min_by(|one, two| one.0.total_cmp(&two.0));
    assert_eq!(
        under, 0,
        "of {of} have a line that can't be read, the worst {worst:?}"
    );
}

/// Where the desk's tone reads, nothing is touched: a widget looks as it did.
#[test]
fn a_widget_that_reads_keeps_the_desks_tone_and_the_plain_glass() {
    for (value, tone) in [(255, Tone::Light), (0, Tone::Dark)] {
        let ground = wallpaper(|_, _| [value; 3]);
        for style in STYLES {
            let desk = desk(&ground, style, ToneChoice::Auto, "desktop");
            for surface in apart(widgets().into_iter().chain(docks()).collect()) {
                let look = desk.look(&surface);
                assert_eq!(
                    look,
                    TextLook {
                        tone,
                        guard: None,
                        help: 0
                    },
                    "{surface:?}"
                );
                assert_eq!(together(&[desk.look_in_each(&surface)]), [look]);
            }
        }
    }
}

#[test]
fn a_surface_over_the_other_half_takes_the_other_tone_before_any_guard() {
    let (_, ground) = wallpapers().remove(3);
    let desk = desk(&ground, GlassStyle::Clear, ToneChoice::Auto, "desktop");
    let look = |top: i32| {
        desk.look(&Surface {
            shows: Shows::Widget(WidgetKind::Weather, WidgetSize::S),
            area: Rect {
                left: 100,
                top,
                right: 264,
                bottom: top + 164,
            },
        })
    };
    // The dock is over the dark ground, so the desk is dark.
    assert_eq!(desk.tone, Tone::Dark);
    let plain = |tone| TextLook {
        tone,
        guard: None,
        help: 0,
    };
    assert_eq!(look(800), plain(Tone::Dark));
    assert_eq!(look(100), plain(Tone::Light));
    // Over both, neither tone reads alone.
    assert!(look(570).guard.is_some());
}

/// The widgets at the tops `tops` of the wallpaper that is bright above and
/// dark below, on a desk that is dark.
fn on_the_desktop(tone: ToneChoice, tops: &[i32]) -> (Desk, Vec<TextLook>) {
    let (_, ground) = wallpapers().remove(3);
    let desk = desk(&ground, GlassStyle::Clear, tone, "desktop");
    let widgets = (0..).step_by(180).zip(tops).map(|(left, top)| Surface {
        shows: Shows::Widget(WidgetKind::Weather, WidgetSize::S),
        area: Rect {
            left,
            top: *top,
            right: left + 164,
            bottom: top + 164,
        },
    });
    let each: Vec<_> = widgets.map(|widget| desk.look_in_each(&widget)).collect();
    let looks = together(&each);
    (desk, looks)
}

/// What a widget needs in each tone, the desk's first: `texts` for its texts
/// and `all` for its marks too.
fn needs(desk: Tone, [first, other]: [(Option<u8>, Option<u8>); 2]) -> Vec<InTone> {
    let one = |tone, (texts, guard)| InTone {
        texts,
        look: TextLook {
            tone,
            guard,
            help: 0,
        },
    };
    vec![
        one(desk, first),
        one(Tone::from_dark(!desk.is_dark()), other),
    ]
}

/// KD-328: a ring that is too faint in the widgets' tone gets its own card
/// more glass, and turns neither that card nor the others.
#[test]
fn a_faint_ring_never_turns_the_widgets() {
    let ring = needs(Tone::Light, [(None, Some(70)), (None, None)]);
    let plain = needs(Tone::Light, [(None, None), (None, None)]);
    let look = |guard| TextLook {
        tone: Tone::Light,
        guard,
        help: 0,
    };
    assert_eq!(together(std::slice::from_ref(&ring)), [look(Some(70))]);
    assert_eq!(together(&[plain, ring]), [look(None), look(Some(70))]);
}

/// The owner's PC, 25 December: a Light widget among Dark ones.
#[test]
fn the_widgets_on_the_desktop_share_one_tone() {
    let plain = |tone| TextLook {
        tone,
        guard: None,
        help: 0,
    };
    let (desk, looks) = on_the_desktop(ToneChoice::Auto, &[800, 820]);
    assert_eq!(desk.tone, Tone::Dark);
    assert_eq!(looks, [plain(Tone::Dark); 2]);
    // All over the bright part: no guard, though the dock stays dark.
    let (_, looks) = on_the_desktop(ToneChoice::Auto, &[100, 120, 140]);
    assert_eq!(looks, [plain(Tone::Light); 3]);
    // One is over the other part: it keeps their tone and gets more glass.
    let (_, looks) = on_the_desktop(ToneChoice::Auto, &[800, 820, 840, 100]);
    assert_eq!(looks[..3], [plain(Tone::Dark); 3]);
    assert_eq!(looks[3].tone, Tone::Dark);
    assert!(looks[3].guard.is_some());
    let (_, looks) = on_the_desktop(ToneChoice::Auto, &[100, 120, 140, 800]);
    assert_eq!(looks[..3], [plain(Tone::Light); 3]);
    assert_eq!(looks[3].tone, Tone::Light);
    assert!(looks[3].guard.is_some());
    // A tone the user asked for is every widget's.
    let (_, looks) = on_the_desktop(ToneChoice::Light, &[800, 820, 100]);
    assert!(looks.iter().all(|look| look.tone == Tone::Light));
    assert_eq!(together(&[]), []);
}

#[test]
fn an_asked_tone_stays_and_only_the_widgets_that_need_it_get_guard() {
    let (_, ground) = wallpapers().remove(3);
    for (tone, bare, held) in [(ToneChoice::Dark, 800, 100), (ToneChoice::Light, 100, 800)] {
        let desk = desk(&ground, GlassStyle::Clear, tone, "desktop");
        let asked = Tone::from_dark(tone == ToneChoice::Dark);
        for (top, guarded) in [(bare, false), (held, true), (570, true)] {
            let look = desk.look(&Surface {
                shows: Shows::Widget(WidgetKind::Calculator, WidgetSize::L),
                area: Rect {
                    left: 100,
                    top,
                    right: 264,
                    bottom: top + 164,
                },
            });
            assert_eq!(look.tone, asked, "{tone:?} at {top}");
            assert_eq!(look.guard.is_some(), guarded, "{tone:?} at {top}");
        }
    }
}

/// KD-324: over a mid grey a card's texts read on Clear, but a ring in the
/// Desktop accent (#2857B2) doesn't; the ring alone gets the card its guard,
/// and with it the ring has the 3:1 a graphic needs.
#[test]
fn a_ring_that_does_not_read_gets_more_glass() {
    let glass = GlassSettings::default();
    let main = Pair {
        ink: crate::tokens::INK_LIGHT,
        ground: [0; 4],
    };
    let main = Text {
        light: main,
        dark: main,
        mark: false,
    };
    let ring = Pair {
        ink: [40, 87, 178, 255],
        ground: [0; 4],
    };
    let ring = Text {
        light: ring,
        dark: ring,
        mark: true,
    };
    let mut held = 0;
    for value in 0..=u8::MAX {
        let cells = [[value; 3]];
        let texts = text_look(glass, Tone::Light, &cells, &[main]);
        let both = text_look(glass, Tone::Light, &cells, &[main, ring]);
        // KD-328: the ring never turns the card.
        assert_eq!(both.tone, texts.tone, "{value}");
        if texts.tone == Tone::Light && texts.guard.is_none() && both.guard.is_some() {
            held += 1;
            let fill = both.guard.map(|percent| guard_at(Tone::Light, percent));
            let fill = fill.unwrap_or_default();
            assert!(
                read_on(fill, Tone::Light, [value; 3], &[ring], What::All, false),
                "{value}"
            );
        }
    }
    assert!(held > 0, "no grey where only the ring needs more glass");
}

/// A faint line and a letter on a tile are fainter than the main ink: over this
/// grey the main ink still reads and they don't.
#[test]
fn the_faintest_text_decides_and_not_the_main_ink() {
    let glass = GlassSettings::default();
    let cells = [[125; 3]];
    let main = Pair {
        ink: crate::tokens::INK_LIGHT,
        ground: [0; 4],
    };
    let main = Text {
        light: main,
        dark: main,
        mark: false,
    };
    let plain = |texts: &[Text]| text_look(glass, Tone::Light, &cells, texts).guard;
    assert_eq!(plain(&[main]), None);
    for (kind, size) in [
        (WidgetKind::Weather, WidgetSize::L),
        (WidgetKind::QuickLauncher, WidgetSize::M),
    ] {
        assert!(plain(&Shows::Widget(kind, size).texts("desktop")).is_some());
    }
}

/// KD-103: a tray with other apps' icons begins up to 819 DIP from the end,
/// and only the last 420 were looked at.
#[test]
fn the_dock_is_judged_from_where_its_tray_begins() {
    let from = |tray: Option<i32>| {
        let dock = Surface {
            shows: Shows::Dock(Vec::new(), tray),
            area: DOCK,
        };
        let lines = dock.lines(1.0);
        DOCK.right
            - lines
                .iter()
                .map(|(_, at)| at.left)
                .min()
                .unwrap_or(DOCK.right)
    };
    for tray in [300, 461, 819, 1200] {
        assert_eq!(from(Some(tray)), tray);
    }
    assert!(from(Some(5000)) <= DOCK.width());
    // Until the page has said, and with a widget before the tray.
    assert!((420..=440).contains(&from(None)));
    let widget = Surface {
        shows: Shows::Dock(vec![WidgetKind::Weather], Some(300)),
        area: DOCK,
    };
    assert!(
        widget
            .lines(1.0)
            .iter()
            .any(|(_, at)| at.left < DOCK.left + 20)
    );
    // On a side it counts from the bottom.
    let side = Surface {
        shows: Shows::Dock(Vec::new(), Some(500)),
        area: Rect {
            left: 8,
            top: 40,
            right: 70,
            bottom: 1000,
        },
    };
    let lines = side.lines(1.0);
    assert_eq!(lines.iter().map(|(_, at)| at.top).min(), Some(500));
}

/// KD-359: over a light wallpaper with one dark spot the dock turned Dark as
/// soon as its tray reached the spot, because Dark needs less extra glass
/// than Light. Its tone is the wallpaper's, whatever stands on it; the spot
/// only asks for more glass.
#[test]
fn the_docks_tone_is_the_same_however_long_its_tray_is() {
    let looks = |spot: [u8; 3], around: [u8; 3], style| {
        let ground = wallpaper(move |x, _| {
            if (0.50..0.58).contains(&x) {
                spot
            } else {
                around
            }
        });
        let desk = desk(&ground, style, ToneChoice::Auto, "desktop");
        let trays = [None].into_iter().chain((300..1800).step_by(20).map(Some));
        let looks = trays.flat_map(|tray| {
            [Vec::new(), vec![WidgetKind::Weather]].map(|kinds| {
                desk.look(&Surface {
                    shows: Shows::Dock(kinds, tray),
                    area: DOCK,
                })
            })
        });
        looks.collect::<Vec<_>>()
    };
    let (light, dark) = ([225; 3], [20; 3]);
    for (spot, around, tone) in [(dark, light, Tone::Light), (light, dark, Tone::Dark)] {
        for style in STYLES {
            let looks = looks(spot, around, style);
            assert!(looks.iter().all(|look| look.tone == tone), "{style:?}");
        }
        // The spot was under a line: else this shows nothing.
        let clear = looks(spot, around, GlassStyle::Clear);
        assert!(clear.iter().any(|look| look.guard.is_some()));
        assert!(clear.iter().any(|look| look.guard.is_none()));
    }
}

/// Nothing read yet, or not to be read: Windows' own theme, never the other.
#[test]
fn a_dock_over_an_unread_wallpaper_is_in_windows_theme() {
    for (apps_dark, tone) in [(false, Tone::Light), (true, Tone::Dark)] {
        for style in STYLES {
            let glass = GlassSettings {
                style,
                tone: ToneChoice::Auto,
            };
            let desk = Desk {
                glass,
                tone: crate::glass::desk_look(glass, None, apps_dark).tone,
                solid: false,
                ground: None,
                scene: "desktop",
            };
            for dock in docks() {
                assert_eq!(desk.look(&dock).tone, tone, "{style:?}");
            }
        }
    }
}

#[test]
fn an_unread_wallpaper_counts_as_both_bright_and_black() {
    let texts = Shows::Dock(Vec::new(), None).texts("desktop");
    let look = text_look(GlassSettings::default(), Tone::Dark, &[], &texts);
    assert!(look.guard.is_some());
}

#[test]
fn solid_and_windows_without_transparency_need_nothing() {
    let (_, ground) = wallpapers().remove(4);
    for (style, solid) in [(GlassStyle::Solid, false), (GlassStyle::Clear, true)] {
        let desk = Desk {
            solid,
            ..desk(&ground, style, ToneChoice::Auto, "desktop")
        };
        for surface in widgets() {
            let TextLook { tone, guard, .. } = desk.look(&surface);
            assert_eq!((tone, guard), (desk.tone, None));
        }
    }
}

/// A Scene the list doesn't know would count as all of them, and get guards
/// it doesn't need.
#[test]
fn every_scene_is_in_the_list() {
    let modes = SceneId::ALL.map(SceneId::mode);
    assert!(modes.iter().all(|mode| SCENES.contains(mode)), "{modes:?}");
    assert!(SCENES.contains(&DESKTOP_MODE));
    assert_eq!(SCENES.len(), modes.len() + 1);
}

#[test]
fn a_scene_or_a_widget_it_does_not_know_counts_as_the_hardest() {
    let one = Shows::Widget(WidgetKind::Calculator, WidgetSize::L);
    assert_eq!(
        one.texts("later").len(),
        one.texts("desktop").len() * SCENES.len()
    );
    // One that was never drawn has them all, until readable.mjs runs again.
    let unlisted = of_listed(&[], WidgetKind::AnalogClock, Place::Dock);
    assert_eq!(unlisted, ALL);
}

/// A look is worked out once, and again only where something changed.
#[test]
fn a_look_is_kept_until_its_widget_or_the_desk_changes() {
    let work = std::cell::Cell::new(0);
    let look = |_: &Surface| {
        work.set(work.get() + 1);
        TextLook {
            tone: Tone::Light,
            guard: None,
            help: 0,
        }
    };
    let mut looks = Looks::new();
    let mut surfaces = widgets()[..3].to_vec();
    let worked = |surfaces: &[Surface], looks: &mut Looks| {
        work.set(0);
        let _ = looks.of(surfaces.to_vec(), look);
        work.get()
    };
    assert_eq!(worked(&surfaces, &mut looks), 3);
    assert_eq!(worked(&surfaces, &mut looks), 0);
    // One is moved.
    surfaces[1].area.left += 40;
    assert_eq!(worked(&surfaces, &mut looks), 1);
    // One is made larger.
    surfaces[2].shows = Shows::Widget(WidgetKind::Date, WidgetSize::L);
    assert_eq!(worked(&surfaces, &mut looks), 1);
    // The wallpaper, the style or the tone changed.
    looks.forget();
    assert_eq!(worked(&surfaces, &mut looks), 3);
}

/// The dock with nothing in it but its own tiles, over one flat colour.
fn dock_over(colour: [u8; 3], style: GlassStyle) -> (Desk, Surface, TextLook) {
    let ground = wallpaper(|_, _| colour);
    let desk = desk(&ground, style, ToneChoice::Auto, "desktop");
    let dock = docks().remove(0);
    let look = desk.look(&dock);
    (desk, dock, look)
}

const WHITE_GLYPH: [u8; 3] = [255, 255, 255];
const BLACK_GLYPH: [u8; 3] = [0, 0, 0];

#[test]
fn a_white_tray_icon_on_a_light_dock_gets_the_dark_well() {
    for style in [GlassStyle::Clear, GlassStyle::Prism, GlassStyle::Frost] {
        let (desk, dock, look) = dock_over([214, 222, 232], style);
        assert_eq!(look.tone, Tone::Light, "{style:?}");
        assert_eq!(
            desk.well_for(&dock, look, WHITE_GLYPH),
            Some(Well::Dark),
            "{style:?}"
        );
        // One drawn for a light taskbar is seen as it is.
        assert_eq!(desk.well_for(&dock, look, BLACK_GLYPH), None, "{style:?}");
    }
}

#[test]
fn a_black_tray_icon_on_a_dark_dock_gets_the_light_well() {
    let (desk, dock, look) = dock_over([24, 28, 40], GlassStyle::Clear);
    assert_eq!(look.tone, Tone::Dark);
    assert_eq!(desk.well_for(&dock, look, BLACK_GLYPH), Some(Well::Light));
    assert_eq!(desk.well_for(&dock, look, WHITE_GLYPH), None);
}

/// Not light or dark alone: the glass as it is there decides.
#[test]
fn a_mid_grey_icon_on_mid_glass_gets_a_well_whatever_the_tone() {
    let (desk, dock, look) = dock_over([128, 128, 128], GlassStyle::Clear);
    let grey = [140, 140, 140];
    let well = desk.well_for(&dock, look, grey);
    assert!(well.is_some(), "tone {:?}", look.tone);
    // And the well it gets sets it off by the glyph's 3:1.
    let ground = match well {
        Some(Well::Dark) => INK_LIGHT,
        _ => INK_DARK,
    };
    assert!(contrast(flat(grey, ground), [0.0; 3]) >= GLYPH_CONTRAST);
    // The same grey over a wallpaper far from it needs none.
    let (desk, dock, look) = dock_over([8, 8, 12], GlassStyle::Clear);
    assert_eq!(desk.well_for(&dock, look, grey), None);
}

#[test]
fn the_well_is_the_neutral_with_the_most_contrast_and_always_enough() {
    assert_eq!(Well::under(WHITE_GLYPH), Well::Dark);
    assert_eq!(Well::under(BLACK_GLYPH), Well::Light);
    // Every grey has 3:1 on one of the two.
    for step in 0..=255_u8 {
        let ink = [step; 3];
        let ground = match Well::under(ink) {
            Well::Dark => INK_LIGHT,
            Well::Light => INK_DARK,
        };
        assert!(
            contrast(flat(ink, ground), [0.0; 3]) >= GLYPH_CONTRAST,
            "grey {step}"
        );
    }
}

#[test]
fn a_solid_dock_judges_the_icon_against_its_own_colour() {
    let (desk, dock, look) = dock_over([24, 28, 40], GlassStyle::Solid);
    // Solid keeps the tone Clear would have had: dark here.
    assert_eq!(
        desk.well_for(&dock, look, BLACK_GLYPH).is_some(),
        look.tone == Tone::Dark
    );
    assert_eq!(
        desk.well_for(&dock, look, WHITE_GLYPH).is_some(),
        look.tone == Tone::Light
    );
}

/// KD-192: in Hidden icons a faint icon was still faint.
#[test]
fn a_glyph_is_faint_on_a_list_of_its_own_tone() {
    assert_eq!(FaintOn::of(WHITE_GLYPH), Some(FaintOn::Light));
    assert_eq!(FaintOn::of(BLACK_GLYPH), Some(FaintOn::Dark));
    // A strong mid tone reads on both.
    assert_eq!(FaintOn::of([120, 120, 120]), None);
    // On the list the tone's own ink is the backing: it sets the glyph
    // off by 3:1 wherever the glyph is faint. And no grey is faint on
    // both tones of list, where nothing would back it.
    let mut both = Vec::new();
    for step in 0..=255_u8 {
        let ink = [step; 3];
        let backs = |ground: [u8; 4]| contrast(flat(ink, ground), [0.0; 3]) >= GLYPH_CONTRAST;
        match FaintOn::of(ink) {
            Some(FaintOn::Light) => assert!(backs(INK_LIGHT), "grey {step} on a light list"),
            Some(FaintOn::Dark) => assert!(backs(INK_DARK), "grey {step} on a dark list"),
            Some(FaintOn::Both) => both.push(step),
            None => {}
        }
    }
    assert!(both.is_empty(), "faint on both tones: {both:?}");
}

/// What the screen shows at the dock's place, by its colour at each point
/// across the dock (0 to 1).
fn screen_at_the_dock(at: impl Fn(f64) -> [u8; 3]) -> Ground {
    let width = DOCK.width().unsigned_abs();
    screen_by_pixel(|x, _| at(f64::from(x) / f64::from(width)))
}

/// The same by its pixels, from the glass's own corner.
fn screen_by_pixel(at: impl Fn(u32, u32) -> [u8; 3]) -> Ground {
    let (width, height) = (DOCK.width().unsigned_abs(), DOCK.height().unsigned_abs());
    let bgra: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let [red, green, blue] = at(x, y);
            [blue, green, red, 255]
        })
        .collect();
    let pixels = Small {
        bgra: &bgra,
        width,
        height,
    };
    Ground::seen(pixels, DOCK, 1.0)
}

const WINDOW: Under = (0x50, MONITOR);
const DARK_WINDOW: [u8; 3] = [24, 24, 28];
const LIGHT_WINDOW: [u8; 3] = [250, 250, 248];

/// KD-404, the owner's PC: Hide on Always, a light wallpaper, a dark window
/// in full size. The dock was read on the wallpaper and stood there in
/// dark ink on the dark window. Read on what the screen shows at its
/// place, it takes the ink that reads, with no more glass.
#[test]
fn a_dock_over_a_window_takes_the_ink_that_reads_there() {
    let cases = [
        ([255; 3], DARK_WINDOW, Tone::Light, Tone::Dark),
        ([0; 3], LIGHT_WINDOW, Tone::Dark, Tone::Light),
    ];
    for (wallpaper_colour, window, on_wallpaper, over_window) in cases {
        for style in [GlassStyle::Clear, GlassStyle::Prism, GlassStyle::Frost] {
            let ground = wallpaper(|_, _| wallpaper_colour);
            let desk = desk(&ground, style, ToneChoice::Auto, "desktop");
            let seen = Behind::Seen(screen_at_the_dock(|_| window), Some(WINDOW));
            for dock in docks() {
                // As it was: the wallpaper's ink, whatever lies on it.
                let plain = desk.look(&dock);
                assert_eq!(plain.tone, on_wallpaper, "{style:?}");
                // Frost here is without its picture: only its fill, which
                // the window shows through.
                let over = desk.behind_dock(&seen, DOCK, false);
                let look = desk.dock_look(&seen, &dock, false);
                assert_eq!(look, over.look(&dock), "a flat window: no more glass");
                assert_eq!(look.tone, over_window, "{style:?} {dock:?}");
                assert!(
                    faintest(&over, &dock, look) >= 1.0,
                    "{style:?} {dock:?} {look:?}"
                );
                // And the wallpaper's ink would not have read there.
                assert!(
                    faintest(&over, &dock, plain) < 1.0,
                    "{style:?} {dock:?}: the case shows nothing"
                );
            }
        }
    }
}

/// Its texts stand at its tray's end. Where a dark window and a light one
/// meet under them, no ink reads on both as it is, so the dock gets the
/// glass that does.
#[test]
fn a_dock_over_a_dark_and_a_light_window_gets_the_glass_that_reads() {
    let ground = wallpaper(|_, _| [255; 3]);
    let desk = desk(&ground, GlassStyle::Clear, ToneChoice::Auto, "desktop");
    let halves = screen_at_the_dock(|x| if x < 0.9 { DARK_WINDOW } else { LIGHT_WINDOW });
    let halves = Behind::Seen(halves, Some(WINDOW));
    let over = desk.behind_dock(&halves, DOCK, false);
    for dock in docks() {
        let look = desk.dock_look(&halves, &dock, false);
        assert!(look.guard.is_some(), "{dock:?} {look:?}");
        assert!(faintest(&over, &dock, look) >= 1.0, "{dock:?}");
    }
}

/// A tone the user chose stays over any window: only the glass changes.
#[test]
fn an_asked_tone_stays_over_a_window() {
    let ground = wallpaper(|_, _| [255; 3]);
    let desk = desk(&ground, GlassStyle::Clear, ToneChoice::Light, "desktop");
    let seen = Behind::Seen(screen_at_the_dock(|_| DARK_WINDOW), Some(WINDOW));
    let over = desk.behind_dock(&seen, DOCK, false);
    for dock in docks() {
        let look = desk.dock_look(&seen, &dock, false);
        assert_eq!(look.tone, Tone::Light);
        assert!(look.guard.is_some(), "{dock:?}");
        assert!(faintest(&over, &dock, look) >= 1.0, "{dock:?}");
    }
}

/// A window that came under the dock while it shows can't be read through
/// it: the dock gets the glass that reads over anything, as over a
/// wallpaper that can't be read.
#[test]
fn a_dock_over_a_window_it_cannot_read_reads_over_anything() {
    let ground = wallpaper(|_, _| [255; 3]);
    let desk = desk(&ground, GlassStyle::Clear, ToneChoice::Auto, "desktop");
    let over = desk.behind_dock(&Behind::Unread(WINDOW), DOCK, false);
    assert_eq!(over.ground, None);
    for dock in docks() {
        let look = desk.dock_look(&Behind::Unread(WINDOW), &dock, false);
        let tones = [over.dock_tone(DOCK)];
        assert_eq!(look, over.look_on(On::Anything, &dock, &tones));
        assert!(look.guard.is_some(), "{dock:?}");
        for colour in [DARK_WINDOW, LIGHT_WINDOW, [128; 3]] {
            let there = desk.behind_dock(
                &Behind::Seen(screen_at_the_dock(|_| colour), Some(WINDOW)),
                DOCK,
                false,
            );
            assert!(
                faintest(&there, &dock, look) >= 1.0,
                "{dock:?} over {colour:?}"
            );
        }
    }
}

/// The first start on a PC, filmed on 27 December: Windows in Light, a dark
/// blue wallpaper that took 3.4 s to read, and dark texts on it until then
/// (KD-525).
#[test]
fn a_dock_whose_wallpaper_was_never_read_reads_over_anything() {
    for (tone, style) in [Tone::Light, Tone::Dark]
        .into_iter()
        .flat_map(|tone| STYLES.map(|style| (tone, style)))
    {
        let glass = GlassSettings {
            style,
            tone: ToneChoice::Auto,
        };
        for dock in docks() {
            let look = |solid| Desk::before_a_look(glass, tone, solid, "desktop", &dock);
            // The tone thread asks for it before the dock has a place.
            let nowhere = Surface {
                area: Rect {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                },
                ..dock.clone()
            };
            let nowhere = Desk::before_a_look(glass, tone, false, "desktop", &nowhere);
            assert_eq!(nowhere, look(false), "{style:?}");
            assert_eq!(look(true).guard, None, "{style:?}");
            let look = look(false);
            assert_eq!(look.tone, tone, "{style:?}");
            if style == GlassStyle::Solid {
                assert_eq!(look.guard, None);
                continue;
            }
            for colour in [[14, 52, 160], [255; 3]] {
                let there = desk(
                    &wallpaper(|_, _| colour),
                    style,
                    ToneChoice::Auto,
                    "desktop",
                );
                let least = faintest(&there, &dock, look);
                assert!(
                    least >= 1.0,
                    "{tone:?} {style:?} over {colour:?}: {least:.2}"
                );
            }
        }
    }
}

/// On the wallpaper, and with what was read for another place, the dock is
/// read exactly as it always was.
#[test]
fn a_dock_that_windows_keep_clear_of_is_read_on_the_wallpaper() {
    let ground = wallpaper(|_, _| [255; 3]);
    let desk = desk(&ground, GlassStyle::Clear, ToneChoice::Auto, "desktop");
    assert_eq!(desk.behind_dock(&Behind::Wallpaper, DOCK, false), desk);
    for dock in docks() {
        assert_eq!(
            desk.dock_look(&Behind::Wallpaper, &dock, false),
            desk.look(&dock)
        );
    }
    let elsewhere = Rect {
        left: DOCK.left,
        top: 20,
        right: DOCK.right,
        bottom: 20 + DOCK.height(),
    };
    let seen = Behind::Seen(screen_at_the_dock(|_| DARK_WINDOW), Some(WINDOW));
    assert_eq!(desk.behind_dock(&seen, elsewhere, false), desk);
}

/// While the dock shows, Windows tells of every window that comes to the
/// front. Only another window under the dock, or none any more, changes
/// what it is read on.
#[test]
fn what_was_read_holds_until_another_window_is_under_the_dock() {
    let other: Under = (0x60, MONITOR);
    let moved: Under = (
        WINDOW.0,
        Rect {
            left: 100,
            ..MONITOR
        },
    );
    let seen = || Behind::Seen(screen_at_the_dock(|_| DARK_WINDOW), Some(WINDOW));
    let on_desktop = || Behind::Seen(screen_at_the_dock(|_| [255; 3]), None);
    // The same window, where it was: a click elsewhere, a window in front
    // that is not under the dock.
    assert_eq!(seen().after_change(Some(WINDOW)), seen());
    assert_eq!(on_desktop().after_change(None), on_desktop());
    // Another window, or the same one moved or sized.
    assert_eq!(seen().after_change(Some(other)), Behind::Unread(other));
    assert_eq!(seen().after_change(Some(moved)), Behind::Unread(moved));
    assert_eq!(
        on_desktop().after_change(Some(other)),
        Behind::Unread(other)
    );
    assert_eq!(
        Behind::Wallpaper.after_change(Some(other)),
        Behind::Unread(other)
    );
    // It stays unread while that window stays, also when the first one is
    // back: what was read of it is gone.
    assert_eq!(
        Behind::Unread(other).after_change(Some(other)),
        Behind::Unread(other)
    );
    assert_eq!(
        Behind::Unread(other).after_change(Some(WINDOW)),
        Behind::Unread(WINDOW)
    );
    // No window under it any more: the wallpaper.
    assert_eq!(seen().after_change(None), Behind::Wallpaper);
    assert_eq!(Behind::Unread(other).after_change(None), Behind::Wallpaper);
    assert_eq!(Behind::Wallpaper.after_change(None), Behind::Wallpaper);
}

/// Frost draws the still, blurred picture of the wallpaper in the dock,
/// whatever lies behind it (glass.css): a window there changes nothing of
/// what its texts stand on, so it stays read on the wallpaper. Read on the
/// window it would take light ink on its light picture (KD Tester on
/// 9243feb5). Solid shows nothing through either.
#[test]
fn frost_with_its_picture_and_solid_stay_on_the_wallpaper_over_a_window() {
    let cases = [([255; 3], DARK_WINDOW), ([0; 3], LIGHT_WINDOW)];
    for (wallpaper_colour, window) in cases {
        let ground = wallpaper(|_, _| wallpaper_colour);
        let words = Behind::Seen(words_on(window, [128; 3]), Some(WINDOW));
        for behind in [
            Behind::Seen(screen_at_the_dock(|_| window), Some(WINDOW)),
            words,
            Behind::Unread(WINDOW),
        ] {
            for (style, pictured) in [(GlassStyle::Frost, true), (GlassStyle::Solid, false)] {
                let desk = desk(&ground, style, ToneChoice::Auto, "desktop");
                assert_eq!(desk.behind_dock(&behind, DOCK, pictured), desk, "{style:?}");
                for dock in docks() {
                    assert_eq!(
                        desk.dock_look(&behind, &dock, pictured),
                        desk.look(&dock),
                        "{style:?} {dock:?}"
                    );
                }
            }
        }
    }
}

/// A new wallpaper while the dock shows (a Scene, Alt and a number with the
/// pointer on the dock): what was read of the bare desktop was the old
/// one, and held the dock in its ink until it had been away once (KD
/// Tester on 9243feb5).
#[test]
fn a_new_wallpaper_while_the_dock_shows_is_not_read_as_the_old_one() {
    let light = wallpaper(|_, _| [255; 3]);
    let dark = wallpaper(|_, _| [0; 3]);
    let on_desktop = Behind::Seen(screen_at_the_dock(|_| [255; 3]), None);
    let before = desk(&light, GlassStyle::Clear, ToneChoice::Auto, "desktop");
    let after = desk(&dark, GlassStyle::Clear, ToneChoice::Auto, "desktop");
    for dock in docks() {
        assert_eq!(
            before.dock_look(&on_desktop, &dock, false).tone,
            Tone::Light
        );
        // What was read of the bare desktop never picks the ink (KD-443).
        assert_eq!(after.dock_look(&on_desktop, &dock, false).tone, Tone::Dark);
        let now = on_desktop.clone().after_wallpaper(DOCK);
        assert_eq!(now, Behind::Wallpaper);
        assert_eq!(after.dock_look(&now, &dock, false), after.look(&dock));
        assert_eq!(after.look(&dock).tone, Tone::Dark);
    }
    // A window over all of the glass still covers it: what was read holds.
    let covered = Behind::Seen(screen_at_the_dock(|_| DARK_WINDOW), Some(WINDOW));
    assert_eq!(covered.clone().after_wallpaper(DOCK), covered);
    // One over a part of it leaves the rest to the new wallpaper, which
    // can't be read through the dock.
    let part: Under = (
        0x70,
        Rect {
            right: 900,
            ..MONITOR
        },
    );
    let partly = Behind::Seen(screen_at_the_dock(|_| DARK_WINDOW), Some(part));
    assert_eq!(partly.after_wallpaper(DOCK), Behind::Unread(part));
    assert_eq!(
        Behind::Unread(WINDOW).after_wallpaper(DOCK),
        Behind::Unread(WINDOW)
    );
    assert_eq!(Behind::Wallpaper.after_wallpaper(DOCK), Behind::Wallpaper);
}

/// KD-523: two or three icons, all of them big, leave nothing free to read
/// through. The glass for that goes again with them, though no window moved.
#[test]
fn a_dock_that_was_covered_by_its_icons_is_read_once_they_are_back() {
    let unread = Behind::Unread(WINDOW);
    assert!(unread.once_icons_are_back(3, 0));
    assert!(!unread.once_icons_are_back(3, 2), "still there");
    assert!(!unread.once_icons_are_back(0, 0), "they never were");
    let seen = Behind::Seen(screen_at_the_dock(|_| DARK_WINDOW), Some(WINDOW));
    for read in [seen, Behind::Wallpaper, Behind::Clear(WINDOW)] {
        assert!(!read.once_icons_are_back(3, 0), "it holds");
    }
}

/// A flat ground with a few lines of words on it, as a window or an icon's
/// name shows them at the dock's place: strokes two pixels wide.
fn words_on(ground: [u8; 3], ink: [u8; 3]) -> Ground {
    screen_by_pixel(move |x, y| {
        let in_a_line = (300..700).contains(&x) && (14..50).contains(&y) && y % 18 < 11;
        if in_a_line && x % 7 < 2 { ink } else { ground }
    })
}

/// The glass a look gives the dock, as a share of glass/guard; none: 0.
fn guard_of(look: TextLook) -> u8 {
    look.guard.unwrap_or(0)
}

/// KD-411 and the other half of KD-404, in the orchestrator's words: "its
/// text reads and the words behind it don't", with the glass the Island
/// has over windows. Over a flat dark window the dock's own texts read
/// without more glass, and the app's words stood sharp through Clear.
/// Where what was read behind it has words in it, it takes at least the
/// glass it has over what it can't read; a flat place takes none for that.
#[test]
fn words_behind_the_dock_get_the_glass_it_has_over_what_it_cannot_read() {
    let cases = [
        ([255; 3], DARK_WINDOW, [236, 236, 240]),
        ([255; 3], DARK_WINDOW, [150, 150, 156]),
        ([0; 3], LIGHT_WINDOW, [20, 20, 24]),
        ([0; 3], LIGHT_WINDOW, [110, 110, 116]),
    ];
    for (wallpaper_colour, window, ink) in cases {
        for style in [GlassStyle::Clear, GlassStyle::Prism, GlassStyle::Frost] {
            let ground = wallpaper(|_, _| wallpaper_colour);
            let desk = desk(&ground, style, ToneChoice::Auto, "desktop");
            let flat = Behind::Seen(screen_at_the_dock(|_| window), Some(WINDOW));
            let words = Behind::Seen(words_on(window, ink), Some(WINDOW));
            for dock in docks() {
                let over_flat = desk.dock_look(&flat, &dock, false);
                assert_eq!(over_flat.guard, None, "{style:?} {dock:?}");
                let look = desk.dock_look(&words, &dock, false);
                assert_eq!(look.tone, over_flat.tone, "{style:?} {dock:?}");
                // As much as over a window it can't read at all, in the
                // same tone: what the Island has there.
                let unread = Desk {
                    tone: look.tone,
                    glass: GlassSettings {
                        style,
                        tone: match look.tone {
                            Tone::Light => ToneChoice::Light,
                            Tone::Dark => ToneChoice::Dark,
                        },
                    },
                    ..desk.clone()
                };
                let least = guard_of(unread.dock_look(&Behind::Unread(WINDOW), &dock, false));
                assert!(least >= 55, "{least}");
                assert!(guard_of(look) >= least, "{style:?} {dock:?} {look:?}");
                let over = desk.behind_dock(&words, DOCK, false);
                assert!(faintest(&over, &dock, look) >= 1.0, "{style:?} {dock:?}");
            }
        }
    }
}

/// On the bare desktop neither the wallpaper's own detail nor the names of
/// the icons on it are something to hide: the dock over them looks as it does
/// on the wallpaper alone. The names got the glass a window's words get
/// (KD-411), and the owner's bar was a plate in every Scene (KD-443).
#[test]
fn neither_the_wallpaper_nor_the_names_on_it_get_glass() {
    // A wallpaper with fine detail all over, read finely, and the screen
    // showing just that.
    let busy = |x: u32, y: u32| {
        if (x / 3 + y / 5).is_multiple_of(4) {
            [40, 60, 90]
        } else {
            [200, 215, 230]
        }
    };
    let bgra: Vec<u8> = (0..1080)
        .flat_map(|y| (0..1920).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let [red, green, blue] = busy(x, y);
            [blue, green, red, 255]
        })
        .collect();
    let picture = Small {
        bgra: &bgra,
        width: 1920,
        height: 1080,
    };
    let placement = Placement {
        width: 1920,
        height: 1080,
        fit: Fit::Fill,
        monitor: MONITOR,
        desktop: MONITOR,
    };
    let ground = Ground::new(Some(picture), Some(picture), &placement, [0; 3], 1.0);
    let desk = desk(&ground, GlassStyle::Clear, ToneChoice::Auto, "desktop");
    let (left, top) = (DOCK.left.unsigned_abs(), DOCK.top.unsigned_abs());
    let bare = Behind::Seen(screen_by_pixel(|x, y| busy(x + left, y + top)), None);
    for dock in docks() {
        assert_eq!(
            desk.dock_look(&bare, &dock, false),
            desk.look(&dock),
            "{dock:?}"
        );
    }
    // A plain wallpaper with icons' names on it.
    let plain = wallpaper(|_, _| [70, 110, 150]);
    let desk = desk_of(&plain);
    let flat = Behind::Seen(screen_at_the_dock(|_| [70, 110, 150]), None);
    let names = Behind::Seen(words_on([70, 110, 150], [250; 3]), None);
    for dock in docks() {
        assert_eq!(desk.dock_look(&flat, &dock, false), desk.look(&dock));
        assert_eq!(desk.dock_look(&names, &dock, false), desk.look(&dock));
    }
}

fn desk_of(ground: &Ground) -> Desk {
    desk(ground, GlassStyle::Clear, ToneChoice::Auto, "desktop")
}
