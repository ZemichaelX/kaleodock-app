//! Reference image: a picture that stays above the user's work, as clear as
//! they set it, and with click-through the mouse goes to what is under it.
//!
//! There is one for the PC, whatever number of widgets. The picture stays
//! where the user has it: only its place on the disk is kept, in
//! `reference.json`, with how it is shown. Both go with the last widget.
//! Its name is never logged.

#[cfg(windows)]
mod picture;
#[cfg(windows)]
mod window;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tracing::warn;

/// Fainter, and it couldn't be found again to change it.
pub const FAINTEST: u8 = 15;
/// The shortest side it can be made, in pixels.
const LEAST: i32 = 48;

/// Where it is on the screen, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// What the user picked, and how it is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reference {
    pub path: Option<PathBuf>,
    /// 15 to 100.
    pub opacity: u8,
    /// The mouse goes to what is under it.
    pub through: bool,
    /// Above every other window.
    pub top: bool,
    /// On the screen now, not only in the widget.
    pub shown: bool,
    /// Where it was last; none until it was shown.
    pub place: Option<Place>,
}

impl Default for Reference {
    fn default() -> Self {
        Self {
            path: None,
            opacity: 80,
            // Off, so a new one can be moved to its place.
            through: false,
            top: true,
            shown: false,
            place: None,
        }
    }
}

static NOW: Mutex<Option<Reference>> = Mutex::new(None);

fn now() -> MutexGuard<'static, Option<Reference>> {
    NOW.lock().unwrap_or_else(PoisonError::into_inner)
}

fn file() -> PathBuf {
    taskbar_guard::paths::data_dir().join("reference.json")
}

fn saved(text: &[u8]) -> Reference {
    let mut reference: Reference = serde_json::from_slice(text).unwrap_or_default();
    reference.opacity = reference.opacity.clamp(FAINTEST, 100);
    reference.place = reference
        .place
        .filter(|place| place.width >= LEAST / 2 && place.height >= LEAST / 2);
    reference
}

fn save(reference: &Reference) {
    // Beside the file and then in its place: a crash leaves the old one.
    let beside = file().with_extension("json.new");
    let saved = serde_json::to_vec(reference)
        .map_err(std::io::Error::other)
        .and_then(|text| std::fs::write(&beside, text))
        .and_then(|()| std::fs::rename(&beside, file()));
    if let Err(err) = saved {
        warn!(%err, "reference image: not saved");
    }
}

/// What there is now; none without a widget.
pub fn current() -> Option<Reference> {
    now().clone()
}

/// Changes it and keeps it. Whether anything changed.
fn change(change: impl FnOnce(&mut Reference)) -> bool {
    let mut now = now();
    let Some(reference) = now.as_mut() else {
        return false;
    };
    let before = reference.clone();
    change(reference);
    reference.opacity = reference.opacity.clamp(FAINTEST, 100);
    if *reference == before {
        return false;
    }
    save(reference);
    true
}

/// A picture's own size made to fit into a third of a screen's free part,
/// at its top right.
fn first_place(picture: (i32, i32), free: Place) -> Place {
    let most = (free.width / 3, free.height / 2);
    let (width, height) = fitted(picture, most);
    let gap = 24;
    Place {
        left: free.left + free.width - width - gap,
        top: free.top + gap,
        width,
        height,
    }
}

/// `picture` no larger than `most`, in its own shape.
fn fitted(picture: (i32, i32), most: (i32, i32)) -> (i32, i32) {
    let (width, height) = (i64::from(picture.0.max(1)), i64::from(picture.1.max(1)));
    let (wide, high) = (i64::from(most.0.max(LEAST)), i64::from(most.1.max(LEAST)));
    let (width, height) = if width <= wide && height <= high {
        (width, height)
    } else if width * high > height * wide {
        (wide, height * wide / width)
    } else {
        (width * high / height, high)
    };
    let side = |length: i64| i32::try_from(length.max(1)).unwrap_or(LEAST);
    (side(width), side(height))
}

/// The corner in the user's hand: whether it is a right and a lower one.
type Corner = (bool, bool);

/// Resized from `was` by a corner that moved so far. It keeps its shape,
/// and the corner across from it stays where it is.
fn resized(was: Place, corner: Corner, moved: (i32, i32), most: (i32, i32)) -> Place {
    let (across, down) = (
        if corner.0 { moved.0 } else { -moved.0 },
        if corner.1 { moved.1 } else { -moved.1 },
    );
    // Whichever way it went further sets the size.
    let (width, height) = (i64::from(was.width), i64::from(was.height));
    let by_width = width + i64::from(across);
    let by_height = (height + i64::from(down)) * width / height.max(1);
    let wide = by_width.max(by_height);
    let short = width.min(height).max(1);
    let least = i64::from(LEAST) * width / short;
    let wide = wide
        .min(i64::from(most.0))
        .min(i64::from(most.1) * width / height.max(1))
        .max(least);
    let high = (wide * height / width.max(1)).max(1);
    let side = |length: i64| i32::try_from(length).unwrap_or(LEAST);
    let (wide, high) = (side(wide), side(high));
    Place {
        left: if corner.0 {
            was.left
        } else {
            was.left + was.width - wide
        },
        top: if corner.1 {
            was.top
        } else {
            was.top + was.height - high
        },
        width: wide,
        height: high,
    }
}

/// The corner at a point inside it, `reach` from both of its sides.
fn corner(place: Place, at: (i32, i32), reach: i32) -> Option<Corner> {
    let side = |at: i32, length: i32| {
        let reach = reach.min(length / 3);
        if at < reach {
            Some(false)
        } else if at >= length - reach {
            Some(true)
        } else {
            None
        }
    };
    Some((side(at.0, place.width)?, side(at.1, place.height)?))
}

/// `place` moved so that enough of it to take hold of is on a screen:
/// `free` are the screens' parts without a taskbar. A monitor may be gone.
fn reachable(place: Place, free: &[Place]) -> Place {
    let seen = |screen: &Place| {
        let across = (place.left + place.width).min(screen.left + screen.width)
            - place.left.max(screen.left);
        let down =
            (place.top + place.height).min(screen.top + screen.height) - place.top.max(screen.top);
        across >= LEAST.min(place.width) && down >= LEAST.min(place.height)
    };
    let Some(first) = free.first() else {
        return place;
    };
    if free.iter().any(seen) {
        return place;
    }
    let (width, height) = fitted((place.width, place.height), (first.width, first.height));
    Place {
        left: place
            .left
            .clamp(first.left, first.left + first.width - width),
        top: place
            .top
            .clamp(first.top, first.top + first.height - height),
        width,
        height,
    }
}

/// Whether it can be a picture by its name; the reader has the last word.
fn may_be_picture(path: &Path) -> bool {
    const KINDS: [&str; 13] = [
        "png", "jpg", "jpeg", "jfif", "webp", "bmp", "gif", "tif", "tiff", "heic", "heif", "avif",
        "ico",
    ];
    path.is_absolute()
        && path
            .extension()
            .and_then(|kind| kind.to_str())
            .is_some_and(|kind| KINDS.contains(&kind.to_ascii_lowercase().as_str()))
}

#[cfg(windows)]
pub use act::{drop_here, hold, pick, set, thumb, wanted};

#[cfg(windows)]
mod act {
    use std::path::PathBuf;

    use tauri::AppHandle;
    use tracing::{info, warn};

    use super::{Reference, change, current, file, may_be_picture, now, picture, saved, window};
    use crate::local::com::Com;
    use crate::local::files;
    use crate::shortcut::{WidgetKey, widget_key};

    /// Whether a widget is out. The first one brings the picture back as it
    /// was; with the last one it is gone, and so is what was kept of it.
    pub fn wanted(app: &AppHandle, yes: bool) {
        {
            let mut now = now();
            if now.is_some() == yes {
                return;
            }
            *now = yes.then(|| {
                std::fs::read(file()).map_or_else(|_| Reference::default(), |text| saved(&text))
            });
        }
        if !yes {
            widget_key(WidgetKey::Reference, None);
            if let Err(err) = std::fs::remove_file(file())
                && err.kind() != std::io::ErrorKind::NotFound
            {
                warn!(%err, "reference image: its file stayed");
            }
        }
        window::follow(app);
    }

    fn changed(app: &AppHandle) {
        window::follow(app);
        crate::ipc::reference_changed(app);
    }

    /// The shortcut shows or hides it; whether it works.
    pub fn hold(app: &AppHandle, on: bool) -> bool {
        let app = app.clone();
        let press = move || {
            if change(|now| now.shown = now.path.is_some() && !now.shown) {
                changed(&app);
            }
        };
        widget_key(WidgetKey::Reference, on.then(|| Box::new(press) as _))
    }

    pub fn set(
        app: &AppHandle,
        opacity: Option<u8>,
        through: Option<bool>,
        top: Option<bool>,
        shown: Option<bool>,
    ) {
        let done = change(|now| {
            now.opacity = opacity.unwrap_or(now.opacity);
            now.through = through.unwrap_or(now.through);
            now.top = top.unwrap_or(now.top);
            now.shown = shown.unwrap_or(now.shown) && now.path.is_some();
        });
        if done {
            changed(app);
        }
    }

    /// Takes a picture, if Windows can read it, and shows it.
    fn take(app: &AppHandle, path: PathBuf) -> bool {
        if !may_be_picture(&path) {
            return false;
        }
        let _com = Com::enter();
        if let Err(err) = picture::size(&path) {
            info!(%err, "reference image: Windows can't read it");
            return false;
        }
        change(|now| {
            if now.path.as_ref() != Some(&path) {
                // A new shape has its own place.
                now.place = None;
            }
            now.path = Some(path);
            now.shown = true;
        });
        changed(app);
        true
    }

    /// The first picture of what was just dropped on the widgets; whether
    /// there was one.
    pub fn drop_here(app: &AppHandle) -> bool {
        files::take_dropped()
            .into_iter()
            .find(|path| may_be_picture(path))
            .is_some_and(|path| take(app, path))
    }

    /// Lets the user pick one in Windows' own dialog. False when it can't
    /// be read; not when they picked none.
    pub fn pick(app: &AppHandle) -> bool {
        let _com = Com::enter();
        match files::pick_picture() {
            Ok(Some(path)) => take(app, path),
            // Cancel is an error to Windows.
            Ok(None) | Err(_) => true,
        }
    }

    /// A small copy for the widget, as a `data:` URL; none when the picture
    /// is gone.
    pub fn thumb(side: u32) -> Option<String> {
        let path = current()?.path?;
        let _com = Com::enter();
        picture::small(&path, side.clamp(64, 640))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn place(left: i32, top: i32, width: i32, height: i32) -> Place {
        Place {
            left,
            top,
            width,
            height,
        }
    }

    #[test]
    fn a_new_one_stands_at_the_top_right() {
        let screen = place(0, 0, 1920, 1032);
        assert_eq!(first_place((4000, 3000), screen), place(1256, 24, 640, 480));
        assert_eq!(first_place((1000, 4000), screen), place(1767, 24, 129, 516));
        // A small one isn't blown up.
        assert_eq!(first_place((200, 100), screen), place(1696, 24, 200, 100));
    }

    #[test]
    fn a_corner_keeps_the_shape_and_the_corner_across() {
        let was = place(100, 100, 400, 200);
        let most = (4000, 4000);
        assert_eq!(
            resized(was, (true, true), (200, 0), most),
            place(100, 100, 600, 300)
        );
        assert_eq!(
            resized(was, (false, false), (-200, -20), most),
            place(-100, 0, 600, 300)
        );
        assert_eq!(
            resized(was, (true, false), (-100, 50), most),
            place(100, 150, 300, 150)
        );
        // Neither too small to take hold of nor larger than the screens.
        assert_eq!(
            resized(was, (true, true), (-900, -900), most),
            place(100, 100, 96, 48)
        );
        assert_eq!(
            resized(was, (true, true), (9000, 0), (1000, 300)),
            place(100, 100, 600, 300)
        );
    }

    #[test]
    fn corners_are_only_near_two_sides() {
        let all = place(0, 0, 300, 200);
        assert_eq!(corner(all, (3, 4), 20), Some((false, false)));
        assert_eq!(corner(all, (299, 199), 20), Some((true, true)));
        assert_eq!(corner(all, (290, 100), 20), None);
        assert_eq!(corner(all, (150, 100), 20), None);
        // A small one still has a middle to move it by.
        assert_eq!(corner(place(0, 0, 48, 48), (24, 24), 20), None);
    }

    #[test]
    fn it_comes_back_from_a_monitor_that_is_gone() {
        let one = place(0, 0, 1920, 1032);
        let two = place(1920, 0, 1920, 1080);
        let there = place(2500, 300, 400, 300);
        assert_eq!(reachable(there, &[one, two]), there);
        assert_eq!(reachable(there, &[one]), place(1520, 300, 400, 300));
        // Half over the edge is the user's own choice.
        let half = place(1800, 900, 400, 300);
        assert_eq!(reachable(half, &[one]), half);
    }

    #[test]
    fn what_was_saved_is_put_right() {
        assert_eq!(saved(b"nonsense"), Reference::default());
        let odd = saved(
            br#"{"path":"C:\\a.png","opacity":3,"place":{"left":1,"top":1,"width":0,"height":9}}"#,
        );
        assert_eq!((odd.opacity, odd.place, odd.top), (FAINTEST, None, true));
        assert_eq!(odd.path, Some(PathBuf::from("C:\\a.png")));
    }

    #[test]
    fn only_pictures_are_taken() {
        let folder = std::env::temp_dir();
        assert!(may_be_picture(&folder.join("Moodboard v2.PNG")));
        for name in ["notes.txt", "a.exe", "png", "a.svg"] {
            assert!(!may_be_picture(&folder.join(name)), "{name}");
        }
        assert!(!may_be_picture(Path::new("a.png")));
    }
}
