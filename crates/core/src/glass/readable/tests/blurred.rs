//! The dock over a window with Windows' blur behind its glass (KD-661).

use super::*;
use crate::glass::readable::blurred::Fill;
use crate::glass::readable::patch::ink_on;

/// Search, the arrow, the language, Wi-Fi, the battery, the sound, the clock
/// and the bell, as on the owner's dock, and Start before them.
fn texts() -> Vec<(Rect, PatchKind)> {
    [
        (60, 100, PatchKind::Start),
        (122, 164, PatchKind::Sign),
        (1380, 1420, PatchKind::Sign),
        (1435, 1485, PatchKind::Own),
        (1500, 1540, PatchKind::Sign),
        (1560, 1600, PatchKind::Sign),
        (1620, 1660, PatchKind::Sign),
        (1680, 1778, PatchKind::Own),
        (1800, 1842, PatchKind::Sign),
    ]
    .into_iter()
    .map(|(left, right, kind)| {
        let text = Rect {
            left,
            top: DOCK.top + 11,
            right,
            bottom: DOCK.bottom - 11,
        };
        (text, kind)
    })
    .collect()
}

/// A window at the dock's place, by its colour at each pixel.
fn window(colour: impl Fn(i32, i32) -> [u8; 3]) -> Behind {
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
    Behind::Seen(Ground::seen(small, DOCK, 1.0), Some((0x50, MONITOR)))
}

/// Words on `paper`: one pixel in seven of `ink`.
fn page(paper: [u8; 3], ink: [u8; 3]) -> Behind {
    window(|x, y| if y % 20 < 10 && x % 7 < 2 { ink } else { paper })
}

/// The owner's picture of 29 December, 21:41: a dark list at both ends, and
/// between them a chart that is light above and black below.
fn owners() -> Behind {
    window(|x, y| {
        let light = (480..1190).contains(&x) && y < 53;
        let word = x % 9 < 2 && (20..32).contains(&y);
        match (light, word) {
            (true, _) => [209, 212, 220],
            (_, true) => [230; 3],
            _ => [10; 3],
        }
    })
}

fn dock() -> Surface {
    Surface {
        shows: Shows::Dock(Vec::new(), Some(520)),
        area: DOCK,
    }
}

const TONES: [ToneChoice; 3] = [ToneChoice::Auto, ToneChoice::Light, ToneChoice::Dark];

fn looked(behind: &Behind, style: GlassStyle, tone: ToneChoice) -> Option<TextLook> {
    let desk = desk(&wallpaper(|_, _| [200, 210, 220]), style, tone, "desktop");
    desk.dock_look_blurred(behind, &dock(), (false, 1.0), &texts())
}

fn windows() -> Vec<(&'static str, Behind)> {
    let mut all = vec![
        ("the owner's", owners()),
        ("a white page", page([255; 3], [20; 3])),
        ("a dark page", page([18; 3], [230; 3])),
        ("white", window(|_, _| [255; 3])),
        ("black", window(|_, _| [0; 3])),
        ("grey", window(|_, _| [128; 3])),
        (
            "light above, dark below",
            window(|_, y| if y < 38 { [250; 3] } else { [5; 3] }),
        ),
        (
            "dark left, light right",
            window(|x, _| if x < 1590 { [5; 3] } else { [250; 3] }),
        ),
        (
            "light left, dark right",
            window(|x, _| if x < 1590 { [250; 3] } else { [5; 3] }),
        ),
        (
            "blinds",
            window(|x, _| if x % 80 < 40 { [250; 3] } else { [5; 3] }),
        ),
    ];
    for red in [0, 90, 180, 255] {
        for green in [0, 90, 180, 255] {
            for blue in [0, 90, 180, 255] {
                all.push(("one colour", window(move |_, _| [red, green, blue])));
            }
        }
    }
    all
}

/// The owner, 29 December: "its more closer to solid than glass". It was 70%
/// in Light and 67% in Dark.
#[test]
fn whatever_the_window_the_glass_stays_glass() {
    for (name, behind) in windows() {
        for style in [GlassStyle::Clear, GlassStyle::Prism] {
            for tone in TONES {
                let look = looked(&behind, style, tone);
                assert!(look.is_some(), "{name} {style:?} {tone:?}");
                let Some(look) = look else { continue };
                let fill = Fill::of(look.tone);
                let guard = look.guard.unwrap_or(100);
                assert!(
                    (fill.least..=fill.most).contains(&guard) && look.help == 0,
                    "{name} {style:?} {tone:?}: {look:?}"
                );
            }
        }
    }
}

/// Every text and sign has its contrast on the glass, or on its tile, over
/// each colour the blur leaves behind it.
#[test]
fn every_text_reads_there() {
    for (name, behind) in windows() {
        for tone in TONES {
            let desk = desk(
                &wallpaper(|_, _| [200, 210, 220]),
                GlassStyle::Clear,
                tone,
                "desktop",
            );
            let look = desk.dock_look_blurred(&behind, &dock(), (false, 1.0), &texts());
            assert!(look.is_some(), "{name} {tone:?}");
            let Some(look) = look else { continue };
            let tiles =
                desk.dock_tiles_blurred(&behind, None, &dock(), look, (false, 1.0), &texts());
            let Behind::Seen(ground, _) = &behind else {
                continue;
            };
            for ((text, kind), tile) in texts().into_iter().zip(tiles) {
                let needs = match kind {
                    PatchKind::Start => continue,
                    PatchKind::Sign => GLYPH_CONTRAST,
                    PatchKind::Own | PatchKind::Widget => TEXT_CONTRAST,
                };
                let bar = guard_at(look.tone, look.guard.unwrap_or(0));
                for seen in ground.blurred_behind(text, false, 1.0) {
                    let mut on = over(bar, seen.map(f64::from));
                    if let Some(denser) = tile.and_then(|tile| tile.tile) {
                        on = over(fill_of(desk.glass.style.fills(), look.tone), on);
                        on = over(guard_at(look.tone, denser), on);
                    }
                    let has = ink_on(look.tone, on);
                    assert!(
                        has >= needs,
                        "{name} {tone:?} {look:?} {kind:?}: {has:.2} of {needs}"
                    );
                }
            }
        }
    }
}

#[test]
fn on_auto_the_texts_pick_the_tone_and_not_the_icons() {
    let auto = |behind: &Behind| looked(behind, GlassStyle::Clear, ToneChoice::Auto);
    let thin = |tone| {
        Some(TextLook {
            tone,
            guard: Some(Fill::of(tone).least),
            help: 0,
        })
    };
    // His texts stand on black there, but for the arrow at the chart's end,
    // whatever is in the middle.
    let his = auto(&owners());
    assert!(
        his.is_some_and(|look| look.tone == Tone::Dark && look.guard < Some(40)),
        "{his:?}"
    );
    assert_eq!(auto(&page([18; 3], [230; 3])), thin(Tone::Dark));
    assert_eq!(auto(&page([255; 3], [20; 3])), thin(Tone::Light));
    // One the user picked stays.
    let light = looked(&owners(), GlassStyle::Clear, ToneChoice::Light);
    assert_eq!(light.map(|look| look.tone), Some(Tone::Light));
}

#[test]
fn without_a_window_or_a_glass_to_see_through_it_says_nothing() {
    let ground = |behind: Behind| match behind {
        Behind::Seen(ground, _) => ground,
        _ => wallpaper(|_, _| [0; 3]),
    };
    let bare = Behind::Seen(ground(owners()), None);
    for behind in [bare, Behind::Wallpaper, Behind::Unread((0x50, MONITOR))] {
        assert_eq!(looked(&behind, GlassStyle::Clear, ToneChoice::Auto), None);
    }
    for style in [GlassStyle::Frost, GlassStyle::Solid] {
        assert_eq!(looked(&owners(), style, ToneChoice::Auto), None);
    }
}

#[test]
fn a_black_blur_is_told_from_a_dark_window() {
    let ground = |behind: Behind| match behind {
        Behind::Seen(ground, _) => ground,
        _ => wallpaper(|_, _| [0; 3]),
    };
    let nothing = ground(window(|_, _| [2; 3]));
    let black = |was: Behind| crate::glass::blur::black_behind(&ground(was), &nothing, DOCK);
    assert!(black(page([255; 3], [20; 3])));
    assert!(black(owners()));
    // A dark window looks like that with a real blur too.
    assert!(!black(page([18; 3], [120; 3])));
    // What was light still shows, or something else has come there.
    let real = ground(owners());
    assert!(!crate::glass::blur::black_behind(
        &ground(owners()),
        &real,
        DOCK
    ));
}
