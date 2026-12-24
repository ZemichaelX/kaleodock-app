//! Jump lists as Windows keeps them on disk, read only. Pure parsers over
//! bytes; `win::apps::jumplist` reads the files and loads the links.
//!
//! Windows has no API that reads an app's pinned items or its own tasks
//! (`IApplicationDocumentLists` gives recent and frequent only), so these
//! come from the files the taskbar writes, in
//! `%APPDATA%\Microsoft\Windows\Recent`:
//!
//! - `AutomaticDestinations\<hash>.automaticDestinations-ms`: an OLE
//!   compound file. Its `DestList` stream lists the entries, each with a pin
//!   position (pinned) or -1 (not pinned); each entry's shortcut is the
//!   stream named by its entry number in hex.
//! - `CustomDestinations\<hash>.customDestinations-ms`: what the app set with
//!   `ICustomDestinationList`: a header, then categories (its own, a known
//!   one such as Recent, or its Tasks), each entry a class ID and a
//!   serialized shortcut (MS-SHLLINK).
//!
//! `<hash>` is [`app_id_hash`] of the app's `AppUserModelID`. The layouts are
//! not documented by Microsoft; they follow the community's description
//! (libyal "Jump lists format") and are checked here byte by byte, so a file
//! in another layout gives less, never a wrong item or a panic.

/// `CLSID_ShellLink` ({00021401-0000-0000-C000-000000000046}) as stored.
pub const LINK_CLASS: [u8; 16] = [
    0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46,
];
/// The end of a category, and of a custom destinations file.
const FOOTER: [u8; 4] = [0xAB, 0xFB, 0xBF, 0xBA];
/// More than any real list has; a count past these is malformed.
const MAX_ENTRIES: usize = 4096;
const MAX_CATEGORIES: usize = 64;

/// The reflected form of the polynomial Windows uses for jump list file
/// names (checked against two names Windows made, in the tests).
const POLY: u64 = 0x92C6_4265_D321_39A4;

const CRC_TABLE: [u64; 256] = crc_table();

const fn crc_table() -> [u64; 256] {
    let mut table = [0u64; 256];
    let mut at = 0;
    let mut byte: u64 = 0;
    while at < 256 {
        let mut crc = byte;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ POLY
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[at] = crc;
        at += 1;
        byte += 1;
    }
    table
}

fn crc64(bytes: impl IntoIterator<Item = u8>) -> u64 {
    bytes.into_iter().fold(u64::MAX, |crc, byte| {
        let low = crc.to_le_bytes()[0];
        CRC_TABLE[usize::from(low ^ byte)] ^ (crc >> 8)
    })
}

/// The name Windows gives an app's jump list files: the CRC-64 of its
/// `AppUserModelID` in upper case (UTF-16 little-endian), in hex.
#[must_use]
pub fn app_id_hash(app_id: &str) -> String {
    let upper: String = app_id
        .chars()
        .map(|c| {
            // One character for one, as Windows' own upper-casing does.
            let mut upper = c.to_uppercase();
            match (upper.next(), upper.next()) {
                (Some(one), None) => one,
                _ => c,
            }
        })
        .collect();
    let bytes = upper.encode_utf16().flat_map(u16::to_le_bytes);
    format!("{:016x}", crc64(bytes))
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let end = at.checked_add(2)?;
    bytes.get(at..end)?.try_into().ok().map(u16::from_le_bytes)
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let end = at.checked_add(4)?;
    bytes.get(at..end)?.try_into().ok().map(u32::from_le_bytes)
}

fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    String::from_utf16_lossy(&units)
}

/// The length of a serialized shortcut (MS-SHLLINK) at the start of
/// `bytes`: its header, ID list, link info, strings and extra data blocks
/// up to the terminal block. `None` if it is not one, or is cut short.
#[must_use]
pub fn link_len(bytes: &[u8]) -> Option<usize> {
    const HEADER: usize = 0x4C;
    if u32_at(bytes, 0)? != 0x4C || bytes.get(4..20)? != LINK_CLASS {
        return None;
    }
    let flags = u32_at(bytes, 0x14)?;
    let mut at = HEADER;
    if flags & 0x1 != 0 {
        // HasLinkTargetIDList: a size, then the list.
        at = at
            .checked_add(2)?
            .checked_add(usize::from(u16_at(bytes, at)?))?;
    }
    if flags & 0x2 != 0 {
        // HasLinkInfo: its size counts itself.
        let size = usize::try_from(u32_at(bytes, at)?).ok()?;
        if size < 4 {
            return None;
        }
        at = at.checked_add(size)?;
    }
    let unicode = flags & 0x80 != 0;
    // Name, relative path, working directory, arguments, icon location.
    for flag in [0x4, 0x8, 0x10, 0x20, 0x40] {
        if flags & flag != 0 {
            let count = usize::from(u16_at(bytes, at)?);
            let chars = if unicode {
                count.checked_mul(2)?
            } else {
                count
            };
            at = at.checked_add(2)?.checked_add(chars)?;
        }
    }
    // Extra data: blocks, each its size first, until one under 4 bytes.
    loop {
        let size = usize::try_from(u32_at(bytes, at)?).ok()?;
        if size < 4 {
            at = at.checked_add(4)?;
            break;
        }
        if size < 8 {
            return None;
        }
        at = at.checked_add(size)?;
    }
    (at <= bytes.len()).then_some(at)
}

/// The pinned entries of a `DestList` stream, in their pinned order: the
/// names of their shortcuts' streams (the entry number in hex). Stops at
/// the first entry that doesn't fit.
#[must_use]
pub fn pinned_streams(dest_list: &[u8]) -> Vec<String> {
    const HEADER: usize = 32;
    let Some(version) = u32_at(dest_list, 0) else {
        return Vec::new();
    };
    // Version 1 (Windows 7 and 8) has a shorter entry; 2 and later (Windows
    // 10 and 11 write 3 and 4) add 16 bytes before the path and 4 after.
    let (path_size_at, tail) = match version {
        1 => (112, 0),
        2..=6 => (128, 4),
        _ => return Vec::new(),
    };
    let count = u32_at(dest_list, 4)
        .and_then(|count| usize::try_from(count).ok())
        .unwrap_or(0)
        .min(MAX_ENTRIES);
    let mut pinned: Vec<(u32, String)> = Vec::new();
    let mut at = HEADER;
    for _ in 0..count {
        let Some(entry) = dest_entry(dest_list, at, path_size_at, tail) else {
            break;
        };
        if let Some(position) = entry.pin {
            pinned.push((position, format!("{:x}", entry.stream)));
        }
        at = entry.next;
    }
    pinned.sort_by_key(|(position, _)| *position);
    pinned.into_iter().map(|(_, stream)| stream).collect()
}

struct DestEntry {
    stream: u32,
    pin: Option<u32>,
    next: usize,
}

fn dest_entry(bytes: &[u8], at: usize, path_size_at: usize, tail: usize) -> Option<DestEntry> {
    let stream = u32_at(bytes, at.checked_add(88)?)?;
    let pin = u32_at(bytes, at.checked_add(108)?)?;
    let path_at = at.checked_add(path_size_at)?;
    let chars = usize::from(u16_at(bytes, path_at)?);
    let next = path_at
        .checked_add(2)?
        .checked_add(chars.checked_mul(2)?)?
        .checked_add(tail)?;
    if next > bytes.len() {
        return None;
    }
    Some(DestEntry {
        stream,
        // -1 is not pinned; anything else is the place in the pinned list.
        pin: (pin != u32::MAX).then_some(pin),
        next,
    })
}

/// A list Windows keeps for every app, which an app can put in its jump
/// list by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Known {
    Frequent,
    Recent,
}

/// One category of a custom destinations file. Entries are the bytes of
/// each shortcut (MS-SHLLINK); entries of any other kind are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Category<'a> {
    /// The app's own category, under its name.
    Custom {
        name: String,
        links: Vec<&'a [u8]>,
    },
    Known(Known),
    Tasks(Vec<&'a [u8]>),
}

/// What a custom destinations file holds. `complete` is false when part of
/// it couldn't be read (a cut-short file, an unknown layout).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CustomList<'a> {
    pub categories: Vec<Category<'a>>,
    pub complete: bool,
}

/// Reads a custom destinations file. Never fails: what can't be read is
/// left out and `complete` says so.
#[must_use]
pub fn custom_destinations(bytes: &[u8]) -> CustomList<'_> {
    let mut list = CustomList::default();
    let (Some(2), Some(count)) = (u32_at(bytes, 0), u32_at(bytes, 4)) else {
        return list;
    };
    let count = usize::try_from(count).unwrap_or(usize::MAX);
    if count > MAX_CATEGORIES {
        return list;
    }
    let mut at = 12;
    for _ in 0..count {
        let Some((category, next, whole)) = category(bytes, at) else {
            return list;
        };
        if let Some(category) = category {
            list.categories.push(category);
        }
        at = next;
        if !whole {
            // An entry of an unknown kind: its length isn't known, so the
            // rest of the file can't be trusted to line up.
            return list;
        }
    }
    list.complete = true;
    list
}

/// One category at `at`: the category (if it is one this reads), where the
/// next one starts, and whether every entry was read.
fn category(bytes: &[u8], at: usize) -> Option<(Option<Category<'_>>, usize, bool)> {
    let kind = u32_at(bytes, at)?;
    let at = at.checked_add(4)?;
    let (category, end, whole) = match kind {
        0 => {
            let chars = usize::from(u16_at(bytes, at)?);
            let name_at = at.checked_add(2)?;
            let name_end = name_at.checked_add(chars.checked_mul(2)?)?;
            let name = utf16(bytes.get(name_at..name_end)?);
            let (links, end, whole) = entries(bytes, name_end)?;
            (Some(Category::Custom { name, links }), end, whole)
        }
        1 => {
            let known = match u32_at(bytes, at)? {
                1 => Some(Category::Known(Known::Frequent)),
                2 => Some(Category::Known(Known::Recent)),
                _ => None,
            };
            (known, at.checked_add(4)?, true)
        }
        2 => {
            let (links, end, whole) = entries(bytes, at)?;
            (Some(Category::Tasks(links)), end, whole)
        }
        _ => return None,
    };
    let end = if bytes.get(end..end.checked_add(4)?) == Some(&FOOTER[..]) {
        end + 4
    } else {
        end
    };
    Some((category, end, whole))
}

/// A count, then that many entries: each a class ID and its object. Stops
/// at an object that isn't a shortcut (its length can't be known).
fn entries(bytes: &[u8], at: usize) -> Option<(Vec<&[u8]>, usize, bool)> {
    let count = usize::try_from(u32_at(bytes, at)?).ok()?;
    if count > MAX_ENTRIES {
        return None;
    }
    let mut at = at.checked_add(4)?;
    let mut links = Vec::new();
    for _ in 0..count {
        let class = bytes.get(at..at.checked_add(16)?)?;
        if class != LINK_CLASS {
            return Some((links, at, false));
        }
        let start = at + 16;
        let len = link_len(bytes.get(start..)?)?;
        let end = start.checked_add(len)?;
        links.push(bytes.get(start..end)?);
        at = end;
    }
    Some((links, at, true))
}

/// What a jump list item is, for its icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    File,
    Folder,
    /// A web page (a browser's pinned or recent page).
    Web,
    /// One of the app's tasks.
    Task,
    /// A task that opens a private window (`InPrivate`, Incognito).
    Private,
}

/// Whether `path` names a place on another computer by its form alone: a
/// UNC path (`\\server\share\...`, also as `\\?\UNC\server\...`). A
/// drive letter may be a network drive too; only Windows knows that
/// (`GetDriveTypeW`, which asks the PC, not the network).
///
/// Asking Windows anything about a file there can wait for as long as the
/// other computer stays silent, so nothing is asked about one (KD-281).
#[must_use]
pub fn is_unc(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    if lower.starts_with(r"\\?\unc\") {
        return true;
    }
    // `\\?\C:\...` and `\\.\...` are this PC's own.
    lower.starts_with(r"\\") && !lower.starts_with(r"\\?\") && !lower.starts_with(r"\\.\")
}

/// The drive of a path that starts with one (`C:\`), as its root: what
/// `GetDriveTypeW` takes.
#[must_use]
pub fn drive_root(path: &str) -> Option<String> {
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    let mut letters = path.chars();
    let drive = letters.next().filter(char::is_ascii_alphabetic)?;
    (letters.next() == Some(':')).then(|| format!("{drive}:\\"))
}

/// A guess at whether `path` is a folder, from its name alone: the last
/// part has no extension. For an item on a network share, where Windows
/// is not asked. A wrong guess only shows the other icon; the item opens
/// the same.
#[must_use]
pub fn looks_like_folder(path: &str) -> bool {
    let last = path
        .trim_end_matches(['\\', '/'])
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or_default();
    !last.is_empty() && !last.trim_start_matches('.').contains('.')
}

/// The last part of a path: the name shown for an item Windows is not
/// asked about.
#[must_use]
pub fn last_part(path: &str) -> &str {
    path.trim_end_matches(['\\', '/'])
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(path)
}

/// The kind of an item that opens `file` with `arguments`: a task, a web
/// page, a folder or a file.
#[must_use]
pub fn item_kind(file: &str, arguments: &str, folder: bool, task: bool) -> ItemKind {
    let arguments = arguments.to_ascii_lowercase();
    if task {
        let private = ["incognito", "inprivate", "private-window", "-private"]
            .iter()
            .any(|flag| arguments.contains(flag));
        return if private {
            ItemKind::Private
        } else {
            ItemKind::Task
        };
    }
    let web = |text: &str| {
        let text = text.to_ascii_lowercase();
        text.contains("http://") || text.contains("https://")
    };
    if web(file) || web(&arguments) {
        ItemKind::Web
    } else if folder {
        ItemKind::Folder
    } else {
        ItemKind::File
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_app_ids_as_windows_names_the_files() {
        // Names Windows gave these apps' jump list files.
        assert_eq!(
            app_id_hash("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\notepad.exe"),
            "9b9cdc69c1c24e2b"
        );
        assert_eq!(
            app_id_hash("Microsoft.Windows.Explorer"),
            "f01b4d95cf55d32a"
        );
        // Case doesn't matter.
        assert_eq!(
            app_id_hash("microsoft.windows.explorer"),
            "f01b4d95cf55d32a"
        );
    }

    fn utf16_bytes(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    /// A shortcut with an ID list, arguments (Unicode) and one extra block.
    fn link(arguments: &str) -> Vec<u8> {
        let mut out = vec![0u8; 0x4C];
        out[0] = 0x4C;
        out[4..20].copy_from_slice(&LINK_CLASS);
        let flags: u32 = 0x1 | 0x20 | 0x80;
        out[0x14..0x18].copy_from_slice(&flags.to_le_bytes());
        // ID list: 6 bytes (one 4-byte item, then the terminator).
        out.extend_from_slice(&6u16.to_le_bytes());
        out.extend_from_slice(&[4, 0, 0x1F, 0x50, 0, 0]);
        let chars = u16::try_from(arguments.encode_utf16().count()).unwrap_or(0);
        out.extend_from_slice(&chars.to_le_bytes());
        out.extend_from_slice(&utf16_bytes(arguments));
        // One 12-byte extra block, then the terminal block.
        out.extend_from_slice(&12u32.to_le_bytes());
        out.extend_from_slice(&[0xA0, 0, 0, 0, 1, 2, 3, 4]);
        out.extend_from_slice(&0u32.to_le_bytes());
        out
    }

    #[test]
    fn measures_a_shortcut() {
        let bytes = link("--incognito");
        assert_eq!(link_len(&bytes), Some(bytes.len()));
        // Followed by anything: the length is still the shortcut's.
        let mut longer = bytes.clone();
        longer.extend_from_slice(&[9; 40]);
        assert_eq!(link_len(&longer), Some(bytes.len()));
        // Cut anywhere, it is not a shortcut.
        for end in 0..bytes.len() {
            assert_eq!(link_len(&bytes[..end]), None, "cut at {end}");
        }
        // Not a shortcut's header.
        let mut wrong = bytes;
        wrong[5] ^= 0xFF;
        assert_eq!(link_len(&wrong), None);
    }

    #[test]
    fn rejects_a_shortcut_with_impossible_sizes() {
        let mut bytes = link("");
        // A link info size under 4.
        let flags: u32 = 0x2;
        bytes[0x14..0x18].copy_from_slice(&flags.to_le_bytes());
        bytes.truncate(0x4C);
        bytes.extend_from_slice(&2u32.to_le_bytes());
        assert_eq!(link_len(&bytes), None);
        // An extra block of 5 bytes.
        let mut bytes = vec![0u8; 0x4C];
        bytes[0] = 0x4C;
        bytes[4..20].copy_from_slice(&LINK_CLASS);
        bytes.extend_from_slice(&5u32.to_le_bytes());
        bytes.extend_from_slice(&[0; 8]);
        assert_eq!(link_len(&bytes), None);
        // A size so large the sum overflows.
        let mut bytes = vec![0u8; 0x4C];
        bytes[0] = 0x4C;
        bytes[4..20].copy_from_slice(&LINK_CLASS);
        bytes.extend_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(link_len(&bytes), None);
    }

    /// A `DestList` of `version` with entries (stream number, pin).
    fn dest_list(version: u32, entries: &[(u32, Option<u32>)]) -> Vec<u8> {
        let mut out = vec![0u8; 32];
        out[0..4].copy_from_slice(&version.to_le_bytes());
        let count = u32::try_from(entries.len()).unwrap_or(0);
        out[4..8].copy_from_slice(&count.to_le_bytes());
        for &(stream, pin) in entries {
            let mut entry = vec![0u8; if version == 1 { 112 } else { 128 }];
            entry[88..92].copy_from_slice(&stream.to_le_bytes());
            entry[108..112].copy_from_slice(&pin.unwrap_or(u32::MAX).to_le_bytes());
            let path = utf16_bytes("C:\\a.txt");
            entry.extend_from_slice(&8u16.to_le_bytes());
            entry.extend_from_slice(&path);
            if version != 1 {
                entry.extend_from_slice(&[0; 4]);
            }
            out.extend_from_slice(&entry);
        }
        out
    }

    #[test]
    fn finds_the_pinned_entries_in_order() {
        let entries = [(1, None), (0x1F, Some(1)), (3, Some(0)), (4, None)];
        for version in [1, 3, 4] {
            let bytes = dest_list(version, &entries);
            assert_eq!(pinned_streams(&bytes), vec!["3", "1f"], "version {version}");
        }
        assert!(pinned_streams(&dest_list(4, &[(1, None)])).is_empty());
        // An unknown version gives nothing rather than a guess.
        assert!(pinned_streams(&dest_list(9, &entries)).is_empty());
        assert!(pinned_streams(&[]).is_empty());
    }

    #[test]
    fn a_cut_dest_list_gives_the_entries_before_the_cut() {
        let bytes = dest_list(4, &[(3, Some(0)), (5, Some(1))]);
        let first_end = 32 + 128 + 2 + 16 + 4;
        assert_eq!(pinned_streams(&bytes[..first_end]), vec!["3"]);
        for end in 0..bytes.len() {
            assert!(pinned_streams(&bytes[..end]).len() <= 2);
        }
        // A count far past what is there.
        let mut lying = bytes;
        lying[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(pinned_streams(&lying), vec!["3", "5"]);
    }

    /// A custom destinations file: a "Most visited" category of two links,
    /// the known Recent category, and two tasks, each category footed.
    fn custom_file() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        let name = "Most visited";
        let chars = u16::try_from(name.len()).unwrap_or(0);
        out.extend_from_slice(&chars.to_le_bytes());
        out.extend_from_slice(&utf16_bytes(name));
        out.extend_from_slice(&2u32.to_le_bytes());
        for arguments in ["https://a.example", "https://b.example"] {
            out.extend_from_slice(&LINK_CLASS);
            out.extend_from_slice(&link(arguments));
        }
        out.extend_from_slice(&FOOTER);
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&FOOTER);
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&2u32.to_le_bytes());
        for arguments in ["", "--incognito"] {
            out.extend_from_slice(&LINK_CLASS);
            out.extend_from_slice(&link(arguments));
        }
        out.extend_from_slice(&FOOTER);
        out
    }

    #[test]
    fn reads_categories_and_tasks() {
        let bytes = custom_file();
        let list = custom_destinations(&bytes);
        assert!(list.complete);
        assert_eq!(list.categories.len(), 3);
        let first = link("https://a.example");
        assert!(matches!(
            &list.categories[0],
            Category::Custom { name, links }
                if name == "Most visited" && links.len() == 2 && links[0] == &first[..]
        ));
        assert_eq!(list.categories[1], Category::Known(Known::Recent));
        let incognito = link("--incognito");
        assert!(matches!(
            &list.categories[2],
            Category::Tasks(tasks) if tasks.len() == 2 && tasks[1] == &incognito[..]
        ));
    }

    #[test]
    fn reads_categories_without_footers() {
        let bytes: Vec<u8> = {
            let mut out = Vec::new();
            out.extend_from_slice(&2u32.to_le_bytes());
            out.extend_from_slice(&2u32.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&1u32.to_le_bytes());
            out.extend_from_slice(&1u32.to_le_bytes());
            out.extend_from_slice(&2u32.to_le_bytes());
            out.extend_from_slice(&1u32.to_le_bytes());
            out.extend_from_slice(&LINK_CLASS);
            out.extend_from_slice(&link(""));
            out
        };
        let list = custom_destinations(&bytes);
        assert!(list.complete);
        assert_eq!(list.categories[0], Category::Known(Known::Frequent));
        assert!(matches!(&list.categories[1], Category::Tasks(tasks) if tasks.len() == 1));
    }

    #[test]
    fn a_cut_or_odd_custom_file_never_panics_and_says_so() {
        let bytes = custom_file();
        for end in 0..bytes.len() {
            let list = custom_destinations(&bytes[..end]);
            // The last footer is all that may be missing for a whole read.
            if end + FOOTER.len() < bytes.len() {
                assert!(!list.complete, "cut at {end}");
            }
            assert!(list.categories.len() <= 3);
        }
        // Every single byte changed: still no panic.
        for at in 0..bytes.len() {
            let mut odd = bytes.clone();
            odd[at] ^= 0x5A;
            let _ = custom_destinations(&odd);
        }
        // An entry that isn't a shortcut: what came before it is kept.
        let mut other = bytes;
        let first_class = 12 + 4 + 2 + 24 + 4;
        other[first_class] ^= 0xFF;
        let list = custom_destinations(&other);
        assert!(!list.complete);
        assert!(matches!(&list.categories[0], Category::Custom { links, .. } if links.is_empty()));
        // Not a custom destinations file at all.
        assert_eq!(custom_destinations(b"hello"), CustomList::default());
    }

    #[test]
    fn tells_items_apart() {
        assert_eq!(
            item_kind("C:\\chrome.exe", "--x -- https://a.example", false, false),
            ItemKind::Web
        );
        assert_eq!(
            item_kind("https://a.example", "", false, false),
            ItemKind::Web
        );
        assert_eq!(item_kind("C:\\Projects", "", true, false), ItemKind::Folder);
        assert_eq!(item_kind("C:\\a.txt", "", false, false), ItemKind::File);
        assert_eq!(
            item_kind("C:\\chrome.exe", "--incognito", false, true),
            ItemKind::Private
        );
        assert_eq!(
            item_kind("C:\\msedge.exe", "-inprivate", false, true),
            ItemKind::Private
        );
        assert_eq!(
            item_kind("C:\\firefox.exe", "-private-window", false, true),
            ItemKind::Private
        );
        assert_eq!(item_kind("C:\\chrome.exe", "", false, true), ItemKind::Task);
    }

    #[test]
    fn a_path_on_another_computer_is_known_by_its_form() {
        assert!(is_unc(r"\\nas\films\holiday.mp4"));
        assert!(is_unc(r"\\NAS"));
        assert!(is_unc(r"\\?\UNC\nas\films\holiday.mp4"));
        assert!(is_unc(r"\\10.0.0.5\share\a.txt"));
        // This PC's own, in the long form and as a device.
        assert!(!is_unc(r"\\?\C:\Users\me\a.txt"));
        assert!(!is_unc(r"\\.\pipe\name"));
        assert!(!is_unc(r"C:\Users\me\a.txt"));
        assert!(!is_unc("https://example.com/a"));
        assert!(!is_unc(""));
    }

    #[test]
    fn the_drive_of_a_path_is_what_windows_is_asked_about() {
        assert_eq!(drive_root(r"Z:\work\plan.docx").as_deref(), Some(r"Z:\"));
        assert_eq!(drive_root(r"c:\a").as_deref(), Some(r"c:\"));
        assert_eq!(drive_root(r"\\?\D:\a").as_deref(), Some(r"D:\"));
        assert_eq!(drive_root(r"\\nas\films"), None);
        assert_eq!(drive_root("notes.txt"), None);
        assert_eq!(drive_root(""), None);
    }

    #[test]
    fn a_network_item_is_named_and_judged_from_its_path_alone() {
        assert_eq!(last_part(r"\\nas\films\holiday.mp4"), "holiday.mp4");
        assert_eq!(last_part(r"\\nas\films\"), "films");
        assert_eq!(last_part("notes.txt"), "notes.txt");
        assert!(looks_like_folder(r"\\nas\films"));
        assert!(looks_like_folder(r"\\nas\films\"));
        assert!(looks_like_folder(r"Z:\work\.git"));
        assert!(!looks_like_folder(r"\\nas\films\holiday.mp4"));
        assert!(!looks_like_folder(r"Z:\work\plan.v2.docx"));
        assert!(!looks_like_folder(""));
    }
}
