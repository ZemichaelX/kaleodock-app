//! What the Recycle Bin widget shows: the bin's size, its count, its
//! oldest item and its latest few, worked out from what the shell lists.

/// What kind of thing a deleted item is, for its icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinKind {
    File,
    Folder,
    Image,
    Video,
}

const IMAGES: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "bmp", "webp", "heic", "heif", "tif", "tiff", "svg", "ico",
    "avif", "raw",
];
const VIDEOS: &[&str] = &[
    "mp4", "mov", "mkv", "avi", "wmv", "webm", "m4v", "flv", "mpg", "mpeg",
];

/// The kind of an item from its own file name (the bin keeps the
/// extension) and whether it is a folder.
#[must_use]
pub fn kind_of(file_name: &str, folder: bool) -> BinKind {
    if folder {
        return BinKind::Folder;
    }
    let Some((_, ext)) = file_name.rsplit_once('.') else {
        return BinKind::File;
    };
    let ext = ext.to_ascii_lowercase();
    if IMAGES.contains(&ext.as_str()) {
        BinKind::Image
    } else if VIDEOS.contains(&ext.as_str()) {
        BinKind::Video
    } else {
        BinKind::File
    }
}

/// One deleted item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinFile {
    /// As Explorer shows it in the bin.
    pub name: String,
    pub bytes: u64,
    /// When it was deleted, in ms since 1970; 0 when the shell didn't say.
    pub deleted_ms: i64,
    pub kind: BinKind,
}

/// The newest `room` items, newest first, and the oldest deletion time.
#[must_use]
pub fn sort_out(mut files: Vec<BinFile>, room: usize) -> (Vec<BinFile>, Option<i64>) {
    let oldest = files
        .iter()
        .map(|file| file.deleted_ms)
        .filter(|ms| *ms > 0)
        .min();
    files.sort_by_key(|file| std::cmp::Reverse(file.deleted_ms));
    files.truncate(room);
    (files, oldest)
}

/// Ms since 1970 from a Windows file time (100 ns ticks since 1601).
#[must_use]
pub fn unix_ms(file_time: u64) -> i64 {
    // 1601 to 1970, in 100 ns ticks.
    const EPOCH: u64 = 116_444_736_000_000_000;
    file_time
        .checked_sub(EPOCH)
        .and_then(|ticks| i64::try_from(ticks / 10_000).ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, deleted_ms: i64) -> BinFile {
        BinFile {
            name: name.into(),
            bytes: 1,
            deleted_ms,
            kind: BinKind::File,
        }
    }

    #[test]
    fn kinds_follow_the_extension() {
        assert_eq!(kind_of("$RAB12CD.mp4", false), BinKind::Video);
        assert_eq!(kind_of("Moodboard v1.PNG", false), BinKind::Image);
        assert_eq!(kind_of("old-export.zip", false), BinKind::File);
        assert_eq!(kind_of("README", false), BinKind::File);
        assert_eq!(kind_of("photos.jpg", true), BinKind::Folder);
    }

    #[test]
    fn newest_first_and_the_oldest_kept() {
        let files = vec![
            file("a", 30),
            file("b", 10),
            file("c", 50),
            file("d", 0),
            file("e", 40),
        ];
        let (latest, oldest) = sort_out(files, 3);
        let names: Vec<_> = latest.iter().map(|file| file.name.as_str()).collect();
        assert_eq!(names, ["c", "e", "a"]);
        assert_eq!(oldest, Some(10));
        assert_eq!(sort_out(Vec::new(), 3), (Vec::new(), None));
    }

    #[test]
    fn file_times_become_unix_ms() {
        assert_eq!(unix_ms(116_444_736_000_000_000), 0);
        assert_eq!(unix_ms(116_444_736_000_000_000 + 10_000 * 1_500), 1_500);
        assert_eq!(unix_ms(5), 0);
    }
}
