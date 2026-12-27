//! On the desktop Clear is clear (KD-443, docs/clear-glass-and-wallpaper.md):
//! with no window behind it no surface in Clear or Prism ever has more glass
//! than [`DESKTOP_MOST`], whatever the wallpaper, the icons on it, the Scene
//! or the tone. The owner's bar was a nearly solid plate in most Scenes.

use super::*;
use crate::glass::desktop_look;
use crate::tone::Linear;

const CLEAR: [GlassStyle; 2] = [GlassStyle::Clear, GlassStyle::Prism];
const TONES: [ToneChoice; 4] = [
    ToneChoice::Auto,
    ToneChoice::Light,
    ToneChoice::Dark,
    ToneChoice::Windows,
];

/// Colours on a coarse grid of the whole cube.
pub(super) fn colours() -> Vec<[u8; 3]> {
    grid(&[0, 64, 128, 192, 255])
}

/// A few of them, where every colour is looked at many times over.
fn some_colours() -> Vec<[u8; 3]> {
    grid(&[0, 128, 255])
}

fn grid(steps: &[u8]) -> Vec<[u8; 3]> {
    let mut colours = Vec::new();
    for red in steps {
        for green in steps {
            colours.extend(steps.iter().map(|blue| [*red, *green, *blue]));
        }
    }
    colours
}

/// Pictures with detail: what no one tone reads on.
pub(super) fn busy() -> Vec<Ground> {
    let checks = |x: f64, y: f64| (x * 24.0).floor() + (y * 14.0).floor();
    vec![
        wallpaper(|x, _| {
            if (x * 40.0) % 2.0 < 1.0 {
                [0; 3]
            } else {
                [255; 3]
            }
        }),
        wallpaper(|_, y| {
            if (y * 60.0) % 2.0 < 1.0 {
                [20, 30, 40]
            } else {
                [230, 220, 200]
            }
        }),
        wallpaper(move |x, y| {
            if checks(x, y) % 2.0 < 1.0 {
                [250, 140, 20]
            } else {
                [10, 12, 30]
            }
        }),
        wallpaper(|x, _| if x < 0.5 { [0; 3] } else { [255; 3] }),
    ]
}

fn most(look: TextLook) -> bool {
    look.guard.is_none_or(|guard| guard <= DESKTOP_MOST)
}

/// One of each widget, in one place, and a few docks.
pub(super) fn each_widget() -> Vec<Surface> {
    let kinds = WidgetKind::ALL.into_iter();
    let all = kinds.flat_map(|kind| {
        SIZES.map(|size| Surface {
            shows: Shows::Widget(kind, size),
            area: places(size)[4],
        })
    });
    apart(all.collect())
}

pub(super) fn some_docks() -> Vec<Surface> {
    let of = |kinds: &[WidgetKind], tray| Surface {
        shows: Shows::Dock(kinds.to_vec(), tray),
        area: DOCK,
    };
    vec![
        of(&[], None),
        of(&[], Some(300)),
        of(&[WidgetKind::NowPlaying, WidgetKind::Focus], None),
        of(&WidgetKind::ALL, None),
    ]
}

/// Every look of `widgets`, the docks and the closed Island on `desk`, with
/// nothing but the desktop behind.
fn looks_of(desk: &Desk, widgets: &[Surface]) -> Vec<(String, TextLook)> {
    let each: Vec<_> = widgets.iter().map(|one| desk.look_in_each(one)).collect();
    let mut looks: Vec<_> = widgets
        .iter()
        .zip(together(&each))
        .map(|(one, look)| (format!("{:?}", one.shows), look))
        .collect();
    for dock in some_docks() {
        let look = desk.dock_look(&Behind::Wallpaper, &dock, false);
        looks.push((format!("{:?}", dock.shows), look));
    }
    let cells: Vec<_> = desk
        .ground
        .iter()
        .flat_map(|ground| {
            let area = Rect {
                left: 860,
                top: 16,
                right: 1060,
                bottom: 60,
            };
            ground.colours_in(area).unwrap_or_default()
        })
        .collect();
    let island = desktop_look(
        desk.glass,
        &cells,
        false,
        "island",
        desk.scene,
        false,
        desk.glass.tone != ToneChoice::Auto,
    );
    looks.push(("the closed Island".into(), island.look));
    looks
}

/// Clear, and with the help right behind them the texts read.
fn assert_clear(desk: &Desk, widgets: &[Surface], on: &str) {
    for (name, look) in looks_of(desk, widgets) {
        assert!(most(look), "{name} {look:?} on {on}, {:?}", desk.glass);
        // In a tone picked by hand a letter gets what Windows takes from it
        // (KD-484); on Auto there is no help before the glass is all it may be.
        let picked = desk.glass.tone != ToneChoice::Auto;
        let full = look.guard == Some(DESKTOP_MOST);
        assert!(picked || full || look.help == 0, "{name} {look:?} on {on}");
    }
    let docks = some_docks();
    for surface in widgets.iter().chain(&docks) {
        for one in desk.look_in_each(surface) {
            let look = one.look;
            // All of glass/guard's colour behind a text is the page's own.
            let what = if look.help > 0 {
                What::InFullInk
            } else {
                What::Texts
            };
            let glass = f64::from(
                look.guard
                    .unwrap_or_else(|| above(fill_of(desk.glass.style.fills(), look.tone))),
            );
            let behind = glass + (100.0 - glass) * f64::from(look.help) / 100.0;
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let fill = match look {
                TextLook {
                    guard: None,
                    help: 0,
                    ..
                } => fill_of(desk.glass.style.fills(), look.tone),
                _ => guard_at(look.tone, behind.ceil() as u8),
            };
            let reads = desk.with_reads(surface, |reads| reads(fill, look.tone, what));
            assert!(
                reads || look.help == 100,
                "{:?} {look:?} on {on}, {:?}",
                surface.shows,
                desk.glass
            );
        }
    }
}

/// Where its texts read as they are a surface has no help: Auto over a
/// plain picture, dark or light.
#[test]
fn a_text_that_reads_gets_no_help() {
    let widgets = each_widget();
    for colour in [[16, 20, 24], [240, 236, 228]] {
        let ground = wallpaper(|_, _| colour);
        let desk = desk(&ground, GlassStyle::Clear, ToneChoice::Auto, "desktop");
        for (name, look) in looks_of(&desk, &widgets) {
            assert_eq!(look.help, 0, "{name} {look:?} on {colour:?}");
        }
    }
}

/// Light over a dark picture, Dark over a light one: a little glass, and
/// the rest right behind the letters.
#[test]
fn a_tone_against_the_picture_gets_help_at_its_texts() {
    let widgets = each_widget();
    for (tone, colour) in [
        (ToneChoice::Light, [16, 20, 24]),
        (ToneChoice::Dark, [240, 236, 228]),
    ] {
        let ground = wallpaper(|_, _| colour);
        let desk = desk(&ground, GlassStyle::Clear, tone, "desktop");
        for (name, look) in looks_of(&desk, &widgets) {
            // A sticky note's texts are on its own paper.
            if name.contains("StickyNote") {
                continue;
            }
            assert_eq!(look.guard, Some(DESKTOP_MOST), "{name} on {colour:?}");
            // A calculator's texts are all on keys of their own.
            assert!(
                (1..=60).contains(&look.help),
                "{name} {look:?} on {colour:?}"
            );
        }
    }
}

/// Over one colour a widget's place says nothing, so each colour has an
/// eighth of the widgets, by turns.
#[test]
fn over_any_colour_nothing_on_the_desktop_is_a_plate() {
    let widgets = each_widget();
    for (nth, colour) in colours().into_iter().enumerate() {
        let ground = wallpaper(|_, _| colour);
        let some: Vec<_> = widgets.iter().skip(nth % 8).step_by(8).cloned().collect();
        for style in CLEAR {
            for tone in TONES {
                let desk = desk(&ground, style, tone, "desktop");
                assert_clear(&desk, &some, &format!("{colour:?}"));
            }
        }
    }
}

#[test]
fn over_a_busy_picture_in_any_scene_nothing_is_a_plate() {
    let widgets = each_widget();
    for (nth, ground) in busy().iter().enumerate() {
        for scene in SCENES {
            for tone in TONES {
                let desk = desk(ground, GlassStyle::Clear, tone, scene);
                assert_clear(&desk, &widgets, &nth.to_string());
            }
        }
    }
}

#[test]
fn a_wallpaper_that_cannot_be_read_is_no_plate_either() {
    let ground = wallpaper(|_, _| [128; 3]);
    for style in CLEAR {
        for tone in TONES {
            let unread = Desk {
                ground: None,
                ..desk(&ground, style, tone, "desktop")
            };
            assert_clear(&unread, &each_widget(), "nothing read");
        }
    }
}

/// The names of the desktop's icons pick no tone and thicken nothing: the
/// dock looks as it does on the wallpaper alone.
#[test]
fn the_icons_on_the_desktop_change_nothing() {
    for colour in some_colours() {
        let ground = wallpaper(|_, _| colour);
        for style in CLEAR {
            for tone in TONES {
                let desk = desk(&ground, style, tone, "desktop");
                for dock in some_docks() {
                    let plain = desk.look(&dock);
                    for ink in [[255; 3], [0; 3]] {
                        let names = Behind::Seen(words_on(colour, ink), None);
                        assert_eq!(desk.dock_look(&names, &dock, false), plain, "{colour:?}");
                    }
                }
            }
        }
    }
}

/// As little as it takes, not the least of glass/guard: what the owner's
/// wallpapers need lies between the two.
#[test]
fn the_glass_grows_in_small_steps() {
    let mut between = 0;
    for colour in colours() {
        let ground = wallpaper(|_, _| colour);
        let desk = desk(&ground, GlassStyle::Clear, ToneChoice::Auto, "desktop");
        let look = desk.look(&some_docks()[1]);
        between += u32::from(look.guard.is_some_and(|guard| guard < DESKTOP_MOST));
    }
    assert!(between > 0);
}

/// A mark in the accent never asks for more glass on the desktop.
#[test]
fn a_faint_mark_thickens_nothing() {
    for colour in some_colours() {
        let ground = wallpaper(|_, _| colour);
        let desk = desk(&ground, GlassStyle::Clear, ToneChoice::Auto, "chill");
        for widget in each_widget() {
            for one in desk.look_in_each(&widget) {
                assert_eq!(one.look.guard, one.texts.map(|need| need.min(DESKTOP_MOST)));
            }
        }
    }
}

/// Over a window the glass that reads over anything stays (KD-404).
#[test]
fn over_a_window_the_glass_that_reads_stays() {
    let ground = wallpaper(|_, _| [255; 3]);
    let desk = desk(&ground, GlassStyle::Clear, ToneChoice::Auto, "desktop");
    for dock in some_docks() {
        for behind in [
            Behind::Seen(words_on(DARK_WINDOW, [236, 236, 240]), Some(WINDOW)),
            Behind::Unread(WINDOW),
        ] {
            let look = desk.dock_look(&behind, &dock, false);
            assert!(look.guard.is_some_and(|guard| guard >= 55), "{look:?}");
        }
        // And as soon as it is gone, clear again.
        let gone = Behind::Unread(WINDOW).after_change(None);
        assert!(most(desk.dock_look(&gone, &dock, false)));
    }
}

#[test]
fn a_closed_island_reads_as_little_glass_as_it_takes() {
    let glass = GlassSettings {
        style: GlassStyle::Clear,
        tone: ToneChoice::Auto,
    };
    let beige = [Linear::from_rgb([226, 212, 190])];
    let look = desktop_look(
        glass,
        &beige,
        false,
        "island",
        "desktop",
        false,
        glass.tone != ToneChoice::Auto,
    );
    assert_eq!(look.look.tone, Tone::Light);
    assert!(most(look.look), "{:?}", look.look);
}

/// The lines of a widget that read on its glass alone get nothing right
/// behind them (KD-484): each of those does read there, and each that is not
/// named has one that doesn't in the same place.
#[test]
fn a_line_that_reads_on_the_glass_alone_is_left_alone() {
    let (light, dark) = ([0xdc, 0xe4, 0xe6], [0x1b, 0x23, 0x38]);
    let area = Rect {
        left: 600,
        top: 400,
        right: 944,
        bottom: 564,
    };
    let surface = Surface {
        shows: Shows::Widget(WidgetKind::Weather, WidgetSize::M),
        area,
    };
    let on = |ground: &Ground, tone| {
        let desk = desk(ground, GlassStyle::Clear, tone, "desktop");
        let look = desk.look(&surface);
        (look, desk.read_alone(&surface, look))
    };
    // Light picked over a dark wallpaper: none of them reads.
    let (look, alone) = on(&wallpaper(|_, _| dark), ToneChoice::Light);
    assert!(look.help > 0 && alone.is_empty(), "{look:?} {alone:?}");
    // A bright strip behind its upper lines: the lower ones need nothing.
    let half = wallpaper(|_, y| if y < 0.42 { light } else { dark });
    let (look, alone) = on(&half, ToneChoice::Dark);
    assert!(look.help > 0 && !alone.is_empty(), "{look:?}");
    let edge = area.top + 50;
    assert!(alone.iter().all(|line| line.bottom > edge), "{alone:?}");
    let lines = surface.lines(1.0);
    let low = lines.iter().filter(|(_, line)| line.top > edge + 40);
    assert!(low.clone().count() > 0);
    for (_, line) in low {
        assert!(alone.contains(line), "{line:?} in {alone:?}");
    }
    // Nobody knows what is behind it, so none is known to read.
    let blind = Desk {
        ground: None,
        ..desk(&half, GlassStyle::Clear, ToneChoice::Dark, "desktop")
    };
    let look = blind.look(&surface);
    assert!(blind.read_alone(&surface, look).is_empty());
}

/// As much as is asked for has to fit in what is drawn: the page puts 1.18
/// times the help there, since a soft patch is thinner at its rim (KD-484,
/// `src/styles/legible.css`).
#[test]
fn the_page_can_draw_all_the_help_there_is() {
    for colour in colours() {
        let ground = wallpaper(move |_, _| colour);
        for tone in TONES {
            let desk = desk(&ground, GlassStyle::Clear, tone, "desktop");
            for kind in [WidgetKind::Weather, WidgetKind::NextEvent] {
                let look = desk.look(&Surface {
                    shows: Shows::Widget(kind, WidgetSize::M),
                    area: places(WidgetSize::M)[1],
                });
                let drawn = f64::from(look.help) * 1.18 + 1.0;
                assert!(drawn <= 100.0, "{tone:?} on {colour:?}: {look:?}");
            }
        }
    }
}

/// The least contrast one of `texts` has on `grey` as Windows draws it at
/// [`DRAWN`], under `look`.
fn as_drawn(texts: &[Text], look: TextLook, style: GlassStyle, grey: u8) -> f64 {
    let own = look.guard.map_or_else(
        || fill_of(style.fills(), look.tone),
        |guard| guard_at(look.tone, guard),
    );
    let glass = over(own, [f64::from(grey); 3]);
    let help = f64::from(look.help) / 100.0;
    let guard = patch::full(look.tone);
    let behind = [0, 1, 2].map(|at| glass[at] + (guard[at] - glass[at]) * help);
    // Read from Windows' screen: what is left of a thin letter's contrast.
    let left = |text: &Text| match (look.tone, style) {
        (Tone::Dark, _) => 0.82,
        // They keep their own ink there: 'of 25 min' had 4.3 (KD-582). One in a
        // colour wasn't measured, and may not ask for a solid plate.
        (Tone::Light, GlassStyle::Frost) if !text.in_colour(look.tone) => 0.72,
        (Tone::Light, _) => 0.79,
    };
    texts
        .iter()
        .map(|text| (text, text.in_tone(look.tone)))
        .filter(|(text, pair)| !text.mark && !pair.has_ground())
        // One on three wells has 5.4 at the most: 4.43 as it is drawn.
        .filter(|(text, pair)| {
            let left = left(text);
            look.help > 0 || contrast(*pair, guard) * left > TEXT_CONTRAST + 0.03 || {
                assert!(contrast(*pair, guard) * left > 4.4, "{pair:?}");
                false
            }
        })
        .map(|(text, pair)| {
            let pair = if look.help > 0 {
                pair.in_full_ink(look.tone)
            } else {
                pair
            };
            contrast(pair, behind) * left(text)
        })
        .fold(f64::INFINITY, f64::min)
}

/// In a tone picked by hand every text of a widget has 4.5 as Windows draws
/// it, on every grey there is, with help and without (KD-484).
#[test]
fn a_picked_tone_reads_as_windows_draws_it_on_every_grey() {
    let widgets = each_widget();
    let mut helped = [0_u32; 2];
    for value in 0..=255 {
        let mut ground = wallpaper(|_, _| [value; 3]);
        ground.scale = DRAWN;
        for style in [GlassStyle::Clear, GlassStyle::Prism, GlassStyle::Frost] {
            for choice in [ToneChoice::Light, ToneChoice::Dark] {
                let desk = desk(&ground, style, choice, "desktop");
                for surface in &widgets {
                    let look = desk.look(surface);
                    helped[usize::from(look.help > 0)] += 1;
                    let texts = surface.shows.texts("desktop");
                    let least = as_drawn(&texts, look, style, value);
                    assert!(
                        least >= TEXT_CONTRAST - 0.02,
                        "{:?} {look:?} on {value}: {least:.2}",
                        surface.shows
                    );
                }
            }
        }
    }
    assert!(helped.iter().all(|times| *times > 1000), "{helped:?}");
}

/// The same of the Island over the bare desktop, closed and open.
#[test]
fn a_picked_tone_reads_in_the_island_on_every_grey() {
    let texts = in_scene("desktop", of_popup("island"));
    let mut helped = [0_u32; 2];
    for value in 0..=255 {
        for style in [GlassStyle::Clear, GlassStyle::Prism, GlassStyle::Frost] {
            for tone in [ToneChoice::Light, ToneChoice::Dark] {
                for open in [false, true] {
                    let cells = [Linear::from_rgb([value; 3])];
                    let glass = GlassSettings { style, tone };
                    let look =
                        desktop_look(glass, &cells, false, "island", "desktop", open, true).look;
                    helped[usize::from(look.help > 0)] += 1;
                    let least = as_drawn(&texts, look, style, value);
                    let case = format!("open {open} {look:?} on {value}: {least:.2}");
                    assert!(least >= TEXT_CONTRAST - 0.02, "{case}");
                }
            }
        }
    }
    assert!(helped.iter().all(|times| *times > 100), "{helped:?}");
}

/// The glass in Frost with Light picked on each of `greys`, the same ones in a
/// row counted.
fn in_frost(greys: &[Ground], kind: WidgetKind, size: WidgetSize, scene: &'static str) -> String {
    let glass: Vec<u8> = greys
        .iter()
        .map(|ground| {
            let look = desk(ground, GlassStyle::Frost, ToneChoice::Light, scene).look(&Surface {
                shows: Shows::Widget(kind, size),
                area: places(size)[1],
            });
            assert_eq!(look.help, 0, "{kind:?} in {scene}");
            look.guard.unwrap_or(0)
        })
        .collect();
    let runs = glass.chunk_by(|one, next| one == next);
    let runs = runs.map(|run| format!("{}x{}", run[0], run.len()));
    runs.collect::<Vec<_>>().join(" ")
}

/// A red word, or the clock's date in the accent, takes the most glass of all
/// in Frost: these had this much before the plain words asked for more, and
/// have it still, in every Scene (KD-582).
#[test]
fn a_word_in_a_colour_takes_no_more_glass_in_frost() {
    const CALENDAR: &str = "90x1 89x16 88x21 87x12 86x15 85x9 84x12 83x7 82x10 81x6 80x8 79x7 78x4 \
        77x6 76x4 75x5 74x3 73x4 72x3 71x4 70x3 69x2 68x3 67x2 66x3 65x2 \
        64x2 63x2 62x2 61x2 60x2 59x2 58x1 57x2 56x1 55x1 54x1 53x2 52x1 \
        51x1 50x1 49x1 48x1 47x1 46x1 45x1 44x1 43x1 42x1 40x1 39x1 0x51";
    let clocks = [
        (
            "focus",
            "79x11 78x8 77x11 76x7 75x10 74x6 73x8 72x5 71x7 70x7 69x4 68x6 67x4 \
            66x5 65x3 64x5 63x2 62x17 57x3 56x2 55x3 54x2 53x3 52x1 51x3 50x2 \
            49x2 48x2 47x2 46x2 45x1 44x2 43x2 42x1 41x2 40x1 39x2 0x92",
        ),
        (
            "game",
            "83x5 82x15 81x9 80x12 79x11 78x7 77x9 76x6 75x8 74x5 73x7 72x4 71x6 \
            70x6 69x3 68x5 67x3 66x4 65x3 64x4 63x3 62x5 60x3 59x3 58x2 57x3 \
            56x2 55x2 54x2 53x2 52x2 51x2 50x2 49x1 48x2 47x1 46x2 45x1 44x1 \
            43x1 42x2 41x1 40x1 39x1 0x77",
        ),
        (
            "stream",
            "79x4 78x8 77x11 76x7 75x10 74x6 73x9 72x5 71x8 70x7 69x4 68x6 67x4 \
            66x5 65x4 64x5 63x3 62x18 57x2 56x2 55x4 54x2 53x2 52x2 51x3 50x2 \
            49x2 48x2 47x2 46x2 45x2 44x2 43x1 42x2 41x1 40x2 39x1 0x94",
        ),
        (
            "chill",
            "78x7 77x12 76x7 75x10 74x6 73x9 72x5 71x8 70x7 69x4 68x6 67x4 66x5 \
            65x4 64x5 63x3 62x20 57x1 56x2 55x3 54x2 53x3 52x2 51x3 50x3 49x1 \
            48x3 47x1 46x2 45x2 44x2 43x1 42x2 41x1 40x2 39x1 0x97",
        ),
        (
            "night",
            "79x2 78x9 77x11 76x7 75x10 74x6 73x9 72x5 71x8 70x7 69x4 68x6 67x4 \
            66x5 65x4 64x5 63x3 62x19 57x1 56x2 55x4 54x2 53x2 52x2 51x3 50x2 \
            49x2 48x2 47x2 46x2 45x2 44x2 43x1 42x2 41x1 40x2 39x1 0x95",
        ),
        (
            "code",
            "79x8 78x8 77x11 76x7 75x10 74x6 73x8 72x6 71x7 70x7 69x4 68x6 67x4 \
            66x5 65x3 64x5 63x3 62x17 57x4 56x2 55x3 54x2 53x3 52x1 51x3 50x2 \
            49x2 48x2 47x1 46x3 45x1 44x2 43x1 42x2 41x1 40x2 39x1 0x93",
        ),
        (
            "create",
            "79x8 78x8 77x11 76x7 75x10 74x6 73x8 72x6 71x7 70x7 69x4 68x6 67x4 \
            66x5 65x3 64x5 63x3 62x17 57x4 56x2 55x3 54x2 53x3 52x1 51x3 50x2 \
            49x2 48x2 47x2 46x2 45x1 44x2 43x2 42x1 41x2 40x1 39x2 0x92",
        ),
        (
            "desktop",
            "80x3 79x13 78x8 77x11 76x6 75x10 74x5 73x9 72x5 71x7 70x6 69x4 68x6 \
            67x4 66x5 65x3 64x5 63x2 62x16 58x1 57x3 56x2 55x3 54x2 53x3 52x1 \
            51x3 50x2 49x2 48x2 47x1 46x3 45x1 44x2 43x1 42x2 41x1 40x2 39x1 \
            0x90",
        ),
    ];
    let greys: Vec<Ground> = (0..=255)
        .map(|value| Ground {
            scale: DRAWN,
            ..wallpaper(|_, _| [value; 3])
        })
        .collect();
    assert_eq!(clocks.map(|(scene, _)| scene), SCENES);
    for (scene, clock) in clocks {
        for (kind, size, had) in [
            (WidgetKind::NextEvent, WidgetSize::M, CALENDAR),
            (WidgetKind::Month, WidgetSize::L, CALENDAR),
            (WidgetKind::Clock, WidgetSize::S, clock),
        ] {
            let has = in_frost(&greys, kind, size, scene);
            assert_eq!(has, had, "{kind:?} in {scene}");
        }
    }
}
