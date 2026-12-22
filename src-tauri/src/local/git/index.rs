//! `.git/index`: the files git follows, with the size and date each had
//! when git last looked. That tells which ones changed without reading them.

use std::collections::HashMap;

use super::store::Id;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// From the repository's folder, with "/".
    pub path: String,
    pub id: Id,
    /// Seconds and nanoseconds since 1970, and the size's lowest 32 bits.
    pub changed: (u32, u32),
    pub size: u32,
    /// Two sides of a merge haven't been settled for it.
    pub torn: bool,
    /// Git is told not to look at it, or it is another repository or a link.
    pub skip: bool,
}

#[derive(Debug, Default)]
pub struct Index {
    /// By path.
    pub entries: Vec<Entry>,
    /// The folders whose entries all are what this tree has.
    pub trees: HashMap<String, Id>,
}

fn word(bytes: &[u8], from: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        bytes.get(from..from + 4)?.try_into().ok()?,
    ))
}

/// None for one this can't read: split over two files, or damaged.
pub fn parse(bytes: &[u8], wide: usize) -> Option<Index> {
    if bytes.get(..4)? != b"DIRC" {
        return None;
    }
    let version = word(bytes, 4)?;
    let count = word(bytes, 8)?;
    if !(2..=4).contains(&version) {
        return None;
    }
    let mut index = Index::default();
    let mut at = 12;
    let mut before: Vec<u8> = Vec::new();
    for _ in 0..count {
        let start = at;
        let look = word(bytes, at + 24)?;
        let changed = (word(bytes, at + 8)?, word(bytes, at + 12)?);
        let size = word(bytes, at + 36)?;
        let id = Id::new(bytes.get(at + 40..at + 40 + wide)?)?;
        at += 40 + wide;
        let flags = word(bytes, at).map(|flags| flags >> 16)?;
        at += 2;
        let mut more = 0;
        if version > 2 && flags & 0x4000 != 0 {
            more = word(bytes, at).map(|more| more >> 16)?;
            at += 2;
        }
        let path = if version == 4 {
            // Only what differs from the path before it.
            let mut cut = 0_usize;
            loop {
                let byte = *bytes.get(at)?;
                at += 1;
                cut = cut << 7 | usize::from(byte & 0x7f);
                if byte < 0x80 {
                    break;
                }
                cut = cut.checked_add(1).filter(|cut| *cut < 1 << 40)?;
            }
            let end = at + bytes.get(at..)?.iter().position(|&byte| byte == 0)?;
            before.truncate(before.len().checked_sub(cut)?);
            before.extend_from_slice(&bytes[at..end]);
            at = end + 1;
            before.clone()
        } else {
            let end = at + bytes.get(at..)?.iter().position(|&byte| byte == 0)?;
            let path = bytes[at..end].to_vec();
            // Entries are padded with one to eight zeros.
            at = start + (end - start + 8) / 8 * 8;
            path
        };
        index.entries.push(Entry {
            path: String::from_utf8_lossy(&path).into_owned(),
            id,
            changed,
            size,
            torn: flags >> 12 & 3 != 0,
            // Said to be unchanged, not checked out; and anything but a file.
            skip: flags & 0x8000 != 0 || more & 0x4000 != 0 || look >> 12 != 0o10,
        });
    }
    while let (Some(name), Some(size)) = (bytes.get(at..at + 4), word(bytes, at + 4)) {
        // The rest is the checksum.
        if at + wide >= bytes.len() {
            break;
        }
        let body = bytes.get(at + 8..at + 8 + size as usize)?;
        match name {
            b"TREE" => index.trees = trees(body, wide).unwrap_or_default(),
            b"link" => return None,
            _ => {}
        }
        at += 8 + size as usize;
    }
    Some(index)
}

fn trees(mut left: &[u8], wide: usize) -> Option<HashMap<String, Id>> {
    let mut found = HashMap::new();
    // The folders above, with how many of their folders are still to come.
    let mut above: Vec<(String, usize)> = Vec::new();
    while !left.is_empty() {
        let end = left.iter().position(|&byte| byte == 0)?;
        let name = String::from_utf8_lossy(&left[..end]).into_owned();
        left = &left[end + 1..];
        let end = left.iter().position(|&byte| byte == b'\n')?;
        let (count, folders) = std::str::from_utf8(&left[..end]).ok()?.split_once(' ')?;
        left = &left[end + 1..];
        while above.last().is_some_and(|(_, left)| *left == 0) {
            above.pop();
        }
        let path = match above.last_mut() {
            Some((folder, left)) => {
                *left -= 1;
                format!("{folder}{name}/")
            }
            None => String::new(),
        };
        // -1: something in it changed since.
        if !count.starts_with('-') {
            let (id, rest) = left.split_at_checked(wide)?;
            found.insert(path.clone(), Id::new(id)?);
            left = rest;
        }
        above.push((path, folders.parse().ok()?));
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_folders() {
        let mut body = b"\x003 2\n".to_vec();
        body.extend([1; 20]);
        body.extend(b"a\x001 1\n");
        body.extend([2; 20]);
        body.extend(b"b\x00-1 0\n");
        body.extend(b"c\x001 0\n");
        body.extend([3; 20]);
        let read = trees(&body, 20).unwrap_or_default();
        assert_eq!(read.get(""), Id::new(&[1; 20]).as_ref());
        assert_eq!(read.get("a/"), Id::new(&[2; 20]).as_ref());
        assert_eq!(read.get("a/b/"), None);
        assert_eq!(read.get("c/"), Id::new(&[3; 20]).as_ref());
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        assert!(parse(b"DIRC\0\0\0\x09\0\0\0\0", 20).is_none());
        assert!(parse(b"DIRC\0\0\0\x02\0\0\0\x01", 20).is_none());
        assert!(parse(b"", 20).is_none());
    }
}
