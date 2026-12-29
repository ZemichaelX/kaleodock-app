//! The names of the desktop's icons behind a widget's texts (KD-462). The
//! dock's are in `patches`.

use super::*;
use crate::glass::names::{Cells, Label, NAME_COVER, Placed};

fn bright() -> Ground {
    wallpaper(|_, _| [230, 214, 189])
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
fn a_widget_covers_only_where_a_line_of_it_lies_on_a_name() {
    let desk = desk(&bright(), GlassStyle::Prism, ToneChoice::Dark, "desktop");
    let widget = widget(WidgetSize::M);
    let covers = |name: Rect| {
        let icon = Placed {
            picture: name,
            name,
            whole: name,
        };
        desk.over_names(&Behind::Wallpaper, &widget, false, Some(&[icon]))
    };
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

/// The desk of KD-576: a widget in M, one folder to the left of it, and
/// nothing behind the widget. The room the folder may take reaches under the
/// widget's first letters.
#[test]
fn a_folder_beside_a_widget_covers_nothing_on_it() {
    let desk = desk(&bright(), GlassStyle::Clear, ToneChoice::Auto, "desktop");
    let widget = widget(WidgetSize::M);
    let cells = Cells {
        spacing: (95, 95),
        icon: (48, 60),
        line: 20,
    };
    let covers = |icon: Placed| {
        let icons = [icon];
        desk.over_names(&Behind::Wallpaper, &widget, false, Some(&icons))
    };
    let label = Some(Label {
        width: 44,
        height: 20,
    });
    let lines = widget.text_boxes();
    let (left, top) = lines
        .iter()
        .fold((i32::MAX, i32::MAX), |(left, top), line| {
            (left.min(line.left), top.min(line.top))
        });
    // The picture ends 8 px short of the letters.
    let beside = |label| cells.placed(left - 68, top - 30, label);
    assert!(covers(beside(None)), "all the room it may take");
    assert!(!covers(beside(label)), "what it takes");
    // The same folder with its name under a line of the widget (KD-462).
    let line = lines[0];
    let under = cells.placed(line.left, line.top - 66, label);
    assert!(covers(under));
}

#[test]
fn glass_no_name_shows_through_needs_no_cover() {
    let covers = |style, behind: &Behind, pictured| {
        let desk = desk(&bright(), style, ToneChoice::Auto, "desktop");
        desk.over_names(behind, &widget(WidgetSize::M), pictured, None)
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
