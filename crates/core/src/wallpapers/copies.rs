//! Each library wallpaper in the size of this PC's screens (KD-444). The
//! files are 5120 pixels wide, and Windows, the ink and the glass each read
//! the one that comes up: on a smaller screen most of that work is for
//! nothing. So a copy that just covers every screen is made once, quietly,
//! and Windows gets that one. The file itself stays for a larger screen.
//!
//! What is known of a file is kept with it: that it was read in full and is
//! what the list says, so that isn't done again at each change.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use taskbar_guard::atomic;

use super::fetch;
use super::library::File as Listed;

/// What is known, in the copies' folder.
const LIST: &str = "copies.json";
const VERSION: u32 = 1;
/// What a copy is called until it is whole.
const PARTIAL: &str = "part";

/// A size in pixels.
pub type Size = (u32, u32);

/// A file as it lies on the disk, without reading it. One that was changed
/// since has another length or another time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    bytes: u64,
    modified_ms: u64,
}

impl Stamp {
    fn of(path: &Path) -> Option<Self> {
        let found = fs::metadata(path).ok().filter(fs::Metadata::is_file)?;
        let since = found.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        Some(Self {
            bytes: found.len(),
            modified_ms: u64::try_from(since.as_millis()).ok()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Copy {
    name: String,
    size: Size,
    stamp: Stamp,
}

/// One file of the library that was read in full and is what the list says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    file: String,
    sha256: String,
    /// The file's own, when it was read.
    stamp: Stamp,
    /// The picture's, once it was opened.
    #[serde(default)]
    size: Option<Size>,
    #[serde(default)]
    copy: Option<Copy>,
}

#[derive(Debug, Serialize, Deserialize)]
struct List {
    version: u32,
    known: Vec<Known>,
}

/// The copies on this PC.
#[derive(Debug)]
pub struct Copies {
    dir: PathBuf,
    known: Vec<Known>,
    /// Files that no copy could be made of in this run, with their stamp:
    /// not tried again until they are others.
    failed: Vec<(String, Stamp)>,
}

/// The size a picture of `full` needs to cover each of `screens` as Windows'
/// "Fill" does. None when a copy would save next to nothing, or no screen is
/// known.
#[must_use]
pub fn covering(full: Size, screens: &[Size]) -> Option<Size> {
    let (full_w, full_h) = (u64::from(full.0), u64::from(full.1));
    if full_w == 0 || full_h == 0 {
        return None;
    }
    // One side is the screen's to the pixel, so Windows scales it no more.
    let size = |screen: &Size| {
        let (w, h) = (u64::from(screen.0), u64::from(screen.1));
        if w * full_h >= h * full_w {
            (w, (w * full_h).div_ceil(full_w))
        } else {
            ((h * full_w).div_ceil(full_h), h)
        }
    };
    let (width, height) = screens.iter().map(size).max().filter(|size| size.0 > 0)?;
    // Four fifths of the width is two thirds of the pixels.
    if width * 5 > full_w * 4 {
        return None;
    }
    Some((u32::try_from(width).ok()?, u32::try_from(height).ok()?))
}

/// A picture's name without its size: `focus-01-5120x2880.jpg` and its
/// copies are all `focus-01`.
pub(super) fn unsized_name(name: &str) -> &str {
    let stem = name.strip_suffix(".jpg").unwrap_or(name);
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    match stem.rsplit_once('-') {
        Some((before, size))
            if size
                .split_once('x')
                .is_some_and(|(w, h)| digits(w) && digits(h)) =>
        {
            before
        }
        _ => stem,
    }
}

fn copy_name(file: &str, size: Size) -> String {
    format!("{}-{}x{}.jpg", unsized_name(file), size.0, size.1)
}

/// A copy to be made, away from the desk so nothing waits for it.
#[derive(Debug)]
pub struct Job {
    file: Listed,
    from: PathBuf,
    dir: PathBuf,
    screens: Vec<Size>,
    known: Option<Known>,
}

/// Opens and shrinks pictures: Windows' codecs in the app, a stand-in in the
/// tests.
pub trait Shrink {
    /// # Errors
    /// It is no picture, or can't be read.
    fn size(&mut self, from: &Path) -> io::Result<Size>;
    /// Writes `from` as a JPEG of `size` to `to`.
    ///
    /// # Errors
    /// It can't be read or written.
    fn shrink(&mut self, from: &Path, to: &Path, size: Size) -> io::Result<()>;
}

impl Job {
    /// Reads the file in full unless that was done, and makes its copy if
    /// one is worth it.
    ///
    /// # Errors
    /// The file isn't what the list says, or there is no copy of it.
    pub fn run(self, codecs: &mut dyn Shrink) -> Result<Known, Failed> {
        let stamp = Stamp::of(&self.from);
        let known = self.make(codecs);
        known.map_err(|why| Failed {
            file: self.file.file,
            stamp,
            why,
        })
    }

    fn make(&self, codecs: &mut dyn Shrink) -> io::Result<Known> {
        let mut known = match &self.known {
            Some(known) => known.clone(),
            None => read_in_full(&self.file, &self.from)?
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "not the wallpaper"))?,
        };
        let full = match known.size {
            Some(size) => size,
            None => codecs.size(&self.from)?,
        };
        known.size = Some(full);
        let Some(size) = covering(full, &self.screens) else {
            return Ok(known);
        };
        fs::create_dir_all(&self.dir)?;
        let name = copy_name(&self.file.file, size);
        let to = self.dir.join(&name);
        let partial = self.dir.join(format!("{name}.{PARTIAL}"));
        let made = codecs.shrink(&self.from, &partial, size).and_then(|()| {
            // On the disk before it has its name: a copy that a power cut
            // left empty would have the right length and be black.
            File::options().write(true).open(&partial)?.sync_all()?;
            fs::rename(&partial, &to)
        });
        if let Err(err) = made {
            let _ = fs::remove_file(&partial);
            return Err(err);
        }
        let stamp = Stamp::of(&to).ok_or_else(|| io::Error::other("the copy is gone"))?;
        known.copy = Some(Copy { name, size, stamp });
        Ok(known)
    }
}

/// Why there is no copy of a file.
#[derive(Debug)]
pub struct Failed {
    file: String,
    stamp: Option<Stamp>,
    pub why: io::Error,
}

/// None for a file that isn't what the list says.
fn read_in_full(file: &Listed, path: &Path) -> io::Result<Option<Known>> {
    // Before it is read: one that changes meanwhile is read again.
    let stamp = Stamp::of(path).ok_or(io::ErrorKind::NotFound)?;
    Ok(fetch::right(file, path)?.then(|| Known {
        file: file.file.clone(),
        sha256: file.sha256.clone(),
        stamp,
        size: None,
        copy: None,
    }))
}

impl Copies {
    /// What an earlier run knew, if it can be read.
    #[must_use]
    pub fn open(dir: PathBuf) -> Self {
        let list: Option<List> = fs::read(dir.join(LIST))
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok());
        Self {
            dir,
            known: list
                .filter(|list| list.version == VERSION)
                .map(|list| list.known)
                .unwrap_or_default(),
            failed: Vec::new(),
        }
    }

    fn save(&self) -> io::Result<()> {
        let list = List {
            version: VERSION,
            known: self.known.clone(),
        };
        atomic::write(&self.dir.join(LIST), &serde_json::to_vec(&list)?)
    }

    /// What is known of `file`, which lies at `path`: nothing once it was
    /// changed.
    fn known(&self, file: &Listed, path: &Path) -> Option<&Known> {
        let known = self.known.iter().find(|known| known.file == file.file)?;
        (known.sha256 == file.sha256 && Stamp::of(path) == Some(known.stamp)).then_some(known)
    }

    /// Whether `file` at `path` was read in full as it is now, and is right.
    #[must_use]
    pub fn is_right(&self, file: &Listed, path: &Path) -> bool {
        self.known(file, path).is_some()
    }

    /// The copy that covers `screens`, whole as it was made.
    #[must_use]
    pub fn of(&self, file: &Listed, path: &Path, screens: &[Size]) -> Option<PathBuf> {
        let known = self.known(file, path)?;
        self.good(known, screens)
    }

    fn good(&self, known: &Known, screens: &[Size]) -> Option<PathBuf> {
        let (copy, wanted) = (known.copy.as_ref()?, covering(known.size?, screens)?);
        let path = self.dir.join(&copy.name);
        // One made for a larger screen that is away does for this one too.
        (copy.size.0 >= wanted.0 && Stamp::of(&path) == Some(copy.stamp)).then_some(path)
    }

    /// What there is to do for `file` at `path`; None when nothing is.
    #[must_use]
    pub fn job(&self, file: &Listed, path: &Path, screens: &[Size]) -> Option<Job> {
        let known = self.known(file, path);
        if let Some(known) = known
            && let Some(size) = known.size
            && (covering(size, screens).is_none() || self.good(known, screens).is_some())
        {
            return None;
        }
        let stamp = Stamp::of(path)?;
        if self.failed.contains(&(file.file.clone(), stamp)) {
            return None;
        }
        Some(Job {
            file: file.clone(),
            from: path.to_owned(),
            dir: self.dir.clone(),
            screens: screens.to_vec(),
            known: known.cloned(),
        })
    }

    /// A job ended.
    ///
    /// # Errors
    /// What is known couldn't be kept for the next run.
    pub fn ended(&mut self, how: Result<Known, Failed>) -> io::Result<()> {
        match how {
            Ok(known) => {
                self.known.retain(|one| one.file != known.file);
                self.known.push(known);
                self.save()
            }
            Err(Failed { file, stamp, .. }) => {
                self.failed.extend(stamp.map(|stamp| (file, stamp)));
                Ok(())
            }
        }
    }

    /// `file` at `path` has just been read in full, and is right. Kept for
    /// the next run with the next copy.
    pub fn was_right(&mut self, file: &Listed, path: &Path) {
        if self.is_right(file, path) {
            return;
        }
        if let Some(stamp) = Stamp::of(path) {
            self.known.retain(|one| one.file != file.file);
            self.known.push(Known {
                file: file.file.clone(),
                sha256: file.sha256.clone(),
                stamp,
                size: None,
                copy: None,
            });
        }
    }

    /// Whether `path` is one of the copies' names, in a size too small for
    /// `screens` now. `path` may lie elsewhere: the desktop's has its own
    /// place.
    #[must_use]
    pub fn is_too_small(&self, path: &Path, screens: &[Size]) -> bool {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            return false;
        };
        let size = |known: &Known| {
            let full = known.size?;
            let (w, h) = name
                .strip_suffix(".jpg")?
                .strip_prefix(unsized_name(&known.file))?
                .strip_prefix('-')?
                .split_once('x')?;
            let size: Size = (w.parse().ok()?, h.parse().ok()?);
            Some((full, size))
        };
        self.known.iter().filter_map(size).any(|(full, size)| {
            size.0 < full.0 && covering(full, screens).is_none_or(|wanted| size.0 < wanted.0)
        })
    }

    /// Deletes the copies nothing knows any more. Only while Windows shows
    /// none of them: it stops naming a picture whose file is gone.
    pub fn tidy(&self) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let known = name == LIST
                || self.known.iter().any(|known| {
                    let copy = known.copy.as_ref();
                    copy.is_some_and(|copy| name == copy.name.as_str())
                });
            if !known {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
mod tests {
    use tempfile::TempDir;

    use super::*;

    const FULL: Size = (5120, 2880);
    const HIS: &[Size] = &[(1920, 1200)];
    const LARGER: &[Size] = &[(1920, 1200), (2560, 1440)];

    #[test]
    fn a_copy_covers_every_screen_and_keeps_the_shape() {
        for (screens, wanted) in [
            (HIS, Some((2134, 1200))),
            (&[(1920, 1080)][..], Some((1920, 1080))),
            (LARGER, Some((2560, 1440))),
            // On its side, the height counts.
            (&[(1080, 1920)], Some((3414, 1920))),
            // Nothing to win.
            (&[(5120, 2880)], None),
            (&[(1920, 1080), (3840, 2560)], None),
            (&[], None),
        ] {
            let size = covering(FULL, screens);
            assert_eq!(size, wanted, "{screens:?}");
            let covers = |size: Size| screens.iter().all(|one| size.0 >= one.0 && size.1 >= one.1);
            assert!(size.is_none_or(covers));
        }
        assert_eq!(covering((0, 0), HIS), None);
        assert_eq!(covering((1920, 1080), &[(1920, 1080)]), None);
    }

    #[test]
    fn a_name_loses_its_size_and_nothing_else() {
        for (name, stem) in [
            ("focus-01-5120x2880.jpg", "focus-01"),
            ("focus-01-2134x1200.jpg", "focus-01"),
            ("focus-01.jpg", "focus-01"),
            ("box-ax4.jpg", "box-ax4"),
            ("box-x.jpg", "box-x"),
        ] {
            assert_eq!(unsized_name(name), stem);
        }
        assert_eq!(copy_name("a-5120x2880.jpg", (2, 1)), "a-2x1.jpg");
        assert_eq!(copy_name("a.jpg", (2, 1)), "a-2x1.jpg");
    }

    /// Says how often it was asked; its pictures are all [`FULL`].
    #[derive(Default)]
    struct Codecs {
        made: Vec<Size>,
        broken: bool,
    }

    impl Shrink for Codecs {
        fn size(&mut self, _: &Path) -> io::Result<Size> {
            Ok(FULL)
        }
        fn shrink(&mut self, _: &Path, to: &Path, size: Size) -> io::Result<()> {
            self.made.push(size);
            fs::write(to, format!("{size:?}"))?;
            if self.broken {
                return Err(io::Error::other("broken"));
            }
            Ok(())
        }
    }

    struct Bench {
        dir: TempDir,
        file: Listed,
        path: PathBuf,
        copies: Copies,
        codecs: Codecs,
    }

    impl Bench {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("a-5120x2880.jpg");
            fs::write(&path, "picture").unwrap();
            Self {
                file: Listed {
                    file: "a-5120x2880.jpg".into(),
                    bytes: 7,
                    sha256: fetch::hash(b"picture"),
                },
                path,
                copies: Copies::open(dir.path().join("sized")),
                codecs: Codecs::default(),
                dir,
            }
        }

        /// Makes what is to be made, and says whether there was any.
        fn work(&mut self, screens: &[Size]) -> bool {
            let Some(job) = self.copies.job(&self.file, &self.path, screens) else {
                return false;
            };
            self.copies.ended(job.run(&mut self.codecs)).unwrap();
            true
        }

        fn of(&self, screens: &[Size]) -> Option<String> {
            let path = self.copies.of(&self.file, &self.path, screens)?;
            assert!(path.is_file());
            Some(path.file_name().unwrap().to_str().unwrap().to_owned())
        }

        fn restart(&mut self) {
            self.copies = Copies::open(self.dir.path().join("sized"));
        }

        fn names(&self) -> Vec<String> {
            let files = fs::read_dir(self.dir.path().join("sized")).unwrap();
            let mut names: Vec<_> = files
                .map(|file| file.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    #[test]
    fn a_copy_is_made_once_and_known_after_a_restart() {
        let mut bench = Bench::new();
        assert!(!bench.copies.is_right(&bench.file, &bench.path));
        assert_eq!(bench.of(HIS), None);
        assert!(bench.work(HIS));
        assert_eq!(bench.of(HIS).unwrap(), "a-2134x1200.jpg");
        assert!(bench.copies.is_right(&bench.file, &bench.path));
        assert!(!bench.work(HIS));
        bench.restart();
        assert!(!bench.work(HIS));
        assert_eq!(bench.of(HIS).unwrap(), "a-2134x1200.jpg");
        assert_eq!(bench.codecs.made, [(2134, 1200)]);
    }

    #[test]
    fn a_larger_screen_gets_its_own_and_a_smaller_one_makes_none() {
        let mut bench = Bench::new();
        bench.work(HIS);
        let old = bench.copies.of(&bench.file, &bench.path, HIS).unwrap();
        assert!(!bench.copies.is_too_small(&old, HIS));
        assert!(bench.copies.is_too_small(&old, LARGER));
        // Until it is there Windows gets the file itself.
        assert_eq!(bench.of(LARGER), None);
        assert!(bench.work(LARGER));
        assert_eq!(bench.of(LARGER).unwrap(), "a-2560x1440.jpg");
        assert!(!bench.work(HIS));
        assert_eq!(bench.of(HIS).unwrap(), "a-2560x1440.jpg");
        // One as large as the file: no copy, and nothing to do.
        assert!(!bench.work(&[FULL]));
        assert_eq!(bench.of(&[FULL]), None);
        assert!(bench.copies.is_too_small(&old, &[FULL]));
        assert!(!bench.copies.is_too_small(&bench.path, &[FULL]));
        assert!(!bench.copies.is_too_small(Path::new("b-1x1.jpg"), &[FULL]));

        assert_eq!(
            bench.names(),
            ["a-2134x1200.jpg", "a-2560x1440.jpg", "copies.json"]
        );
        bench.copies.tidy();
        assert_eq!(bench.names(), ["a-2560x1440.jpg", "copies.json"]);
    }

    /// Never a picture of another file, or half of one.
    #[test]
    fn a_file_or_a_copy_that_was_changed_is_no_longer_known() {
        let mut bench = Bench::new();
        bench.work(HIS);
        let copy = bench.copies.of(&bench.file, &bench.path, HIS).unwrap();
        fs::write(&copy, "cut").unwrap();
        assert_eq!(bench.of(HIS), None);
        assert!(bench.work(HIS));
        assert!(bench.of(HIS).is_some());

        // Another list with another picture under the name.
        let was = bench.file.clone();
        bench.file.sha256 = fetch::hash(b"another");
        assert!(!bench.copies.is_right(&bench.file, &bench.path));
        assert_eq!(bench.of(HIS), None);
        bench.file = was;

        let later = fs::metadata(&bench.path).unwrap().modified().unwrap()
            + std::time::Duration::from_secs(9);
        fs::write(&bench.path, "PICTURE").unwrap();
        File::options()
            .write(true)
            .open(&bench.path)
            .unwrap()
            .set_modified(later)
            .unwrap();
        assert!(!bench.copies.is_right(&bench.file, &bench.path));
        assert_eq!(bench.of(HIS), None);
        // It isn't what the list says, so there is no copy of it either.
        assert!(bench.work(HIS));
        assert_eq!(bench.of(HIS), None);
        assert!(!bench.work(HIS), "tried once in a run");
    }

    #[test]
    fn a_copy_that_fails_leaves_nothing_and_is_not_tried_again_and_again() {
        let mut bench = Bench::new();
        bench.codecs.broken = true;
        assert!(bench.work(HIS));
        assert_eq!(bench.of(HIS), None);
        assert!(bench.names().is_empty());
        assert!(!bench.work(HIS));
        bench.codecs.broken = false;
        bench.restart();
        assert!(bench.work(HIS));
        assert!(bench.of(HIS).is_some());
    }

    #[test]
    fn a_file_that_was_read_at_a_change_is_not_read_again() {
        let mut bench = Bench::new();
        bench.copies.was_right(&bench.file, &bench.path);
        assert!(bench.copies.is_right(&bench.file, &bench.path));
        assert_eq!(bench.of(HIS), None);
        assert!(bench.work(HIS));
        assert!(bench.of(HIS).is_some());
        // Read again, it keeps its copy.
        bench.copies.was_right(&bench.file, &bench.path);
        assert!(bench.of(HIS).is_some());
    }

    #[test]
    fn a_list_that_cannot_be_read_starts_over() {
        let mut bench = Bench::new();
        bench.work(HIS);
        fs::write(bench.dir.path().join("sized").join(LIST), "{").unwrap();
        bench.restart();
        assert_eq!(bench.of(HIS), None);
        assert!(bench.work(HIS));
        assert!(bench.of(HIS).is_some());
    }
}
