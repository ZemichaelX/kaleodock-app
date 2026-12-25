//! Scenes: what the pages can ask for, and what puts one on ([`win`]). The
//! rules are `kaleo_core::scenes`.
//!
//! Every page follows [`ScenesChanged`]: the Scene's accent is Figma's
//! Scene mode, `data-scene` on the page's root (`src/scenes/follow.ts`).

use kaleo_core::scenes::auto::{Kind, When};
use kaleo_core::scenes::{SceneId, ScenesSettings};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

#[cfg(windows)]
mod auto;
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use auto::{apps_changed, look as time_set};
#[cfg(windows)]
pub use win::{
    Hint, answered, away, by_hand, configure, fullscreen, heard_quiet, on, pins_changed,
    pins_saved, quiet_reached, say_hint, set_games, set_keys, set_quiet, set_when, start, switch,
    take_hint, take_over_quiet,
};

/// What the first Scene that turned on by itself says, once no app has the
/// whole screen: why it came and the way back (KD-292). A toast's title is
/// one line, its text two.
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows has toasts"))]
#[derive(Debug, PartialEq, Eq)]
struct SelfHint {
    title: String,
    text: &'static str,
    go_back: bool,
    /// The button that stops it.
    not_again: &'static str,
}

#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows has toasts"))]
impl SelfHint {
    /// `still_on`: the Scene is on, for the reason it came with. `alt_0`:
    /// that key goes back to what was on before. `None` when there is
    /// nothing to say any more: the user set it, and it came and went.
    fn new(scene: SceneId, why: Kind, still_on: bool, alt_0: bool) -> Option<Self> {
        let title = format!("{} turned on by itself", scene.name());
        match (why, still_on) {
            (Kind::Game, true) => Some(Self {
                title,
                text: if alt_0 {
                    "It does that with a full-screen game. Alt+0 goes back to your desktop."
                } else {
                    "It does that with a full-screen game."
                },
                go_back: true,
                not_again: "Not for games",
            }),
            (Kind::Game, false) => Some(Self {
                title: format!("{} was on while you played", scene.name()),
                text: "It turns on by itself with a full-screen game.",
                go_back: false,
                not_again: "Not for games",
            }),
            (Kind::App | Kind::Time, true) => Some(Self {
                title,
                text: match (why, alt_0) {
                    (Kind::App, true) => {
                        "The app you chose for it is open. Alt+0 goes back to your desktop."
                    }
                    (Kind::App, false) => "The app you chose for it is open.",
                    (_, true) => {
                        "This is the time you chose for it. Alt+0 goes back to your desktop."
                    }
                    (_, false) => "This is the time you chose for it.",
                },
                go_back: true,
                not_again: "Not by itself",
            }),
            (Kind::App | Kind::Time, false) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SceneName {
    Focus,
    Game,
    Stream,
    Chill,
    Night,
    Code,
    Create,
}

impl From<SceneId> for SceneName {
    fn from(id: SceneId) -> Self {
        match id {
            SceneId::Focus => Self::Focus,
            SceneId::Game => Self::Game,
            SceneId::Stream => Self::Stream,
            SceneId::Chill => Self::Chill,
            SceneId::Night => Self::Night,
            SceneId::Code => Self::Code,
            SceneId::Create => Self::Create,
        }
    }
}

impl From<SceneName> for SceneId {
    fn from(name: SceneName) -> Self {
        match name {
            SceneName::Focus => Self::Focus,
            SceneName::Game => Self::Game,
            SceneName::Stream => Self::Stream,
            SceneName::Chill => Self::Chill,
            SceneName::Night => Self::Night,
            SceneName::Code => Self::Code,
            SceneName::Create => Self::Create,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneView {
    pub id: SceneName,
    /// It turns Do Not Disturb on.
    pub quiet: bool,
    /// When it turns on by itself; `null` for never.
    pub when: Option<SceneWhen>,
    /// The widgets it starts with in this build, by name.
    pub starts: Vec<String>,
}

/// When a Scene turns on by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SceneWhen {
    /// While this app is open.
    App { key: String, name: String },
    /// Between two times of day, in minutes since midnight.
    Time { from: u32, to: u32 },
}

impl From<When> for SceneWhen {
    fn from(when: When) -> Self {
        match when {
            When::App { key, name, .. } => Self::App { key, name },
            When::Time { from, to } => Self::Time { from, to },
        }
    }
}

impl From<SceneWhen> for When {
    fn from(when: SceneWhen) -> Self {
        match when {
            SceneWhen::App { key, name } => Self::App {
                key,
                name,
                pin: None,
            },
            SceneWhen::Time { from, to } => Self::Time { from, to },
        }
    }
}

/// An app a Scene can turn on with: one in the dock now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneApp {
    pub key: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScenesView {
    /// The Scene that is on; `null` for the Desktop.
    pub on: Option<SceneName>,
    /// It turned on by itself, and goes again by itself.
    pub by_itself: bool,
    /// Game turns on by itself with a full-screen game.
    pub games: bool,
    /// In the order of their keys, Alt+1 to Alt+7.
    pub scenes: Vec<SceneView>,
    /// Alt+1 to Alt+7 and Alt+0 switch.
    pub keys: bool,
    /// The numbers whose key another app has.
    pub taken: Vec<u8>,
    /// The last switch couldn't be saved, so what was on stayed on: why,
    /// for the user.
    pub unsaved: Option<String>,
}

impl ScenesView {
    fn new(scenes: &ScenesSettings, taken: &[u8], unsaved: Option<&str>) -> Self {
        Self {
            on: scenes.on.map(Into::into),
            by_itself: scenes.back.is_some(),
            games: scenes.games,
            scenes: SceneId::ALL
                .into_iter()
                .map(|id| {
                    let scene = scenes.scene(id);
                    SceneView {
                        id: id.into(),
                        quiet: scene.quiet,
                        when: scene.when.map(Into::into),
                        starts: id
                            .comes_with()
                            .iter()
                            .map(|kind| kind.name().to_owned())
                            .collect(),
                    }
                })
                .collect(),
            keys: scenes.keys,
            taken: taken.to_vec(),
            unsaved: unsaved.map(str::to_owned),
        }
    }
}

/// Another Scene is on, or a setting of theirs changed.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct ScenesChanged(pub ScenesView);

/// A page asks once, as it starts, then follows [`ScenesChanged`].
#[tauri::command]
#[specta::specta]
pub fn read_scenes() -> ScenesView {
    #[cfg(windows)]
    {
        win::view()
    }
    #[cfg(not(windows))]
    {
        ScenesView::new(&ScenesSettings::default(), &[], None)
    }
}

/// Switches to a Scene, or back to the Desktop for `null`.
#[tauri::command]
#[specta::specta]
pub fn switch_scene(scene: Option<SceneName>) {
    #[cfg(windows)]
    switch(scene.map(Into::into), "asked for in Kaleo");
    #[cfg(not(windows))]
    let _ = scene;
}

/// Whether a Scene turns Do Not Disturb on.
#[tauri::command]
#[specta::specta]
pub fn set_scene_quiet(scene: SceneName, on: bool) {
    #[cfg(windows)]
    set_quiet(scene.into(), on);
    #[cfg(not(windows))]
    let _ = (scene, on);
}

/// When a Scene turns on by itself; `null` for never.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri hands arguments over by value.
pub fn set_scene_when(scene: SceneName, when: Option<SceneWhen>) {
    #[cfg(windows)]
    set_when(scene.into(), when.map(Into::into));
    #[cfg(not(windows))]
    let _ = (scene, when);
}

/// Whether Game turns on by itself with a full-screen game.
#[tauri::command]
#[specta::specta]
pub fn set_scene_games(on: bool) {
    #[cfg(windows)]
    set_games(on);
    #[cfg(not(windows))]
    let _ = on;
}

/// The apps a Scene can turn on with: those in the dock now, by name. One
/// that a Scene has already goes by the key it has there, whatever its pin
/// here says.
#[tauri::command]
#[specta::specta]
pub fn read_scene_apps() -> Vec<SceneApp> {
    let mut apps: Vec<SceneApp> = crate::ipc::APPS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .map(|app| SceneApp {
            key: app.key.clone(),
            name: app.name.clone(),
        })
        .collect();
    #[cfg(windows)]
    win::known_by_rules(&mut apps);
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}

/// Alt+1 to Alt+7 and Alt+0, on or off.
#[tauri::command]
#[specta::specta]
pub fn set_scene_keys(on: bool) {
    #[cfg(windows)]
    set_keys(on);
    #[cfg(not(windows))]
    let _ = on;
}

/// The Settings window at its Scenes page, for the Island's Scene tile.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri hands arguments over by value.
pub fn open_scenes(app: tauri::AppHandle) {
    #[cfg(windows)]
    crate::settings_window::open_scenes(&app);
    #[cfg(not(windows))]
    let _ = app;
}

#[cfg(test)]
mod tests {
    use kaleo_core::widgets::WidgetKind;

    use super::*;

    #[test]
    fn the_first_scene_by_itself_says_why_and_how_to_go_back() {
        let hint = |why, on, alt_0| SelfHint::new(SceneId::Game, why, on, alt_0);
        let game = hint(Kind::Game, true, true);
        assert!(game.as_ref().is_some_and(|hint| hint.go_back
            && hint.not_again == "Not for games"
            && hint.title == "Game turned on by itself"
            && hint.text.contains("Alt+0")));
        // Another app has the key, or a Scene was on before.
        assert!(hint(Kind::Game, true, false).is_some_and(|hint| !hint.text.contains("Alt+0")));
        // The game is closed, and the Scene went with it: nothing to go back
        // from.
        assert!(
            hint(Kind::Game, false, true)
                .is_some_and(|hint| !hint.go_back && hint.not_again == "Not for games")
        );
        for why in [Kind::App, Kind::Time] {
            assert!(
                hint(why, true, true)
                    .is_some_and(|hint| hint.go_back && hint.not_again == "Not by itself")
            );
            assert_eq!(hint(why, false, true), None);
        }
    }

    #[test]
    fn a_page_sees_the_scenes_in_the_order_of_their_keys() {
        let mut scenes = ScenesSettings {
            on: Some(SceneId::Night),
            ..ScenesSettings::default()
        };
        scenes.scene_mut(SceneId::Focus).quiet = true;
        let view = ScenesView::new(&scenes, &[3], None);
        assert_eq!(view.on, Some(SceneName::Night));
        assert_eq!(view.taken, [3]);
        let ids: Vec<SceneId> = view.scenes.iter().map(|one| one.id.into()).collect();
        assert_eq!(ids, SceneId::ALL);
        assert_eq!(view.scenes[0].starts, ["Focus timer", "Next event"]);
        let github = WidgetKind::GithubPulls.offered();
        let code: &[&str] = if github {
            &["CPU", "Clock", "GitHub PRs", "GitHub CI"]
        } else {
            &["CPU", "Clock"]
        };
        assert_eq!(view.scenes[5].starts, code);
        let quiet: Vec<SceneName> = view
            .scenes
            .iter()
            .filter(|one| one.quiet)
            .map(|one| one.id)
            .collect();
        assert_eq!(
            quiet,
            [SceneName::Focus, SceneName::Stream, SceneName::Night]
        );
    }
}
