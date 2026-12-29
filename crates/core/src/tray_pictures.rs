//! Which picture goes with which mirrored tray icon.
//!
//! UI Automation gives an icon's tooltip and nothing else about it: no
//! pixels, no program. Windows keeps a record of every tray icon it has
//! seen (`HKCU\Control Panel\NotifyIconSettings`, read only): the
//! program's path, the first tooltip it saw and a still picture of the
//! first icon. A mirrored icon gets the record whose tooltip or program
//! name matches its own tooltip; each record goes to one icon at most.
//! With no match the icon shows without a picture (the dock draws a
//! neutral glyph), never somebody else's.

/// Windows' record of an icon, as far as matching goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The program, as Windows stored it (a known folder's id may stand
    /// for its start, as in `{6D809377-...}\Steam\steam.exe`).
    pub executable: String,
    /// The tooltip when Windows first saw the icon.
    pub tooltip: String,
    /// On the taskbar, which is where UI Automation can see it.
    pub promoted: bool,
}

/// Whether a tray icon on Windows 10 is one of Windows' own that the dock
/// has a tile for: volume, network and battery. Windows 10 keeps them in
/// the same toolbars as other apps' icons, each with a fixed id of its
/// own. "Safely Remove Hardware" is Windows' too, but the dock has
/// nothing in its place, so it stays.
#[must_use]
pub fn windows_own_icon(automation_id: &str) -> bool {
    const OWN: [&str; 3] = [
        "{7820AE73-23E3-4229-82C1-E41CB67D5B9C}", // volume
        "{7820AE74-23E3-4229-82C1-E41CB67D5B9C}", // network
        "{7820AE75-23E3-4229-82C1-E41CB67D5B9C}", // battery
    ];
    OWN.iter()
        .any(|own| own.eq_ignore_ascii_case(automation_id.trim()))
}

/// Windows 10's record of the tray icons it has seen: the one value
/// `IconStreams` (under `...\\CurrentVersion\\TrayNotify`), which holds
/// every icon in one block. Read off build 20348 (CI run 51519354978):
/// a 20-byte header whose last number says where the first record
/// starts, then records of 1640 bytes each: the program's path (UTF-16,
/// 528 bytes), a number, another, the tooltip (UTF-16, from byte 536).
/// Every letter in both texts is ROT13. Windows 11 keeps a key an icon
/// instead (`NotifyIconSettings`).
///
/// Every record counts as promoted: on Windows 10 UI Automation sees the
/// overflow's icons too. A block that doesn't look like this gives none.
#[must_use]
pub fn icon_streams(bytes: &[u8]) -> Vec<Record> {
    const RECORD: usize = 1640;
    const PATH: std::ops::Range<usize> = 0..528;
    const TOOLTIP: std::ops::Range<usize> = 536..1056;
    let number = |at: usize| {
        bytes
            .get(at..at + 4)
            .and_then(|four| <[u8; 4]>::try_from(four).ok())
            .map(u32::from_le_bytes)
            .and_then(|number| usize::try_from(number).ok())
    };
    // The header's own length first, the first record's start last.
    let (Some(20), Some(first)) = (number(0), number(16)) else {
        return Vec::new();
    };
    let text = |record: &[u8], field: std::ops::Range<usize>| {
        let units: Vec<u16> = record[field]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|&unit| unit != 0)
            .collect();
        String::from_utf16_lossy(&units)
            .chars()
            .map(rot13)
            .collect::<String>()
    };
    bytes
        .get(first..)
        .unwrap_or_default()
        .chunks_exact(RECORD)
        .map(|record| Record {
            executable: text(record, PATH),
            tooltip: text(record, TOOLTIP),
            promoted: true,
        })
        .filter(|record| !record.executable.is_empty())
        .collect()
}

/// ROT13 for the plain letters; everything else as it is.
fn rot13(c: char) -> char {
    let turn = |first: u8| char::from(first + (c as u8 - first + 13) % 26);
    match c {
        'a'..='z' => turn(b'a'),
        'A'..='Z' => turn(b'A'),
        _ => c,
    }
}

/// For each tooltip in `names`, the index of its record in `records`.
pub fn pair(names: &[&str], records: &[Record]) -> Vec<Option<usize>> {
    let mut taken = vec![false; records.len()];
    let mut paired = vec![None; names.len()];
    // Best evidence first, across every icon, so a weak match for one icon
    // never takes the record another icon matches exactly.
    for strength in [
        Match::Exact,
        Match::Prefixed,
        Match::FirstLine,
        Match::Program,
    ] {
        for (at, name) in names.iter().enumerate() {
            if paired[at].is_some() {
                continue;
            }
            // A promoted record first: only those can be on the taskbar.
            let found = [true, false].into_iter().find_map(|promoted| {
                (0..records.len()).find(|&index| {
                    !taken[index]
                        && records[index].promoted == promoted
                        && matches(name, &records[index], strength)
                })
            });
            if let Some(index) = found {
                taken[index] = true;
                paired[at] = Some(index);
            }
        }
    }
    paired
}

#[derive(Clone, Copy)]
enum Match {
    /// The same tooltip.
    Exact,
    /// The record's tooltip, a space, then more: how Windows names an icon
    /// whose tooltip changed (see [`tooltip`]).
    Prefixed,
    /// The same first line (apps add a status line: "Steam" then "Online").
    FirstLine,
    /// The program's name appears in the tooltip (`OneDrive - Personal`).
    Program,
}

fn matches(name: &str, record: &Record, strength: Match) -> bool {
    let name = name.trim();
    if name.is_empty() {
        return false;
    }
    match strength {
        Match::Exact => name.eq_ignore_ascii_case(record.tooltip.trim()),
        Match::Prefixed => {
            let first = record.tooltip.trim();
            !first.is_empty()
                && name
                    .get(..first.len())
                    .is_some_and(|start| start.eq_ignore_ascii_case(first))
                && name
                    .get(first.len()..)
                    .is_some_and(|rest| rest.starts_with(' '))
        }
        Match::FirstLine => {
            let first = first_line(&record.tooltip);
            !first.is_empty() && first.eq_ignore_ascii_case(first_line(name))
        }
        Match::Program => program_name(&record.executable).is_some_and(|program| {
            program.len() >= 3 && name.to_lowercase().contains(&program.to_lowercase())
        }),
    }
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default().trim()
}

/// An icon's name as text to show: without the invisible characters
/// Windows may put in it (zero-width spaces and joiners, direction marks,
/// embeddings and isolates, byte order marks), and with no-break spaces as
/// plain ones, so a tooltip reads and compares as the text it shows.
pub fn plain(name: &str) -> String {
    name.chars()
        .filter(|c| {
            !matches!(
                c,
                '\u{200B}'..='\u{200F}'
                    | '\u{202A}'..='\u{202E}'
                    | '\u{2060}'..='\u{2064}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{FEFF}'
            )
        })
        .map(|c| {
            if matches!(c, '\u{00A0}' | '\u{202F}') {
                ' '
            } else {
                c
            }
        })
        .collect()
}

/// The tooltip in the name Windows gives an icon. Once an icon's tooltip
/// changes, Windows 11 names it by the tooltip the icon had when it came,
/// a space, then the new one (CI: `Kaleo test icon Kaleo test icon
/// renamed`). `first` is the name the dock first saw the icon with, which
/// is that start when the dock was there before the change. Without it,
/// a new tooltip that repeats the start (`Discord Discord - 3 unread`)
/// gives it away. Otherwise the name stays whole.
pub fn tooltip<'a>(name: &'a str, first: &str) -> &'a str {
    let first = first.trim();
    if !first.is_empty()
        && name != first
        && let Some(rest) = name
            .strip_prefix(first)
            .and_then(|rest| rest.strip_prefix(' '))
            .filter(|rest| !rest.trim().is_empty())
    {
        return rest;
    }
    for (at, _) in name.match_indices(' ') {
        let start = name.get(..at).unwrap_or_default();
        let rest = name.get(at + 1..).unwrap_or_default();
        if start.chars().count() >= 3 && rest.starts_with(start) {
            return rest;
        }
    }
    name
}

/// `steam` for `...\Steam\steam.exe`.
pub fn program_name(executable: &str) -> Option<&str> {
    let file = executable.rsplit(['\\', '/']).next()?;
    let stem = file
        .rsplit_once('.')
        .map_or(file, |(stem, _extension)| stem);
    (!stem.is_empty()).then_some(stem)
}

/// A path that starts with a known folder's id (`{GUID}\rest`), split into
/// the id (without braces) and the rest.
pub fn known_folder(executable: &str) -> Option<(&str, &str)> {
    let inner = executable.strip_prefix('{')?;
    let (id, rest) = inner.split_once('}')?;
    let rest = rest.trim_start_matches('\\');
    (id.len() == 36).then_some((id, rest))
}

/// The one colour a tray icon is drawn in, if it is a glyph: a flat shape
/// in one ink, as Windows' own icons and many apps' are (white for a dark
/// taskbar, black for a light one). `rgba` is the picture's pixels, four
/// bytes each, not premultiplied. A picture in several colours carries
/// its own contrast and has none.
///
/// Nine tenths of what can be seen (by alpha) must be within a few steps
/// of the mean colour: an edge's soft pixels keep the ink's colour and
/// only lose alpha, so they count as the ink.
#[must_use]
pub fn flat_ink(rgba: &[u8]) -> Option<[u8; 3]> {
    /// Below this alpha a pixel is not seen.
    const SEEN: u8 = 16;
    /// How far a channel may be from the mean and still be the same ink.
    const NEAR: f64 = 40.0;
    /// The share of the picture that must be that ink.
    const FLAT: f64 = 0.9;
    let seen = || {
        rgba.chunks_exact(4)
            .filter(|pixel| pixel[3] >= SEEN)
            .map(|pixel| {
                (
                    f64::from(pixel[3]),
                    [pixel[0], pixel[1], pixel[2]].map(f64::from),
                )
            })
    };
    let total: f64 = seen().map(|(alpha, _)| alpha).sum();
    if total <= 0.0 {
        return None;
    }
    let mut mean = [0.0; 3];
    for (alpha, colour) in seen() {
        for at in 0..3 {
            mean[at] += colour[at] * alpha / total;
        }
    }
    let near: f64 = seen()
        .filter(|(_, colour)| (0..3).all(|at| (colour[at] - mean[at]).abs() <= NEAR))
        .map(|(alpha, _)| alpha)
        .sum();
    // Within 8 bits: a mean of bytes.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ink = mean.map(|channel| channel.round().clamp(0.0, 255.0) as u8);
    (near / total >= FLAT).then_some(ink)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One record as Windows 10 lays it out, with `path` and `tooltip`
    /// already ROT13.
    fn stream_record(path: &str, tooltip: &str) -> Vec<u8> {
        let mut record = vec![0u8; 1640];
        let put = |record: &mut Vec<u8>, at: usize, text: &str| {
            for (index, unit) in text.encode_utf16().enumerate() {
                record[at + 2 * index..at + 2 * index + 2].copy_from_slice(&unit.to_le_bytes());
            }
        };
        put(&mut record, 0, path);
        record[528] = 2;
        put(&mut record, 536, tooltip);
        // The icon's own id, which is not text, sits further on.
        record[1068..1072].copy_from_slice(&[0x74, 0xAE, 0x20, 0x78]);
        record
    }

    /// The header and two of the records build 20348 had, byte for byte
    /// where it matters: the known folder's id keeps its digits, the
    /// letters turn, and a tooltip's second line stays.
    #[test]
    fn windows_10s_record_is_read_as_it_was_seen() {
        let mut bytes = vec![
            0x14, 0, 0, 0, 0x02, 0, 0, 0, 0x01, 0, 0x01, 0, 0x02, 0, 0, 0, 0x14, 0, 0, 0,
        ];
        bytes.extend(stream_record(
            "{S38OS404-1Q43-42S2-9305-67QR0O28SP23}\\rkcybere.rkr",
            "Argjbex\nVagrearg npprff",
        ));
        bytes.extend(stream_record(
            "P:\\Cebtenz Svyrf\\Qvfpbeq\\Qvfpbeq.rkr",
            "Qvfpbeq",
        ));
        let records = icon_streams(&bytes);
        assert_eq!(
            records,
            [
                Record {
                    executable: "{F38BF404-1D43-42F2-9305-67DE0B28FC23}\\explorer.exe".into(),
                    tooltip: "Network\nInternet access".into(),
                    promoted: true,
                },
                Record {
                    executable: "C:\\Program Files\\Discord\\Discord.exe".into(),
                    tooltip: "Discord".into(),
                    promoted: true,
                },
            ]
        );
        assert_eq!(
            known_folder(&records[0].executable),
            Some(("F38BF404-1D43-42F2-9305-67DE0B28FC23", "explorer.exe"))
        );
    }

    /// Anything else gives no records and never panics: no value, a cut
    /// header, another header, a record cut short, one with no program.
    #[test]
    fn a_block_that_is_not_windows_10s_gives_nothing() {
        assert!(icon_streams(&[]).is_empty());
        assert!(icon_streams(&[0x14, 0, 0, 0]).is_empty());
        let mut other = vec![0u8; 20];
        other[0] = 0x18;
        other.extend(stream_record("N.rkr", "N"));
        assert!(icon_streams(&other).is_empty());
        let header = [
            0x14, 0, 0, 0, 0x01, 0, 0, 0, 0x01, 0, 0x01, 0, 0x01, 0, 0, 0, 0x14, 0, 0, 0,
        ];
        let mut cut = header.to_vec();
        cut.extend(&stream_record("N.rkr", "N")[..1000]);
        assert!(icon_streams(&cut).is_empty());
        let mut empty = header.to_vec();
        empty.extend(stream_record("", "N"));
        assert!(icon_streams(&empty).is_empty());
        // The first record's start past the end.
        let mut far = header.to_vec();
        far[16] = 0xFF;
        assert!(icon_streams(&far).is_empty());
    }

    /// Seen on build 20348 (CI run 51518151873): Network and the audio
    /// icon carry these ids; Safely Remove Hardware, an app with an id of
    /// its own and one with none stay.
    #[test]
    fn only_windows_own_volume_network_and_battery_are_left_out() {
        assert!(windows_own_icon("{7820AE74-23E3-4229-82C1-E41CB67D5B9C}"));
        assert!(windows_own_icon("{7820AE73-23E3-4229-82C1-E41CB67D5B9C}"));
        assert!(windows_own_icon("{7820ae75-23e3-4229-82c1-e41cb67d5b9c}"));
        assert!(!windows_own_icon("{7820AE78-23E3-4229-82C1-E41CB67D5B9C}"));
        assert!(!windows_own_icon("{1EEFBA33-6DA2-48A1-BEDF-4B10F9A104A6}"));
        assert!(!windows_own_icon(""));
        assert!(!windows_own_icon("NotifyItemIcon"));
    }

    fn record(executable: &str, tooltip: &str, promoted: bool) -> Record {
        Record {
            executable: executable.into(),
            tooltip: tooltip.into(),
            promoted,
        }
    }

    #[test]
    fn exact_tooltips_pair_first() {
        let records = [
            record(r"C:\Apps\one.exe", "Steam", true),
            record(r"C:\Apps\steam.exe", "Steam", true),
        ];
        assert_eq!(pair(&["Steam"], &records), vec![Some(0)]);
    }

    #[test]
    fn a_status_line_still_pairs() {
        let records = [record(r"C:\Apps\steam.exe", "Steam", true)];
        assert_eq!(pair(&["Steam\nOnline"], &records), vec![Some(0)]);
    }

    #[test]
    fn the_program_name_pairs_when_the_tooltip_changed() {
        let records = [record(
            r"{6D809377-6AF0-444B-8957-A3773F02200E}\Microsoft OneDrive\OneDrive.exe",
            "OneDrive",
            true,
        )];
        assert_eq!(
            pair(&["onedrive - Personal\nUp to date"], &records),
            vec![Some(0)]
        );
    }

    #[test]
    fn a_record_goes_to_one_icon() {
        let records = [record(r"C:\Apps\steam.exe", "Steam", true)];
        assert_eq!(pair(&["Steam", "Steam"], &records), vec![Some(0), None]);
    }

    #[test]
    fn an_exact_match_beats_an_earlier_weak_one() {
        // The first icon only contains the program's name; the second is
        // the record's exact tooltip and must get it.
        let records = [record(r"C:\Apps\vpn.exe", "VPN connected", true)];
        assert_eq!(
            pair(&["Work vpn tools", "VPN connected"], &records),
            vec![None, Some(0)]
        );
    }

    #[test]
    fn promoted_records_come_first() {
        let records = [
            record(r"C:\Old\steam.exe", "Steam", false),
            record(r"C:\Apps\steam.exe", "Steam", true),
        ];
        assert_eq!(pair(&["Steam"], &records), vec![Some(1)]);
    }

    #[test]
    fn no_match_means_no_picture() {
        let records = [record(r"C:\Apps\x.exe", "Discord", true)];
        assert_eq!(pair(&["Volume", ""], &records), vec![None, None]);
    }

    #[test]
    fn short_program_names_never_match_inside_words() {
        let records = [record(r"C:\Apps\go.exe", "", true)];
        assert_eq!(pair(&["Google Drive"], &records), vec![None]);
    }

    #[test]
    fn a_name_windows_prefixed_pairs_with_the_first_tooltip() {
        let records = [record(r"C:\Apps\x.exe", "Kaleo test icon", true)];
        assert_eq!(
            pair(&["Kaleo test icon Backup done"], &records),
            vec![Some(0)]
        );
        // Only at a word's end.
        assert_eq!(pair(&["Kaleo test iconic"], &records), vec![None]);
    }

    #[test]
    fn the_tooltip_drops_the_start_windows_adds() {
        // The start the dock saw first.
        assert_eq!(
            tooltip("Kaleo test icon Backup done", "Kaleo test icon"),
            "Backup done"
        );
        // A new tooltip that repeats the start, seen first by the dock.
        assert_eq!(
            tooltip(
                "Kaleo test icon Kaleo test icon renamed",
                "Kaleo test icon Kaleo test icon renamed"
            ),
            "Kaleo test icon renamed"
        );
        assert_eq!(
            tooltip("Discord Discord - 3 unread", ""),
            "Discord - 3 unread"
        );
        // A name that never changed stays whole.
        assert_eq!(tooltip("Steam", "Steam"), "Steam");
        assert_eq!(
            tooltip(
                "OneDrive - Personal\nUp to date",
                "OneDrive - Personal\nUp to date"
            ),
            "OneDrive - Personal\nUp to date"
        );
        assert_eq!(tooltip("Speakers: 50%", ""), "Speakers: 50%");
        // Short words that repeat are not a start.
        assert_eq!(tooltip("Go Go Go", ""), "Go Go Go");
        assert_eq!(tooltip("", ""), "");
    }

    #[test]
    fn plain_names_lose_invisible_characters() {
        assert_eq!(
            plain("\u{2068}Kaleo test icon\u{00A0}renamed\u{2069}\u{200E}"),
            "Kaleo test icon renamed"
        );
        assert_eq!(plain("Steam\nOnline"), "Steam\nOnline");
        assert_eq!(plain("Café 50%"), "Café 50%");
    }

    /// A 4 x 4 picture: `ink` where `shape` says, clear elsewhere.
    fn picture(pixels: [[u8; 4]; 16]) -> Vec<u8> {
        pixels.concat()
    }

    #[test]
    fn a_glyph_has_one_flat_ink() {
        const CLEAR: [u8; 4] = [0, 0, 0, 0];
        const WHITE: [u8; 4] = [255, 255, 255, 255];
        // A white shape with a soft edge, on nothing.
        let mut glyph = [CLEAR; 16];
        for at in [5, 6, 9, 10] {
            glyph[at] = WHITE;
        }
        glyph[1] = [255, 255, 255, 90];
        assert_eq!(flat_ink(&picture(glyph)), Some([255, 255, 255]));
        // A flat colour is an ink too: its luminance decides later.
        assert_eq!(
            flat_ink(&picture([[232, 89, 12, 255]; 16])),
            Some([232, 89, 12])
        );
        // A mid grey one.
        assert_eq!(
            flat_ink(&picture([[128, 128, 128, 200]; 16])),
            Some([128, 128, 128])
        );
    }

    #[test]
    fn a_picture_in_several_colours_has_none() {
        // A blue disc with a white letter: a fifth of it is the letter.
        let mut two = [[40, 90, 200, 255]; 16];
        for at in [5, 6, 9] {
            two[at] = [255, 255, 255, 255];
        }
        assert_eq!(flat_ink(&picture(two)), None);
        // A dark outline around a light fill.
        let mut outlined = [[20, 20, 20, 255]; 16];
        for at in [5, 6, 9, 10] {
            outlined[at] = [240, 240, 240, 255];
        }
        assert_eq!(flat_ink(&picture(outlined)), None);
        // Nothing to see, or not a picture.
        assert_eq!(flat_ink(&picture([[255, 255, 255, 4]; 16])), None);
        assert_eq!(flat_ink(&[]), None);
    }

    #[test]
    fn program_names_and_known_folders() {
        assert_eq!(program_name(r"C:\A\steam.exe"), Some("steam"));
        assert_eq!(program_name("steam"), Some("steam"));
        assert_eq!(program_name(r"C:\A\"), None);
        assert_eq!(
            known_folder(r"{6D809377-6AF0-444B-8957-A3773F02200E}\Steam\steam.exe"),
            Some(("6D809377-6AF0-444B-8957-A3773F02200E", r"Steam\steam.exe"))
        );
        assert_eq!(known_folder(r"C:\Steam\steam.exe"), None);
    }
}
