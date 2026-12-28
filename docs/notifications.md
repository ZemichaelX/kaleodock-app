# Notifications in v1: the bell's list and Kaleo's toast

Lane 4. Design: Figma "Notification list" 463:27651 (Default, Do not disturb, Empty, Access off), "Toast" 463:27394 (Kind=Kaleo), "Tray notifications" 463:27308. Decision: docs/decisions.md, "Notifications in v1" (owner, 2026-12-17). Research: docs/research-system-features.md, section 3.

## The toast's tone (KD-070, KD-569)

The toast lies over other programs' windows as well as over the wallpaper. Over a light window with a dark wallpaper it once had bare Dark glass: pale words on pale glass, and an alarm's Stop and Snooze could not be read.

Until 27 December it then picked its tone from what is behind it, and came Light alone on a Dark desk over a dark picture with something bright in it. On Auto it now has the desk's tone, as Alt+Tab, the Island and the widgets have it, and more glass where its words need it. A tone picked by hand stays.

- Before the window shows, the screen is read where the toast's box will be (the window is hidden, so nothing of the toast is in it). The page is told the look (`ToastLook`), draws it, and answers `toast_look_drawn`; only then does the window show. A page that is slow is not waited for longer than 300 ms. So the toast never shows in one tone and turns to another.
- While it shows, the window under it is followed. When that changes, a strip beside the box that the toast does not cover is read again, and the toast gets more or less glass without being hidden. When the wallpaper turns the desk, the toast turns with it at once, and its glass is read again once the new picture stands still.
- With transparency effects off the toast is solid and has the desk's tone.
- Measured in Chromium when it still picked its own tone, on an alarm's and a timer's toast, every line and both buttons: as found, 1.2:1 to 1.4:1 over a white window with the dock Dark; told its look, 12.3:1 at the least, over white, light grey, dark grey and black windows, whichever tone the dock has. On Windows the design job's toast case measures the same on screen (`Test-ToastTone`), which has not run yet.

## What v1 does

- **The bell's list** reads Windows' notifications **when it opens**, and only with the user's notification access on. Kaleo never changes that switch and never asks for it.
  - Access off: one line, "Windows notifications show here once access is on.", and a button that opens Windows' page (`ms-settings:privacy-notifications`). Kaleo's own notifications still show under it.
  - Access on: grouped by app, the newest group first, each with how old it is ("now", "2 min", "1h", "3d").
  - A group's close removes those notifications. **Clear all** removes everything, Windows' too, as Windows' own notification centre does.
  - What Windows held is kept in the app's memory only while the list is open, so one of Kaleo's own that arrives meanwhile can be added without a new read. Closing the list drops it, and a read that comes back after the list closed is dropped whole. The list's read is copied for the Notifications widget only while one is out (`notifications::widget_wanted`).
  - The list as it was last answered stays in its page's memory (`src/notifications/lastList.ts`), so the next opening shows it at once and the new answer replaces it row by row. A group's close and Clear all take theirs out of it in the same moment, and an answer that says access is off empties it. It goes with the page. Nothing is written to disk or logged in words, and nothing leaves the PC.
  - Until Windows has answered the list's first read, a list with nothing to show from the last time has quiet rows without words and says nothing about access (`access` is null): it never says access is off for want of an answer, and never shows Kaleo's own first and the rest after.
- **Kaleo's own toast**, from the dock's end: a timer that ended, a Focus round, the File shelf, a Smart moment.
  - One at a time. It shows for 6 seconds with a line that runs out. The pointer on it keeps it open ("Kept open") and shows a close button.
  - Up to two buttons. "Dismiss" removes it. Any other button goes back to what posted it.
  - It stays in the list until dismissed. Kaleo keeps its newest 50 while the dock runs.
- **Do Not Disturb**: while it is on, a new Kaleo notification waits in the list without a toast. Turning it off doesn't replay what was missed.
- **The bell in its tile**: the tray's tile is round, clips what leaves it and has a 1 px rim, so the bell's own stylesheet (`src/notifications/bell.css`) makes its tile the 40 px square alone, draws the square over the tile's whole box, and lets the badge show past the round corner. The badge is held by its right side, so "9+" grows towards the bell and stays inside the tile. On every dock edge. Pictures: `docs/screenshots/notifications/bell-tile-9plus-light.png` and `-dark.png` (upper row: the tray's tiles with words; lower row: icons only).
- **The bell**: a badge with how many Kaleo posted since the list was last open ("9+" from nine), the Do Not Disturb mark while it is on. Windows' own are not counted: they are read only while the list is open.
- **Not in v1**: Kaleo's toast for other apps' notifications. That needs the listener's change event, which needs package identity, which needs the signed installer. Windows shows its own toasts for those until then.

## What is built, and where

| Part | File | State |
|---|---|---|
| The rules: Kaleo's notifications, the toast's turn, quiet, the bell, the merged list, ages, making other apps' text plain | `crates/core/src/notifications.rs` | Done, 12 tests, runs on any OS |
| The list | `src/notifications/NotificationList.tsx` | Done, 7 tests, checked against Figma in both tones |
| The toast | `src/notifications/Toast.tsx` | Done, 4 tests, checked against Figma in both tones |
| Run time: the one store, asking Windows, telling the pages, opening Windows' pages | `src-tauri/src/notifications.rs` | Written. Not compiled until the lead adds `mod notifications;` (it is in the patch) |
| Windows' listener (`UserNotificationListener`) | `crates/core/src/win/notifications.rs` | In the patch: shared file |

## What the lead adds (shared files)

### 1. The patch, in the PR's description

Under "For the lead". The shared files are not touched on this branch, the `pub mod notifications;` line in `crates/core/src/lib.rs` among them. Until the patch lands, `crates/core/src/notifications.rs` is not compiled, so its tests do not run in CI; with the patch they do, and pass.

| File | Change |
|---|---|
| `crates/core/Cargo.toml` | `windows` features `ApplicationModel`, `Foundation_Collections`, `UI_Notifications`, `UI_Notifications_Management`. No new crate. |
| `crates/core/src/win/notifications.rs` (new), `win/mod.rs` | `WindowsListener`: access, read, remove one, clear. No `unsafe`. |
| `crates/core/src/lib.rs` | `pub mod notifications;` |
| `src-tauri/src/lib.rs` | `mod notifications;` |
| `src-tauri/src/app.rs` | `start_notifications`, a function of its own, and one line that calls it after `island::start`. Its `tell` only logs for now. |

With it applied: `cargo clippy -D warnings` (Windows and Linux targets) and `cargo test --workspace` pass. The WinRT calls are type-checked for Windows. They have not run on Windows.

### 2. IPC: commands and events

Each is one line that calls `crate::notifications`. The view types mirror `kaleo_core::notifications` (`ListView`, `Group`, `Item`, `ItemKey`, `Note`, `Action`, `Source`, `Access`, `Bell`), which already serialize in camelCase. `src/notifications/types.ts` has the same shapes.

| Command | Arguments | Returns | Calls |
|---|---|---|---|
| `read_notifications` (async: Windows can take a moment) | | `ListView` | `notifications::list()` |
| `dismiss_notifications` | `keys: Vec<ItemKey>` | | `notifications::dismiss(&keys)` |
| `clear_notifications` | | | `notifications::clear_all()` |
| `notification_toast_done` | | | `notifications::toast_done()` |
| `notification_action` | `id: u64, action: String` | | `notifications::act(id, &action)` |
| `open_notification_access` | | | `notifications::open_access()` |
| `open_notification_settings` | | | `notifications::open_settings()` |

| Event | Payload | From |
|---|---|---|
| `NotificationToast` | `Option<Note>` | `Told::Toast` |
| `NotificationBell` | `Bell` | `Told::Bell` |
| `NotificationAction` | `{ source, id, action }` | `Told::Action`, for whoever posted it |

The list's Do not disturb switch uses the existing `set_quiet`. When Do Not Disturb changes (the tray already knows), call `notifications::set_quiet(on)`.

### 3. Where they show

- **The bell**: a tray tile (Figma 463:27308: None, Unread, Do not disturb; Panel open or closed) and a panel kind for the list, in the popups' window like the Control Center. The list is `<NotificationList view actions />`: it draws its own glass card, 380 wide.
- **The toast**: built, see "The toast's window" below.
- **Posting from a page**: the Island's Timer done and the Focus widget run in pages. A `post_notification(source, title, body, actions)` command lets them post. The Island would post "Timer done" when its window is hidden (a full-screen app in front).

## The toast's window

Design: Figma "Toast" 463:27394, Kind=Kaleo (the one with two buttons). There is no Alarm frame in the file; an alarm's toast uses Kind=Kaleo as it is.

- **Where.** At the dock's end, 12 from it: over a dock across the bottom, under one across the top, beside one down a side, at its lower end. Never off the screen.
- **The window** (`src-tauri/src/notifications.rs`, `window`) is not made at start: a web view kept hidden since start cost about 7 MB that most sessions never use. It is made for the first toast, and ahead of one when an alarm is about to ring: within two minutes of it the rings' thread says so (`notifications::expect`), so an alarm's toast is never late and an alarm set for tomorrow costs nothing today. A timer or a break reminder only sounds and shows no toast, so neither makes the window. Once made it stays, hidden until a toast is drawn. The app logs how long a toast took from being asked for to its window on screen, and whether the window had to be made for it (`toast: shown ms=… window_made_for_it=…`). The page (`src/notifications/ToastWindow.tsx`, `?view=toast`) draws the toast and says where its box is; the window is put so that box lands at the dock's end, and shows only while something is drawn and no full-screen app is in front.
- **It never takes the pointer.** The window is larger than the toast (the shadow needs room), so it is click-through for good, and a sensor of its own, cut to the toast's rounded box, takes the pointer there and tells the page (docs/island-hover.md has the design). A click beside the toast reaches what is under it. The page marks the button under the pointer and presses it on a press and release that both land on it (`src/notifications/pointer.ts`).
- **It never takes the keyboard**, unless the user sends it there. While a toast shows, the dock's shortcut (Win+Alt+D) goes to the toast first: its window takes the keyboard, the page puts it on the toast's first button, Tab moves between them, and Esc gives the keyboard back to the app that had it. Pressed again, the shortcut goes on to the dock. With no toast it is the dock's, as before. The rule is `kaleo_core::notifications::ToastKeys::takes_shortcut` (with a test); `shortcut.rs` calls it.
- **Screen readers.** An alarm that rings is announced at once (`role="alert"`); every other toast when the reader is next idle (`role="status"`). The sensor's window hands UI Automation the toast's own content, as the Island's does.
- **Coming and going** is by opacity only (180 ms in, 150 ms out), so the box is where it is drawn from the first frame. A toast that goes gives up its box at once; its window stays until it has faded.

### Alarms (docs/decisions.md, "Alarms")

- **An alarm that rings** shows as a toast with Snooze and Stop: its name (or "Alarm"), "Set for 07:30." and "Ringing". It shows over any other toast and through Do Not Disturb and quiet hours. It has no time to run out and no close; it goes when the alarm no longer rings, by any route (the widget, the toast, or its minute is over). It is not in the list. A toast it covered comes back after it.
- **Stop and Snooze** go to the Alarm widgets' core for that widget's alarm only. If a second alarm still rings, its toast shows next.
- **In a full-screen app** the toast's window is hidden; when the dock is back it shows if the alarm still rings.
  The dock says when a full-screen app is in front and when it has gone (`notifications::fullscreen`, `island::fullscreen`). Where it has said nothing, the toast and the Island each look at their own screen once before they come up (`island::app_fills_screen_of`: an app's window fills that screen, or, with one screen only, Windows says full screen; Windows' word is for the whole PC, so with several screens a film on another one doesn't keep them from this one, `kaleo_core::island::screen_taken`), since a notice from Windows can come late or not at all (KD-211: on CI's Windows the dock dropped every notice, and a toast came over the full-screen window after 479 ms). If an app fills the screen they stay away and look again, after 250 ms, then once a second, then every five seconds after half a minute, one look at a time, and only while something is due: nobody else would tell them the app has gone. The rule is `kaleo_core::island::due`, tested with no Windows in it. A reminder that waits for a good moment (`not_read::when_seen`) asks `cover::fullscreen_in_front()`.
- **Alarms that were missed** (rang out unanswered, or were due while the PC slept or was off) are one toast: "Missed alarm" with its name and time, or "2 missed alarms" with each listed (four at most, then "and 2 more"), and one Dismiss for all. It stays until dismissed, makes no sound, and shows under an alarm that rings.

The rules are `kaleo_core::notifications::Store::{ringing, missed}` (7 tests). The four connections to the Alarm widgets' core (lane 2, PR 90). They are made, and `ipc::tests::the_alarms_and_kaleos_toast_are_joined` fails if one goes missing:

| Where | What to add |
|---|---|
| `crate::ipc::alarms_ringing(app, Vec<local::ring::Ringing>)`, where the `AlarmsRinging` event is sent | `crate::notifications::alarms_ringing(&list)` with each alarm as `Ringing { widget, name, at_ms }` (lane 2's `at`, ms since 1970). All that ring, the first to ring at the front; empty when none does |
| `crate::ipc::alarms_missed(app, Vec<local::ring::Due>)`, where the `AlarmsMissed` event is sent | `crate::notifications::alarms_missed(&list)`, the same shape from `Due { widget, name, at }`. All that were missed, the oldest first; empty when none are left |
| `Told::Alarm { widget, snooze }` in `app.rs` (`answer_alarm`) | `crate::local::ring::answer(app, widget, snooze)`. The core then sends the ringing list again, and the toast follows it |
| `Told::MissedSeen` in `app.rs` | `crate::local::ring::seen()`. The core then sends the empty missed list |

Nothing needs reading at start-up. The notifications keep what they were last told whether or not the toast's window exists yet, and the toast's page asks for the toast that shows when it loads (`toast_now`). So a missed list sent early after a restart is shown as soon as the window is there. Lane 2's core never lists an alarm as missed while it rings, so the two toasts never show the same alarm.

On this branch `app.rs` only logs the last two, and nothing calls the first two, because lane 2's core is not in the tree yet. The toast's window needs none of lane 2's grants: its page calls `toast_action` and `toast_dismiss`, and Rust calls lane 2.

### What the lead adds for the toast (shared files, as commits on the branch)

| File | Change |
|---|---|
| `src-tauri/src/ipc.rs`, `build.rs` | Commands `toast_now`, `toast_hit(parts, resting)`, `toast_action(id, action)`, `toast_done`, `toast_dismiss(id)`, `toast_leave`; events `NotificationToast(Option<ToastNote>)`, `ToastInput(IslandInput)` |
| `src-tauri/capabilities/toast.json`, `tauri.conf.json`, `permissions/autogenerated/toast_*.toml` | The toast window's grants, and its capability listed |
| `src-tauri/src/app.rs` | `start_notifications` starts the toast's sensor and sends what the notifications say; `answer_alarm` |
| `src-tauri/src/dock.rs` | `notifications::area_changed` and `notifications::fullscreen`, beside the Island's |
| `src/main.tsx`, `src/ipc/{core,bindings}.ts` | The `?view=toast` view, loaded only by the toast's window; `tauriToastCore` |
| `src-tauri/src/shortcut.rs` | Win+Alt+D goes to a toast that shows first, then on to the dock |

## The bell and its list in the tray (Figma 463:27308, 463:27651)

- **The tile's inside** is `BellIcon({ bell })` (`src/notifications/BellIcon.tsx`): the bell at 20, the badge (16, at 24 and 2 of the 40 px tile) with Kaleo's own count, or the bell struck through while Do Not Disturb is on. `bellLabel(bell)` is what it says to a screen reader. The tile itself, its hover and its backing while the list is open are the tray's.
- **The bell's state** for the tile is `useBell(core)`: read once (`notifications_bell`), then heard (`NotificationBell`).
- **The list in its panel** is `BellPanel({ core })` (`src/notifications/BellPanel.tsx`). It is made when the panel opens and taken away when it closes, and that is how it knows:
  - it reads Windows when it is made (`notifications_list(true)`), and again after the user's own actions in it: a group's close, Clear all;
  - when the bell changes while it is open (one of Kaleo's came or went, Do Not Disturb switched) it asks again without reading Windows (`notifications_list(false)`);
  - when it is taken away it says so (`notifications_list_closed`), and the core drops what Windows held; it asks nothing more after that;
  - every answer carries `made`, the app's count of its answers in the order it made them. The page keeps the one with the highest count, whichever order they arrive in: the first read's answer comes after the quick ones asked while Windows was still answering, and it is the newer;
  - never on a timer.
- **A press never looks dead, and the panel opens once (KD-416).** Windows needs 486 to 640 ms for its answer on the owner's PC. The panel doesn't wait for it: it opens at the size it had last (`lastSize.ts`; 480 px the first time) with the heading, the Do not disturb switch as the tray has it, quiet rows where the notifications will be, and the two actions unless the list was empty last. Clear all does nothing until there is something to see. When Windows answers, the notifications fade in where they stand; if they need another size, the card glides there. If Windows doesn't answer within 5 seconds (`WITHOUT_WINDOWS_MS`), the list goes on with Kaleo's own, and still takes a later answer. That is the only timer, and it reads nothing.
- **Its height** is at most the room beside the dock on that screen, for every dock edge. The panel's page is told the room with the panel (`PanelView.room`, in DIP, the same `room()` Search gets) and sets it as `--panel-room`; the card takes it as its `max-height`. The heading, the switch, the Do Not Disturb line and the two actions keep their place. Only the groups scroll, newest first, the first whole at the top, with the More apps list's bar (3 px, the tertiary ink, no track). The bar lies in the card's padding, so the groups are as wide with it as without. The core also cuts any panel at the room, so none is drawn over the dock or off the screen.
- **The keyboard.** Opened from the keyboard, the switch takes the focus as soon as the list is drawn, before Windows has answered, once: what fills in later does not move it. After a group is dismissed with its X, the focus goes to the X of the group that takes its place (the next, or the one before if it was the last); with no group left, or after Clear all, to the switch; with no control left at all, to the list itself. Never to the page. The helper is `src/notifications/focus.ts`, shared with the File shelf's flyout and the language list.
- **Logs**: counts only. `notifications: the list was read access=… read=… groups=… ms=…` and `notifications: the list was closed`. `ms` is how long that answer took, Windows' read included. Beside it, `panels: shown seq=… kind=Notifications ms=…` is the time from the press to the panel on screen.
- **Do Not Disturb** reaches the bell and the toast through `notifications::set_quiet(on)`, which the tray calls when it changes. That call is in the Smart moments PR's change to `tray.rs`; until it is on `next`, the bell never shows its Do Not Disturb state.

### The commands (shared files, as a "For the lead" commit on the branch)

| Command or event | Arguments | Returns | Calls |
|---|---|---|---|
| `notifications_bell` | | `BellState` | `notifications::bell()` |
| `notifications_list` (async, off the UI thread) | `read: bool` | `NotificationsList` | `notifications::list(read)` |
| `notifications_list_closed` | | | `notifications::list_closed()` |
| `notifications_clear_all` (async, off the UI thread) | | | `notifications::clear_all()` |
| `notifications_open_settings` | | | `notifications::open_settings()` |
| `notifications_clear`, `notifications_open_access` | | | the Notifications widget's two, used here for a group's close and the access button |
| event `NotificationBell` | `BellState` | | `Told::Bell`, to every page that listens |

`BellState` is `"none"`, `"doNotDisturb"` or `{ unread: n }`; `NotificationsList` has the shape of `ListView` in `src/notifications/types.ts`. Granted so far: the list's commands to the popups' window, `notifications_bell` to the dock's.

### What is left (the lead)

| What | Where | Note |
|---|---|---|
| The bell's tile and its place among the tray's tiles | `src/tray` | Draws `BellIcon`, labelled with `bellLabel`. |
| A panel for the list | the popups' window, `PanelKind` | Opened by the tile and the keyboard as the other panels are; hosts `<BellPanel core />`. The list draws its own glass card, 380 wide. |
| The two cores | `src/ipc/core.ts` | `BellCore` (`read`, `listen`) and `NotificationsListCore` (`read(fresh)`, `listen`, `dismiss(keys)`, `clearAll`, `closed`, `setQuiet`, `openSettings`, `openAccess`), both declared in `BellPanel.tsx`. `setQuiet` is the tray's existing one. |
| `pnpm kitset` | once the tray imports `BellIcon` | `bell` is in the later icon set today, and the tray is start-up code. |

## The Notifications widget (Figma 332:37556)

The notifications that wait, on the desktop and in the dock: S is the count and the first three apps, M the latest two and which apps the rest are from, L the latest four with Clear all and a line when Do Not Disturb holds alerts. The dock tile is the bell and the count. The dock is never covered and has no flyout for a widget, so a press on the tile reads Windows again; with access off, it opens Windows' page.

- **It is not a live mirror.** Windows is read when a face comes into sight (Kaleo starts, the widget is added, the desktop is uncovered), when the dock tile is pressed, and after Clear all. Never on a timer, never as notifications arrive: that is the live mirroring that waits for the signed installer. Between reads the widget shows what the last read found.
- **Kaleo's own show at once**, since they are ours: a change of them asks for the view again without a new read of Windows.
- **Only with notification access on.** With it off, every size says "Windows notifications show here once access is on." with a button to Windows' own page. Kaleo never flips the switch. Kaleo's own are not listed then either; the bell's list has them.
- **"7 new" is every notification that waits**: what Windows held at the last read plus Kaleo's own. It is what the lines and the "more" add up to in the design (four and "3 more", two and "5 more").
- **Clear all** clears what the widget held when it was pressed, all of it and nothing else: the lines it lists and the ones it only counts, in Windows' Notification Center too (as Windows' own close button does, one by one). A notification that reached Windows after the widget's last read is not cleared unseen. Then Windows is read again.
- **Times** are written the user's way: the time for one of today's, the day ("11 Dec") for an older one.
- **Icons.** An app's own icon is read by Windows' id for the app (`aumid:` and its AppUserModelID), through the same reader the Quick launcher uses. An app without an id, or whose icon can't be read, shows the first letter of its name. Kaleo's own show their Kitset icon.
- **Do Not Disturb** has an end to name ("until 22:00") only where Kaleo knows one: set until a time in the Do not disturb widget, a meeting's end or the end of quiet hours (Smart moments), whichever comes first (`moments::quiet_until_ms`). Switched by the user or by Windows it has none, and the line reads "Do not disturb holds alerts". The Island names the same end ("Until 21:49") and says "Until you turn it off" only where there is none (KD-262).
- **Nothing is stored or logged.** What the last read found is held in memory (`HELD` in `src-tauri/src/notifications.rs`) and replaced by the next read. The log has counts only: `notifications: the widget was read access=… read=… count=…`.

Where it is: the view and its rules in `crates/core/src/notifications.rs` (`WidgetView`, `Store::widget`); the read in `src-tauri/src/notifications.rs` (`widget(read)`); the faces in `src/notifications/NotificationsWidget.tsx` (`NotificationsWidget({ size, calendar, core })`), on the local widgets' sheet and parts; the dock's tile in `src/notifications/NotificationsTile.tsx` (`NotificationsTile({ core, frame })`, which imports none of the faces: the dock loads tiles only); what both ask of the core, and when, in `src/notifications/widgetCore.ts` (`NotificationsCore`, `useNotifications`).

### The commands

| Command or event | Arguments | Returns | Calls |
|---|---|---|---|
| `notifications_widget` (async, off the UI thread) | `read: bool` | `NotificationsView` | `notifications::widget(read)` |
| `notifications_clear` (async, off the UI thread) | `keys: Vec<NotificationKey>` | | `notifications::dismiss(&keys)` |
| `notifications_open_access` | | | `notifications::open_access()` |
| event `NotificationsChanged` | | | `Told::Widget`, to the desktop's page and the dock's |

`NotificationsView` and `NotificationsRow` in the bindings have the shape of `WidgetView` and `WidgetRow` in `src/notifications/types.ts`. The three commands are granted to the widgets' window (`capabilities/widgets.json`); all but `notifications_clear` to the dock's.

### How it is placed

It is the kind `notifications` among the local widgets (`src/widgets/local/registry.tsx`, its tile through `tiles.tsx`), in the library under News. The page's core is `NotificationsCore` in `src/ipc/core.ts`. Only the desktop's page may clear; the dock's reads the widget and opens Windows' page.

## A toast when a timer or a Focus session runs out

- **What gets one**: the Island's quick timer, a Focus round, and a break, when it runs out by itself. Not one the user paused, skipped, reset or gave more time.
- **The words** are the core's (`session_words`), so they are in one place: "Timer done" and "4 min timer."; "Focus round done" and "25 min of focus. Time for a break."; "Break over" and "5 min break. The next round starts when you press Start."
- **One toast for one end.** The page that sees a timer run out tells the core (`session_ended`): what it was, its key ("quick", "focus:4"), how long it ran and when it ended. The Island and a Focus widget both watch a Focus timer, so the same end can be told twice; the core posts it once (same key, end times within 2 s).
- **Not late.** An end told more than a minute after it happened gets no toast: the page was hidden or the PC asleep, and "Timer done" a while later is not news. The widget and the Island still show it.
- **Who tells**: the Island, for every timer it shows (`endedSession` in `src/island/timer.ts`). Its page is always there, also while the desktop's widgets are covered and their clocks stand still, so the toast comes on time. Each look at the timers is held against the look before it. The Focus widget may tell the same end with the same call (lane 2), which covers a PC where the Island is off.
- **Do Not Disturb**: it waits in the bell's list without a toast, as every Kaleo notification does except an alarm that rings.
- **The Island's own "Timer done"** line still shows for its ten seconds. It is not a notification (notifications never use the Island); the toast is what stays in the bell's list.
- **Logs**: the kind and the minutes, nothing a user typed. `notifications: a session ran out; its toast is posted kind=… minutes=…`.

For another lane's page: `core.sessionEnded({ kind, key, minutes, endedAt })`, the `SessionEnded` type in `src/notifications/types.ts`, over the `session_ended` command (granted to the Island's and the widgets' windows).

For a toast from Rust with one button (the trial's reminder): `notifications::post(Source::Trial, title, line, vec![Action { label, id }])`. The press comes back through `Told::Action { source, id, action }` in `app.rs`.

## Decisions

- **Clear all clears Windows' notifications too.** It is what the button says, and what Windows' own does. A group's close does the same for that app.
- **Access off is checked every time the list opens.** The user can flip the switch in Settings at any moment.
- **A Windows app shows its initial**, not its logo. The listener gives no picture this way. The app's icon from the shell (as the dock has it) could replace it later.
- **Other apps' text is made one plain line** and cut at 80 (title) and 200 (body) characters before it is shown.
- **The Do not disturb line reads "Quiet for now."** Figma's "Quiet until 08:00" needs an end time, which only quiet hours has (Smart moments).
- **A toast's button dismisses its notification.** It has been answered.


## The first Scene that comes by itself

A game turns Game on, and what the person then finds with Alt+Tab is another
wallpaper and other apps, with nothing that says why (KD-292). So the first
one says it: "Game turned on by itself", with Go back and Not for games. It
comes 4 seconds after no app has the whole screen (`scenes::say_why`): by
then a game that closed has taken its Scene with it, and the toast says "Game
was on while you played" with Not for games alone, since there is nothing to
go back from. The first Scene that comes with an app or at a time the user
chose says so too, once, with Go back and Not by itself. Each is said once
per PC (`gameHint` and `selfHint` in the settings, saved with the toast, not
before), and shows through Do Not Disturb as every question does. The log
says game, app or time, never which.

A toast about a Scene shows that Scene's own icon in place of Kaleo's key
(`notifications::ask_scene`, `SCENE_ICON` in `src/notifications/types.ts`),
and so does the one after the first Scene by its key. Figma has no icon per
Scene (its Start search shows one half-filled circle for them all), so they
are Kitset's: target for Focus, gamepad for Game, broadcast for Stream,
coffee for Chill, moon for Night, braces for Code, palette for Create.

## Two questions in one toast

Two things to ask at one moment are one toast, never two (tester round
1W: the first Scene started by its key says how to get back, and the
wallpaper question may be due at the same moment). `notifications::ask_both`
takes the first question as `ask` does and a `Part` for the second: whose
it is (`source`), its title, its line and up to two buttons. The toast
shows the first part as any toast, then a hairline, then the second
part's title, line and buttons. It shows through Do Not Disturb, as every
question does. Any button closes the whole toast and dismisses the note.
A press on a button of the second part is told as that part's source's
(`Store::asked_by`), so whoever asks that question alone hears the answer
the same way here. The list shows the note under the first part's title.
Toasts keep the monitor's scale whatever Windows' text size is (KD-144),
so the four buttons fit the same at 100% and at 200%.

It stays at least 12 seconds on the screen, twice a plain toast's time:
there is twice as much to read (tester round 1Y). The page counts 13,
since its time starts a moment before its window shows. No toast goes while the pointer is on
it or the keyboard is on one of its buttons; its whole time starts again
once both have left.

The toast only tells presses. A question whose buttons nobody pressed,
because the other part's button closed the toast or its time ran out, has
no answer, and nothing here marks it answered. Whoever asked it decides
when it comes again. The wallpaper question comes once more, at the next
Scene, whatever the reason (the orchestrator's ruling on KD-225): Go back,
Turn these keys off, Alt+0, its time ran out, or a game hid it. After that
second time it only waits in Settings, never in a third toast. Two things
don't use the second time up: a toast that a full-screen app would hide,
and a Scene that comes while the first toast is still up
(`WallpaperSettings::asks_now`).
