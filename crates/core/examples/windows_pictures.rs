//! KD-510: how many widgets have a word too faint to read over a picture.
//!
//!     windows_pictures NAME=FILE...
//!
//! FILE is 1920 x 1080 pixels, four bytes each (blue, green, red, any), or a
//! colour as #RRGGBB. Every widget the user can add, in S, M and L, goes where
//! the app puts the first one on an empty desktop. It prints one line a
//! picture and scale, never the picture. "Too faint" is under 5.25 by the
//! word's colour: a thin letter is drawn paler, under 4.3 on test Windows.

use std::process::ExitCode;

use kaleo_core::{
    appbar::Rect,
    glass::{Desk, GlassSettings, GlassStyle, Ground, Shows, Small, Surface, ToneChoice, together},
    tone::{Fit, Placement, Tone},
    widgets::{Added, WidgetKind, WidgetLayout, WidgetSize},
};

const WIDTH: i32 = 1920;
const HEIGHT: i32 = 1080;
const PIXELS: usize = 1920 * 1080;
/// Room the dock takes, in the app's own units.
const DOCK: f64 = 80.0;
const TOO_FAINT: f64 = 5.25;
const UNDER_4_5: f64 = 5.5;

fn pixels(of: &str) -> Result<Vec<u8>, String> {
    let Some(hex) = of.strip_prefix('#') else {
        let read = std::fs::read(of).map_err(|error| format!("{of}: {error}"))?;
        if read.len() == PIXELS * 4 {
            return Ok(read);
        }
        return Err(format!("{of} has {} bytes", read.len()));
    };
    let colour = u32::from_str_radix(hex, 16).map_err(|error| format!("{of}: {error}"))?;
    let [blue, green, red, _] = colour.to_le_bytes();
    Ok([blue, green, red, 255].repeat(PIXELS))
}

#[allow(clippy::cast_possible_truncation)]
fn whole(value: f64) -> i32 {
    value.round() as i32
}

fn count(name: &str, bgra: &[u8], scale: f64) -> String {
    let screen = Rect {
        left: 0,
        top: 0,
        right: WIDTH,
        bottom: HEIGHT,
    };
    let small = Small {
        bgra,
        width: 1920,
        height: 1080,
    };
    let place = Placement {
        width: 1920,
        height: 1080,
        fit: Fit::Stretch,
        monitor: screen,
        desktop: screen,
    };
    let desk = Desk {
        glass: GlassSettings {
            style: GlassStyle::Clear,
            tone: ToneChoice::Auto,
        },
        tone: Tone::from_dark(false),
        solid: false,
        ground: Some(Ground::new(Some(small), Some(small), &place, [0; 3], scale)),
        scene: "desktop",
    };
    let area = (
        whole(f64::from(WIDTH) / scale),
        whole(f64::from(HEIGHT) / scale - DOCK),
    );
    let px = |value: i32| whole(f64::from(value) * scale);
    let (mut all, mut faint, mut under, mut inked) = (0, 0, 0, 0);
    let mut lowest = (f64::INFINITY, String::new());
    for kind in WidgetKind::ALL.into_iter().filter(|kind| kind.offered()) {
        for size in [WidgetSize::S, WidgetSize::M, WidgetSize::L] {
            let mut on = WidgetLayout::default();
            if !matches!(on.add(kind, size, area), Added::Placed(_)) {
                continue;
            }
            let Some(item) = on.items.first() else {
                continue;
            };
            let ((width, height), (left, top)) = (size.dip(), (px(item.x), px(item.y)));
            let surface = Surface {
                shows: Shows::Widget(kind, size),
                area: Rect {
                    left,
                    top,
                    right: left + px(width),
                    bottom: top + px(height),
                },
            };
            let looks = together(&[desk.look_in_each(&surface)]);
            let Some(&look) = looks.first() else {
                continue;
            };
            let Some((now, then)) = desk.lowest_word(&surface, look) else {
                continue;
            };
            all += 1;
            faint += usize::from(now < TOO_FAINT);
            under += usize::from(now < UNDER_4_5);
            inked += usize::from(then < TOO_FAINT);
            if now < lowest.0 {
                let tone = if look.tone.is_dark() { "Dark" } else { "Light" };
                lowest = (now, format!("{kind:?} {size:?} in {tone}"));
            }
        }
    }
    let percent = whole(scale * 100.0);
    format!(
        "COUNT {name} | {percent} % | {all} widgets | too faint {faint} | under 4.5 {under} | \
         too faint with the ink mend {inked} | lowest {:.2} {}",
        lowest.0, lowest.1
    )
}

fn main() -> ExitCode {
    let mut wrong = false;
    for one in std::env::args().skip(1) {
        let Some((name, of)) = one.split_once('=') else {
            eprintln!("NOT JUDGED: {one} has no name");
            wrong = true;
            continue;
        };
        match pixels(of) {
            Ok(bgra) => {
                for scale in [1.0, 1.25, 1.5] {
                    println!("{}", count(name, &bgra, scale));
                }
            }
            Err(error) => {
                println!("NOT JUDGED: {name}: {error}");
                wrong = true;
            }
        }
    }
    if wrong {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
