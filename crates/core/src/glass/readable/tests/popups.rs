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
    let texts = in_scene("desktop", of_popup(popup));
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
