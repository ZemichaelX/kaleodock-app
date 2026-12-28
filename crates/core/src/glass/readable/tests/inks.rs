//! On Auto a widget's faint words take the full ink where they are too faint
//! once Windows has drawn them, and no more glass (KD-510).

use super::clear::each_widget;
use super::*;

/// The widgets on Auto over a flat `grey`, each with its look and whether it
/// is in the full ink.
fn over_grey(style: GlassStyle, grey: u8) -> Vec<(Surface, TextLook, bool)> {
    let desk = desk(
        &wallpaper(|_, _| [grey; 3]),
        style,
        ToneChoice::Auto,
        "desktop",
    );
    let widgets = each_widget();
    let each: Vec<_> = widgets.iter().map(|on| desk.look_in_each(on)).collect();
    let looks = together(&each);
    let with = widgets.into_iter().zip(looks);
    with.map(|(on, look)| {
        let inked = desk.in_full_ink(&on, look);
        (on, look, inked)
    })
    .collect()
}

/// The least a plain word of `on` has there by its colour, in the ink it is
/// drawn in.
fn least(style: GlassStyle, grey: u8, on: &Surface, look: TextLook, inked: bool) -> f64 {
    let glass = over(patch::fill_in(style, look), [f64::from(grey); 3]);
    let texts = on.shows.texts("desktop").into_iter();
    texts
        .filter(|text| !text.mark && !text.in_colour(look.tone))
        .map(|text| text.in_tone(look.tone))
        .filter(|pair| !pair.has_ground())
        .map(|pair| {
            if inked {
                pair.in_full_ink(look.tone)
            } else {
                pair
            }
        })
        .map(|pair| contrast(pair, glass))
        .fold(f64::INFINITY, f64::min)
}

/// A twentieth more than 4.5: a small letter's own colour on test Windows was
/// so much fainter than its ink (4.45 came out as 4.2).
const BY_COLOUR: f64 = 4.5 * 1.06;

#[test]
fn over_a_mid_grey_no_plain_word_is_too_faint_once_it_is_drawn() {
    let mut inked = 0;
    let mut faint = Vec::new();
    for style in [GlassStyle::Clear, GlassStyle::Frost] {
        for grey in (0..=255).step_by(5) {
            for (on, look, full) in over_grey(style, grey) {
                inked += usize::from(full);
                // One with help has the full ink and a patch.
                let has = least(style, grey, &on, look, full);
                if look.help == 0 && has < BY_COLOUR {
                    faint.push(format!("{style:?} {grey} {:?}: {has:.2}", on.shows));
                }
            }
        }
    }
    let some = &faint[..faint.len().min(12)];
    assert!(faint.is_empty(), "{} of them: {some:#?}", faint.len());
    assert!(inked > 1000, "{inked}");
}

#[test]
fn where_the_faint_words_read_they_stay_faint() {
    for style in [GlassStyle::Clear, GlassStyle::Frost] {
        for grey in [0, 20, 200, 255] {
            let inked = over_grey(style, grey)
                .into_iter()
                .filter(|(.., full)| *full);
            let kinds: Vec<_> = inked.map(|(on, ..)| on.shows).collect();
            assert!(kinds.is_empty(), "{style:?} over {grey}: {kinds:?}");
        }
    }
}

#[test]
fn a_tone_picked_by_hand_and_a_solid_widget_keep_their_inks() {
    let ground = wallpaper(|_, _| [128; 3]);
    for (style, tone) in [
        (GlassStyle::Clear, ToneChoice::Light),
        (GlassStyle::Clear, ToneChoice::Dark),
        (GlassStyle::Solid, ToneChoice::Auto),
    ] {
        let desk = desk(&ground, style, tone, "desktop");
        for on in each_widget() {
            let look = desk.look(&on);
            assert!(!desk.in_full_ink(&on, look), "{style:?} {tone:?} {on:?}");
        }
    }
}

/// `ground` on a display at `scale`.
fn at(scale: f64, grey: u8) -> Desk {
    let mut ground = wallpaper(|_, _| [grey; 3]);
    ground.scale = scale;
    desk(&ground, GlassStyle::Clear, ToneChoice::Auto, "desktop")
}

/// The least the plain faint words of `on` have there by their colour, in
/// their own ink.
fn quiet_least(grey: u8, on: &Surface, look: TextLook) -> f64 {
    let glass = over(
        patch::fill_in(GlassStyle::Clear, look),
        [f64::from(grey); 3],
    );
    let texts = on.shows.texts("desktop").into_iter();
    texts
        .filter(|text| text.is_quiet(look.tone))
        .map(|text| contrast(text.in_tone(look.tone), glass))
        .fold(f64::INFINITY, f64::min)
}

/// What the lowest word of two letters or more had left at 100 % of the
/// contrast of its colour ('30' in Date L: 3.8 of 6.1).
const LEFT_AT_100: f64 = 0.62;

#[test]
fn at_100_percent_a_quiet_word_has_what_a_thin_letter_loses() {
    let mut faint = Vec::new();
    let mut mended = 0;
    for grey in (0..=255).step_by(5) {
        let desk = at(1.0, grey);
        for on in each_widget() {
            let look = desk.look(&on);
            let drawn = quiet_least(grey, &on, look) * LEFT_AT_100;
            let inked = desk.in_full_ink(&on, look);
            if look.help > 0 || inked || drawn >= 4.45 {
                continue;
            }
            if desk.quiet_in_full_ink(&on, look) {
                mended += 1;
            } else {
                faint.push(format!("{grey} {:?}: {drawn:.2}", on.shows));
            }
        }
    }
    let some = &faint[..faint.len().min(12)];
    assert!(faint.is_empty(), "{} of them: {some:#?}", faint.len());
    assert!(mended > 100, "{mended}");
}

#[test]
fn from_125_percent_on_no_more_words_are_inked_than_before() {
    for grey in (0..=255).step_by(5) {
        let desk = at(1.25, grey);
        for on in each_widget() {
            let look = desk.look(&on);
            let more = desk.quiet_in_full_ink(&on, look) && !desk.in_full_ink(&on, look);
            assert!(!more, "{grey} {:?}", on.shows);
        }
    }
}
