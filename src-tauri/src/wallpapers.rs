//! The Wallpapers page of the Settings window: what it can ask for. The
//! library, the picks, the downloads and the folder are
//! `kaleo_core::wallpapers`; [`win`] runs them.
//!
//! Windows' own wallpaper changes in one place, [`show`], by the owner's
//! ruling (docs/wallpapers.md): what the user picks for the desktop stays;
//! what a Scene shows is put back.

use kaleo_core::wallpapers::Scene;
use kaleo_core::wallpapers::back::Trouble;
use kaleo_core::wallpapers::fetch::Failure;
use kaleo_core::wallpapers::folder::Every;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

#[cfg(windows)]
mod show;
#[cfg(windows)]
mod sized;
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use show::{Took, answered, clicked, ending, left_over, put_back, scene, screens_changed};
#[cfg(windows)]
pub use win::{configure, start, woke};

/// An enum of the core's as the pages name it, both ways.
macro_rules! named {
    ($(#[$about:meta])* $name:ident = $core:ty { $($one:ident),+ $(,)? }) => {
        $(#[$about])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
        #[serde(rename_all = "camelCase")]
        pub enum $name { $($one),+ }

        impl From<$core> for $name {
            fn from(one: $core) -> Self {
                match one { $(<$core>::$one => Self::$one),+ }
            }
        }

        impl From<$name> for $core {
            fn from(one: $name) -> Self {
                match one { $($name::$one => Self::$one),+ }
            }
        }
    };
}

named!(
    /// Whose wallpaper it is: a Scene's, or the desktop's with no Scene on.
    WallpaperScene = Scene {
        Desktop,
        Focus,
        Game,
        Stream,
        Chill,
        Night,
        Code,
        Create
    }
);
named!(
    /// How often the folder's next picture comes up.
    FolderEvery = Every {
        Never,
        HalfHour,
        Hour,
        Day
    }
);
named!(
    /// Why a wallpaper didn't download.
    WallpaperFailure = Failure {
        Offline,
        Busy,
        Wrong,
        Disk
    }
);

named!(
    /// Why the wallpaper a Scene would replace can't be put back as it was.
    WallpaperTrouble = Trouble {
        Spotlight,
        FileGone
    }
);

/// Where a wallpaper is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WallpaperState {
    OnPc,
    /// In the release: it downloads when it is picked.
    Away,
    /// Downloading, 0 to 100.
    Coming(u8),
    /// The last try. It is tried again when it is picked again.
    Failed(WallpaperFailure),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LibraryWallpaper {
    pub id: String,
    pub name: String,
    /// The size of its download.
    pub bytes: u32,
    pub state: WallpaperState,
}

/// The wallpapers that belong together. A Scene's own set has the Scene's
/// name as its id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperSet {
    pub id: String,
    pub name: String,
    pub wallpapers: Vec<LibraryWallpaper>,
}

/// What a Scene shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScenePick {
    pub scene: WallpaperScene,
    /// The library's wallpaper; none for the user's folder, for a desktop
    /// with what the user chose in Windows, and in a build that came without
    /// wallpapers.
    pub id: Option<String>,
    /// It shows the user's folder.
    pub folder: bool,
    /// The one it came with.
    pub own: Option<String>,
    /// The one it shows once that has downloaded.
    pub waits_for: Option<String>,
}

/// How the user's folder is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FolderState {
    Reading,
    Gone,
    #[serde(rename_all = "camelCase")]
    Pictures {
        count: u32,
        /// Left out: only in the cloud, and showing one would download it.
        online: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperFolder {
    pub path: String,
    pub state: FolderState,
    /// The file name of the picture that is up.
    pub picture: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WallpapersView {
    pub library: Vec<WallpaperSet>,
    pub scenes: Vec<ScenePick>,
    /// The Scene that is on now.
    pub on: WallpaperScene,
    pub folder: Option<WallpaperFolder>,
    pub every: FolderEvery,
    pub shuffle: bool,
    /// Scenes change the wallpaper.
    pub in_scenes: bool,
    /// A Scene waits for the user's word: what is there now can't be put
    /// back as it was.
    pub asks: Option<WallpaperTrouble>,
    /// Windows didn't take the last one, as on a PC whose organisation
    /// chooses the wallpaper.
    pub refused: bool,
}

/// Something about the wallpapers changed.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct WallpapersChanged(pub WallpapersView);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WallpaperChange {
    /// One of the library's for one Scene; it downloads if it isn't here.
    Pick {
        scene: WallpaperScene,
        id: String,
    },
    /// The folder that was chosen before, for one Scene.
    Folder(WallpaperScene),
    Every(FolderEvery),
    Shuffle(bool),
    /// Whether Scenes change the wallpaper. Yes is also the answer to
    /// `asks`.
    InScenes(bool),
}

/// Runs what may wait for the disk away from the UI thread.
#[cfg(windows)]
async fn away<T: Default + Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .unwrap_or_default()
}

/// The wallpapers as they are now; then the page follows
/// [`WallpapersChanged`].
#[tauri::command]
#[specta::specta]
pub async fn read_wallpapers() -> Option<WallpapersView> {
    #[cfg(windows)]
    {
        away(win::read).await
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[tauri::command]
#[specta::specta]
pub async fn change_wallpapers(change: WallpaperChange) {
    #[cfg(windows)]
    away(move || win::change(change)).await;
    #[cfg(not(windows))]
    let _ = change;
}

/// Lets the user choose a folder in Windows' own dialog, for one Scene.
#[tauri::command]
#[specta::specta]
pub async fn choose_wallpaper_folder(scene: WallpaperScene) {
    #[cfg(windows)]
    away(move || win::choose_folder(scene.into())).await;
    #[cfg(not(windows))]
    let _ = scene;
}

/// A small picture of one of the library's, or of the one that is up in the
/// user's folder, as a `data:` URL.
#[tauri::command]
#[specta::specta]
pub async fn wallpaper_picture(id: Option<String>) -> Option<String> {
    #[cfg(windows)]
    {
        away(move || win::picture(id.as_deref())).await
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        None
    }
}
