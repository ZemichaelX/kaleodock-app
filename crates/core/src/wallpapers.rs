//! Wallpapers (docs/wallpapers.md): the launch library, the user's own
//! folder and how it turns, and which of them is up. [`back`] is the one
//! part that changes Windows' wallpaper, and the one that puts it back; it
//! lives in `taskbar-guard`, as the watchdog needs it too.
//!
//! No Windows in these files, so they are tested on any OS.

use std::collections::BTreeMap;

use crate::scenes::SceneId;
use serde::{Deserialize, Serialize};

pub mod copies;
pub mod desk;
pub mod fetch;
pub mod folder;
pub mod library;
pub mod picks;

pub use taskbar_guard::wallpaper as back;

use folder::Every;
use library::Library;

/// Whose wallpaper it is: a Scene's, or the desktop's with no Scene on.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "camelCase")]
pub enum Scene {
    #[default]
    Desktop,
    Focus,
    Game,
    Stream,
    Chill,
    Night,
    Code,
    Create,
}

impl Scene {
    pub const ALL: [Self; 8] = [
        Self::Desktop,
        Self::Focus,
        Self::Game,
        Self::Stream,
        Self::Chill,
        Self::Night,
        Self::Code,
        Self::Create,
    ];

    /// The seven, without the desktop.
    pub const SCENES: [Self; 7] = [
        Self::Focus,
        Self::Game,
        Self::Stream,
        Self::Chill,
        Self::Night,
        Self::Code,
        Self::Create,
    ];
}

impl From<Option<SceneId>> for Scene {
    fn from(on: Option<SceneId>) -> Self {
        match on {
            None => Self::Desktop,
            Some(SceneId::Focus) => Self::Focus,
            Some(SceneId::Game) => Self::Game,
            Some(SceneId::Stream) => Self::Stream,
            Some(SceneId::Chill) => Self::Chill,
            Some(SceneId::Night) => Self::Night,
            Some(SceneId::Code) => Self::Code,
            Some(SceneId::Create) => Self::Create,
        }
    }
}

/// What the user picked for a Scene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Pick {
    /// One of the library's, by its id.
    Library(String),
    /// The picture that is up in the user's own folder.
    Folder,
}

/// Whether a Scene may change the wallpaper.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InScenes {
    /// Yes, but the user is asked first if what is there can't be put back
    /// as it was ([`back::Trouble`]).
    #[default]
    Ask,
    /// Asked, and it may.
    Yes,
    /// The user's own stays up in every Scene.
    No,
}

impl InScenes {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "how serde calls skip_serializing_if"
    )]
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The `wallpapers` part of settings.json.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WallpaperSettings {
    /// A Scene that isn't here shows its own first wallpaper. Without the
    /// desktop here, the user has whatever they chose in Windows.
    pub picks: BTreeMap<Scene, Pick>,
    /// The user's folder: one for every Scene that uses it.
    pub folder: Option<String>,
    pub every: Every,
    pub shuffle: bool,
    #[serde(default, skip_serializing_if = "InScenes::is_default")]
    pub in_scenes: InScenes,
    /// The user was asked ([`InScenes::Ask`]) and hasn't answered. The
    /// question comes once more, at the next Scene. A Scene's that could be
    /// put back clears both.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
    /// It came once more, and still has no answer: from now on it only
    /// waits on the pages.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked_twice: bool,
}

/// What a Scene shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown<'a> {
    Library(&'a library::Wallpaper),
    /// The user's folder.
    Folder(&'a str),
}

impl WallpaperSettings {
    /// What `scene` shows. A pick that can't be kept (a wallpaper an update
    /// took away, a folder that was never chosen) counts as none. None for
    /// the desktop is what the user has in Windows: Kaleo leaves it. One of
    /// the library's that an update took away from the desktop is the
    /// desktop's own instead. That alone changes nothing on the screen: the
    /// desktop's comes up when the user picks it, never by itself.
    #[must_use]
    pub fn shown<'a>(&'a self, library: &'a Library, scene: Scene) -> Option<Shown<'a>> {
        let picked = match self.picks.get(&scene) {
            Some(Pick::Library(id)) => library
                .find(id)
                .or_else(|| library.own(scene))
                .map(Shown::Library),
            Some(Pick::Folder) => self.folder.as_deref().map(Shown::Folder),
            None => None,
        };
        if scene == Scene::Desktop {
            return picked;
        }
        picked.or_else(|| library.own(scene).map(Shown::Library))
    }

    /// What came of a Scene's wallpaper: whether the user is to be asked
    /// now. A question without an answer comes once more, at the next Scene
    /// (`next`), whatever the reason: Go back, Turn these keys off, Alt+0,
    /// its time ran out, or a game hid it. Then it only waits on the pages:
    /// never a third toast. A Scene that could show its own starts that
    /// over, for a trouble that comes later.
    ///
    /// `seen`: whether a toast would be seen as a new one. Behind a
    /// full-screen app, or while the first is still up, the second time
    /// isn't used up.
    pub fn asks_now(&mut self, shown: back::Shown, next: bool, seen: bool) -> bool {
        match shown {
            back::Shown::Asks(_) if !self.asked => {
                self.asked = true;
                seen
            }
            back::Shown::Asks(_) if next && seen && !self.asked_twice => {
                self.asked_twice = true;
                true
            }
            back::Shown::Yes => {
                self.asked = false;
                self.asked_twice = false;
                false
            }
            back::Shown::Asks(_) | back::Shown::Theirs | back::Shown::Left => false,
        }
    }

    /// Whether the question still waits for the user's answer. It stays on
    /// the pages until then, with a Scene on or not.
    #[must_use]
    pub fn unanswered(&self) -> bool {
        self.asked && self.in_scenes == InScenes::Ask
    }

    /// Picks for `scene`. Its own first wallpaper is kept as no pick, so a
    /// Scene that shows its own follows an update that changes it.
    pub fn pick(&mut self, library: &Library, scene: Scene, pick: Pick) {
        let own = library.own(scene).map(|own| own.id.as_str());
        if scene != Scene::Desktop && matches!(&pick, Pick::Library(id) if own == Some(id)) {
            self.picks.remove(&scene);
        } else {
            self.picks.insert(scene, pick);
        }
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;

    fn library() -> Library {
        library::test::library()
    }

    fn id(shown: Option<Shown>) -> String {
        match shown {
            Some(Shown::Library(one)) => one.id.clone(),
            Some(Shown::Folder(path)) => format!("folder {path}"),
            None => "none".into(),
        }
    }

    #[test]
    fn every_scene_starts_with_its_own() {
        let (settings, library) = (WallpaperSettings::default(), library());
        assert_eq!(settings.shown(&library, Scene::Desktop), None);
        for scene in Scene::SCENES {
            let own = library.own(scene).unwrap();
            assert_eq!(id(settings.shown(&library, scene)), own.id);
        }
    }

    #[test]
    fn a_pick_is_one_scene_s_only() {
        let (mut settings, library) = (WallpaperSettings::default(), library());
        let game = library.own(Scene::Game).unwrap().id.clone();
        settings.pick(&library, Scene::Focus, Pick::Library(game.clone()));
        assert_eq!(id(settings.shown(&library, Scene::Focus)), game);
        assert_ne!(id(settings.shown(&library, Scene::Code)), game);
        // Its own again: nothing is kept for it.
        let own = library.own(Scene::Focus).unwrap().id.clone();
        settings.pick(&library, Scene::Focus, Pick::Library(own.clone()));
        assert!(settings.picks.is_empty());
        assert_eq!(id(settings.shown(&library, Scene::Focus)), own);
    }

    fn again(settings: &WallpaperSettings) -> WallpaperSettings {
        serde_json::from_str(&serde_json::to_string(settings).unwrap()).unwrap()
    }

    /// The same for each way a toast goes without an answer: this knows
    /// none of them, so none can use the question up.
    #[test]
    fn a_question_without_an_answer_comes_once_more() {
        use back::{Shown, Trouble};
        let asks = Shown::Asks(Trouble::Spotlight);
        let mut settings = WallpaperSettings::default();
        assert!(settings.asks_now(asks, true, true));
        assert!(settings.unanswered());
        // The same Scene looks again: a restart, or a pick on the pages.
        let mut settings = again(&settings);
        assert!(!settings.asks_now(asks, false, true));
        // The next one, while the toast is still up, and then after it.
        assert!(!settings.asks_now(asks, true, false));
        let mut settings = again(&settings);
        assert!(settings.asks_now(asks, true, true));
        // Never a third time; the pages have it.
        let mut settings = again(&settings);
        for _ in 0..3 {
            assert!(!settings.asks_now(asks, true, true));
        }
        assert!(settings.unanswered());
        // The user had one that could come back since, and now another.
        assert!(!settings.asks_now(Shown::Left, true, true));
        assert!(!settings.asks_now(asks, true, true));
        assert!(!settings.asks_now(Shown::Yes, true, true));
        assert!(!settings.unanswered());
        assert!(settings.asks_now(asks, true, true));
        assert!(settings.asks_now(asks, true, true));
        assert!(!settings.asks_now(asks, true, true));
        // Answered, either way.
        for answer in [InScenes::Yes, InScenes::No] {
            settings.in_scenes = answer;
            assert!(!settings.unanswered(), "{answer:?}");
        }
    }

    #[test]
    fn a_question_that_a_game_hides_comes_at_the_next_scene_that_shows_it() {
        use back::{Shown, Trouble};
        let asks = Shown::Asks(Trouble::FileGone);
        let mut settings = WallpaperSettings::default();
        for _ in 0..3 {
            assert!(!settings.asks_now(asks, true, false));
            // The pages have it meanwhile.
            assert!(settings.unanswered());
        }
        let mut settings = again(&settings);
        assert!(settings.asks_now(asks, true, true));
        assert!(!settings.asks_now(asks, true, true));
    }

    #[test]
    fn a_file_from_before_the_second_time_still_reads() {
        let mut old = serde_json::to_value(WallpaperSettings::default()).unwrap();
        old["asked"] = true.into();
        let old: WallpaperSettings = serde_json::from_value(old).unwrap();
        assert!(old.asked && !old.asked_twice);
    }

    #[test]
    fn a_pick_that_is_gone_counts_as_none() {
        let (mut settings, library) = (WallpaperSettings::default(), library());
        let own = library.own(Scene::Night).unwrap().id.clone();
        settings.pick(&library, Scene::Night, Pick::Library("not-there".into()));
        assert_eq!(id(settings.shown(&library, Scene::Night)), own);
        settings.pick(&library, Scene::Night, Pick::Folder);
        assert_eq!(id(settings.shown(&library, Scene::Night)), own);
        settings.folder = Some(r"D:\Walls".into());
        assert_eq!(
            id(settings.shown(&library, Scene::Night)),
            r"folder D:\Walls"
        );
    }

    #[test]
    fn a_desktop_pick_that_is_gone_is_the_desktop_s_own() {
        let (mut settings, library) = (WallpaperSettings::default(), library());
        settings
            .picks
            .insert(Scene::Desktop, Pick::Library("classics/01".into()));
        let own = library.own(Scene::Desktop).unwrap().id.clone();
        assert_eq!(id(settings.shown(&library, Scene::Desktop)), own);
        // A build without wallpapers has none to give.
        let none = Library::shipped().unwrap();
        assert_eq!(settings.shown(&none, Scene::Desktop), None);
    }

    #[test]
    fn settings_read_back_as_written() {
        let mut settings = WallpaperSettings {
            folder: Some(r"D:\Walls".into()),
            every: Every::Hour,
            shuffle: true,
            ..Default::default()
        };
        settings.picks.insert(Scene::Desktop, Pick::Folder);
        settings
            .picks
            .insert(Scene::Code, Pick::Library("a-1".into()));
        let text = serde_json::to_string(&settings).unwrap();
        assert_eq!(
            text,
            r#"{"picks":{"desktop":"folder","code":{"library":"a-1"}},"folder":"D:\\Walls","every":"hour","shuffle":true}"#
        );
        assert_eq!(
            serde_json::from_str::<WallpaperSettings>(&text).unwrap(),
            settings
        );
    }
}
