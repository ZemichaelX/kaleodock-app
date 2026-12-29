//! The popups' own texts, over what of the screen is behind them.

use super::*;

const POPUPS: [&str; 8] = [
    "menu",
    "panel",
    "previews",
    "switcher",
    "tooltip",
    "dragged icon",
    "settings",
    "license",
];
const TONES: [ToneChoice; 3] = [ToneChoice::Auto, ToneChoice::Light, ToneChoice::Dark];

fn grey(value: u8) -> Linear {
    Linear::from_rgb([value; 3])
}

/// The least contrast a text of `popup` has on `fill`, over any of `cells`.
fn faintest(popup: &str, tone: Tone, fill: [u8; 4], cells: &[[u8; 3]]) -> f64 {
    let texts = popup_texts("desktop", popup);
    let each = cells
        .iter()
        .map(|cell| least_contrast(fill, tone, *cell, &texts));
    each.fold(f64::INFINITY, f64::min)
}

/// What the page draws a popup with `look` on.
fn drawn(style: GlassStyle, look: TextLook) -> [u8; 4] {
    look.guard.map_or_else(
        || fill_of(style.fills(), look.tone),
        |percent| guard_at(look.tone, percent),
    )
}

#[test]
fn small_text_reads_on_mid_grey() {
    // Bare Clear has a menu's hints at 4.1 there, and a panel's at 2.5.
    for popup in POPUPS {
        for value in 90..=170 {
            let cells = [grey(value)];
            for choice in TONES {
                let glass = GlassSettings {
                    style: GlassStyle::Clear,
                    tone: choice,
                };
                let look = popup_look(glass, &cells, false, popup, "desktop").look;
                let least = faintest(
                    popup,
                    look.tone,
                    drawn(GlassStyle::Clear, look),
                    &[[value; 3]],
                );
                assert!(least >= TEXT_CONTRAST, "{popup} {value} {look:?}: {least}");
            }
        }
    }
}

#[test]
fn every_text_reads_in_every_style_and_tone_over_any_two_greys() {
    for style in [GlassStyle::Clear, GlassStyle::Prism, GlassStyle::Frost] {
        for tone in TONES {
            let glass = GlassSettings { style, tone };
            for one in (0..=255).step_by(17) {
                for two in (one..=255).step_by(17) {
                    for popup in POPUPS {
                        let look =
                            popup_look(glass, &[grey(one), grey(two)], false, popup, "desktop");
                        let PopupLook { look, worst } = look;
                        let cells = [[one; 3], [two; 3]];
                        let fill = drawn(style, look);
                        let least = faintest(popup, look.tone, fill, &cells);
                        assert!((least - worst).abs() < 0.001, "{least} and {worst}");
                        assert!(
                            least >= TEXT_CONTRAST,
                            "{popup} {glass:?} over {one} and {two}, {look:?}: {least}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_popup_keeps_its_bare_glass_where_all_of_it_reads() {
    for value in [0, 20, 235, 255] {
        let cells = [grey(value)];
        for popup in ["menu", "previews", "tooltip"] {
            let glass = GlassSettings::default();
            let look = popup_look(glass, &cells, false, popup, "desktop").look;
            let tone = Tone::from_dark(value < 128);
            assert_eq!(
                look,
                TextLook {
                    tone,
                    guard: None,
                    help: 0
                },
                "{popup} on {value}"
            );
        }
    }
}

#[test]
fn a_popup_that_could_not_read_the_screen_is_guarded_in_the_windows_tone() {
    for apps_dark in [false, true] {
        let look = popup_look(GlassSettings::default(), &[], apps_dark, "menu", "desktop").look;
        assert_eq!(look.tone, Tone::from_dark(apps_dark));
        assert!(look.guard >= Some(least_guard(look.tone)), "{look:?}");
    }
}

/// A menu, the previews, a tooltip, a dragged icon and a panel open from the
/// dock: one desk, one tone (KD-448).
#[test]
fn what_opens_from_the_dock_has_the_docks_tone_and_reads() {
    const FROM_THE_DOCK: [&str; 5] = ["menu", "panel", "previews", "tooltip", "dragged icon"];
    for style in [GlassStyle::Clear, GlassStyle::Prism, GlassStyle::Frost] {
        let auto = GlassSettings {
            style,
            tone: ToneChoice::Auto,
        };
        for dock in [Tone::Light, Tone::Dark] {
            for one in (0..=255).step_by(15) {
                for two in (one..=255).step_by(15) {
                    for popup in FROM_THE_DOCK {
                        let cells = [grey(one), grey(two)];
                        let glass = auto.opened_from(dock);
                        let PopupLook { look, worst } =
                            popup_look(glass, &cells, !dock.is_dark(), popup, "desktop");
                        assert_eq!(look.tone, dock, "{popup} {style:?} {one} {two}");
                        assert!(
                            worst >= TEXT_CONTRAST,
                            "{popup} {one} {two} {look:?}: {worst}"
                        );
                    }
                }
            }
        }
    }
}

/// Alt+Tab's look in Auto on a desk with the tone `desk`.
fn alt_tab(desk: Tone, cells: &[Linear]) -> PopupLook {
    on_a_desk("switcher", desk, cells)
}

/// The look in Auto of what has the desk's tone, on a desk with `desk`'s.
fn on_a_desk(name: &str, desk: Tone, cells: &[Linear]) -> PopupLook {
    let auto = GlassSettings::default();
    assert_eq!(auto.tone, ToneChoice::Auto);
    let glass = auto.opened_from(desk);
    popup_look(glass, cells, !desk.is_dark(), name, "desktop")
}

/// Kaleo's own moon: a night sky with a bright rim through it. By what is
/// behind it alone the card came Light, with the dock, the Island and the
/// widgets Dark round it (KD-568).
#[test]
fn alt_tab_over_a_dark_picture_with_a_bright_rim_is_dark_as_the_desk_is() {
    let moon: Vec<Linear> = std::iter::repeat_n([9, 18, 42], 19)
        .chain([[255, 214, 140]])
        .map(Linear::from_rgb)
        .collect();
    // The picture is one that turns a card with a tone of its own, or the
    // rest says nothing.
    let own = popup_look(GlassSettings::default(), &moon, true, "switcher", "desktop");
    assert_eq!(own.look.tone, Tone::Light, "{own:?}");
    let PopupLook { look, worst } = alt_tab(Tone::Dark, &moon);
    assert_eq!(look.tone, Tone::Dark, "{look:?}");
    assert!(worst >= TEXT_CONTRAST, "{look:?}: {worst}");
}

/// A window behind it doesn't turn it either: more glass, as much as its
/// texts take.
#[test]
fn alt_tab_over_a_window_of_the_other_tone_keeps_the_desks_and_reads() {
    for (desk, window) in [(Tone::Light, 24), (Tone::Dark, 250)] {
        let PopupLook { look, worst } = alt_tab(desk, &[grey(window)]);
        assert_eq!(look.tone, desk, "{look:?}");
        assert!(look.guard.is_some(), "{look:?}");
        assert!(worst >= TEXT_CONTRAST, "{look:?}: {worst}");
    }
}

/// Over a plain wallpaper it looks as it does with a tone of its own. Only
/// on a mid grey the two may pick another tone, and there it has the least
/// glass/guard there is.
#[test]
fn alt_tab_over_a_plain_wallpaper_has_no_more_glass_than_by_itself() {
    let auto = GlassSettings::default();
    for value in 0..=255 {
        for apps_dark in [false, true] {
            let cells = [grey(value)];
            let desk = crate::tone::pick(Some(cells[0]), apps_dark).0;
            let look = |glass| popup_look(glass, &cells, apps_dark, "switcher", "desktop").look;
            let (own, of_the_desk) = (look(auto), look(auto.opened_from(desk)));
            if own.tone == desk {
                assert_eq!(of_the_desk, own, "{value} {apps_dark}");
            } else {
                assert!((115..=136).contains(&value), "{value} {apps_dark}");
                assert_eq!(of_the_desk.guard, Some(least_guard(desk)), "{value}");
            }
        }
    }
}

/// Dark pictures with something bright at a toast's place, as Kaleo's own
/// have: lime discs, a violet nebula, red strokes, a sleeping town, a moonlit
/// sea. By what is
/// behind it alone the toast came Light over each, on a Dark desk (KD-569).
/// It has the desk's tone, and reads.
#[test]
fn a_toast_over_a_dark_picture_with_bright_spots_is_dark_as_the_desk_is() {
    for (ground, spot) in [
        ([14, 20, 10], [199, 240, 70]),
        ([24, 14, 52], [214, 190, 255]),
        ([22, 8, 10], [255, 150, 130]),
        ([10, 14, 34], [255, 214, 140]),
        ([8, 20, 36], [236, 242, 250]),
    ] {
        let cells: Vec<Linear> = std::iter::repeat_n(ground, 17)
            .chain([spot; 3])
            .map(Linear::from_rgb)
            .collect();
        // One with a tone of its own turns there, or the rest says nothing.
        let own = popup_look(GlassSettings::default(), &cells, true, "toast", "desktop").look;
        assert_eq!(own.tone, Tone::Light, "{ground:?}: {own:?}");
        let PopupLook { look, worst } = on_a_desk("toast", Tone::Dark, &cells);
        assert_eq!(look.tone, Tone::Dark, "{ground:?}: {look:?}");
        assert!(worst >= TEXT_CONTRAST, "{ground:?}: {look:?}: {worst}");
    }
}

/// Nor does a window turn it, and it reads there.
#[test]
fn a_toast_over_a_window_of_the_other_tone_keeps_the_desks_and_reads() {
    for (desk, window) in [(Tone::Light, 0), (Tone::Dark, 255)] {
        for scale in [1.0, 1.25, 1.5] {
            let glass = GlassSettings::default().opened_from(desk);
            let cells = [grey(window)];
            let PopupLook { look, worst } =
                popup_look_drawn(glass, &cells, true, "toast", "desktop", scale);
            assert_eq!(look.tone, desk, "{scale}: {look:?}");
            assert!(look.guard.is_some(), "{scale}: {look:?}");
            assert!(worst >= TEXT_CONTRAST, "{scale}: {look:?}: {worst}");
        }
    }
}

/// More glass, never the other tone, whatever Windows' own is.
#[test]
fn unread_it_has_the_docks_tone_and_more_glass() {
    for dock in [Tone::Light, Tone::Dark] {
        for apps_dark in [false, true] {
            let glass = GlassSettings::default().opened_from(dock);
            let look = popup_look(glass, &[], apps_dark, "menu", "desktop").look;
            assert_eq!(look.tone, dock);
            assert!(look.guard >= Some(least_guard(dock)), "{look:?}");
        }
    }
}

#[test]
fn a_tone_the_user_picked_stays_whatever_it_opens_from() {
    for tone in [ToneChoice::Light, ToneChoice::Dark, ToneChoice::Windows] {
        let glass = GlassSettings {
            style: GlassStyle::Clear,
            tone,
        };
        for dock in [Tone::Light, Tone::Dark] {
            assert_eq!(glass.opened_from(dock), glass);
        }
    }
}

/// A preview's title is drawn lighter than the plain ink, to read better on
/// the glass there is, not on less of it (KD-539).
#[test]
fn a_stronger_ink_takes_no_glass_away() {
    let plain: Vec<Text> = TEXTS[0].iter().copied().filter(Text::is_plain).collect();
    assert_eq!(plain.len(), 1);
    let own = in_scene("desktop", of_popup("previews"));
    let dark = |texts: &[Text], fill| least_contrast(fill, Tone::Dark, [250; 3], texts);
    let glass = GlassSettings::default().opened_from(Tone::Dark);
    for scale in [1.0, 1.25, 1.5] {
        let look = popup_look_drawn(glass, &[grey(250)], true, "previews", "desktop", scale).look;
        let fill = drawn(GlassStyle::Clear, look);
        let (usual, title) = (dark(&plain, fill), dark(&own, fill));
        assert!(
            usual >= TEXT_CONTRAST * patch::fainter(scale),
            "{scale}: {usual}"
        );
        assert!(
            title >= usual * 1.07,
            "{scale}: {title}, {usual} in the plain ink"
        );
    }
}

/// A panel's links are drawn stronger than accent/text for the same reason:
/// the glass stays what accent/text needs, in every Scene (KD-539).
#[test]
fn a_stronger_link_takes_no_glass_away() {
    let glass = GlassSettings::default().opened_from(Tone::Light);
    for scene in SCENES {
        let panel = in_scene(scene, of_popup("panel"));
        let usual: Vec<Text> = panel.iter().filter_map(|t| t.as_accent_text()).collect();
        assert!(!usual.is_empty(), "{scene}: no link");
        let links: Vec<Text> = panel
            .into_iter()
            .filter(|text| text.as_accent_text().is_some())
            .collect();
        for scale in [1.0, 1.25, 1.5] {
            let look = popup_look_drawn(glass, &[grey(20)], false, "panel", scene, scale).look;
            let fill = drawn(GlassStyle::Clear, look);
            let on = |texts: &[Text]| least_contrast(fill, Tone::Light, [20; 3], texts);
            let (usual, link) = (on(&usual), on(&links));
            assert!(
                usual >= TEXT_CONTRAST * patch::fainter(scale),
                "{scene}, {scale}: {usual}"
            );
            assert!(
                link >= usual * 1.07,
                "{scene}, {scale}: {link}, {usual} in accent/text"
            );
        }
    }
}

/// The Settings window can be moved over anything, so its cover can't be
/// picked from what is behind it.
#[test]
fn settings_read_over_anything() {
    reads_over_anything(
        "settings",
        include_str!("../../../../../../src/settings/settings.css"),
        [
            ".kd-set[data-tone=\"light\"]",
            ".kd-set[data-tone=\"dark\"]",
        ],
    );
}

/// Clear, Prism and Frost are the same window ([`settings_read_over_anything`]):
/// only Solid is another, page/raised, whatever is behind it (KD-449).
#[test]
fn settings_read_in_every_style() {
    let css = include_str!("../../../../../../src/settings/settings.css");
    assert!(
        !css.contains("data-glass"),
        "a style of its own is judged too"
    );
    let tokens = include_str!("../../../../../../src/styles/tokens.css");
    let mut raised = tokens.split("--kd-page-raised: #").skip(1).map(|after| {
        let whole = u32::from_str_radix(&after[..6], 16).unwrap_or_default();
        let [_, colour @ ..] = whole.to_be_bytes();
        colour.map(f64::from)
    });
    let (light, dark) = (raised.next(), raised.next());
    for (ground, is_dark) in [(light, false), (dark, true)] {
        let ground = ground.unwrap_or([128.0; 3]);
        assert_eq!(ground[0] < 128.0, is_dark, "{ground:?}");
        for scene in SCENES {
            for text in in_scene(scene, of_popup("settings")) {
                let pair = if is_dark { text.dark } else { text.light };
                let least = contrast(pair, ground);
                assert!(
                    least >= text.needs(TEXT_CONTRAST),
                    "{scene} dark={is_dark}, mark {}: {least}",
                    text.mark
                );
            }
        }
    }
}

/// Nor can the license window's, and what is behind it was black on the
/// owner's PC (KD-343).
#[test]
fn the_license_window_reads_over_anything() {
    reads_over_anything(
        "license",
        include_str!("../../../../../../src/license/license.css"),
        [
            "html:not([data-surface=\"solid\"]) .kd-lic",
            "@media (prefers-color-scheme: dark)",
        ],
    );
}

/// The window `name` over every grey, its cover read from its `css` after
/// the Light and the Dark rule.
fn reads_over_anything(name: &str, css: &str, rules: [&str; 2]) {
    // Its cover in a tone, as the page sets it.
    let cover = |rule: &str| -> u8 {
        let (_, after) = css.split_once(rule).unwrap_or_default();
        let (_, percent) = after
            .split_once("rgb(from var(--kd-glass-guard) r g b / ")
            .unwrap_or_default();
        percent
            .split_once('%')
            .and_then(|(percent, _)| percent.parse().ok())
            .unwrap_or_default()
    };
    for (tone, percent) in [
        (Tone::Light, cover(rules[0])),
        (Tone::Dark, cover(rules[1])),
    ] {
        let under = fill_of(Fills::CLEAR, tone);
        for scene in SCENES {
            for value in 0..=255 {
                // The cover lies over Clear's own fill.
                let base = over(under, [value; 3].map(f64::from));
                let glass = over(guard_at(tone, percent), base);
                for text in in_scene(scene, of_popup(name)) {
                    let pair = match tone {
                        Tone::Light => text.light,
                        Tone::Dark => text.dark,
                    };
                    // Its texts 4.5:1, its marks in the accent 3:1: by
                    // more cover, not another blue (the orchestrator's
                    // ruling on KD-324).
                    let least = contrast(pair, glass);
                    assert!(
                        least >= text.needs(TEXT_CONTRAST),
                        "{name} {tone:?} {percent}% on {value}, mark {}: {least}",
                        text.mark
                    );
                }
            }
        }
    }
}

/// How much of the contrast worked out test Windows showed at least, in an
/// app's menu and in the language list (27 December, 125 %).
const COMES_OUT: f64 = 0.88;
/// The same for a faint or coloured one on Light: "Language settings" had 4.3.
const FAINT_COMES_OUT: f64 = 0.84;

#[test]
fn a_popups_texts_read_as_the_screen_shows_them() {
    for popup in ["menu", "panel", "previews", "switcher", "tooltip"] {
        for style in [GlassStyle::Clear, GlassStyle::Prism, GlassStyle::Frost] {
            for choice in TONES {
                for value in (0..=255).step_by(5) {
                    let glass = GlassSettings {
                        style,
                        tone: choice,
                    };
                    let cells = [grey(value)];
                    let before = popup_look(glass, &cells, false, popup, "desktop").look;
                    let look = popup_look_drawn(glass, &cells, false, popup, "desktop", 1.25).look;
                    let case = format!("{popup} {glass:?} on {value}: {before:?}, {look:?}");
                    assert_eq!(look.tone, before.tone, "{case}");
                    assert!(look.guard >= before.guard, "{case}");
                    for text in in_scene("desktop", of_popup(popup)) {
                        let one = [text];
                        let on = least_contrast(drawn(style, look), look.tone, [value; 3], &one);
                        let at_best =
                            least_contrast(guard_at(look.tone, 100), look.tone, [value; 3], &one);
                        let faint = look.tone == Tone::Light && text.light.is_faint_on_light();
                        let enough =
                            TEXT_CONTRAST / if faint { FAINT_COMES_OUT } else { COMES_OUT };
                        assert!(
                            text.mark || on >= enough || at_best < enough + 0.1,
                            "{case}: {on:.2}, {at_best:.2} at best"
                        );
                    }
                }
            }
        }
    }
}

/// Only against the dock's tone does a popup get more glass than it had when
/// it picked its own (KD-448), and never more than so much.
#[test]
fn it_has_no_more_glass_where_its_own_tone_was_the_docks() {
    const MOST: [(&str, u8); 4] = [
        ("menu", 74),
        ("panel", 93),
        ("previews", 69),
        ("tooltip", 73),
    ];
    for style in [GlassStyle::Clear, GlassStyle::Prism, GlassStyle::Frost] {
        let auto = GlassSettings {
            style,
            tone: ToneChoice::Auto,
        };
        for dock in [Tone::Light, Tone::Dark] {
            for (popup, most) in MOST {
                let look = |glass: GlassSettings, cells: &[Linear], drawn: f64| {
                    popup_look_drawn(glass, cells, dock.is_dark(), popup, "desktop", drawn).look
                };
                for one in 0..=255_u8 {
                    for cells in [vec![grey(one)], vec![grey(one), grey(255 - one)]] {
                        for drawn in [1.0, 1.25] {
                            let own = look(auto, &cells, drawn);
                            let new = look(auto.opened_from(dock), &cells, drawn);
                            assert!(new.guard <= Some(most), "{popup} {one}: {new:?}");
                            if own.tone == dock {
                                assert_eq!(own, new, "{popup} {style:?} on {one}");
                            }
                        }
                    }
                }
            }
        }
    }
}
