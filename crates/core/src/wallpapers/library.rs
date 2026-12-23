//! The launch library: which wallpapers there are, and the hash each file
//! must have. The list is part of the build, so a downloaded file is
//! checked against what the installer brought, never what a server says.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Scene;

/// Test pictures until the owner's pack is here
/// (scripts/gen-test-wallpapers.mjs).
const LIST: &str = include_str!("library.json");
/// Where the release with the rest is.
const RELEASES: &str = "https://github.com/ZemichaelX/kaleodock-releases/releases/download";
/// No wallpaper is bigger; a list that says so is wrong.
const MOST_BYTES: u64 = 40 << 20;

/// The set a wallpaper belongs to: a Scene's own, or one of the kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Set {
    Desktop,
    Focus,
    Game,
    Stream,
    Chill,
    Night,
    Code,
    Create,
    Abstract,
    Glass,
    Nature,
    Cities,
    Space,
    Minimal,
    Classics,
}

impl From<Scene> for Set {
    fn from(scene: Scene) -> Self {
        match scene {
            Scene::Desktop => Self::Desktop,
            Scene::Focus => Self::Focus,
            Scene::Game => Self::Game,
            Scene::Stream => Self::Stream,
            Scene::Chill => Self::Chill,
            Scene::Night => Self::Night,
            Scene::Code => Self::Code,
            Scene::Create => Self::Create,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Wallpaper {
    pub id: String,
    pub name: String,
    pub set: Set,
    /// A dark picture: the dock over it takes light ink.
    pub dark: bool,
    /// `<id>.<ext>`, in the installer and in the release.
    pub file: String,
    pub bytes: u64,
    /// Lowercase hex.
    pub sha256: String,
    /// The installer carries it.
    #[serde(default)]
    pub shipped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    /// The release's tag.
    release: String,
    wallpapers: Vec<Wallpaper>,
}

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error("the list doesn't read: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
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
    /// The list this build came with.
    pub fn shipped() -> Result<Self, LibraryError> {
        Self::parse(LIST)
    }

    pub fn parse(text: &str) -> Result<Self, LibraryError> {
        let library: Self = serde_json::from_str(text)?;
        let wrong = |what: String| Err(LibraryError::Wrong(what));
        if !plain(&library.release) {
            return wrong(format!("release {:?}", library.release));
        }
        let mut seen = HashSet::new();
        for one in &library.wallpapers {
            let kind = one
                .file
                .strip_prefix(one.id.as_str())
                .and_then(|rest| rest.strip_prefix('.'));
            if !plain(&one.id) || !matches!(kind, Some("jpg" | "png" | "avif")) {
                return wrong(format!("{:?} in {:?}", one.id, one.file));
            }
            if !seen.insert(one.id.as_str()) {
                return wrong(format!("{} is there twice", one.id));
            }
            let hex = one
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
            if one.sha256.len() != 64 || !hex {
                return wrong(format!("{}: its hash", one.id));
            }
            if one.bytes == 0 || one.bytes > MOST_BYTES {
                return wrong(format!("{}: {} bytes", one.id, one.bytes));
            }
        }
        for scene in Scene::ALL {
            if library.own(scene).is_none_or(|own| !own.shipped) {
                return wrong(format!("{scene:?} has none in the installer"));
            }
        }
        Ok(library)
    }

    #[must_use]
    pub fn all(&self) -> &[Wallpaper] {
        &self.wallpapers
    }

    #[must_use]
    pub fn find(&self, id: &str) -> Option<&Wallpaper> {
        self.wallpapers.iter().find(|one| one.id == id)
    }

    /// The Scene's own: the first of its set.
    #[must_use]
    pub fn own(&self, scene: Scene) -> Option<&Wallpaper> {
        let set = Set::from(scene);
        self.wallpapers.iter().find(|one| one.set == set)
    }

    /// Where it downloads from.
    #[must_use]
    pub fn address(&self, one: &Wallpaper) -> String {
        format!("{RELEASES}/{}/{}", self.release, one.file)
    }
}

impl Wallpaper {
    /// Its file, if it is on this PC: with the app, or downloaded before.
    /// A download is checked in full before it gets this name, so its size
    /// is enough here.
    #[must_use]
    pub fn on_disk(&self, installed: &Path, downloaded: &Path) -> Option<PathBuf> {
        [installed, downloaded]
            .into_iter()
            .map(|dir| dir.join(&self.file))
            .find(|path| {
                fs::metadata(path).is_ok_and(|found| found.is_file() && found.len() == self.bytes)
            })
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_list_reads() {
        let library = Library::shipped().unwrap();
        let shipped = library.all().iter().filter(|one| one.shipped).count();
        assert_eq!(shipped, 8, "Four petals and each Scene's 01");
    }

    /// What the installer brings is what the list says.
    #[test]
    fn the_shipped_files_fit_their_hashes() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/wallpapers");
        let library = Library::shipped().unwrap();
        for one in library.all().iter().filter(|one| one.shipped) {
            let path = one.on_disk(&dir, Path::new("nowhere")).unwrap();
            let bytes = fs::read(path).unwrap();
            assert_eq!(super::super::fetch::hash(&bytes), one.sha256, "{}", one.id);
        }
        for one in library.all().iter().filter(|one| !one.shipped) {
            assert_eq!(one.on_disk(&dir, &dir), None, "{} would ship", one.id);
        }
    }

    #[test]
    fn an_address_is_the_release_s() {
        let library = Library::shipped().unwrap();
        let one = library.find("test-focus-2").unwrap();
        assert_eq!(
            library.address(one),
            "https://github.com/ZemichaelX/kaleodock-releases/releases/download/wallpapers-test/test-focus-2.jpg"
        );
    }

    #[test]
    fn a_wrong_list_is_refused() {
        let good: serde_json::Value = serde_json::from_str(LIST).unwrap();
        let with = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut list = good.clone();
            change(&mut list);
            Library::parse(&list.to_string())
        };
        assert!(with(&|_| ()).is_ok());
        assert!(with(&|list| list["release"] = "../x".into()).is_err());
        assert!(with(&|list| list["wallpapers"][0]["id"] = r"..\x".into()).is_err());
        assert!(with(&|list| list["wallpapers"][0]["file"] = "other.jpg".into()).is_err());
        assert!(with(&|list| list["wallpapers"][0]["sha256"] = "00".into()).is_err());
        assert!(with(&|list| list["wallpapers"][0]["bytes"] = 0.into()).is_err());
        assert!(with(&|list| list["wallpapers"][0]["shipped"] = false.into()).is_err());
        assert!(
            with(&|list| {
                let twice = list["wallpapers"][0].clone();
                list["wallpapers"].as_array_mut().unwrap().push(twice);
            })
            .is_err()
        );
    }
}
