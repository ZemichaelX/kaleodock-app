//! The names of the desktop's icons behind a text (KD-462).

use super::*;
use crate::glass::names::NAME_COVER;

fn bright() -> Ground {
    wallpaper(|_, _| [230, 214, 189])
}

fn dock() -> Surface {
    Surface {
        shows: Shows::Dock(vec![WidgetKind::Weather], None),
        area: DOCK,
    }
}

fn widget(size: WidgetSize) -> Surface {
    let (width, height) = size.dip();
    Surface {
        shows: Shows::Widget(WidgetKind::Clock, size),
        area: Rect {
            left: 100,
            top: 100,
            right: 100 + width,
            bottom: 100 + height,
        },
    }
}

fn at(left: i32, top: i32) -> Rect {
    Rect {
        left,
        top,
        right: left + 20,
        bottom: top + 12,
    }
}

#[test]
fn an_icon_behind_the_dock_covers_and_one_above_it_does_not() {
    let desk = desk(&bright(), GlassStyle::Clear, ToneChoice::Auto, "desktop");
    let covers =
        |icons: Option<&[Rect]>| desk.over_names(&Behind::Wallpaper, &dock(), false, icons);
    assert!(covers(Some(&[at(300, 1020)])));
    // Between two tiles too: all of them look alike.
    assert!(covers(Some(&[at(1700, 1060)])));
    assert!(!covers(Some(&[at(300, 900), at(20, 1020)])));
    assert!(!covers(Some(&[])), "\"Show desktop icons\" is off");
    assert!(covers(None), "Windows did not say where they are");
}

#[test]
fn a_widget_covers_only_where_a_line_of_it_lies_on_a_name() {
    let desk = desk(&bright(), GlassStyle::Prism, ToneChoice::Dark, "desktop");
    let widget = widget(WidgetSize::M);
    let covers = |icon: Rect| desk.over_names(&Behind::Wallpaper, &widget, false, Some(&[icon]));
    let lines = widget.text_boxes();
    assert!(!lines.is_empty());
    for line in &lines {
        assert!(covers(at(line.left, line.top)), "{line:?}");
    }
    // Its corner holds no text.
    let corner = at(widget.area.right - 21, widget.area.top + 1);
    assert!(
        lines
            .iter()
            .all(|line| line.intersection(&corner).is_none())
    );
    assert!(!covers(corner));
    assert!(!covers(at(600, 600)));
}

#[test]
fn glass_no_name_shows_through_needs_no_cover() {
    let covers = |style, behind: &Behind, pictured| {
        let desk = desk(&bright(), style, ToneChoice::Auto, "desktop");
        desk.over_names(behind, &dock(), pictured, None)
    };
    assert!(covers(GlassStyle::Clear, &Behind::Wallpaper, false));
    assert!(covers(GlassStyle::Prism, &Behind::Wallpaper, false));
    assert!(!covers(GlassStyle::Solid, &Behind::Wallpaper, false));
    assert!(!covers(GlassStyle::Frost, &Behind::Wallpaper, true));
    // A window covers the desktop and its icons; its own words have their
    // own rule (KD-411).
    let window: Under = (0x50, MONITOR);
    assert!(!covers(GlassStyle::Clear, &Behind::Unread(window), false));
}

/// A name is Windows' own light ink on a dark shadow: the two ends there
/// are, on what covers them, stand out from each other by 1.3:1 at most,
/// and full ink on either reads.
#[test]
fn what_covers_a_name_hides_it_and_carries_the_text() {
    for tone in [Tone::Light, Tone::Dark] {
        let cover = guard_at(tone, NAME_COVER);
        let light = over(cover, [255.0; 3]);
        let dark = over(cover, [0.0; 3]);
        let shows = (luminance(light).max(luminance(dark)) + 0.05)
            / (luminance(light).min(luminance(dark)) + 0.05);
        assert!(shows <= 1.3, "{tone:?}: a name shows {shows:.2}");
        // ink/primary.
        let ink: [u8; 3] = match tone {
            Tone::Light => [0x16, 0x18, 0x1b],
            Tone::Dark => [0xf4, 0xf1, 0xea],
        };
        for ground in [light, dark] {
            let reads = contrast(flat(ink, [0; 4]), ground);
            assert!(reads >= 4.5, "{tone:?}: {reads:.2}");
        }
    }
}

#[test]
fn the_page_covers_as_much_as_the_core_says() {
    let css = include_str!("../../../../../../src/styles/legible.css");
    let cover = format!("--kd-cover: rgb(from var(--kd-glass-guard) r g b / {NAME_COVER}%);");
    assert!(css.contains(&cover), "legible.css has another --kd-cover");
}
