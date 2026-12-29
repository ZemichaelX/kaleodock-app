//! The closed Island over a window's edge (KD-557): as little of glass/guard
//! as its own lines take over both sides of it, and not what every text there
//! is would. That is the fill of an open panel, nearly a plate.

use super::super::texts::{ALL, of_popup};
use super::{
    GlassSettings, GlassStyle, INK_LIGHT, Linear, Pair, PopupLook, TEXT_CONTRAST, Text, TextLook,
    What, fill_of, guard_at, in_scene, least_contrast, least_guard, once, patch, reads_at,
};
use crate::tone::Tone;

/// What the closed Island has on its glass (src/island/Island.css): a title
/// and a caption, a song's bars, a sign on its badge, and a small button or
/// "+2" on its well. In the accent of `scene`.
pub(super) fn lines(scene: &str) -> Vec<Text> {
    let known = in_scene(scene, ALL);
    let mut lines = in_scene(scene, of_popup("tooltip"));
    let bare = |text: &&Text| text.light.ground[3] == 0;
    let song = known.iter().filter(|text| text.mark).find(bare).copied();
    lines.extend(song);
    let inked = |text: &&Text| !text.mark && text.light.ink == INK_LIGHT;
    let faintest = |grounds: &dyn Fn(&Text) -> bool| {
        let on = known.iter().filter(inked).filter(|text| grounds(text));
        on.min_by_key(|text| text.light.ground[3]).copied()
    };
    // accent/soft is the same in both tones, the wells are in their inks.
    let soft = faintest(&|text| text.light.ground[3] > 0 && text.light.ground == text.dark.ground);
    let well =
        faintest(&|text| text.light.ground[3] > 0 && text.light.ground[..3] == INK_LIGHT[..3]);
    lines.extend(song.zip(soft).map(|(sign, badge)| {
        let on = |ink: [u8; 4], ground| Pair { ink, ground };
        Text {
            light: on(sign.light.ink, badge.light.ground),
            dark: on(sign.dark.ink, badge.dark.ground),
            mark: true,
        }
    }));
    lines.extend(well);
    lines
}

/// The closed Island's look in `tone` over `cells`, with a DIP `drawn` in so
/// many pixels: what it `has` of glass/guard (`None`: the style's own fill)
/// where its lines read on that.
#[must_use]
pub fn pill_look(
    glass: GlassSettings,
    (tone, has): (Tone, Option<u8>),
    cells: &[Linear],
    scene: &str,
    drawn: f64,
) -> PopupLook {
    let cells = once(cells.iter().map(Linear::to_rgb));
    let lines = lines(scene);
    let needs = TEXT_CONTRAST * patch::fainter(drawn);
    let reads = |fill: [u8; 4]| {
        cells
            .iter()
            .all(|cell| reads_at(fill, tone, *cell, &lines, What::All, needs))
    };
    let fill = |guard: Option<u8>| {
        guard.map_or_else(
            || fill_of(glass.style.fills(), tone),
            |percent| guard_at(tone, percent),
        )
    };
    let guard = if glass.style == GlassStyle::Solid || reads(fill(has)) {
        has
    } else {
        let least = (least_guard(tone)..100).find(|percent| reads(fill(Some(*percent))));
        Some(least.unwrap_or(100))
    };
    let contrasts = cells
        .iter()
        .map(|cell| least_contrast(fill(guard), tone, *cell, &lines));
    PopupLook {
        look: TextLook {
            tone,
            guard,
            help: 0,
        },
        worst: contrasts.fold(f64::INFINITY, f64::min),
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::texts::SCENES;
    use super::*;

    /// The colour the design has for `name` in the block of `scene`.
    fn token(scene: &str, name: &str) -> [u8; 4] {
        let css = include_str!("../../../../../src/styles/tokens.css");
        let block = css.split(&format!("[data-scene=\"{scene}\"]")).nth(1);
        let from = block.unwrap_or(css);
        let hex = from.split(&format!("--kd-{name}: #")).nth(1).unwrap_or("");
        let at = |nth: usize| u8::from_str_radix(&hex[nth..nth + 2], 16).unwrap_or(0);
        [at(0), at(2), at(4), at(6)]
    }

    #[test]
    fn it_has_the_pills_own_lines_as_the_design_has_them() {
        for scene in SCENES {
            let all = lines(scene);
            assert_eq!(all.len(), 5, "{scene}: {all:?}");
            let (title, caption, bars, sign, button) = (all[0], all[1], all[2], all[3], all[4]);
            assert!(title.is_plain() && !caption.mark && bars.mark && sign.mark);
            assert_eq!(caption.light.ground[3], 0);
            assert_eq!(bars.light.ground[3], 0);
            assert_eq!(sign.light.ink, bars.light.ink);
            if scene != "desktop" {
                assert_eq!(sign.light.ground, token(scene, "accent-soft"), "{scene}");
            }
            assert_eq!(button.light.ground, token("", "fill-well-strong"));
        }
    }

    #[test]
    fn over_light_and_dark_it_takes_what_its_own_lines_need() {
        let both = [[243; 3], [24, 24, 28]].map(Linear::from_rgb);
        for (tone, most) in [(Tone::Light, 74), (Tone::Dark, 78)] {
            for scene in SCENES {
                for scale in [1.0, 1.25, 1.5] {
                    let glass = GlassSettings::default();
                    let over = pill_look(glass, (tone, None), &both, scene, scale);
                    let guard = over.look.guard.unwrap_or(0);
                    assert!(
                        (1..=most).contains(&guard),
                        "{tone:?} {scene} {scale}: {guard}"
                    );
                    assert!(over.worst >= TEXT_CONTRAST, "{tone:?} {scene}: {over:?}");
                    let again = pill_look(glass, (tone, Some(guard)), &both, scene, scale);
                    assert_eq!(again, over, "that does");
                }
            }
        }
    }
}
