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

/// What of `icons` a line of `widget` on Auto has to be covered from.
fn behind(desk: &Desk, widget: &Surface, icons: Option<&[Placed]>) -> Vec<Rect> {
    let look = desk.look(widget);
    desk.behind_widget(look, widget, false, icons)
        .into_iter()
        .filter(|name| name.seen.is_none())
        .map(|name| name.area)
        .collect()
}

#[test]
fn a_name_behind_a_widget_is_told_where_it_is_and_nowhere_else() {
    let desk = desk(&bright(), GlassStyle::Prism, ToneChoice::Dark, "desktop");
    let widget = widget(WidgetSize::M);
    let named = |name: Rect| {
        let icon = Placed {
            picture: at(900, 900),
            name,
            whole: name,
        };
        behind(&desk, &widget, Some(&[icon]))
    };
    let line = widget.text_boxes()[0];
    let under = at(line.left, line.top);
    assert_eq!(named(under), [under]);
    // Half under it: the half.
    let half = at(widget.area.right - 10, widget.area.top + 20);
    assert_eq!(
        named(half),
        [half.intersection(&widget.area).unwrap_or_default()]
    );
    assert_eq!(named(at(600, 600)), []);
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
    let lines = widget.text_boxes();
    let covers = |icon: Placed| {
        let names = behind(&desk, &widget, Some(&[icon]));
        let on = |line: &Rect| names.iter().any(|name| name.intersection(line).is_some());
        lines.iter().any(on)
    };
    let label = Some(Label {
        width: 44,
        height: 20,
    });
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
    let covers = |style, pictured| {
        let desk = desk(&bright(), style, ToneChoice::Auto, "desktop");
        let widget = widget(WidgetSize::M);
        // Windows didn't say where they are: anywhere, so all of it.
        !desk
            .behind_widget(desk.look(&widget), &widget, pictured, None)
            .is_empty()
    };
    assert!(covers(GlassStyle::Clear, false));
    assert!(covers(GlassStyle::Prism, false));
    assert!(covers(GlassStyle::Frost, false), "without its picture");
    assert!(!covers(GlassStyle::Solid, false));
    assert!(!covers(GlassStyle::Frost, true));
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
