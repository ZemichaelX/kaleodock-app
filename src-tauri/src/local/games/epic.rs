//! The Epic Games Launcher's games on this PC, from the file it keeps for
//! each (`Manifests\*.item`).

use std::path::{Path, PathBuf};

use kaleo_core::outside;
use serde::Deserialize;

use super::{Game, Install, Start, Store};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Item {
    #[serde(deserialize_with = "outside::read")]
    display_name: String,
    app_name: String,
    #[serde(default)]
    main_game_app_name: String,
    #[serde(default)]
    catalog_namespace: String,
    #[serde(default)]
    catalog_item_id: String,
    #[serde(default)]
    install_location: String,
    #[serde(default)]
    launch_executable: String,
    #[serde(default, rename = "bIsIncompleteInstall")]
    incomplete: bool,
}

impl Item {
    /// None for an add-on, which has a file like a game's.
    fn read(text: &str) -> Option<Self> {
        serde_json::from_str::<Self>(text).ok().filter(|item| {
            item.main_game_app_name.is_empty() || item.main_game_app_name == item.app_name
        })
    }

    fn key(&self) -> String {
        format!("epic:{}", self.app_name)
    }

    /// Only what Epic's own names are made of goes into the link.
    fn link(&self) -> Option<String> {
        let parts = [
            &self.catalog_namespace,
            &self.catalog_item_id,
            &self.app_name,
        ];
        parts
            .iter()
            .all(|part| {
                !part.is_empty()
                    && part
                        .chars()
                        .all(|letter| letter.is_ascii_alphanumeric() || "-_.".contains(letter))
            })
            .then(|| {
                format!(
                    "com.epicgames.launcher://apps/{}%3A{}%3A{}?action=launch&silent=true",
                    self.catalog_namespace, self.catalog_item_id, self.app_name
                )
            })
    }

    fn game(&self) -> Option<Game> {
        let dir = PathBuf::from(&self.install_location);
        Some(Game {
            id: self.key(),
            name: self.display_name.clone(),
            store: Store::Epic,
            start: Start::Link(self.link()?),
            played: None,
            installing: self.incomplete,
            picture: None,
            icon: (!self.launch_executable.is_empty()).then(|| dir.join(&self.launch_executable)),
            dir: (!self.install_location.is_empty()).then_some(dir),
        })
    }
}

fn items(folder: &Path) -> Vec<Item> {
    let Ok(files) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    files
        .flatten()
        .filter(|file| file.path().extension().is_some_and(|end| end == "item"))
        .filter_map(|file| Item::read(&std::fs::read_to_string(file.path()).ok()?))
        .collect()
}

pub fn games(folder: &Path) -> Vec<Game> {
    items(folder).iter().filter_map(Item::game).collect()
}

/// Epic writes down that a game isn't there yet, not how far it is.
pub fn installs(folder: &Path) -> Vec<Install> {
    items(folder)
        .iter()
        .filter(|item| item.incomplete)
        .map(|item| Install {
            id: item.key(),
            name: item.display_name.clone(),
            store: Store::Epic,
            fresh: true,
            runs: false,
            paused: false,
            had: 0,
            wanted: 0,
            speed: None,
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test may fail here")]
mod tests {
    use super::*;

    fn item(app: &str, main: &str, incomplete: bool) -> String {
        format!(
            r#"{{"FormatVersion":0,"bIsIncompleteInstall":{incomplete},"DisplayName":"Hollow Tide","AppName":"{app}","MainGameAppName":"{main}","CatalogNamespace":"ns","CatalogItemId":"c1","InstallLocation":"D:\\Epic\\HollowTide","LaunchExecutable":"Bin/Tide.exe"}}"#
        )
    }

    #[test]
    fn a_name_no_row_has_room_for_is_cut() {
        let dir = tempfile::tempdir().unwrap();
        let text = item("Tide", "Tide", false).replace("Hollow Tide", &"a".repeat(10_000));
        std::fs::write(dir.path().join("a.item"), text).unwrap();
        let games = games(dir.path());
        assert_eq!(
            games.first().unwrap().name.chars().count(),
            outside::MOST + 1
        );
    }

    #[test]
    fn a_game_starts_through_its_launcher_and_an_add_on_is_no_game() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).unwrap();
        write("a.item", &item("Tide", "Tide", false));
        write("b.item", &item("TideMusic", "Tide", false));
        write("c.item", "{ broken");
        write("d.txt", &item("No", "No", false));
        let games = games(dir.path());
        assert_eq!(games.len(), 1);
        let game = games.first().unwrap();
        assert_eq!(
            game.start,
            Start::Link(
                "com.epicgames.launcher://apps/ns%3Ac1%3ATide?action=launch&silent=true".into()
            )
        );
        assert!(installs(dir.path()).is_empty());
        write("a.item", &item("Tide", "Tide", true));
        assert_eq!(installs(dir.path()).len(), 1);
    }

    #[test]
    fn a_name_that_would_change_the_link_is_left_out() {
        let odd = Item::read(&item("Tide&action=uninstall", "", false)).unwrap();
        assert_eq!(odd.link(), None);
        assert!(odd.game().is_none());
    }
}
