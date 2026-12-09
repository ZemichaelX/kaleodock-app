//! The taskbar's pinned items, as Explorer keeps them in the registry
//! (`HKCU\...\Explorer\Taskband`, value `Favorites`), read only.
//!
//! The format is undocumented, so it is read defensively. Each entry is a
//! flag byte, a 4-byte little-endian size, then that many bytes of shell
//! item ID list (the item: a shortcut in the pinned folder, or a Store
//! app in `shell:AppsFolder`); a flag byte of 0xFF ends the list. The
//! entries are in taskbar order. Anything that doesn't fit stops the read
//! and keeps what was read before it.

const END: u8 = 0xFF;

/// The ID lists of the pinned items, in taskbar order.
#[must_use]
pub fn pinned_id_lists(blob: &[u8]) -> Vec<Vec<u8>> {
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
            items.push(list.to_vec());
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
        assert_eq!(pinned_id_lists(&blob), vec![shortcut, store]);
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
        assert_eq!(pinned_id_lists(&blob), vec![first]);
    }

    #[test]
    fn skips_an_entry_that_is_not_an_id_list() {
        let good = id_list(&[b"\x1f\x80good"]);
        // Its first item claims to run past the end.
        let bad = vec![0x40, 0, 1, 2, 3, 0, 0];
        let mut blob = entry(&bad);
        blob.extend(entry(&good));
        blob.push(END);
        assert_eq!(pinned_id_lists(&blob), vec![good]);
    }

    #[test]
    fn an_empty_id_list_is_not_a_pin() {
        assert!(pinned_id_lists(&entry(&[0, 0])).is_empty());
    }
}
