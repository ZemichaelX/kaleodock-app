//! The popups' own texts, over what of the screen is behind them.

use super::*;

const POPUPS: [&str; 6] = [
    "menu",
    "panel",
    "previews",
    "tooltip",
    "dragged icon",
    "settings",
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
            assert_eq!(look, TextLook { tone, guard: None }, "{popup} on {value}");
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

/// The Settings window can be moved over anything, so its cover can't be
/// picked from what is behind it.
#[test]
fn settings_read_over_anything() {
    let css = include_str!("../../../../../../src/settings/settings.css");
    // Its cover in a tone, as the page sets it.
    let cover = |tone: &str| -> u8 {
        let rule = format!(".kd-set[data-tone=\"{tone}\"]");
        let (_, after) = css.split_once(&rule).unwrap_or_default();
        let (_, percent) = after
            .split_once("rgb(from var(--kd-glass-guard) r g b / ")
            .unwrap_or_default();
        percent
            .split_once('%')
            .and_then(|(percent, _)| percent.parse().ok())
            .unwrap_or_default()
    };
    for (tone, percent) in [(Tone::Light, cover("light")), (Tone::Dark, cover("dark"))] {
        let under = fill_of(Fills::CLEAR, tone);
        for scene in SCENES {
            for value in 0..=255 {
                // The cover lies over Clear's own fill.
                let base = over(under, [value; 3].map(f64::from));
                let glass = over(guard_at(tone, percent), base);
                for text in in_scene(scene, of_popup("settings")) {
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
                        "{tone:?} {percent}% on {value}, mark {}: {least}",
                        text.mark
                    );
                }
            }
        }
    }
}
