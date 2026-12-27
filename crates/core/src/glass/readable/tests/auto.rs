//! On Auto the glass stays as clear as it was on 27 December 2026 (the owner:
//! Clear has to look clear): in either tone no surface over the desktop has
//! more glass or more help right behind its texts than `auto.txt` says, on
//! greys, on a grid of colours and on pictures with detail. Only a tone picked
//! by hand takes more (KD-484). Less is fine, and a widget that isn't in the
//! file yet has nothing to be held to.

use super::clear::{busy, colours, each_widget, some_docks};
use super::*;
use crate::glass::desktop_look;
use std::collections::{BTreeMap, HashMap};

const KEPT: &str = include_str!("auto.txt");
const GREYS: usize = 5;

fn grounds() -> Vec<Ground> {
    let greys = (0..=255u8).step_by(GREYS).map(|grey| [grey; 3]);
    let flat = greys
        .chain(colours())
        .map(|colour| wallpaper(move |_, _| colour));
    flat.chain(busy()).collect()
}

/// How much glass and how much help each surface has in each tone, one after
/// the other for every one of [`grounds`]. The dock has the one tone of the
/// desk.
fn now() -> BTreeMap<String, Vec<(u8, u8)>> {
    let mut rows: BTreeMap<String, Vec<(u8, u8)>> = BTreeMap::new();
    let mut say = |name: String, look: TextLook| {
        rows.entry(name)
            .or_default()
            .push((look.guard.unwrap_or(0), look.help));
    };
    let (widgets, docks) = (each_widget(), some_docks());
    for ground in grounds() {
        let desk = desk(&ground, GlassStyle::Clear, ToneChoice::Auto, DESKTOP_MODE);
        for widget in &widgets {
            for one in desk.look_in_each(widget) {
                say(format!("{:?} {:?}", widget.shows, one.look.tone), one.look);
            }
        }
        for (nth, dock) in docks.iter().enumerate() {
            say(
                format!("dock {nth}"),
                desk.dock_look(&Behind::Wallpaper, dock, false),
            );
        }
        let pill = Rect {
            left: 860,
            top: 16,
            right: 1060,
            bottom: 60,
        };
        let cells = ground.colours_in(pill).unwrap_or_default();
        for tone in [ToneChoice::Light, ToneChoice::Dark] {
            let glass = GlassSettings { tone, ..desk.glass };
            // On Auto the Island takes the dock's tone and asks for it so.
            let island = desktop_look(glass, &cells, false, "island", DESKTOP_MODE, false, false);
            say(format!("Island {tone:?}"), island.look);
        }
    }
    rows
}

/// `glass.help` for each background, the same ones in a row counted.
fn written(row: &[(u8, u8)]) -> String {
    let runs = row.chunk_by(|one, next| one == next);
    let runs = runs.map(|run| format!("{}.{}x{}", run[0].0, run[0].1, run.len()));
    runs.collect::<Vec<_>>().join(" ")
}

fn read(row: &str) -> Vec<(u8, u8)> {
    let number = |text: &str| text.parse::<u8>().expect("a number");
    let runs = row.split(' ').map(|run| {
        let (look, times) = run.split_once('x').expect("how often");
        let (glass, help) = look.split_once('.').expect("glass and help");
        ((number(glass), number(help)), usize::from(number(times)))
    });
    runs.flat_map(|(look, times)| std::iter::repeat_n(look, times))
        .collect()
}

#[test]
fn on_auto_nothing_has_more_glass_than_it_had() {
    let kept: HashMap<&str, Vec<(u8, u8)>> = KEPT
        .lines()
        .filter_map(|line| line.split_once(" = "))
        .flat_map(|(names, row)| names.split("; ").map(|name| (name, read(row))))
        .collect();
    let mut held = 0;
    let mut more = Vec::new();
    for (name, row) in now() {
        let Some(had) = kept.get(name.as_str()) else {
            continue;
        };
        assert_eq!(row.len(), had.len(), "{name}: other backgrounds");
        held += 1;
        let over = row.iter().zip(had).enumerate();
        more.extend(
            over.filter(|(_, (has, had))| has.0 > had.0 || has.1 > had.1)
                .map(|(nth, (has, had))| {
                    format!("{name} on background {nth}: {has:?}, had {had:?}")
                }),
        );
    }
    assert!(held > 600, "{held}");
    assert!(
        more.is_empty(),
        "{} of them: {:#?}",
        more.len(),
        &more[..more.len().min(20)]
    );
}

/// Writes `auto.txt` afresh, only when Auto is meant to change: it is what the test
/// above holds everything to.
#[test]
#[ignore = "writes the file the others are held to"]
fn write_auto() {
    let mut alike: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, row) in now() {
        alike.entry(written(&row)).or_default().push(name);
    }
    let mut lines: Vec<_> = alike
        .into_iter()
        .map(|(row, names)| format!("{} = {row}\n", names.join("; ")))
        .collect();
    lines.sort();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/glass/readable/tests/auto.txt"
    );
    std::fs::write(path, lines.concat()).expect("the file is written");
}
