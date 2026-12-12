//! The taskbar's pinned items, as Explorer keeps them in the registry
//! (`HKCU\...\Explorer\Taskband`, value `Favorites`), read only.
//!
//! The format is undocumented, so it is read defensively. Each entry is a
//! flag byte, a 4-byte little-endian size, then that many bytes of shell
//! item ID list (the item: a shortcut in the pinned folder, or a Store
//! app in `shell:AppsFolder`); a flag byte of 0xFF ends the list. The
//! entries are in taskbar order. Anything that doesn't fit stops the read
//! and keeps what was read before it.
//!
//! A packaged app's item carries its App User Model ID as text. Should an
//! item not open as a shell item (a layout this reader doesn't know),
//! [`packaged_aumids`] still finds those IDs, with where they are in the
//! list, so the pin keeps its place.

const END: u8 = 0xFF;

/// The ID lists of the pinned items, in taskbar order, each with where it
/// starts in `blob`.
#[must_use]
pub fn pinned_id_lists(blob: &[u8]) -> Vec<(usize, Vec<u8>)> {
    let mut items = Vec::new();
    let mut at = 0;
    while let Some(&flag) = blob.get(at) {
        if flag == END {
            break;
        }
        let Some(size) = blob
            .get(at + 1..at + 5)
            .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
            .map(u32::from_le_bytes)
            .and_then(|size| usize::try_from(size).ok())
        else {
            break;
        };
        let Some(list) = blob.get(at + 5..at + 5 + size) else {
            break;
        };
        if is_id_list(list) {
            items.push((at, list.to_vec()));
        }
        at += 5 + size;
    }
    items
}

/// A well-formed ITEMIDLIST: items that each start with their 2-byte size,
/// ending in a zero size, all inside `bytes`, with at least one item.
fn is_id_list(bytes: &[u8]) -> bool {
    let mut at = 0;
    let mut count = 0;
    loop {
        let Some(size) = bytes
            .get(at..at + 2)
            .and_then(|pair| <[u8; 2]>::try_from(pair).ok())
            .map(u16::from_le_bytes)
        else {
            return false;
        };
        if size == 0 {
            return count > 0;
        }
        if size < 2 {
            return false;
        }
        at += usize::from(size);
        count += 1;
    }
}

/// Whether `text` is a packaged app's App User Model ID:
/// `<name>_<publisher id>!<app id>`, where the publisher ID is 13 lowercase
/// letters and digits (for example `Microsoft.WindowsAlarms_8wekyb3d8bbwe!App`).
#[must_use]
pub fn is_packaged_aumid(text: &str) -> bool {
    let Some((family, app)) = text.split_once('!') else {
        return false;
    };
    let Some((name, publisher)) = family.rsplit_once('_') else {
        return false;
    };
    let name_ok = (3..=50).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    let publisher_ok = publisher.len() == 13
        && publisher
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    let app_ok = (1..=64).contains(&app.len())
        && app.bytes().next().is_some_and(|b| b.is_ascii_alphabetic())
        && app
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_');
    name_ok && publisher_ok && app_ok
}

/// Every packaged app ID written in `blob` (as UTF-16 or as single bytes,
/// at any alignment), in order, each once, with where it starts. The text
/// before an ID can happen to look like part of it (a length that reads as
/// a letter), so each comes as its possible readings, longest first: the
/// caller keeps the one Windows knows.
#[must_use]
pub fn packaged_aumids(blob: &[u8]) -> Vec<(usize, Vec<String>)> {
    let mut found: Vec<(usize, Vec<String>)> = Vec::new();
    // Single bytes, then UTF-16 at even and at odd offsets (an entry's ID
    // list starts 5 bytes in, so its text can sit at odd offsets).
    for (width, start) in [(1, 0), (2, 0), (2, 1)] {
        let mut run = String::new();
        let mut run_at = start;
        let mut at = start;
        while let Some(unit) = blob.get(at..at + width) {
            let byte = match unit {
                [b] | [b, 0] => Some(*b).filter(|&b| is_id_char(b)),
                _ => None,
            };
            if let Some(b) = byte {
                if run.is_empty() {
                    run_at = at;
                }
                run.push(char::from(b));
            } else {
                take_aumid(&mut run, run_at, &mut found);
            }
            at += width;
        }
        take_aumid(&mut run, run_at, &mut found);
    }
    found.sort();
    let mut seen: Vec<String> = Vec::new();
    found.retain(|(_, readings)| {
        let readings: Vec<String> = readings.iter().map(|id| id.to_ascii_lowercase()).collect();
        let new = !readings.iter().any(|id| seen.contains(id));
        seen.extend(readings);
        new
    });
    found
}

fn is_id_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'!')
}

/// Keeps the readings of a run of ID characters that are app IDs: the
/// whole run, and the run without its first one or two characters.
fn take_aumid(run: &mut String, at: usize, found: &mut Vec<(usize, Vec<String>)>) {
    if run.contains('!') {
        let readings: Vec<String> = (0..run.len().min(3))
            .map(|skip| &run[skip..])
            .filter(|reading| is_packaged_aumid(reading))
            .map(str::to_owned)
            .collect();
        if !readings.is_empty() {
            found.push((at, readings));
        }
    }
    run.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An ID list with one item per entry of `items`, as bytes.
    fn id_list(items: &[&[u8]]) -> Vec<u8> {
        let mut list = Vec::new();
        for item in items {
            let size = u16::try_from(item.len() + 2).unwrap_or(u16::MAX);
            list.extend_from_slice(&size.to_le_bytes());
            list.extend_from_slice(item);
        }
        list.extend_from_slice(&[0, 0]);
        list
    }

    fn entry(list: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0];
        let size = u32::try_from(list.len()).unwrap_or(u32::MAX);
        bytes.extend_from_slice(&size.to_le_bytes());
        bytes.extend_from_slice(list);
        bytes
    }

    #[test]
    fn reads_every_pin_in_order() {
        let shortcut = id_list(&[b"\x1f\x80root", b"\x31\x00Users", b"\x32\x00Edge.lnk"]);
        let store = id_list(&[b"\x1f\x80apps", b"\x00calculator"]);
        let mut blob = entry(&shortcut);
        blob.extend(entry(&store));
        blob.push(END);
        let store_at = 5 + shortcut.len();
        assert_eq!(
            pinned_id_lists(&blob),
            vec![(0, shortcut), (store_at, store)]
        );
    }

    #[test]
    fn nothing_pinned() {
        assert!(pinned_id_lists(&[END]).is_empty());
        assert!(pinned_id_lists(&[]).is_empty());
    }

    #[test]
    fn keeps_what_it_read_before_a_damaged_entry() {
        let first = id_list(&[b"\x1f\x80one"]);
        let mut blob = entry(&first);
        // Says 500 bytes follow; there are 3.
        blob.extend_from_slice(&[0, 0xF4, 0x01, 0, 0, 1, 2, 3]);
        assert_eq!(pinned_id_lists(&blob), vec![(0, first)]);
    }

    #[test]
    fn skips_an_entry_that_is_not_an_id_list() {
        let good = id_list(&[b"\x1f\x80good"]);
        // Its first item claims to run past the end.
        let bad = vec![0x40, 0, 1, 2, 3, 0, 0];
        let mut blob = entry(&bad);
        blob.extend(entry(&good));
        blob.push(END);
        assert_eq!(pinned_id_lists(&blob), vec![(5 + bad.len(), good)]);
    }

    #[test]
    fn an_empty_id_list_is_not_a_pin() {
        assert!(pinned_id_lists(&entry(&[0, 0])).is_empty());
    }

    fn utf16(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn knows_a_packaged_app_id_when_it_sees_one() {
        assert!(is_packaged_aumid(
            "Microsoft.WindowsAlarms_8wekyb3d8bbwe!App"
        ));
        assert!(is_packaged_aumid(
            "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"
        ));
        assert!(is_packaged_aumid(
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"
        ));
        // A program's ID, the Explorer ID, and near misses.
        assert!(!is_packaged_aumid("Microsoft.Windows.Explorer"));
        assert!(!is_packaged_aumid("Microsoft.WindowsAlarms_8wekyb3d8bbwe"));
        assert!(!is_packaged_aumid(
            "Microsoft.WindowsAlarms_8WEKYB3D8BBWE!App"
        ));
        assert!(!is_packaged_aumid(
            "Microsoft.WindowsAlarms_8wekyb3d8bbw!App"
        ));
        assert!(!is_packaged_aumid(
            "Microsoft.WindowsAlarms_8wekyb3d8bbwe!1App"
        ));
    }

    fn readings(text: &str) -> Vec<String> {
        (0..3).map(|skip| text[skip..].to_owned()).collect()
    }

    #[test]
    fn finds_app_ids_in_order_at_any_alignment() {
        let mut blob = vec![0, 0x2A, 0, 0, 0];
        // UTF-16 at an odd offset, preceded by a length that reads as "A".
        blob.extend(utf16("A"));
        blob.extend(utf16("Microsoft.WindowsAlarms_8wekyb3d8bbwe!App"));
        blob.extend([0, 0, 7]);
        let clock_at = 5;
        // UTF-16 at an even offset.
        let spotify_at = blob.len() + 1;
        blob.push(1);
        blob.extend(utf16("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"));
        // Single bytes, and the clock again in other case: listed once.
        blob.extend([0, 9]);
        let whatsapp_at = blob.len();
        blob.extend(b"5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App");
        blob.extend([0]);
        blob.extend(utf16("MICROSOFT.WINDOWSALARMS_8wekyb3d8bbwe!App"));
        let clock = "Microsoft.WindowsAlarms_8wekyb3d8bbwe!App";
        let spotify = "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify";
        let whatsapp = "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App";
        assert_eq!(
            packaged_aumids(&blob),
            vec![
                (clock_at, readings(&format!("A{clock}"))),
                (spotify_at, readings(spotify)),
                (whatsapp_at, readings(whatsapp)),
            ]
        );
    }

    #[test]
    fn no_app_ids_in_a_list_of_shortcuts() {
        let shortcut = id_list(&[b"\x1f\x80root", b"\x32\x00Code.lnk", b"\x32\x00x!y_z"]);
        assert!(packaged_aumids(&entry(&shortcut)).is_empty());
    }
}
