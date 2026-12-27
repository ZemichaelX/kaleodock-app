//! The launch library: which wallpapers there are, and the hash each file
//! must have. The list is part of the build, so a downloaded file is
//! checked against what the installer brought, never what a server says.
//!
//! It is the owner's own list as it is (design-handoff/wallpapers on its
//! branch). What the app has no use for, such as the AVIF files, is
//! skipped: Windows sets a JPEG on every PC, an AVIF only with an extension.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::Scene;
use super::copies::unsized_name;

/// Empty in this public repository: a build with the owner's pack gets the
/// pack's own list and files (docs/wallpapers.md). The tests have a list and
/// made-up files of their own in `test/` (scripts/gen-test-wallpapers.py).
const LIST: &str = include_str!("library.json");
/// The release with the files. To move the wallpapers to another host,
/// change this and [`FILE_HOSTS`]: scripts/release/wallpapers.mjs reads the
/// address from here.
const RELEASE: &str =
    "https://github.com/ZemichaelX/kaleodock-releases/releases/download/wallpapers-v1";
/// Where that address may send the app on to: GitHub's file hosts.
pub(super) const FILE_HOSTS: [&str; 2] = [
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
];
/// The version of the list's form that this reads.
const VERSION: u32 = 1;
/// No wallpaper is bigger; a list that says so is wrong.
const MOST_BYTES: u64 = 40 << 20;

/// The two shapes each wallpaper comes in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum Shape {
    #[default]
    #[serde(rename = "16:9")]
    Wide,
    #[serde(rename = "21:9")]
    Ultrawide,
}

impl Shape {
    /// The one that loses least on a screen of this size.
    #[must_use]
    pub const fn of(width: u32, height: u32) -> Self {
        // Halfway between 16:9 and 21:9.
        if width as u64 * 100 > height as u64 * 205 {
            Self::Ultrawide
        } else {
            Self::Wide
        }
    }

    const fn other(self) -> Self {
        match self {
            Self::Wide => Self::Ultrawide,
            Self::Ultrawide => Self::Wide,
        }
    }
}

/// One file, in the installer or in the release.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct File {
    pub file: String,
    pub bytes: u64,
    /// Lowercase hex.
    pub sha256: String,
}

impl File {
    /// Where it downloads from.
    #[must_use]
    pub fn address(&self) -> String {
        format!("{RELEASE}/{}", self.file)
    }

    /// Its path in `dir`, if it is there. Only its size is looked at, so
    /// that the whole list is quick: a download is read in full before it
    /// gets its name, and again before it is set ([`super::desk::Download`]).
    fn within(&self, dir: &Path) -> Option<PathBuf> {
        let path = dir.join(&self.file);
        fs::metadata(&path)
            .is_ok_and(|found| found.is_file() && found.len() == self.bytes)
            .then_some(path)
    }

    fn right(&self) -> bool {
        self.file.strip_suffix(".jpg").is_some_and(plain)
            && (1..=MOST_BYTES).contains(&self.bytes)
            && self.sha256.len() == 64
            && self
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Variant {
    jpg: File,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Variants {
    #[serde(rename = "16:9")]
    wide: Variant,
    #[serde(rename = "21:9")]
    ultrawide: Variant,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Wallpaper {
    /// `<set>/<name>`: never a file's name.
    pub id: String,
    pub name: String,
    variants: Variants,
}

impl Wallpaper {
    #[must_use]
    pub const fn file(&self, shape: Shape) -> &File {
        match shape {
            Shape::Wide => &self.variants.wide.jpg,
            Shape::Ultrawide => &self.variants.ultrawide.jpg,
        }
    }

    /// Its file, if it is on this PC: with the app, or downloaded before.
    /// Better the other shape than none.
    #[must_use]
    pub fn on_disk(&self, installed: &Path, downloaded: &Path, shape: Shape) -> Option<PathBuf> {
        self.found(installed, downloaded, shape)
            .map(|(_, path)| path)
    }

    /// As [`Self::on_disk`], and which of its files that is.
    pub(super) fn found(
        &self,
        installed: &Path,
        downloaded: &Path,
        shape: Shape,
    ) -> Option<(&File, PathBuf)> {
        [shape, shape.other()]
            .into_iter()
            .find_map(|shape| Some((self.file(shape), self.cut(installed, downloaded, shape)?)))
    }

    /// As [`Self::on_disk`], but in this shape and no other.
    #[must_use]
    pub fn cut(&self, installed: &Path, downloaded: &Path, shape: Shape) -> Option<PathBuf> {
        let file = self.file(shape);
        file.within(installed).or_else(|| file.within(downloaded))
    }

    /// Whether `path` has the name of one of its files, in either shape, or
    /// of a copy of one in another size ([`super::copies`]).
    #[must_use]
    pub fn is_named(&self, path: &Path) -> bool {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            return false;
        };
        [Shape::Wide, Shape::Ultrawide].into_iter().any(|shape| {
            let file = &self.file(shape).file;
            name == file
                || path.extension() == Some("jpg".as_ref())
                    && unsized_name(name) == unsized_name(file)
        })
    }

    /// The file name of its small picture, which the installer brings.
    #[must_use]
    pub fn small(&self) -> String {
        format!("{}.jpg", self.id.replace('/', "-"))
    }
}

/// The wallpapers that belong together, as the page lists them.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Set {
    pub id: String,
    pub name: String,
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Tones {
    light: String,
}

/// What each Scene shows until the user picks: the eight that the
/// installer carries.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Defaults {
    desktop: Tones,
    #[serde(flatten)]
    scenes: BTreeMap<Scene, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Library {
    version: u32,
    /// Only a list with no wallpapers has none.
    defaults: Option<Defaults>,
    sets: Vec<Set>,
    wallpapers: Vec<Wallpaper>,
}

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error("the list doesn't read: {0}")]
    Json(#[from] serde_json::Error),
    #[error("the list is wrong: {0}")]
    Wrong(String),
}

/// Lowercase letters, digits and hyphens: safe in a path and in an address.
fn plain(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl Library {
    /// The list this build came with: empty without the owner's pack.
    ///
    /// # Errors
    /// [`LibraryError`], as [`Self::parse`].
    pub fn shipped() -> Result<Self, LibraryError> {
        Self::parse(LIST)
    }

    /// # Errors
    /// [`LibraryError`] for a list that doesn't read or can't be right.
    pub fn parse(text: &str) -> Result<Self, LibraryError> {
        let library: Self = serde_json::from_str(text)?;
        let wrong = |what: String| Err(LibraryError::Wrong(what));
        if library.version != VERSION {
            return wrong(format!("version {}", library.version));
        }
        let mut seen = HashSet::new();
        for one in &library.wallpapers {
            if !one
                .id
                .split_once('/')
                .is_some_and(|(set, name)| plain(set) && plain(name))
            {
                return wrong(format!("the id {:?}", one.id));
            }
            for shape in [Shape::Wide, Shape::Ultrawide] {
                let file = one.file(shape);
                if !file.right() {
                    return wrong(format!("{}, {shape:?}", one.id));
                }
                if !seen.insert(file.file.as_str()) {
                    return wrong(format!("{} is there twice", file.file));
                }
            }
            if !seen.insert(one.id.as_str()) {
                return wrong(format!("{} is there twice", one.id));
            }
        }
        for id in library.sets.iter().flat_map(|set| &set.ids) {
            if library.find(id).is_none() {
                return wrong(format!("{id} is in a set only"));
            }
        }
        for scene in Scene::ALL {
            if !library.wallpapers.is_empty() && library.own(scene).is_none() {
                return wrong(format!("{scene:?} has none"));
            }
        }
        Ok(library)
    }

    #[must_use]
    pub fn all(&self) -> &[Wallpaper] {
        &self.wallpapers
    }

    #[must_use]
    pub fn sets(&self) -> &[Set] {
        &self.sets
    }

    #[must_use]
    pub fn find(&self, id: &str) -> Option<&Wallpaper> {
        self.wallpapers.iter().find(|one| one.id == id)
    }

    /// The Scene's own. None in a build without the owner's pack.
    #[must_use]
    pub fn own(&self, scene: Scene) -> Option<&Wallpaper> {
        let defaults = self.defaults.as_ref()?;
        let id = match scene {
            Scene::Desktop => &defaults.desktop.light,
            scene => defaults.scenes.get(&scene)?,
        };
        self.find(id)
    }
}

/// A made-up library for the tests, with the files an installer has.
#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
pub(super) mod test {
    use super::{Library, Path, PathBuf};

    pub const LIST: &str = include_str!("test/library.json");

    pub fn library() -> Library {
        Library::parse(LIST).unwrap()
    }

    pub fn installed() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/wallpapers/test")
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::super::fetch;
    use super::test::{LIST, installed};
    use super::*;

    /// What the installer brings: each Scene's own at 16:9 and a small
    /// picture of every one, no more.
    #[test]
    fn the_installer_s_files_are_the_list_s() {
        let dir = installed();
        let library = test::library();
        let own = Scene::ALL.map(|scene| library.own(scene).unwrap().id.as_str());
        for one in library.all() {
            assert!(dir.join("small").join(one.small()).is_file(), "{}", one.id);
            let path = one.on_disk(&dir, Path::new("nowhere"), Shape::Wide);
            assert_eq!(path.is_some(), own.contains(&one.id.as_str()), "{}", one.id);
            if let Some(path) = path {
                let bytes = fs::read(path).unwrap();
                assert_eq!(fetch::hash(&bytes), one.file(Shape::Wide).sha256);
            }
        }
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 8 + 1 + 1);
    }

    /// Nobody is shown a made-up wallpaper: this repository's build has none,
    /// in its list or in its installer.
    #[test]
    fn without_the_pack_there_are_none() {
        let library = Library::shipped().unwrap();
        assert!(library.all().is_empty() && library.sets().is_empty());
        for scene in Scene::ALL {
            assert_eq!(library.own(scene), None);
        }
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/wallpapers");
        let names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["README.txt"]);
    }

    #[test]
    fn an_address_has_the_file_s_name() {
        let library = test::library();
        let one = library.find("focus/test-2").unwrap();
        assert_eq!(
            one.file(Shape::Ultrawide).address(),
            "https://github.com/ZemichaelX/kaleodock-releases/releases/download/wallpapers-v1/focus-02-test-2-1920x823.jpg"
        );
    }

    #[test]
    fn a_screen_gets_the_shape_that_fits_it() {
        for (width, height, shape) in [
            (1920, 1080, Shape::Wide),
            (2560, 1600, Shape::Wide),
            (1080, 1920, Shape::Wide),
            (3440, 1440, Shape::Ultrawide),
            (5120, 1440, Shape::Ultrawide),
        ] {
            assert_eq!(Shape::of(width, height), shape, "{width}x{height}");
        }
    }

    #[test]
    fn the_right_shape_comes_before_the_other() {
        let library = test::library();
        let one = library.own(Scene::Focus).unwrap();
        let found = |shape| one.on_disk(&installed(), Path::new("nowhere"), shape);
        assert_eq!(found(Shape::Ultrawide), found(Shape::Wide));
        let dir = tempfile::tempdir().unwrap();
        let file = one.file(Shape::Ultrawide);
        let size = usize::try_from(file.bytes).unwrap();
        fs::write(dir.path().join(&file.file), vec![0; size]).unwrap();
        let path = one.on_disk(&installed(), dir.path(), Shape::Ultrawide);
        assert_eq!(path, Some(dir.path().join(&file.file)));
        // A file of another size is not it.
        fs::write(dir.path().join(&file.file), "half").unwrap();
        assert_eq!(
            one.on_disk(&installed(), dir.path(), Shape::Ultrawide),
            found(Shape::Wide)
        );
    }

    #[test]
    fn a_copy_in_another_size_still_has_its_name() {
        let library = test::library();
        let own = |scene| library.own(scene).unwrap();
        let file = &own(Scene::Focus).file(Shape::Wide).file;
        let copy = format!("{}-640x360.jpg", unsized_name(file));
        for name in [file, &copy] {
            let path = Path::new("somewhere").join(name);
            assert!(own(Scene::Focus).is_named(&path), "{name}");
            assert!(!own(Scene::Night).is_named(&path), "{name}");
        }
        assert!(!own(Scene::Focus).is_named(Path::new("mine-640x360.jpg")));
        assert!(!own(Scene::Focus).is_named(Path::new(&copy.replace(".jpg", ".png"))));
    }

    #[test]
    fn a_wrong_list_is_refused() {
        let good: serde_json::Value = serde_json::from_str(LIST).unwrap();
        let refused = |at: &str, to: serde_json::Value| {
            let mut list = good.clone();
            *list.pointer_mut(at).unwrap() = to;
            assert!(Library::parse(&list.to_string()).is_err(), "{at}");
        };
        assert!(Library::parse(&good.to_string()).is_ok());
        refused("/version", 2.into());
        refused("/wallpapers/0/id", "../x".into());
        refused("/wallpapers/0/id", "desktop/a/b".into());
        refused("/wallpapers/0/id", good["wallpapers"][1]["id"].clone());
        let jpg = |part| format!("/wallpapers/1/variants/21:9/jpg/{part}");
        refused(&jpg("file"), "../../x.jpg".into());
        refused(&jpg("file"), "x.exe".into());
        refused(
            &jpg("file"),
            good["wallpapers"][1]["variants"]["16:9"]["jpg"]["file"].clone(),
        );
        refused(&jpg("sha256"), "00".into());
        refused(&jpg("bytes"), 0.into());
        refused("/defaults", serde_json::Value::Null);
        refused("/defaults/focus", "focus/none".into());
        refused("/sets/0/ids/0", "desktop/none".into());
    }
}
