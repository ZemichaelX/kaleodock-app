//! The ink the dock picked last time, kept from one start to the next
//! (KD-357).
//!
//! The dock picks its ink from the wallpaper behind it. The first read of
//! the wallpaper's pixels in a run takes about a second while the web view
//! is starting (`pixels_read=1169` in run 51843048295), and until it ended
//! the dock had the ink of Windows' own app theme: drawn 749 ms after the
//! start, its text flipped to the wallpaper's ink at 1637 ms.
//!
//! So the pick is written down in the app's own folder, with everything it
//! was picked for. When the dock is first placed, Windows is asked what it
//! shows (a few milliseconds), and while all of it is the same the dock
//! starts in that ink. The first look always runs after it, and confirms
//! the ink or corrects it.
//!
//! The wallpaper is named by a hash of its path, never by the path.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::tone::Tone;

const FILE: &str = "tone.json";

/// Everything a pick depends on, but for the picture's pixels: those are
/// taken to be the same while the file's path and date are. Where the dock
/// stands on its screen is not in it: the file holds the last pick of the
/// last run, and the dock starts where that run left it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PickedFor {
    /// The app's version and the commit it was built from.
    pub app: String,
    /// [`path_hash`] of the wallpaper's picture; none for a plain colour.
    pub wallpaper: Option<String>,
    /// The picture file's date as Windows gives it, in milliseconds since
    /// 1970.
    pub modified: Option<u64>,
    /// How Windows fits the picture.
    pub fit: String,
    /// Windows' background colour, behind a picture that leaves room.
    pub background: [u8; 3],
    /// The dock's screen: left, top, right, bottom in pixels.
    pub screen: [i32; 4],
    /// Windows' app theme, which decides over a mid-toned wallpaper.
    pub apps_dark: bool,
    /// The glass style, whose fill changes what an ink is read against.
    pub glass: String,
    /// The Scene that is on: its accent is another one to read.
    pub scene: String,
    /// Every surface is solid (transparency effects off, energy saver).
    pub solid: bool,
}

/// A pick and what it was made for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Kept {
    pub picked_for: PickedFor,
    /// The desk's ink is the dark tone's: every window but the dock has it.
    pub dark: bool,
    /// The dock's own: the other one where its texts can't be read in the
    /// desk's.
    pub dock_dark: bool,
    /// Why, for whoever reads the file.
    pub reason: String,
}

/// The inks to start in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inks {
    pub desk: Tone,
    pub dock: Tone,
}

impl Kept {
    #[must_use]
    pub fn inks(&self) -> Inks {
        Inks {
            desk: Tone::from_dark(self.dark),
            dock: Tone::from_dark(self.dock_dark),
        }
    }
}

/// A wallpaper's path as the file names it: a hash, so the file says
/// nothing of the user's folders or pictures. Letter case is folded, as
/// Windows' file names are.
#[must_use]
pub fn path_hash(path: &Path) -> String {
    let folded = path.to_string_lossy().to_lowercase();
    let hash = Sha256::digest(folded.as_bytes());
    hash.iter().take(16).fold(String::new(), |mut hex, byte| {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

fn file(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// What the last run wrote down, if it can be understood. A file that is
/// missing, cut off or of another shape is no pick.
#[must_use]
pub fn read(dir: &Path) -> Option<Kept> {
    let text = std::fs::read(file(dir)).ok()?;
    serde_json::from_slice(&text).ok()
}

/// The inks to start in: the kept ones, only while the user leaves the
/// tone to the wallpaper (`auto`) and everything they were picked for is
/// as it is `now`. Anything else starts as it always did.
#[must_use]
pub fn inks(kept: Option<&Kept>, now: &PickedFor, auto: bool) -> Option<Inks> {
    let kept = kept?;
    (auto && kept.picked_for == *now).then(|| kept.inks())
}

/// Whether the file has to be written: the pick or what it was made for is
/// not what the file holds.
#[must_use]
pub fn changed(kept: Option<&Kept>, picked: &Kept) -> bool {
    kept != Some(picked)
}

/// Writes the pick down.
///
/// # Errors
/// The file can't be written: the next start has no kept ink.
pub fn keep(dir: &Path, picked: &Kept) -> io::Result<()> {
    let text = serde_json::to_vec_pretty(picked)?;
    taskbar_guard::atomic::write(&file(dir), &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picked_for() -> PickedFor {
        PickedFor {
            app: "1.0.0 (33dcbd6a)".into(),
            wallpaper: Some(path_hash(Path::new(r"C:\Users\ann\Pictures\hills.jpg"))),
            modified: Some(1_766_700_000_000),
            fit: "Fill".into(),
            background: [0, 0, 0],
            screen: [0, 0, 1920, 1080],
            apps_dark: false,
            glass: "Clear".into(),
            scene: "desktop".into(),
            solid: false,
        }
    }

    fn kept() -> Kept {
        Kept {
            picked_for: picked_for(),
            dark: true,
            dock_dark: true,
            reason: "Wallpaper".into(),
        }
    }

    const BOTH_DARK: Inks = Inks {
        desk: Tone::Dark,
        dock: Tone::Dark,
    };

    #[test]
    fn the_pick_is_known_at_the_next_start() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        assert_eq!(read(dir.path()), None);
        keep(dir.path(), &kept())?;
        let back = read(dir.path());
        assert_eq!(back, Some(kept()));
        assert_eq!(inks(back.as_ref(), &picked_for(), true), Some(BOTH_DARK));
        // The dock's own ink is kept beside the desk's, also where it is
        // the other one.
        let other = Kept {
            dark: false,
            ..kept()
        };
        keep(dir.path(), &other)?;
        let back = read(dir.path());
        assert_eq!(
            inks(back.as_ref(), &picked_for(), true),
            Some(Inks {
                desk: Tone::Light,
                dock: Tone::Dark
            })
        );
        Ok(())
    }

    /// Whatever the pick depends on has changed since: the kept ink is not
    /// used, and the start is as it always was.
    #[test]
    fn a_pick_for_something_else_is_not_used() {
        let now = |change: fn(&mut PickedFor)| {
            let mut now = picked_for();
            change(&mut now);
            now
        };
        let sea = |now: &mut PickedFor| {
            now.wallpaper = Some(path_hash(Path::new(r"C:\Users\ann\Pictures\sea.jpg")));
        };
        for now in [
            // Another wallpaper, the same one saved again, or a colour.
            now(sea),
            now(|now| now.modified = Some(1_766_700_000_001)),
            now(|now| now.modified = None),
            now(|now| now.wallpaper = None),
            now(|now| now.fit = "Center".into()),
            now(|now| now.background = [255, 255, 250]),
            // Another screen, or this one at another size.
            now(|now| now.screen = [1920, 0, 4480, 1440]),
            now(|now| now.screen = [0, 0, 2560, 1440]),
            // Windows' app theme, the glass, a Scene, solid surfaces.
            now(|now| now.apps_dark = true),
            now(|now| now.glass = "Frost".into()),
            now(|now| now.scene = "focus".into()),
            now(|now| now.solid = true),
            // Another version of the app, or another build of this one.
            now(|now| now.app = "1.0.1 (33dcbd6a)".into()),
            now(|now| now.app = "1.0.0 (05c36b28)".into()),
        ] {
            assert_eq!(inks(Some(&kept()), &now, true), None, "{now:?}");
        }
        assert_eq!(inks(Some(&kept()), &picked_for(), true), Some(BOTH_DARK));
    }

    /// A Light or Dark the user chose wins, as it always did.
    #[test]
    fn a_tone_the_user_chose_ignores_the_kept_ink() {
        assert_eq!(inks(Some(&kept()), &picked_for(), false), None);
        assert_eq!(inks(None, &picked_for(), true), None);
    }

    #[test]
    fn a_broken_file_is_no_pick() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let whole = String::from_utf8(serde_json::to_vec_pretty(&kept())?)
            .map_err(|err| io::Error::other(err.to_string()))?;
        let cut = &whole[..whole.len() / 2];
        // A file of an older or newer shape: a value missing, one too many.
        let missing = whole.replace("\"dockDark\": true,", "");
        let more = whole.replacen('{', "{ \"path\": \"C:\\\\x.jpg\",", 1);
        assert_ne!(missing, whole);
        assert_ne!(more, whole);
        for text in ["", "{", "[]", "null", "true", cut, &missing, &more] {
            std::fs::write(file(dir.path()), text)?;
            assert_eq!(read(dir.path()), None, "{text:?}");
        }
        // The same with a byte order mark, or as UTF-16, as an editor may
        // save it.
        std::fs::write(file(dir.path()), format!("\u{feff}{whole}"))?;
        assert_eq!(read(dir.path()), None);
        let wide: Vec<u8> = whole.encode_utf16().flat_map(u16::to_le_bytes).collect();
        std::fs::write(file(dir.path()), wide)?;
        assert_eq!(read(dir.path()), None);
        // A folder in the file's place.
        std::fs::remove_file(file(dir.path()))?;
        std::fs::create_dir(file(dir.path()))?;
        assert_eq!(read(dir.path()), None);
        Ok(())
    }

    /// The file is written when the pick or what it was made for changes,
    /// and not again while both stay.
    #[test]
    fn the_file_is_written_only_when_something_changed() {
        assert!(changed(None, &kept()));
        assert!(!changed(Some(&kept()), &kept()));
        let desk = Kept {
            dark: false,
            ..kept()
        };
        let dock = Kept {
            dock_dark: false,
            ..kept()
        };
        assert!(changed(Some(&kept()), &desk));
        assert!(changed(Some(&kept()), &dock));
        let mut moved = kept();
        moved.picked_for.screen = [1920, 0, 4480, 1440];
        assert!(changed(Some(&kept()), &moved));
    }

    /// The file names no folder and no picture.
    #[test]
    fn the_wallpaper_is_a_hash_and_never_a_path() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        keep(dir.path(), &kept())?;
        let text = std::fs::read_to_string(file(dir.path()))?;
        for word in ["ann", "Pictures", "hills", ".jpg", "Users", ":\\"] {
            assert!(!text.contains(word), "{word} in {text}");
        }
        let hash = path_hash(Path::new(r"C:\Users\ann\Pictures\hills.jpg"));
        assert_eq!(hash.len(), 32);
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
        // The same file by Windows' other spelling is the same wallpaper.
        assert_eq!(
            hash,
            path_hash(Path::new(r"c:\users\ANN\pictures\Hills.JPG"))
        );
        assert_ne!(
            hash,
            path_hash(Path::new(r"C:\Users\ann\Pictures\hills2.jpg"))
        );
        Ok(())
    }
}
