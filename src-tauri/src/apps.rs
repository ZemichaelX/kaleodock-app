//! Wires the apps service (`kaleo_core::win::apps`) to the dock: keeps the
//! IPC copy of the apps current, tells the UI, saves pins, and builds each
//! app's right-click menu.
//!
//! The service starts with the watchdog, before the dock window exists, so
//! its first list is usually ready when the UI asks for it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use kaleo_core::apps::{Identity, PinnedApp};
use kaleo_core::edit::AppsBefore;
use kaleo_core::jumplist::ItemKind;
use kaleo_core::menu::RowIds;
use kaleo_core::scenes::{Pins, SavePins, SceneId, ShowPins};
use kaleo_core::settings::Settings;
use kaleo_core::win::apps::{
    AppMenu, AppView, AppsService, ClickInput, Command, JumpItem, JumpList, Listener, PutIn,
    WindowAction,
};
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::warn;

use crate::ipc::{
    APPS, AppIcon, AppIconsAdded, AppsChanged, DockAppInfo, DockWindowInfo, ICONS, MenuApp,
    MenuIcon, MenuItem, MenuSection, PxRect,
};
use crate::menu::{Anchor, Owner};

static SERVICE: OnceLock<AppsService> = OnceLock::new();
static HANDLE: OnceLock<AppHandle> = OnceLock::new();
/// The app clicked last and its slot, for the previews a click opens.
static CLICKED: Mutex<Option<(String, PxRect)>> = Mutex::new(None);

/// The apps the dock has no room for, and the rows "More apps" last had.
static MORE: Mutex<More> = Mutex::new(More {
    behind: Vec::new(),
    rows: RowIds::new(),
    shown: Vec::new(),
});

struct More {
    /// Their keys, in the dock's order.
    behind: Vec<String>,
    rows: RowIds,
    shown: Vec<DockAppInfo>,
}

/// How long a right-click waits for the apps thread to say what the menu
/// is for. The jump list is not part of that wait: it is read on a thread
/// of its own, and the menu opens without it after 250 ms (KD-281).
const MENU_WAIT: Duration = Duration::from_millis(400);
const LAUNCH: u32 = 1;
const PIN: u32 = 2;
const UNPIN: u32 = 3;
const CLOSE: u32 = 4;
const RESTORE: u32 = 5;
const MINIMIZE: u32 = 6;
const MAXIMIZE: u32 = 7;
const END_TASK: u32 = 8;
/// Jump list item `n` (pinned, then each group, then the tasks) is item
/// `JUMP + n`.
const JUMP: u32 = 100;
/// In "More apps", row `n` is item `n`, and its app's own menu `OWN_MENU + n`.
const OWN_MENU: u32 = 1000;

/// Starts the service. Never fails the app: without it the dock shows no
/// apps, and the log says why.
pub fn start(settings: &Settings, icon_px: u32) {
    #[cfg(feature = "bench")]
    if crate::bench::no_apps() {
        return;
    }
    let listener = Listener {
        apps: Box::new(|views| {
            let windows = views.iter().flat_map(|app| &app.windows);
            crate::now_playing::windows_changed(
                windows
                    .clone()
                    .map(|one| (&one.identity, one.title.as_str())),
            );
            let windows: Vec<Identity> = windows.map(|one| one.identity.clone()).collect();
            let front = views.iter().find(|app| app.active);
            let front = front.map(|app| (app.key.clone(), app.name.clone()));
            let apps: Vec<DockAppInfo> = views.into_iter().map(info).collect();
            if let Ok(mut current) = APPS.lock() {
                current.clone_from(&apps);
            }
            crate::local::games::apps_changed();
            crate::local::usage::apps_changed();
            crate::scenes::apps_changed(windows, front);
            if let Some(app) = HANDLE.get() {
                let keys: Vec<String> = apps.iter().map(|app| app.key.clone()).collect();
                crate::flyout::apps_changed(keys.clone());
                crate::menu::apps_changed(keys);
                crate::menu::refresh_more_apps(more_rows);
                crate::search::apps_changed(app);
                let _ = AppsChanged(apps).emit(app);
                crate::edit::changed();
                crate::preview::apps_changed();
                crate::switcher::apps_changed();
            }
        }),
        icons: Box::new(|icons| {
            let icons: Vec<AppIcon> = icons
                .into_iter()
                .map(|(key, png)| AppIcon {
                    key,
                    url: format!("data:image/png;base64,{}", base64(&png)),
                })
                .collect();
            if let Ok(mut current) = ICONS.lock() {
                current.retain(|icon| !icons.iter().any(|new| new.key == icon.key));
                current.extend(icons.iter().cloned());
            }
            if let Some(app) = HANDLE.get() {
                let _ = AppIconsAdded(icons).emit(app);
            }
        }),
        pins: Box::new(save_pins),
        changing: Box::new(crate::edit::apps_changing),
        clicked: Box::new(|key, previews| {
            let anchor = CLICKED.lock().ok().and_then(|clicked| {
                clicked
                    .as_ref()
                    .filter(|(at, _)| *at == key)
                    .map(|&(_, anchor)| anchor)
            });
            match anchor {
                Some(anchor) if previews => crate::preview::toggle(key, anchor),
                _ => crate::preview::close_for_click(),
            }
        }),
    };
    match AppsService::start(
        Pins::new(settings.scenes.on, settings.apps.pinned.clone()),
        !settings.apps.imported_taskbar_pins,
        icon_px,
        listener,
    ) {
        Ok(service) => {
            let _ = SERVICE.set(service);
        }
        Err(err) => warn!(%err, "apps service failed to start; the dock shows no apps"),
    }
}

/// From now on, changes are sent to the UI too.
pub fn attach(app: &AppHandle) {
    let _ = HANDLE.set(app.clone());
}

fn send(command: Command) {
    if let Some(service) = SERVICE.get() {
        service.send(command);
    }
}

/// A click on an app, with the keys held and where its slot is (for the
/// previews, if it has several windows).
pub fn click(key: String, input: ClickInput, anchor: PxRect) {
    if let Ok(mut clicked) = CLICKED.lock() {
        *clicked = Some((key.clone(), anchor));
    }
    send(Command::Click(key, input));
}

/// Win+1 to Win+0 on the app in `slot` (1 to 10), as a click on it.
pub fn shortcut(slot: u8, how: kaleo_core::shortcuts::AppKeys) {
    send(Command::Shortcut(slot, how));
}

/// A drag of an app ended: it moves, or the log says why not.
pub fn drag(key: String, end: kaleo_core::win::apps::DragEnd) {
    send(Command::Drag(key, end));
}

/// Start search's Enter on an app the dock shows: decided and done as a
/// click with these keys would be.
pub fn press(key: String, input: ClickInput) {
    send(Command::Click(key, input));
}

/// Start search's "New window": another copy of the app starts.
pub fn launch(key: String) {
    send(Command::Launch(key));
}

/// Start search's "Pin to dock" (`on`) or "Unpin from dock" for an app
/// the dock shows, in the Scene that is on.
pub fn pin_shown(key: String, on: bool) {
    send(Command::PinShown(key, on));
}

/// Start search's "Pin to dock" for an app of the Start menu's list that
/// the dock doesn't show.
pub fn pin_listed(app: PinnedApp) {
    send(Command::PinListed(app));
}

/// Edit dock: an app goes in at place `to` of the dock's apps, or behind
/// the last pinned one.
pub fn put_in(app: PutIn, to: Option<usize>) {
    send(Command::PutIn(app, to));
}

/// Edit dock's minus: its pin in `place` goes, as from its menu.
pub fn unpin(place: Option<SceneId>, key: String) {
    send(Command::Unpin(place, key));
}

/// Edit dock's Undo: the pins of `place` and the dock's order as before.
pub fn take_back(place: Option<SceneId>, before: AppsBefore) {
    send(Command::TakeBack(place, before));
}

/// Esc in the dock: the keyboard goes back to the window that had it.
pub fn return_keyboard() {
    send(Command::ReturnKeyboard);
}

/// The Start button. Without the apps service (it failed to start), the
/// Windows key is pressed straight away.
pub fn open_start() {
    if let Some(service) = SERVICE.get() {
        service.send(Command::Start);
    } else if !kaleo_core::win::start::toggle_start_menu() {
        warn!("Windows did not take the Start key press");
    }
}

/// The Show desktop strip: every window out of the way, or back.
pub fn show_desktop() {
    send(Command::ShowDesktop);
}

/// Brings one window forward. `id` is its handle as the UI got it.
pub fn focus_window(id: &str) {
    if let Ok(hwnd) = id.parse() {
        send(Command::FocusWindow(hwnd));
    }
}

/// Asks one window to close.
pub fn close_window(id: &str) {
    if let Ok(hwnd) = id.parse() {
        send(Command::CloseWindow(hwnd));
    }
}

/// `scene` is on (`None`: the Desktop) and has these pins in the settings
/// file. On the settings writer's thread, so [`PINS_SAVED`] is what the
/// file has.
pub fn set_pins(scene: Option<SceneId>, pins: Vec<PinnedApp>) {
    send(Command::SetPins(ShowPins {
        place: scene,
        pins,
        saved: PINS_SAVED.load(Ordering::SeqCst),
    }));
}

pub fn set_icon_px(px: u32) {
    send(Command::SetIconSize(px));
}

fn info(view: AppView) -> DockAppInfo {
    DockAppInfo {
        key: view.key,
        name: view.name,
        pinned: view.pinned,
        active: view.active,
        attention: view.attention,
        starting: view.starting,
        windows: view
            .windows
            .into_iter()
            .map(|window| DockWindowInfo {
                id: window.id.to_string(),
                title: window.title,
                minimized: window.minimized,
            })
            .collect(),
    }
}

/// The number of the last change to the pins that is in the file.
static PINS_SAVED: AtomicU64 = AtomicU64::new(0);

/// Saves pinned apps with the Scene they were changed in, which may not be
/// on any more, keeping everything else in the file.
fn save_pins(
    SavePins {
        place,
        pins,
        number,
    }: SavePins,
) {
    crate::settings_write::change_then(
        "pinned apps",
        move |settings| {
            settings.save_pins(place, pins);
            settings.apps.imported_taskbar_pins = true;
        },
        move |saved| {
            if let Ok(((), settings)) = saved {
                PINS_SAVED.store(number, Ordering::SeqCst);
                crate::scenes::pins_saved(settings);
            }
        },
    );
}

/// Opens an app's menu (Figma "App menu - jump list" 826:35045): its
/// jump list (pinned items, recent and the app's own groups, its tasks), a
/// new window or the app itself, pin or unpin, End task (when Windows'
/// setting is on) and close. With Shift held on a running app, the window menu instead:
/// restore, minimise, maximise and close. Call it off the IPC callback: it
/// waits for the apps service.
pub fn open_menu(key: &str, anchor: PxRect, keyboard: bool, window_menu: bool) {
    let Some(service) = SERVICE.get() else {
        return;
    };
    let key = key.to_owned();
    // The dock stays while this waits.
    let _asking = crate::menu::asking();
    let Some(Some(menu)) = service.ask(|reply| Command::Menu(key, reply), MENU_WAIT) else {
        return;
    };
    let owner = Owner::App(menu.key.clone());
    let anchor = Anchor::Slot(anchor);
    if window_menu && menu.windows > 0 {
        let AppMenu { key, .. } = menu.clone();
        crate::menu::open(
            owner,
            window_sections(&menu),
            anchor,
            keyboard,
            Box::new(move |chosen| {
                let action = match chosen {
                    Some(RESTORE) => WindowAction::Restore,
                    Some(MINIMIZE) => WindowAction::Minimize,
                    Some(MAXIMIZE) => WindowAction::Maximize,
                    Some(CLOSE) => WindowAction::Close,
                    _ => return,
                };
                send(Command::Windows(key, action));
            }),
        );
        return;
    }
    let menu = with_jump_list(menu);
    let sections = app_sections(&menu);
    let AppMenu {
        key,
        place,
        to_pin,
        jump,
        ..
    } = menu;
    crate::menu::open(
        owner,
        sections,
        anchor,
        keyboard,
        Box::new(move |chosen| {
            let Some(chosen) = chosen else {
                return;
            };
            let command = match chosen {
                LAUNCH => Command::Launch(key),
                PIN => {
                    let Some(app) = to_pin else {
                        return;
                    };
                    Command::Pin(place, app)
                }
                UNPIN => Command::Unpin(place, key),
                CLOSE => Command::CloseApp(key),
                END_TASK => Command::EndTask(key),
                _ => {
                    let Some(item) = chosen
                        .checked_sub(JUMP)
                        .and_then(|at| usize::try_from(at).ok())
                        .and_then(|at| jump_items(&jump).nth(at))
                    else {
                        return;
                    };
                    Command::OpenJump(item.open.clone())
                }
            };
            send(command);
        }),
    );
}

/// The "More apps" menu: `keys`, the apps without room in the dock, as the
/// dock would show them, and following them while it is open. A row does
/// what a click on the app's icon does, its previews beside the button
/// (`anchor`); a right-click or the menu key opens the app's own menu there.
pub fn open_more(keys: Vec<String>, anchor: PxRect, keyboard: bool) {
    if let Ok(mut more) = MORE.lock() {
        more.behind = keys;
        more.rows = RowIds::new();
    }
    let (items, rows) = more_rows();
    if items.is_empty() {
        return;
    }
    crate::menu::open_more_apps(
        items,
        rows,
        anchor,
        keyboard,
        Box::new(move |chosen| {
            let Some(chosen) = chosen else {
                return;
            };
            let app = MORE.lock().ok().and_then(|more| {
                let key = more.rows.key(chosen % OWN_MENU)?;
                more.shown.iter().find(|app| app.key == key).cloned()
            });
            let Some(app) = app else {
                return;
            };
            if chosen >= OWN_MENU {
                // It waits for the apps service: not on the main thread.
                drop(tauri::async_runtime::spawn_blocking(move || {
                    open_menu(&app.key, anchor, keyboard, false);
                }));
                return;
            }
            let input = ClickInput {
                seen_running: !app.windows.is_empty(),
                ..ClickInput::default()
            };
            click(app.key, input, anchor);
        }),
    );
}

/// The apps the dock has no room for now: "More apps" follows.
pub fn set_behind(keys: Vec<String>) {
    if let Ok(mut more) = MORE.lock() {
        more.behind = keys;
    }
    crate::menu::refresh_more_apps(more_rows);
}

/// The rows of "More apps" as the apps are now.
fn more_rows() -> (Vec<MenuItem>, Vec<MenuApp>) {
    let Ok(all) = APPS.lock().map(|apps| apps.clone()) else {
        return (Vec::new(), Vec::new());
    };
    let icons = ICONS.lock().map(|icons| icons.clone()).unwrap_or_default();
    let Ok(mut more) = MORE.lock() else {
        return (Vec::new(), Vec::new());
    };
    let shown: Vec<DockAppInfo> = more
        .behind
        .iter()
        .filter_map(|key| all.iter().find(|app| app.key == *key).cloned())
        .collect();
    let rows = shown
        .iter()
        .map(|app| {
            let id = more.rows.id(&app.key);
            let item = MenuItem {
                id,
                label: app.name.clone(),
                icon: MenuIcon::None,
                hint: None,
            };
            let row = MenuApp {
                id,
                icon: icons
                    .iter()
                    .find(|icon| icon.key == app.key)
                    .map(|icon| icon.url.clone()),
                running: !app.windows.is_empty(),
                active: app.active,
                attention: app.attention,
                menu: OWN_MENU + id,
            };
            (item, row)
        })
        .unzip();
    more.shown = shown;
    rows
}

/// The menu with the app's jump list, where Windows hands it over in
/// time; without it otherwise, so a right-click always opens a menu. A
/// recent file on a network share that doesn't answer once kept the menu
/// shut and every other click on the dock waiting (KD-281).
fn with_jump_list(mut menu: AppMenu) -> AppMenu {
    let Some(app_id) = menu.app_id.clone() else {
        return menu;
    };
    let begun = std::time::Instant::now();
    let jump = kaleo_core::win::apps::jump_list(&app_id);
    let ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
    let Some(jump) = jump else {
        tracing::info!(
            ms,
            "apps: the menu opens without its jump list; Windows is still reading it"
        );
        return menu;
    };
    // Counts only: what the items are is the user's own.
    tracing::debug!(
        pinned = jump.pinned.len(),
        groups = jump.groups.len(),
        items = jump
            .groups
            .iter()
            .map(|group| group.items.len())
            .sum::<usize>(),
        tasks = jump.tasks.len(),
        ms,
        "apps: the menu's jump list"
    );
    menu.jump = jump;
    menu
}

/// Every item of a jump list in menu order: pinned, each group, tasks.
fn jump_items(jump: &JumpList) -> impl Iterator<Item = &JumpItem> {
    jump.pinned
        .iter()
        .chain(jump.groups.iter().flat_map(|group| &group.items))
        .chain(&jump.tasks)
}

fn jump_icon(kind: ItemKind) -> MenuIcon {
    match kind {
        ItemKind::File => MenuIcon::Document,
        ItemKind::Folder => MenuIcon::Folder,
        ItemKind::Web => MenuIcon::Web,
        ItemKind::Task => MenuIcon::Desktop,
        ItemKind::Private => MenuIcon::Private,
    }
}

fn item(id: u32, label: impl Into<String>, icon: MenuIcon, hint: Option<&str>) -> MenuItem {
    MenuItem {
        id,
        label: label.into(),
        icon,
        hint: hint.map(Into::into),
    }
}

fn close_item(windows: usize) -> MenuItem {
    if windows == 1 {
        item(CLOSE, "Close window", MenuIcon::Dismiss, Some("Alt+F4"))
    } else {
        item(
            CLOSE,
            format!("Close all {windows} windows"),
            MenuIcon::Dismiss,
            None,
        )
    }
}

/// The app menu's parts, top to bottom, as in Figma: the file groups
/// (Pinned, then Recent and the app's own, sharing one scrolling area),
/// Tasks, the app's actions, then End task and close. An empty part is
/// left out with its divider.
fn app_sections(menu: &AppMenu) -> Vec<MenuSection> {
    let mut ids = JUMP..;
    let mut part = |heading: &str, items: &[JumpItem], scrolls: bool| MenuSection {
        heading: Some(heading.to_owned()),
        // Items first: zip stops at the last item without taking another id.
        items: items
            .iter()
            .zip(ids.by_ref())
            .map(|(entry, id)| item(id, entry.name.clone(), jump_icon(entry.kind), None))
            .collect(),
        scrolls,
    };
    let jump = &menu.jump;
    let mut sections = vec![part("Pinned", &jump.pinned, true)];
    for group in &jump.groups {
        sections.push(part(&group.heading, &group.items, true));
    }
    sections.push(part("Tasks", &jump.tasks, false));
    let start = if menu.windows > 0 {
        "New window".to_owned()
    } else {
        menu.name.clone()
    };
    // Chrome and Edge bring a task of their own with this very name, which
    // does the same: the menu says it once (KD-453).
    let own = |task: &JumpItem| task.name.trim().eq_ignore_ascii_case(&start);
    let twice = menu.windows > 0 && jump.tasks.iter().any(own);
    let mut middle = Vec::new();
    if !twice {
        middle.push(item(LAUNCH, start, MenuIcon::Desktop, None));
    }
    if menu.pinned {
        middle.push(item(UNPIN, "Unpin from dock", MenuIcon::PinOff, None));
    } else if menu.to_pin.is_some() {
        middle.push(item(PIN, "Pin to dock", MenuIcon::Pin, None));
    }
    sections.push(MenuSection {
        heading: None,
        items: middle,
        scrolls: false,
    });
    // End task above close, as on the Windows 11 taskbar and in Figma.
    let mut last = Vec::new();
    if menu.end_task {
        last.push(item(END_TASK, "End task", MenuIcon::EndTask, None));
    }
    if menu.windows > 0 {
        last.push(close_item(menu.windows));
    }
    sections.push(MenuSection {
        heading: None,
        items: last,
        scrolls: false,
    });
    sections
}

/// The window menu (Shift+right-click on a running app).
fn window_sections(menu: &AppMenu) -> Vec<MenuSection> {
    let several = menu.windows > 1;
    let label = |one: &str, all: &str| {
        if several {
            all.to_owned()
        } else {
            one.to_owned()
        }
    };
    let mut items = vec![
        item(
            RESTORE,
            label("Restore", "Restore all windows"),
            MenuIcon::Desktop,
            None,
        ),
        item(
            MINIMIZE,
            label("Minimise", "Minimise all windows"),
            MenuIcon::None,
            None,
        ),
    ];
    if !several {
        items.push(item(MAXIMIZE, "Maximise", MenuIcon::None, None));
    }
    vec![
        MenuSection {
            heading: None,
            items,
            scrolls: false,
        },
        MenuSection {
            heading: None,
            items: vec![close_item(menu.windows)],
            scrolls: false,
        },
    ]
}

/// Standard base64 with padding, for `data:` URLs.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18u32, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(
                    ALPHABET[usize::try_from((n >> shift) & 63).unwrap_or(0)],
                ));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{JUMP, LAUNCH, app_sections, base64, jump_items};
    use kaleo_core::jumplist::ItemKind;
    use kaleo_core::win::apps::{AppMenu, JumpGroup, JumpItem, JumpList, JumpOpen};

    fn jump(name: &str) -> JumpItem {
        JumpItem {
            name: name.to_owned(),
            kind: ItemKind::File,
            open: JumpOpen {
                file: name.to_owned(),
                arguments: String::new(),
                directory: String::new(),
            },
        }
    }

    fn menu(windows: usize, jump: JumpList) -> AppMenu {
        AppMenu {
            key: "app".into(),
            name: "App".into(),
            pinned: true,
            place: None,
            to_pin: None,
            windows,
            app_id: None,
            jump,
            end_task: true,
        }
    }

    /// The rows named "New window" or the app's own name, by their numbers.
    fn starts(windows: usize, tasks: &[&str]) -> Vec<u32> {
        let tasks = tasks.iter().map(|name| jump(name)).collect();
        let jump = JumpList {
            tasks,
            ..JumpList::default()
        };
        app_sections(&menu(windows, jump))
            .into_iter()
            .flat_map(|section| section.items)
            .filter(|row| row.label.eq_ignore_ascii_case("new window") || row.label == "App")
            .map(|row| row.id)
            .collect()
    }

    /// KD-453: Chrome's menu had "New window" twice, its own task and ours.
    #[test]
    fn new_window_stands_in_a_menu_once() {
        assert_eq!(starts(2, &["New window", "New Incognito window"]), [JUMP]);
        assert_eq!(starts(1, &["New Window"]), [JUMP]);
        assert_eq!(starts(1, &["New private window"]), [LAUNCH]);
        assert_eq!(starts(1, &[]), [LAUNCH]);
        // Not running, ours has the app's name and stays.
        assert_eq!(starts(0, &["New window"]), [JUMP, LAUNCH]);
    }

    #[test]
    fn each_jump_row_chooses_its_own_item() {
        let menu = menu(
            1,
            JumpList {
                pinned: vec![jump("a"), jump("b")],
                groups: vec![
                    JumpGroup {
                        heading: "Recent".into(),
                        items: vec![jump("c")],
                    },
                    JumpGroup {
                        heading: "Most visited".into(),
                        items: Vec::new(),
                    },
                ],
                tasks: vec![jump("d")],
            },
        );
        let rows: Vec<(u32, String)> = app_sections(&menu)
            .into_iter()
            .flat_map(|section| section.items)
            .filter(|row| row.id >= JUMP)
            .map(|row| (row.id, row.label))
            .collect();
        for (id, label) in rows {
            let at = usize::try_from(id - JUMP).unwrap_or(usize::MAX);
            let chosen = jump_items(&menu.jump).nth(at).map(|item| item.name.clone());
            assert_eq!(chosen, Some(label));
        }
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xFF, 0xEE]), "/+4=");
    }
}
