use serde_json::json;

use super::*;
use crate::settings::{NotKept, SettingsWriter};
use crate::widgets::WidgetKind;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Files as the builds of tonight's branches wrote them, with everything in
/// them set to something: next, glass, Scenes, the dock's edges, wallpapers,
/// in the way. Two of them are version 14.
const FILES: [(&str, &str); 6] = [
    ("next", include_str!("../v12.json")),
    ("glass", include_str!("../v13.json")),
    ("scenes", include_str!("../v14.json")),
    ("edges", include_str!("../v14-edges.json")),
    ("wallpapers", include_str!("../v15.json")),
    ("in the way", include_str!("../v17.json")),
];

fn store() -> io::Result<(tempfile::TempDir, SettingsStore)> {
    let dir = tempfile::tempdir()?;
    let store = SettingsStore::in_dir(dir.path());
    Ok((dir, store))
}

/// next's file as this version writes it: whatever that is by now, a start
/// has no reason to change it.
fn mine() -> Result<String, Box<dyn std::error::Error>> {
    let (known, _) = parse(FILES[0].1.as_bytes())?;
    Ok(serde_json::to_string(&known.value)?)
}

fn change(
    store: &SettingsStore,
    change: impl FnOnce(&mut Settings) + Send + 'static,
) -> TestResult {
    let writer = SettingsWriter::new(SettingsStore {
        path: store.path.clone(),
        shut: false,
    })?;
    writer.change("test", change);
    writer.finish();
    Ok(())
}

fn file(store: &SettingsStore) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_slice(&std::fs::read(store.path())?)?)
}

/// What both know is the same, at every depth: a field only one of them
/// has (one an older file never had, one a newer build added) is not
/// compared here.
fn agrees(here: &Value, file: &Value, at: &str) {
    if let (Value::Object(here), Value::Object(file)) = (here, file) {
        for (key, value) in here {
            if let Some(was) = file.get(key) {
                agrees(value, was, &format!("{at}.{key}"));
            }
        }
    } else {
        assert_eq!(here, file, "{at} changed");
    }
}

/// Every field of `file` that `now` has, by its value; `now` may have more.
fn holds(now: &Value, file: &Value, at: &str) {
    if let (Value::Object(now), Value::Object(file)) = (now, file) {
        for (key, value) in file {
            let at = format!("{at}.{key}");
            assert!(now.contains_key(key), "{at} is gone");
            holds(&now[key], value, &at);
        }
    } else {
        assert_eq!(now, file, "{at} changed");
    }
}

/// KD-077 and KD-078, the tester's matrix: an update from any of the
/// branches to this build. Nothing is reset, whatever the versions are, and
/// a change saves everything this build doesn't know along with the rest.
#[test]
fn every_branchs_file_loads_here() -> TestResult {
    for (name, text) in FILES {
        let written: Value = serde_json::from_str(text)?;
        // As it is, and as if this build's version were the same number.
        for version in [version_of(&written), SETTINGS_VERSION] {
            let mut doc = written.clone();
            doc["version"] = version.into();
            let (_dir, store) = store()?;
            let bytes = serde_json::to_vec(&doc)?;
            std::fs::write(store.path(), &bytes)?;
            let (settings, outcome) = store.load();
            let as_read = format!("{name} as version {version}: {outcome:?}");
            let newer = version > SETTINGS_VERSION;
            match outcome {
                LoadOutcome::NewerVersionKept { .. } => assert!(newer, "{as_read}"),
                LoadOutcome::Loaded
                | LoadOutcome::Migrated { .. }
                | LoadOutcome::Partly { unread: 0, .. } => assert!(!newer, "{as_read}"),
                _ => return Err(as_read.into()),
            }
            // What both know is as the user set it.
            let here = serde_json::to_value(&settings)?;
            // A dock from before it could move stands at the bottom.
            doc["dock"]
                .as_object_mut()
                .ok_or("no dock")?
                .entry("edge")
                .or_insert_with(|| "bottom".into());
            for (key, value) in here.as_object().ok_or("not an object")? {
                if let (Some(was), false) = (doc.get(key), key == "version") {
                    agrees(value, was, &format!("{as_read} {key}"));
                }
            }
            assert!(!settings.apps.pinned.is_empty(), "{as_read}");
            assert!(!settings.widgets.items.is_empty(), "{as_read}");
            // Widgets put away with another Scene aren't seen here.
            let all = known::highest_widget(&doc).unwrap_or_default();
            let seen = known::highest_widget(&here).unwrap_or_default();
            let unseen = outcome.unseen(&settings);
            assert!(unseen > 0 || seen == all, "{as_read}");

            change(&store, |settings| settings.dock.clock_seconds = false)?;
            if newer {
                assert_eq!(std::fs::read(store.path())?, bytes, "{as_read}");
                continue;
            }
            doc["dock"]["clockSeconds"] = false.into();
            doc["version"] = SETTINGS_VERSION.into();
            holds(&file(&store)?, &doc, &as_read);
        }
    }
    Ok(())
}

/// Every field of the file, one after the other, missing or unreadable:
/// the rest is as it was.
#[test]
fn one_field_never_costs_another() -> TestResult {
    let whole: Value = serde_json::from_str(&mine()?)?;
    let mut sections = 0;
    for (section, fields) in whole.as_object().ok_or("not an object")? {
        let Some(fields) = fields.as_object() else {
            continue;
        };
        for field in fields.keys() {
            for bad in [None, Some(json!({ "later": 1 })), Some(json!([[]]))] {
                let mut doc = whole.clone();
                let holder = doc[section].as_object_mut().ok_or("no section")?;
                match bad {
                    None => holder.remove(field),
                    Some(bad) => holder.insert(field.clone(), bad),
                };
                let (_dir, store) = store()?;
                std::fs::write(store.path(), serde_json::to_vec(&doc)?)?;
                let (settings, outcome) = store.load();
                let at = format!("{section}.{field}: {outcome:?}");
                assert!(
                    !matches!(outcome, LoadOutcome::RecoveredFromCorrupt { .. }),
                    "{at}"
                );
                let mut now = serde_json::to_value(&settings)?;
                let mut before = whole.clone();
                for doc in [&mut now, &mut before] {
                    let holder = doc[section].as_object_mut().ok_or("no section")?;
                    holder.remove(field);
                }
                holds(&now, &before, &at);
                // Without the list of widgets, there may be some.
                let widgets = section == "widgets" && field == "items";
                assert_eq!(outcome.unseen(&settings) > 0, widgets, "{at}");
            }
        }
        sections += 1;
    }
    assert!(sections >= 7);
    Ok(())
}

/// Every struct of the settings finds a field it doesn't know, so that it
/// is kept: `deny_unknown_fields` on each of them.
#[test]
fn an_unknown_field_is_kept_everywhere() -> TestResult {
    fn add(value: &mut Value, added: &mut usize) {
        match value {
            // A wallpaper's pick is a name and what it is, not a struct.
            Value::Object(map) if !map.contains_key("library") => {
                map.values_mut().for_each(|value| add(value, added));
                map.insert("later".into(), json!({ "n": added }));
                *added += 1;
            }
            Value::Array(list) => list.iter_mut().for_each(|value| add(value, added)),
            _ => {}
        }
    }
    for (name, text) in FILES {
        // Every version's file has something in every section it knew.
        let mut doc: Value = serde_json::from_str(text)?;
        doc["version"] = SETTINGS_VERSION.into();
        let mut added = 0;
        add(&mut doc, &mut added);
        assert!(added > 15);
        let (_dir, store) = store()?;
        std::fs::write(store.path(), serde_json::to_vec(&doc)?)?;
        store.load();
        change(&store, |settings| {
            settings.updates.check = !settings.updates.check;
        })?;
        let check = &mut doc["updates"]["check"];
        *check = (*check == false).into();
        holds(&file(&store)?, &doc, name);
    }
    Ok(())
}

/// KD-079: the last file that was read whole takes a damaged one's place,
/// and what widgets kept isn't forgotten, at this start and later ones.
#[test]
fn a_damaged_file_is_replaced_by_the_last_good_one() -> TestResult {
    let (_dir, store) = store()?;
    std::fs::write(store.path(), mine()?)?;
    let (good, _) = store.load();
    assert_eq!(std::fs::read(store.good_copy())?, mine()?.as_bytes());
    // All zeros, as a PC that lost power can leave it.
    let damaged = vec![0_u8; 700];
    std::fs::write(store.path(), &damaged)?;

    let (settings, outcome) = store.load();
    let LoadOutcome::RecoveredFromCorrupt { backup, from_good } = &outcome else {
        return Err(format!("{outcome:?}").into());
    };
    assert!(from_good);
    assert_eq!(std::fs::read(backup)?, damaged);
    let lost = settings.lost_widgets;
    assert_eq!(
        settings,
        Settings {
            lost_widgets: lost,
            ..good
        }
    );
    assert_eq!(outcome.unseen(&settings), lost);
    assert!(lost >= WIDGETS_A_FILE);
    // The next start is an ordinary one, and still forgets nothing.
    let (settings, outcome) = store.load();
    assert_eq!(outcome, LoadOutcome::Loaded);
    assert_eq!(outcome.unseen(&settings), lost);
    Ok(())
}

/// KD-090: after a damaged file the run keeps changes as ever, and so do
/// the ones after it, though widgets may be missing for good. Only a file
/// from a newer version, or one that can't be read, is said to keep none.
#[test]
fn only_a_newer_file_is_said_to_be_from_a_newer_version() -> TestResult {
    let (_dir, store) = store()?;
    std::fs::write(store.path(), mine()?)?;
    store.load();
    let whole = mine()?;
    std::fs::write(store.path(), &whole[..whole.len() / 2])?;
    for start in 0..4 {
        let (settings, outcome) = store.load();
        assert_eq!(outcome.not_kept(), None, "start {start}: {outcome:?}");
        assert!(outcome.unseen(&settings) > 0, "start {start}");
    }
    let mut doc = file(&store)?;
    doc["version"] = (SETTINGS_VERSION + 1).into();
    std::fs::write(store.path(), serde_json::to_vec(&doc)?)?;
    for _ in 0..2 {
        assert_eq!(store.load().1.not_kept(), Some(NotKept::Newer));
    }
    std::fs::remove_file(store.path())?;
    std::fs::create_dir(store.path())?;
    assert_eq!(store.load().1.not_kept(), Some(NotKept::NotRead));
    Ok(())
}

/// What a run changed is in the good copy after its Quit, so a file damaged
/// before the next start costs none of it.
#[test]
fn a_quit_refreshes_the_good_copy() -> TestResult {
    let (_dir, store) = store()?;
    std::fs::write(store.path(), mine()?)?;
    store.load();
    change(&store, |settings| settings.dock.clock_seconds = false)?;
    store.keep_good_at_quit();
    let saved = std::fs::read(store.path())?;
    assert_eq!(std::fs::read(store.good_copy())?, saved);
    std::fs::write(store.path(), b"{")?;
    let (settings, _) = store.load();
    assert!(!settings.dock.clock_seconds);

    // Damaged, not all readable or from a newer version: the copy stays.
    let good = std::fs::read(store.good_copy())?;
    let mut partly: Value = serde_json::from_slice(&good)?;
    partly["dock"]["size"] = "xl".into();
    let mut newer: Value = serde_json::from_slice(&good)?;
    newer["version"] = (SETTINGS_VERSION + 1).into();
    for bytes in [
        b"{".to_vec(),
        serde_json::to_vec(&partly)?,
        serde_json::to_vec(&newer)?,
    ] {
        std::fs::write(store.path(), bytes)?;
        store.keep_good_at_quit();
        assert_eq!(std::fs::read(store.good_copy())?, good);
    }
    Ok(())
}

/// A run that couldn't read the file knows nothing of it.
#[test]
fn a_run_without_the_file_copies_nothing_at_its_quit() -> TestResult {
    let (_dir, store) = store()?;
    std::fs::write(store.path(), mine()?)?;
    let store = store.shut();
    store.keep_good_at_quit();
    assert!(!store.good_copy().exists());
    Ok(())
}

#[test]
fn with_both_damaged_defaults_are_used_and_nothing_is_forgotten() -> TestResult {
    let (dir, store) = store()?;
    let mut before = 0;
    for _ in 0..3 {
        std::fs::write(store.path(), b"{\"version\": 1, \"wid")?;
        std::fs::write(store.good_copy(), b"")?;
        let (settings, outcome) = store.load();
        assert!(matches!(
            outcome,
            LoadOutcome::RecoveredFromCorrupt {
                from_good: false,
                ..
            }
        ));
        assert!(settings.widgets.items.is_empty());
        // Every loss has numbers of its own.
        assert!(outcome.unseen(&settings) > before);
        before = outcome.unseen(&settings);
        assert_eq!(store.load().1, LoadOutcome::Loaded);
        assert_eq!(store.load().0.lost_widgets, before);
    }
    let set_aside = std::fs::read_dir(dir.path())?
        .flatten()
        .filter(|file| file.file_name().to_string_lossy().contains("corrupt"))
        .count();
    assert_eq!(set_aside, 3, "none was written over");
    assert!(before < FAR_ABOVE);
    Ok(())
}

/// A file damaged while the app runs: the change goes to the good copy.
#[test]
fn a_change_to_a_damaged_file_keeps_the_rest() -> TestResult {
    let (_dir, store) = store()?;
    std::fs::write(store.path(), mine()?)?;
    let (good, _) = store.load();
    std::fs::write(store.path(), b"{")?;
    change(&store, |settings| settings.dock.clock_seconds = false)?;
    let saved = store.read()?;
    assert_eq!(saved.apps, good.apps);
    assert_eq!(saved.widgets, good.widgets);
    assert!(!saved.dock.clock_seconds);
    assert!(saved.lost_widgets > 0);
    Ok(())
}

/// The good copy may be a newer version's, after a way back: it is put in
/// place as it is, and never written over.
#[test]
fn a_newer_good_copy_is_never_written_over() -> TestResult {
    let (_dir, store) = store()?;
    let newer = SETTINGS_VERSION + 1;
    let mut doc: Value = serde_json::from_str(&mine()?)?;
    doc["version"] = newer.into();
    let bytes = serde_json::to_vec(&doc)?;
    std::fs::write(store.good_copy(), &bytes)?;
    std::fs::write(store.path(), b"{")?;
    let (settings, outcome) = store.load();
    assert!(matches!(outcome, LoadOutcome::NewerVersionKept { version, .. } if version == newer));
    assert!(!settings.widgets.items.is_empty());
    change(&store, |settings| settings.dock.clock_seconds = false)?;
    assert_eq!(std::fs::read(store.path())?, bytes);
    assert_eq!(std::fs::read(store.good_copy())?, bytes);

    // A file of this version's own is there again: the newer one stays.
    std::fs::remove_file(store.newer_copy(newer))?;
    std::fs::write(store.path(), mine()?)?;
    assert_eq!(store.load().1, LoadOutcome::Loaded);
    assert_eq!(std::fs::read(store.good_copy())?, mine()?.as_bytes());
    assert_eq!(std::fs::read(store.newer_copy(newer))?, bytes);
    Ok(())
}

/// A file with values given up isn't copied over one that was read whole.
#[test]
fn only_a_file_read_whole_is_a_good_copy() -> TestResult {
    let (_dir, store) = store()?;
    std::fs::write(store.path(), mine()?)?;
    store.load();
    let mut doc: Value = serde_json::from_str(&mine()?)?;
    doc["dock"]["size"] = "xl".into();
    std::fs::write(store.path(), serde_json::to_vec(&doc)?)?;
    store.load();
    assert_eq!(std::fs::read(store.good_copy())?, mine()?.as_bytes());
    // A widget this build has no kind for is still in the file: it is whole.
    doc["dock"]["size"] = "l".into();
    doc["widgets"]["items"][0]["kind"] = "aquarium".into();
    let bytes = serde_json::to_vec(&doc)?;
    std::fs::write(store.path(), &bytes)?;
    let (settings, outcome) = store.load();
    assert!(
        matches!(outcome, LoadOutcome::Partly { unread: 1, .. }),
        "{outcome:?}"
    );
    assert!(outcome.unseen(&settings) > 0);
    assert_eq!(std::fs::read(store.good_copy())?, bytes);
    change(&store, |settings| settings.widgets.items.clear())?;
    assert_eq!(file(&store)?["widgets"]["items"][0]["kind"], "aquarium");
    assert!(WidgetKind::ALL.len() > 1);
    Ok(())
}

/// The good copy is there, but another program holds it: nothing is thrown
/// away for defaults.
#[test]
fn a_good_copy_that_is_held_is_waited_for_at_the_next_start() -> TestResult {
    let (_dir, store) = store()?;
    std::fs::write(store.path(), b"{")?;
    std::fs::create_dir(store.good_copy())?;
    assert_eq!(
        store.load(),
        (Settings::default(), LoadOutcome::UnreadableKept)
    );
    assert_eq!(std::fs::read(store.path())?, b"{");
    Ok(())
}

#[test]
fn a_byte_order_mark_is_no_damage() -> TestResult {
    let (_dir, store) = store()?;
    std::fs::write(store.path(), format!("\u{feff}{}", mine()?))?;
    assert_eq!(store.load().1, LoadOutcome::Loaded);
    Ok(())
}
