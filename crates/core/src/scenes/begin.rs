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
    /// menu, the same in every language ([`find`] has more ways).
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

    /// All it starts with in this build, its two first: a widget that is
    /// held back ([`WidgetKind::offered`]) isn't there.
    #[must_use]
    pub fn comes_with(self) -> Vec<WidgetKind> {
        let all = self.starts_with().into_iter();
        all.chain(self.starts_on_desk().iter().copied())
            .filter(|kind| kind.offered())
            .collect()
    }

    /// How many widgets it starts with at most, for their numbers.
    #[must_use]
    pub fn starts_with_many(self) -> u32 {
        let desk = u32::try_from(self.starts_on_desk().len()).unwrap_or_default();
        desk.saturating_add(2)
    }
}

impl Settings {
    /// Whether a Scene still waits for its own apps ([`Scene::given`]).
    #[must_use]
    pub fn waits_for_apps(&self) -> bool {
        let mut scenes = self.scenes.scenes.values();
        scenes.any(|scene| scene.given.is_some())
    }

    /// The Start menu's apps are known, `installed`: every Scene that waited
    /// for them gets its own of those, on or not. With none of them, or once
    /// the user has changed its pins, it keeps what it has. Returns who got
    /// how many.
    ///
    /// [`Scene::given`]: super::Scene::given
    pub fn start_pins(&mut self, installed: &[PinnedApp]) -> Vec<(SceneId, usize)> {
        let on = self.scenes.on;
        let mut got = Vec::new();
        for (&id, scene) in &mut self.scenes.scenes {
            let Some(given) = scene.given.take() else {
                continue;
            };
            let pins = if on == Some(id) {
                &mut self.apps.pinned
            } else if let Some(set) = &mut scene.set {
                &mut set.pinned
            } else {
                continue;
            };
            if *pins != given {
                continue;
            }
            let own = own_apps(id, installed, &given);
            if !own.is_empty() {
                got.push((id, own.len()));
                *pins = own;
            }
        }
        got
    }
}

/// The apps of `id` that are `installed`. The user's own pin of one goes
/// first: its shortcut can carry arguments.
fn own_apps(id: SceneId, installed: &[PinnedApp], pinned: &[PinnedApp]) -> Vec<PinnedApp> {
    let apps = id.starts_with_apps().iter();
    apps.filter_map(|name| {
        let app = find(installed, name)?;
        let own = pinned
            .iter()
            .find(|pin| called(pin, name) || app.identity.belongs_to(&pin.identity));
        Some(own.unwrap_or(app).clone())
    })
    .collect()
}

/// The app the Start menu calls `name`, first with that name alone, then
/// with something in brackets behind it ("OBS Studio (64bit)"), then under
/// any name, by its program or by the end of its AUMID. So "Notion Calendar"
/// is never Notion.
fn find<'a>(installed: &'a [PinnedApp], name: &str) -> Option<&'a PinnedApp> {
    let by = |is: &dyn Fn(&PinnedApp) -> bool| installed.iter().find(|app| is(app));
    by(&|app| app.name.trim().eq_ignore_ascii_case(name))
        .or_else(|| by(&|app| called(app, name)))
        .or_else(|| by(&|app| runs(app, program(name))))
}

fn called(app: &PinnedApp, name: &str) -> bool {
    without_brackets(&app.name).eq_ignore_ascii_case(name)
}

/// `name` without the bracketed part at its end.
fn without_brackets(name: &str) -> &str {
    let name = name.trim();
    name.strip_suffix(')')
        .and_then(|open| open.rsplit_once('('))
        .map_or(name, |(before, _)| before.trim_end())
}

/// The program of the app the Start menu calls `name`, without ".exe".
fn program(name: &str) -> &str {
    match name {
        CHROME => "chrome",
        CODE => "Code",
        OBS => "obs64",
        // Discord, Figma, Notion, Spotify and Steam.
        same => same,
    }
}

/// Whether `app` starts `program`: its file has that name, or its AUMID
/// ends in it. Discord and Figma have an updater for their file
/// (`com.squirrel.Discord.Discord`), and an app from the Store has none
/// (`SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify`).
fn runs(app: &PinnedApp, program: &str) -> bool {
    let file = app.identity.exe.as_ref().map(|exe| exe.to_string_lossy());
    let file = file
        .as_deref()
        .and_then(|exe| exe.rsplit(['\\', '/']).next());
    let stem = file
        .and_then(|file| file.rsplit_once('.'))
        .map(|(stem, _)| stem);
    let id = app.identity.aumid.as_deref();
    let end = id.and_then(|id| id.rsplit(['.', '!']).next());
    [stem, end]
        .iter()
        .flatten()
        .any(|one| one.eq_ignore_ascii_case(program))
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
        assert_eq!(settings.start_pins(&[app("Notion", "notion")]), []);
    }

    fn program_at(name: &str, exe: &str) -> PinnedApp {
        PinnedApp::listed(
            name.into(),
            format!(r"{{6D809377}}\{exe}"),
            Some(exe.into()),
        )
    }

    /// KD-082: Stream started without OBS, which its installer lists as
    /// "OBS Studio (64bit)".
    #[test]
    fn an_app_is_found_with_a_bracketed_part_behind_its_name() {
        let installed = [
            program_at(
                "OBS Studio (64bit)",
                r"C:\Program Files\obs-studio\bin\64bit\other.exe",
            ),
            app("Discord Tools (beta)", "no"),
        ];
        let settings = begun(SceneId::Stream, &installed);
        assert_eq!(names(&settings), ["OBS Studio (64bit)"]);
        // The whole name goes first.
        let both = [app("Notion (old)", "old"), app("Notion", "new")];
        assert_eq!(names(&begun(SceneId::Night, &both)), ["Notion"]);
        assert_eq!(without_brackets("(x)"), "");
        assert_eq!(without_brackets("a) b"), "a) b");
    }

    /// KD-082, the second way: a renamed entry.
    #[test]
    fn an_app_is_found_by_its_program_under_any_name() {
        let installed = [
            program_at(
                "Recording",
                r"C:\Program Files\obs-studio\bin\64bit\OBS64.EXE",
            ),
            app("Voice", "com.squirrel.Discord.Discord"),
            app("Beta voice", "com.squirrel.DiscordPTB.DiscordPTB"),
            program_at(
                "Browser",
                r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            ),
            app("Music", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"),
            program_at(
                "Editor",
                r"C:\Users\me\AppData\Local\Programs\Microsoft VS Code\Code.exe",
            ),
            program_at(
                "Notes",
                r"C:\Users\me\AppData\Local\Programs\Notion\Notion.exe",
            ),
            program_at("Dates", r"C:\Users\me\Notion Calendar\Notion Calendar.exe"),
            app("Design", "com.squirrel.Figma.Figma"),
            program_at("Games", r"C:\Program Files (x86)\Steam\steam.exe"),
        ];
        let start = |id| {
            let mut settings = Settings::default();
            settings.switch_scene(Some(id), AREA, 0);
            settings.start_pins(&installed);
            names(&settings).join(", ")
        };
        assert_eq!(start(SceneId::Stream), "Recording, Voice, Browser");
        assert_eq!(start(SceneId::Game), "Games, Voice, Music");
        assert_eq!(start(SceneId::Create), "Design, Browser, Music, Notes");
        assert_eq!(start(SceneId::Code), "Editor, Browser, Notes, Music");
    }

    /// KD-083: a list that came late, or never in that run, used up the
    /// Scene's first time.
    #[test]
    fn a_scene_waits_for_its_apps_until_the_start_menu_is_listed() -> Result<(), serde_json::Error>
    {
        let mut settings = Settings::default();
        settings.apps.pinned = vec![app("File Explorer", "explorer")];
        settings.switch_scene(Some(SceneId::Night), AREA, 0);
        assert!(settings.waits_for_apps());
        assert_eq!(
            names(&settings),
            ["File Explorer"],
            "the Desktop's meanwhile"
        );
        // Off and on again, with another one new and a restart in between.
        settings.switch_scene(Some(SceneId::Game), AREA, 0);
        settings.switch_scene(None, AREA, 0);
        let mut settings: Settings = serde_json::from_slice(&serde_json::to_vec(&settings)?)?;
        settings.switch_scene(Some(SceneId::Night), AREA, 0);
        assert!(settings.waits_for_apps());

        let installed = [app("Notion", "notion"), app("Steam", "steam")];
        let got = settings.start_pins(&installed);
        assert_eq!(got, [(SceneId::Game, 1), (SceneId::Night, 1)]);
        assert_eq!(names(&settings), ["Notion"]);
        settings.switch_scene(Some(SceneId::Game), AREA, 0);
        assert_eq!(names(&settings), ["Steam"], "put away when they came");
        assert!(!settings.waits_for_apps());
        Ok(())
    }

    #[test]
    fn pins_the_user_changed_while_it_waited_stay() {
        let mut settings = Settings::default();
        settings.apps.pinned = vec![app("File Explorer", "explorer")];
        settings.switch_scene(Some(SceneId::Night), AREA, 0);
        settings.apps.pinned.push(app("Paint", "paint"));
        assert_eq!(settings.start_pins(&[app("Notion", "notion")]), []);
        assert_eq!(names(&settings), ["File Explorer", "Paint"]);
        assert!(!settings.waits_for_apps(), "for good");
    }

    #[test]
    fn an_empty_list_that_came_counts() {
        let mut settings = begun(SceneId::Night, &[]);
        assert!(!settings.waits_for_apps());
        assert_eq!(settings.start_pins(&[app("Notion", "notion")]), []);
        assert_eq!(names(&settings), ["File Explorer", "spotify"]);
    }
}
