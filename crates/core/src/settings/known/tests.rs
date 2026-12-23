use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Settings of the shape they may take: a map by a name from a list, a
/// choice with parts of its own, optional parts, lists inside.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Doc {
    size: Size,
    apps: Apps,
    rooms: Rooms,
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Size {
    #[default]
    M,
    L,
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Apps {
    pinned: Vec<Pin>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Pin {
    name: String,
    launch: Launch,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum Launch {
    Exe { path: String },
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Rooms {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    all: BTreeMap<Room, Set>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    picks: BTreeMap<Room, Pick>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Room {
    Day,
    Night,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Set {
    pinned: Vec<Pin>,
    widgets: Widgets,
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Widgets {
    items: Vec<Item>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Item {
    id: u32,
    size: String,
    x: i32,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Pick {
    Library(String),
    Folder,
}

fn doc() -> Value {
    json!({
        "size": "l",
        "apps": { "pinned": [
            { "name": "One", "launch": { "kind": "exe", "path": "1" } },
            { "name": "Two", "launch": { "kind": "exe", "path": "2" } },
            { "name": "Three", "launch": { "kind": "exe", "path": "3" } },
        ] },
        "rooms": {
            "all": {
                "day": { "pinned": [], "widgets": { "items": [
                    { "id": 4, "size": "S", "x": 5 },
                    { "id": 6, "size": "L", "x": 7 },
                ] } },
                "night": { "pinned": [], "widgets": { "items": [{ "id": 9, "size": "M", "x": 1 }] } },
            },
            "picks": { "day": { "library": "reeds" }, "night": "folder" },
        },
    })
}

fn known(doc: Value) -> Result<Known<Doc>, String> {
    read::<Doc>(doc).ok_or_else(|| "not read".into())
}

fn saved(known: &Known<Doc>) -> Result<Value, serde_json::Error> {
    let mut doc = serde_json::to_value(&known.value)?;
    known.rest.put_back(&mut doc);
    Ok(doc)
}

#[test]
fn a_document_this_version_wrote_is_read_whole() -> TestResult {
    let known = known(doc())?;
    assert!(known.rest.is_empty());
    assert!(!known.given_up && !known.lost);
    assert_eq!(known.unseen, None);
    assert_eq!(saved(&known)?, doc());
    Ok(())
}

#[test]
fn unknown_fields_stay_where_they_were() -> TestResult {
    let mut later = doc();
    later["glow"] = json!({ "id": 40 });
    later["apps"]["pinned"][1]["badge"] = json!(true);
    later["apps"]["pinned"][1]["launch"]["as"] = json!("admin");
    later["rooms"]["all"]["day"]["widgets"]["items"][1]["tone"] = json!("dark");
    later["rooms"]["all"]["party"] = json!({ "pinned": 1 });
    let known = known(later.clone())?;
    assert_eq!(known.value, self::known(doc())?.value);
    assert!(known.unread.is_empty() && known.missing.is_empty());
    assert!(!known.given_up && !known.lost);
    assert_eq!(known.unknown.len(), 5);
    assert_eq!(known.unseen, Some(40));
    assert_eq!(saved(&known)?, later);
    Ok(())
}

/// What the user does meanwhile wins, and an entry's field follows it.
#[test]
fn unknown_fields_follow_their_entry() -> TestResult {
    let mut later = doc();
    later["apps"]["pinned"][1]["badge"] = json!(true);
    later["apps"]["pinned"][2]["badge"] = json!(false);
    later["rooms"]["all"]["day"]["widgets"]["items"][1]["tone"] = json!("dark");
    let mut known = known(later)?;
    known.value.apps.pinned.rotate_left(1);
    let gone = known.value.apps.pinned.remove(1);
    assert_eq!(gone.name, "Three");
    let day = known.value.rooms.all.get_mut(&Room::Day).ok_or("no day")?;
    day.widgets.items.remove(0);
    day.widgets.items[0].x = 300;
    let saved = saved(&known)?;
    assert_eq!(saved["apps"]["pinned"][0]["badge"], true);
    assert_eq!(saved["apps"]["pinned"][1].get("badge"), None);
    let item = &saved["rooms"]["all"]["day"]["widgets"]["items"][0];
    assert_eq!(
        *item,
        json!({ "id": 6, "size": "L", "x": 300, "tone": "dark" })
    );
    Ok(())
}

/// One bad value, wherever it is, costs that value and nothing beside it.
#[test]
fn an_unreadable_value_costs_only_itself() -> TestResult {
    let mut bad = doc();
    bad["size"] = json!("xl");
    bad["rooms"]["all"]["day"]["widgets"]["items"][0]["size"] = json!(7);
    bad["rooms"]["all"]["night"]["pinned"] = json!("none");
    bad["rooms"]["picks"]["day"] = json!({ "cloud": "reeds" });
    let known = known(bad)?;
    let mut expected = self::known(doc())?.value;
    expected.size = Size::M;
    expected.rooms.picks.remove(&Room::Day);
    let day = expected.rooms.all.get_mut(&Room::Day).ok_or("no day")?;
    day.widgets.items[0].size = "M".into();
    assert_eq!(known.value, expected);
    assert_eq!(known.unread.len(), 4, "{:?}", known.unread);
    assert!(known.unknown.is_empty(), "{:?}", known.unknown);
    assert!(known.given_up && !known.lost);
    Ok(())
}

/// A pin that can't be read stays in the file, whole and in its place, and
/// so does a widget. The others are used.
#[test]
fn unreadable_entries_stay_in_the_file() -> TestResult {
    let mut bad = doc();
    let pins = &mut bad["apps"]["pinned"];
    pins[0]["launch"] = json!({ "kind": "teleport", "to": "Mars" });
    pins[1]["badge"] = json!(true);
    pins[1]["launch"]["path"] = json!(2);
    pins[2]["badge"] = json!(true);
    bad["rooms"]["all"]["day"]["widgets"]["items"][1]["id"] = json!("six");
    bad["rooms"]["all"]["night"]["widgets"]["items"][0] =
        json!({ "id": 9, "tone": "dark", "x": {} , "size": 1, "shape": 3 });
    let known = known(bad.clone())?;
    let names: Vec<_> = known
        .value
        .apps
        .pinned
        .iter()
        .map(|pin| pin.name.as_str())
        .collect();
    assert_eq!(names, ["Three"]);
    assert_eq!(known.unread.len(), 5, "{:?}", known.unread);
    assert_eq!(
        known.unseen,
        Some(1),
        "one is there, its number isn't known"
    );
    let saved = saved(&known)?;
    assert_eq!(saved["apps"], bad["apps"]);
    assert_eq!(
        saved["rooms"]["all"]["day"]["widgets"]["items"],
        bad["rooms"]["all"]["day"]["widgets"]["items"]
    );
    let night = &saved["rooms"]["all"]["night"]["widgets"]["items"][0];
    assert_eq!(
        *night,
        json!({ "id": 9, "tone": "dark", "x": 24, "size": "M", "shape": 3 })
    );
    Ok(())
}

#[test]
fn a_list_of_widgets_that_is_gone_is_known_to_be() -> TestResult {
    for gone in [json!(null), json!(3), json!({ "one": { "id": 77 } })] {
        let mut bad = doc();
        bad["rooms"]["all"]["day"]["widgets"]["items"] = gone.clone();
        let known = known(bad)?;
        assert!(known.lost, "{gone}");
        assert_eq!(known.unseen, (gone["one"]["id"] == 77).then_some(77));
        assert_eq!(known.value.rooms.all.len(), 2);
        assert_eq!(known.value.apps.pinned.len(), 3);
    }
    let mut bad = doc();
    bad["rooms"]["all"]["day"]
        .as_object_mut()
        .ok_or("no day")?
        .remove("widgets");
    let known = known(bad)?;
    assert!(known.lost);
    assert_eq!(known.missing, ["rooms.all.day.widgets"]);
    Ok(())
}

#[test]
fn an_empty_document_is_all_defaults() -> TestResult {
    assert_eq!(known(json!({}))?.value, Doc::default());
    let wrong = json!({ "size": [], "apps": 3, "rooms": "none" });
    assert_eq!(known(wrong)?.value, Doc::default());
    Ok(())
}
