//! Scenes switched as fast as the keys go, with a pin and a widget made in
//! each, against the real writer of settings.json. As in the app, the pins
//! are the apps service's thread's and the widgets are the main thread's:
//! both hear of a switch only after it is saved, and what they change
//! meanwhile is of the Scene they still show.
#![allow(clippy::unwrap_used, reason = "a test")]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use kaleo_core::apps::PinnedApp;
use kaleo_core::scenes::{Changes, Pins, SceneId, ScenesSettings, ShowPins};
use kaleo_core::settings::{Settings, SettingsStore, SettingsWriter};
use kaleo_core::widgets::{WidgetKind, WidgetLayout, WidgetSize};

type Place = Option<SceneId>;
const AREA: (i32, i32) = (1920, 1040);

fn app(name: &str) -> PinnedApp {
    serde_json::from_value(serde_json::json!({
        "name": name,
        "identity": { "exe": format!("C:\\{name}.exe") },
        "launch": { "kind": "exe", "path": format!("C:\\{name}.exe") },
    }))
    .unwrap()
}

/// What the file has for each place: the pins' names, the widgets' numbers.
type Look = BTreeMap<Place, (Vec<String>, Vec<u32>)>;

fn look(settings: &Settings) -> Look {
    let entry = |pins: &[PinnedApp], widgets: &WidgetLayout| {
        (
            pins.iter().map(|pin| pin.name.clone()).collect(),
            widgets.items.iter().map(|item| item.id).collect(),
        )
    };
    let ScenesSettings {
        on,
        desktop,
        scenes,
        ..
    } = &settings.scenes;
    let mut all: Look = scenes
        .iter()
        .filter_map(|(id, scene)| Some((Some(*id), scene.set.as_ref()?)))
        .chain(desktop.iter().map(|set| (None, set)))
        .map(|(place, set)| (place, entry(&set.pinned, &set.widgets)))
        .collect();
    all.insert(*on, entry(&settings.apps.pinned, &settings.widgets));
    all
}

enum Dock {
    Show(ShowPins),
    Pin(String),
}

enum Desk {
    Show(Place, WidgetLayout, u64),
    Add,
}

/// Which place each thing was made in, as its thread saw it.
type Made<T> = Arc<Mutex<Vec<(Place, T)>>>;

struct App {
    writer: Arc<SettingsWriter>,
    dock: Sender<Dock>,
    desk: Sender<Desk>,
    pins_saved: Arc<AtomicU64>,
    widgets_saved: Arc<AtomicU64>,
    numbers: Arc<AtomicU32>,
}

impl App {
    fn switch(&self, to: Place) {
        let (dock, desk) = (self.dock.clone(), self.desk.clone());
        let (pins_saved, widgets_saved) = (self.pins_saved.clone(), self.widgets_saved.clone());
        let numbers = self.numbers.clone();
        self.writer.change_then(
            "scene",
            move |settings| {
                // As `widgets::take_numbers`: in one step, or a widget added
                // between two would get a number the Scene takes.
                let new = to.filter(|_| settings.scenes.first_time(to));
                let many = new.map_or(0, SceneId::starts_with_many);
                let known = settings.highest_widget();
                let taken = numbers.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |highest| {
                    Some(highest.max(known) + many)
                });
                let above = taken.unwrap().max(known);
                settings.switch_scene(to, AREA, above)
            },
            move |saved| {
                let (_, settings) = saved.unwrap();
                let place = settings.scenes.on;
                let pins = ShowPins {
                    place,
                    pins: settings.apps.pinned.clone(),
                    saved: pins_saved.load(Ordering::SeqCst),
                };
                let _ = dock.send(Dock::Show(pins));
                let saved = widgets_saved.load(Ordering::SeqCst);
                let _ = desk.send(Desk::Show(place, settings.widgets.clone(), saved));
            },
        );
    }
}

fn run_dock(
    mut pins: Pins,
    heard: &Receiver<Dock>,
    writer: &SettingsWriter,
    saved: &Arc<AtomicU64>,
    made: &Made<String>,
) -> Vec<PinnedApp> {
    let mut place = None;
    for message in heard {
        match message {
            Dock::Show(show) => {
                place = show.place;
                pins.show(show);
            }
            Dock::Pin(name) => {
                pins.list.push(app(&name));
                made.lock().unwrap().push((place, name));
                let save = pins.changed();
                let (number, saved) = (save.number, saved.clone());
                writer.change_then(
                    "pins",
                    move |settings| settings.save_pins(save.place, save.pins),
                    move |_| saved.store(number, Ordering::SeqCst),
                );
            }
        }
    }
    pins.list
}

fn run_desk(
    mut layout: WidgetLayout,
    heard: &Receiver<Desk>,
    writer: &SettingsWriter,
    saved: &Arc<AtomicU64>,
    numbers: &AtomicU32,
    made: &Made<u32>,
) -> WidgetLayout {
    let mut place = None;
    let mut changes = Changes::default();
    for message in heard {
        match message {
            Desk::Show(to, file, saved) => {
                place = to;
                layout = changes.newest(to, saved, file);
            }
            Desk::Add => {
                layout.above = numbers.fetch_add(1, Ordering::SeqCst);
                let id = layout.add(WidgetKind::Uuid, WidgetSize::S, AREA).id();
                made.lock().unwrap().push((place, id));
                let number = changes.made(place, &layout);
                let (now, saved) = (layout.clone(), saved.clone());
                writer.change_then(
                    "widgets",
                    move |settings| settings.save_widgets(place, now),
                    move |_| saved.store(number, Ordering::SeqCst),
                );
            }
        }
    }
    layout
}

/// The file at the end, and what was made where.
struct Ended {
    file: Settings,
    pins: Vec<(Place, String)>,
    widgets: Vec<(Place, u32)>,
}

/// Fifty switches, `pause` apart. `adding`: with a pin and a widget made
/// right after each.
fn fifty(store: &SettingsStore, pause: Duration, adding: bool) -> Ended {
    let start = store.read().unwrap();
    let writer = Arc::new(
        SettingsWriter::new(SettingsStore::in_dir(store.path().parent().unwrap()), || {}).unwrap(),
    );
    let (dock, dock_heard) = channel();
    let (desk, desk_heard) = channel();
    let app = App {
        writer: writer.clone(),
        dock,
        desk,
        pins_saved: Arc::default(),
        widgets_saved: Arc::default(),
        numbers: Arc::new(AtomicU32::new(start.highest_widget())),
    };
    let (made_pins, made_widgets): (Made<String>, Made<u32>) = (Arc::default(), Arc::default());
    let dock_thread = {
        let (writer, saved, made) = (writer.clone(), app.pins_saved.clone(), made_pins.clone());
        let pins = Pins::new(None, start.apps.pinned.clone());
        thread::spawn(move || run_dock(pins, &dock_heard, &writer, &saved, &made))
    };
    let desk_thread = {
        let (writer, saved) = (writer.clone(), app.widgets_saved.clone());
        let (numbers, made) = (app.numbers.clone(), made_widgets.clone());
        let layout = start.widgets.clone();
        thread::spawn(move || run_desk(layout, &desk_heard, &writer, &saved, &numbers, &made))
    };
    for at in 0..50_usize {
        // Every Scene and, now and then, the Desktop and straight back.
        let to = SceneId::of_key(u8::try_from([1, 5, 0, 1, 3, 0, 7, 2, 1, 6][at % 10]).unwrap());
        app.switch(to.unwrap());
        if adding {
            app.dock.send(Dock::Pin(format!("pin-{at}"))).unwrap();
            app.desk.send(Desk::Add).unwrap();
        }
        thread::sleep(pause);
    }
    // Every switch is saved and shown before the threads hear the end.
    let (done, wait) = channel();
    writer.change_then("the end", |_| (), move |_| done.send(()).unwrap());
    wait.recv().unwrap();
    drop(app);
    let shown_pins = dock_thread.join().unwrap();
    let shown_widgets = desk_thread.join().unwrap();
    writer.finish();
    let file = store.read().unwrap();
    assert_eq!(shown_pins, file.apps.pinned, "the dock shows what is saved");
    assert_eq!(shown_widgets.items, file.widgets.items);
    let pins = made_pins.lock().unwrap().clone();
    let widgets = made_widgets.lock().unwrap().clone();
    Ended {
        file,
        pins,
        widgets,
    }
}

fn desktop() -> (tempfile::TempDir, SettingsStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = SettingsStore::in_dir(dir.path());
    let mut settings = Settings::default();
    settings.apps.pinned = vec![app("mine"), app("yours")];
    settings
        .widgets
        .add(WidgetKind::QuickNote, WidgetSize::M, AREA);
    settings.widgets.add(WidgetKind::Alarm, WidgetSize::S, AREA);
    store.save(&settings).unwrap();
    (dir, store)
}

#[test]
fn a_pin_and_a_widget_made_in_each_of_fifty_switches_stay_in_their_scene() {
    for pause in [0, 1, 4] {
        let (_dir, store) = desktop();
        let Ended {
            file,
            pins,
            widgets,
        } = fifty(&store, Duration::from_millis(pause), true);
        let all = look(&file);
        assert_eq!((pins.len(), widgets.len()), (50, 50));
        for (place, name) in &pins {
            assert!(all[place].0.contains(name), "{name} left {place:?}");
            // A Scene used for the first time starts with the Desktop's.
            let elsewhere = all.iter().filter(|(of, _)| *of != place);
            for (of, (names, _)) in elsewhere {
                assert!(place.is_none() || !names.contains(name), "{name} in {of:?}");
            }
        }
        for (place, id) in &widgets {
            assert!(all[place].1.contains(id), "widget {id} left {place:?}");
        }
        let numbers: Vec<u32> = all.values().flat_map(|(_, ids)| ids.clone()).collect();
        let different: BTreeSet<u32> = numbers.iter().copied().collect();
        assert_eq!(numbers.len(), different.len(), "two widgets share a number");
        assert!(all[&None].0.starts_with(&["mine".into(), "yours".into()]));
        assert!(all[&None].1.starts_with(&[1, 2]));
    }
}

#[test]
fn ended_at_any_moment_of_fifty_switches_the_desktop_is_whole() {
    let (_dir, store) = desktop();
    let start = look(&store.read().unwrap());
    // What End task would leave: the file as it is, read all along.
    let over = Arc::new(AtomicBool::new(false));
    let watcher = {
        let (over, start) = (over.clone(), start.clone());
        let store = SettingsStore::in_dir(store.path().parent().unwrap());
        thread::spawn(move || {
            let mut seen = BTreeSet::new();
            while !over.load(Ordering::SeqCst) {
                let mut settings = store.read().unwrap();
                seen.insert(settings.scenes.on);
                assert_eq!(look(&settings)[&None], start[&None]);
                // And Alt+0 at the next start brings it out.
                settings.switch_scene(None, AREA, 0);
                let back = look(&settings);
                assert_eq!((&settings.scenes.on, &back[&None]), (&None, &start[&None]));
            }
            seen.len()
        })
    };
    let end = fifty(&store, Duration::from_millis(1), false).file;
    over.store(true, Ordering::SeqCst);
    assert!(watcher.join().unwrap() > 3, "it looked while they switched");
    assert_eq!(look(&end)[&None], start[&None]);
}
