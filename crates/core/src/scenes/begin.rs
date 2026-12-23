//! What a Scene has the first time it turns on, as the site shows it
//! (`src/lib/scenes.ts` there): its apps in the dock, of those this PC has,
//! and what is only on its desk. Its two widgets are in
//! [`SceneId::starts_with`].

use super::SceneId;
use crate::apps::PinnedApp;
use crate::settings::Settings;
use crate::widgets::WidgetKind;

const CHROME: &str = "Google Chrome";
const CODE: &str = "Visual Studio Code";
const DISCORD: &str = "Discord";
const FIGMA: &str = "Figma";
const NOTION: &str = "Notion";
const OBS: &str = "OBS Studio";
const SPOTIFY: &str = "Spotify";
const STEAM: &str = "Steam";

impl SceneId {
    /// The apps it starts with, in dock order, by their names in the Start
    /// menu: the same in every language.
    #[must_use]
    pub const fn starts_with_apps(self) -> &'static [&'static str] {
        match self {
            Self::Focus => &[CHROME, CODE, NOTION, SPOTIFY],
            Self::Game => &[STEAM, DISCORD, SPOTIFY],
            Self::Stream => &[OBS, DISCORD, CHROME],
            Self::Chill => &[SPOTIFY, CHROME, FIGMA],
            Self::Night => &[NOTION, SPOTIFY],
            Self::Code => &[CODE, CHROME, NOTION, SPOTIFY],
            Self::Create => &[FIGMA, CHROME, SPOTIFY, NOTION],
        }
    }

    /// The widgets it starts with on the desk alone, small, beside its two.
    #[must_use]
    pub const fn starts_on_desk(self) -> &'static [WidgetKind] {
        match self {
            Self::Code => &[WidgetKind::GithubPulls, WidgetKind::GithubChecks],
            Self::Create => &[WidgetKind::ColourPicker],
            _ => &[],
        }
    }

    /// How many widgets it starts with at most, for their numbers.
    #[must_use]
    pub fn starts_with_many(self) -> u32 {
        let desk = u32::try_from(self.starts_on_desk().len()).unwrap_or_default();
        desk.saturating_add(2)
    }
}

impl Settings {
    /// Gives the Scene that has just turned on for the first time its own
    /// apps, of those `installed`, the Start menu's. With none of them it
    /// keeps the Desktop's, which it was given. Returns how many it got.
    pub fn start_pins(&mut self, installed: &[PinnedApp]) -> usize {
        let Some(id) = self.scenes.on else {
            return 0;
        };
        let own: Vec<PinnedApp> =
            id.starts_with_apps()
                .iter()
                .filter_map(|name| {
                    let app = installed.iter().find(|app| called(app, name))?;
                    // The user's own pin of it goes first: its shortcut can
                    // carry arguments.
                    let pinned =
                        self.apps.pinned.iter().find(|pin| {
                            called(pin, name) || app.identity.belongs_to(&pin.identity)
                        });
                    Some(pinned.unwrap_or(app).clone())
                })
                .collect();
        let many = own.len();
        if many > 0 {
            self.apps.pinned = own;
        }
        many
    }
}

fn called(app: &PinnedApp, name: &str) -> bool {
    app.name.trim().eq_ignore_ascii_case(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::{Identity, Launch};

    const AREA: (i32, i32) = (1920, 1032);

    fn app(name: &str, id: &str) -> PinnedApp {
        PinnedApp {
            name: name.into(),
            identity: Identity {
                aumid: Some(id.into()),
                exe: None,
            },
            launch: Launch::AppsFolder { aumid: id.into() },
        }
    }

    fn begun(id: SceneId, installed: &[PinnedApp]) -> Settings {
        let mut settings = Settings::default();
        settings.apps.pinned = vec![app("File Explorer", "explorer"), app("spotify", "mine")];
        settings.switch_scene(Some(id), AREA, 0);
        settings.start_pins(installed);
        settings
    }

    fn names(settings: &Settings) -> Vec<&str> {
        let pins = settings.apps.pinned.iter();
        pins.map(|pin| pin.name.as_str()).collect()
    }

    #[test]
    fn a_scene_starts_with_its_apps_that_are_installed_in_its_order() {
        let installed = [
            app("Discord", "discord"),
            app("Steam Support Center", "no"),
            app("Notion Calendar", "no"),
            app("Steam", "steam"),
        ];
        assert_eq!(
            names(&begun(SceneId::Game, &installed)),
            ["Steam", "Discord"]
        );
    }

    #[test]
    fn with_none_of_them_it_starts_with_the_desktops() {
        for installed in [vec![], vec![app("Steam", "steam")]] {
            let settings = begun(SceneId::Night, &installed);
            assert_eq!(names(&settings), ["File Explorer", "spotify"]);
        }
    }

    #[test]
    fn an_app_the_user_pinned_keeps_their_pin() {
        let settings = begun(SceneId::Night, &[app("Spotify", "listed")]);
        assert_eq!(settings.apps.pinned, [app("spotify", "mine")]);
        // By what it is, when the pin has another name.
        let mut settings = Settings::default();
        settings.apps.pinned = vec![app("Music", "listed")];
        settings.switch_scene(Some(SceneId::Night), AREA, 0);
        settings.start_pins(&[app("Spotify", "listed")]);
        assert_eq!(names(&settings), ["Music"]);
    }

    #[test]
    fn the_desktop_keeps_its_own_pins() {
        let mut settings = begun(SceneId::Night, &[app("Notion", "notion")]);
        assert_eq!(names(&settings), ["Notion"]);
        settings.switch_scene(None, AREA, 0);
        assert_eq!(names(&settings), ["File Explorer", "spotify"]);
        assert_eq!(settings.start_pins(&[app("Notion", "notion")]), 0);
    }
}
