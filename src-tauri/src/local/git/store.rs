//! Reads commits, folders and files out of a repository's `.git`, straight
//! from the files there. Nothing is written, and git itself isn't run.

use std::collections::{BinaryHeap, HashMap};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use flate2::read::ZlibDecoder;
use kaleo_core::outside;

/// Bigger ones aren't worth counting lines in.
pub const BIG: u64 = 4 * 1024 * 1024;
/// How deep a chain of changes may go; git makes them 50 deep at most, and
/// 250 when told to.
const DEEP: usize = 300;
/// How many commits are looked at for "2 ahead".
const FAR: usize = 20_000;

/// An object's name: 20 bytes, or 32 in a SHA-256 repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Id([u8; 32]);

impl Id {
    pub fn new(bytes: &[u8]) -> Option<Self> {
        let mut id = [0; 32];
        id.get_mut(..bytes.len())?.copy_from_slice(bytes);
        Some(Self(id))
    }

    pub fn parse(hex: &str) -> Option<Self> {
        let hex = hex.trim();
        if !matches!(hex.len(), 40 | 64) || !hex.is_ascii() {
            return None;
        }
        let bytes = (0..hex.len() / 2)
            .map(|at| u8::from_str_radix(&hex[2 * at..2 * at + 2], 16))
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        Self::new(&bytes)
    }

    pub fn hex(&self, bytes: usize) -> String {
        use std::fmt::Write;
        self.0
            .iter()
            .take(bytes)
            .fold(String::new(), |mut hex, byte| {
                let _ = write!(hex, "{byte:02x}");
                hex
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Commit,
    Tree,
    Blob,
    Tag,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub tree: Id,
    pub parents: Vec<Id>,
    pub author: String,
    pub email: String,
    /// When it was made, seconds since 1970.
    pub at: i64,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Child {
    pub name: String,
    pub id: Id,
    pub folder: bool,
    /// Another repository inside this one.
    pub module: bool,
}

struct Pack {
    index: File,
    data: File,
    /// How many objects have a first byte up to this one.
    upto: Vec<u32>,
}

pub struct Store {
    folders: Vec<PathBuf>,
    packs: Vec<Pack>,
    /// How long an id is, 20 or 32.
    pub wide: usize,
}

fn at<const N: usize>(file: &mut File, from: u64) -> Option<[u8; N]> {
    let mut bytes = [0; N];
    file.seek(SeekFrom::Start(from)).ok()?;
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

impl Pack {
    fn open(index: &Path) -> Option<Self> {
        let data = File::open(index.with_extension("pack")).ok()?;
        let mut index = File::open(index).ok()?;
        // Version 2, the only one written since 2007.
        if at::<8>(&mut index, 0)? != *b"\xfftOc\0\0\0\x02" {
            return None;
        }
        let table = at::<1024>(&mut index, 8)?;
        let upto = table
            .chunks_exact(4)
            .filter_map(|word| word.try_into().ok().map(u32::from_be_bytes))
            .collect();
        Some(Self { index, data, upto })
    }

    /// Where in the pack an object starts.
    fn find(&mut self, id: &Id, wide: usize) -> Option<u64> {
        let first = usize::from(id.0[0]);
        let mut low = if first == 0 {
            0
        } else {
            u64::from(*self.upto.get(first - 1)?)
        };
        let mut high = u64::from(*self.upto.get(first)?);
        let all = u64::from(*self.upto.last()?);
        let long = wide as u64;
        let names = 8 + 1024;
        while low < high {
            let middle = low.midpoint(high);
            let mut name = vec![0; wide];
            self.index
                .seek(SeekFrom::Start(names + middle * long))
                .ok()?;
            self.index.read_exact(&mut name).ok()?;
            match name.as_slice().cmp(&id.0[..wide]) {
                std::cmp::Ordering::Less => low = middle + 1,
                std::cmp::Ordering::Greater => high = middle,
                std::cmp::Ordering::Equal => {
                    // Behind the names a checksum each, then the places.
                    let places = names + all * (long + 4);
                    let place = u32::from_be_bytes(at::<4>(&mut self.index, places + middle * 4)?);
                    if place >> 31 == 0 {
                        return Some(place.into());
                    }
                    let far = u64::from(place & 0x7fff_ffff);
                    return at::<8>(&mut self.index, places + all * 4 + far * 8)
                        .map(u64::from_be_bytes);
                }
            }
        }
        None
    }
}

/// Unpacks at most `size` bytes; none when there are fewer or it is too big.
fn unpack(from: impl Read, size: u64) -> Option<Vec<u8>> {
    if size > BIG {
        return None;
    }
    let mut data = Vec::new();
    ZlibDecoder::new(from)
        .take(size)
        .read_to_end(&mut data)
        .ok()?;
    (data.len() as u64 == size).then_some(data)
}

/// Takes a number written seven bits at a time, the lowest first.
fn number(bytes: &mut &[u8]) -> Option<usize> {
    let (mut value, mut shift) = (0_usize, 0);
    loop {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= usize::from(byte & 0x7f).checked_shl(shift)?;
        shift += 7;
        if byte < 0x80 {
            return Some(value);
        }
    }
}

/// The new text from an old one and the changes to it.
fn patch(old: &[u8], mut changes: &[u8]) -> Option<Vec<u8>> {
    let from = number(&mut changes)?;
    let size = number(&mut changes)?;
    if from != old.len() || size as u64 > BIG {
        return None;
    }
    let mut new = Vec::with_capacity(size);
    while let Some((&what, rest)) = changes.split_first() {
        changes = rest;
        if what & 0x80 == 0 {
            // The next `what` bytes are new.
            let (fresh, rest) = changes.split_at_checked(what.into())?;
            new.extend_from_slice(fresh);
            changes = rest;
        } else {
            // A piece of the old one: which bytes of its place and length follow.
            let mut parts = [0_usize; 7];
            for (bit, part) in parts.iter_mut().enumerate() {
                if what >> bit & 1 == 1 {
                    let (&byte, rest) = changes.split_first()?;
                    *part = byte.into();
                    changes = rest;
                }
            }
            let together =
                |parts: &[usize]| parts.iter().rev().fold(0, |all, part| all << 8 | part);
            let start = together(&parts[..4]);
            let long = match together(&parts[4..]) {
                0 => 0x1_0000,
                long => long,
            };
            new.extend_from_slice(old.get(start..start.checked_add(long)?)?);
        }
        if new.len() > size {
            return None;
        }
    }
    (new.len() == size).then_some(new)
}

impl Store {
    pub fn open(objects: &Path, wide: usize) -> Self {
        let mut folders = vec![objects.to_owned()];
        // Folders of objects borrowed from another copy.
        if let Ok(more) = std::fs::read_to_string(objects.join("info/alternates")) {
            folders.extend(
                more.lines()
                    .filter(|line| !line.is_empty())
                    .map(|line| objects.join(line)),
            );
        }
        let packs = folders
            .iter()
            .filter_map(|folder| std::fs::read_dir(folder.join("pack")).ok())
            .flatten()
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| path.extension().is_some_and(|end| end == "idx"))
            .filter_map(|path| Pack::open(&path))
            .collect();
        Self {
            folders,
            packs,
            wide,
        }
    }

    pub fn read(&mut self, id: &Id) -> Option<(Kind, Vec<u8>)> {
        self.read_deep(id, 0)
    }

    fn read_deep(&mut self, id: &Id, deep: usize) -> Option<(Kind, Vec<u8>)> {
        for pack in 0..self.packs.len() {
            if let Some(place) = self.packs[pack].find(id, self.wide) {
                return self.packed(pack, place, deep);
            }
        }
        let hex = id.hex(self.wide);
        let (folder, name) = hex.split_at(2);
        let file = self
            .folders
            .iter()
            .find_map(|objects| File::open(objects.join(folder).join(name)).ok())?;
        let mut data = Vec::new();
        ZlibDecoder::new(BufReader::new(file))
            .take(BIG + 64)
            .read_to_end(&mut data)
            .ok()?;
        let end = data.iter().take(64).position(|&byte| byte == 0)?;
        let head = std::str::from_utf8(&data[..end]).ok()?;
        let (kind, size) = head.split_once(' ')?;
        let kind = match kind {
            "commit" => Kind::Commit,
            "tree" => Kind::Tree,
            "blob" => Kind::Blob,
            _ => Kind::Tag,
        };
        let size: usize = size.parse().ok()?;
        data.drain(..=end);
        (data.len() == size).then_some((kind, data))
    }

    fn packed(&mut self, pack: usize, place: u64, deep: usize) -> Option<(Kind, Vec<u8>)> {
        if deep > DEEP {
            return None;
        }
        let file = &mut self.packs[pack].data;
        file.seek(SeekFrom::Start(place)).ok()?;
        let mut from = BufReader::with_capacity(4096, file);
        let mut next = || {
            let mut byte = [0];
            from.read_exact(&mut byte).ok().map(|()| byte[0])
        };
        // Its kind and size: four bits, then seven at a time.
        let mut byte = next()?;
        let what = byte >> 4 & 7;
        let (mut size, mut shift) = (u64::from(byte & 15), 4);
        while byte >= 0x80 {
            byte = next()?;
            size |= u64::from(byte & 0x7f).checked_shl(shift)?;
            shift += 7;
        }
        let kind = match what {
            1 => Kind::Commit,
            2 => Kind::Tree,
            3 => Kind::Blob,
            4 => Kind::Tag,
            6 => {
                // Changes to an object further ahead in this pack.
                byte = next()?;
                let mut back = u64::from(byte & 0x7f);
                while byte >= 0x80 {
                    byte = next()?;
                    back = (back + 1).checked_mul(128)? | u64::from(byte & 0x7f);
                }
                let changes = unpack(from, size)?;
                let (kind, old) = self.packed(pack, place.checked_sub(back)?, deep + 1)?;
                return Some((kind, patch(&old, &changes)?));
            }
            7 => {
                let mut name = vec![0; self.wide];
                from.read_exact(&mut name).ok()?;
                let changes = unpack(from, size)?;
                let (kind, old) = self.read_deep(&Id::new(&name)?, deep + 1)?;
                return Some((kind, patch(&old, &changes)?));
            }
            _ => return None,
        };
        Some((kind, unpack(from, size)?))
    }

    pub fn commit(&mut self, id: &Id) -> Option<Commit> {
        let (Kind::Commit, data) = self.read(id)? else {
            return None;
        };
        commit(&String::from_utf8_lossy(&data))
    }

    pub fn tree(&mut self, id: &Id) -> Option<Vec<Child>> {
        let (Kind::Tree, data) = self.read(id)? else {
            return None;
        };
        let mut left = data.as_slice();
        let mut children = Vec::new();
        while !left.is_empty() {
            let end = left.iter().position(|&byte| byte == 0)?;
            let head = String::from_utf8_lossy(&left[..end]).into_owned();
            let (mode, name) = head.split_once(' ')?;
            let (id, rest) = left[end + 1..].split_at_checked(self.wide)?;
            children.push(Child {
                name: name.to_owned(),
                id: Id::new(id)?,
                folder: mode == "40000",
                module: mode == "160000",
            });
            left = rest;
        }
        Some(children)
    }

    pub fn blob(&mut self, id: &Id) -> Option<Vec<u8>> {
        self.read(id)
            .filter(|(kind, _)| *kind == Kind::Blob)
            .map(|(_, data)| data)
    }

    /// How many commits only `ours` has, and how many only `theirs`; none
    /// when they are too far apart to count.
    pub fn apart(&mut self, ours: Id, theirs: Id) -> Option<(usize, usize)> {
        const OURS: u8 = 1;
        const THEIRS: u8 = 2;
        const BOTH: u8 = 3;
        if ours == theirs {
            return Some((0, 0));
        }
        // Whose it is, and when it was made.
        let mut seen: HashMap<Id, (u8, i64)> = HashMap::new();
        // The newest first, so that a commit comes after all that follow it.
        let mut next = BinaryHeap::new();
        for (id, side) in [(ours, OURS), (theirs, THEIRS)] {
            let at = self.commit(&id)?.at;
            seen.insert(id, (side, at));
            next.push((at, id));
        }
        while let Some(&(newest, _)) = next.peek() {
            let shared = |id| seen.get(id).is_some_and(|(side, _)| *side == BOTH);
            // Once all that is left is on both sides it ends, but not before
            // the commits made in the same second have had their turn.
            if next.iter().all(|(_, id)| shared(id))
                && seen
                    .values()
                    .all(|(side, at)| *side == BOTH || *at > newest)
            {
                break;
            }
            let (_, id) = next.pop()?;
            let (side, _) = seen.get(&id).copied()?;
            // A shallow copy ends without the older ones.
            let parents = self
                .commit(&id)
                .map(|commit| commit.parents)
                .unwrap_or_default();
            for parent in parents {
                let had = seen.get(&parent).map_or(0, |(side, _)| *side);
                if had | side == had {
                    continue;
                }
                let at = self.commit(&parent).map(|commit| commit.at);
                seen.insert(parent, (had | side, at.unwrap_or(0)));
                next.extend(at.map(|at| (at, parent)));
            }
            if seen.len() > FAR {
                return None;
            }
        }
        let count = |side| seen.values().filter(|(one, _)| *one == side).count();
        Some((count(OURS), count(THEIRS)))
    }
}

fn commit(text: &str) -> Option<Commit> {
    let (head, words) = text.split_once("\n\n").unwrap_or((text, ""));
    let mut tree = None;
    let mut parents = Vec::new();
    let mut by = None;
    let mut at = 0;
    for line in head.lines() {
        match line.split_once(' ') {
            Some(("tree", id)) => tree = Id::parse(id),
            Some(("parent", id)) => parents.extend(Id::parse(id)),
            Some(("author", who)) => {
                let (name, rest) = who.split_once(" <").unwrap_or((who, ""));
                by = Some((
                    name.to_owned(),
                    rest.split('>').next().unwrap_or_default().to_owned(),
                ));
            }
            Some(("committer", who)) => {
                at = who
                    .rsplit(' ')
                    .nth(1)
                    .and_then(|at| at.parse().ok())
                    .unwrap_or(0);
            }
            _ => {}
        }
    }
    let (author, email) = by?;
    Some(Commit {
        tree: tree?,
        parents,
        author: outside::words(author),
        email,
        at,
        title: outside::words(words.lines().next().unwrap_or_default().trim().to_owned()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_commit() {
        let id = "1234567890123456789012345678901234567890";
        let read = commit(&format!(
            "tree {id}\nparent {id}\nauthor A B <a@b.c> 1700000000 +0100\ncommitter C <c@d.e> 1700000100 +0100\n\nTitle here\n\nMore\n"
        ));
        assert_eq!(
            read,
            Some(Commit {
                tree: Id::parse(id).unwrap_or_default(),
                parents: vec![Id::parse(id).unwrap_or_default()],
                author: "A B".into(),
                email: "a@b.c".into(),
                at: 1_700_000_100,
                title: "Title here".into(),
            })
        );
        assert_eq!(Id::parse(id).map(|id| id.hex(20)).as_deref(), Some(id));
        assert_eq!(Id::parse("ref: refs/heads/main"), None);
    }

    #[test]
    fn a_title_no_row_has_room_for_is_cut() {
        let id = "1234567890123456789012345678901234567890";
        let long = "a".repeat(10_000);
        let read = commit(&format!(
            "tree {id}\nauthor {long} <a@b.c> 1700000000 +0100\ncommitter C <c@d.e> 1700000100 +0100\n\n{long}\n"
        ));
        let lengths = read.map(|read| (read.title.chars().count(), read.author.chars().count()));
        assert_eq!(lengths, Some((outside::MOST + 1, outside::MOST + 1)));
    }

    #[test]
    fn puts_changes_on_an_old_text() {
        // Old 5 long, new 8: its first three, then "xyz", then its last two.
        let changes = [5, 8, 0x90, 3, 3, b'x', b'y', b'z', 0x91, 3, 2];
        assert_eq!(patch(b"abcde", &changes).as_deref(), Some(&b"abcxyzde"[..]));
        // Past the old one's end, or cut short.
        assert_eq!(patch(b"abcde", &[5, 8, 0x91, 4, 9]), None);
        assert_eq!(patch(b"abcde", &[5, 8, 9, b'x']), None);
    }
}
