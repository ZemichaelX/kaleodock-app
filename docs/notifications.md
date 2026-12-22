# Notifications in v1: the bell's list and Kaleo's toast

Lane 4. Design: Figma "Notification list" 463:27651 (Default, Do not disturb, Empty, Access off), "Toast" 463:27394 (Kind=Kaleo), "Tray notifications" 463:27308. Decision: docs/decisions.md, "Notifications in v1" (owner, 2026-12-17). Research: docs/research-system-features.md, section 3.

## What v1 does

- **The bell's list** reads Windows' notifications **when it opens**, and only with the user's notification access on. Kaleo never changes that switch and never asks for it.
  - Access off: one line, "Windows notifications show here once access is on.", and a button that opens Windows' page (`ms-settings:privacy-notifications`). Kaleo's own notifications still show under it.
  - Access on: grouped by app, the newest group first, each with how old it is ("now", "2 min", "1 h", "3 d").
  - A group's close removes those notifications. **Clear all** removes everything, Windows' too, as Windows' own notification centre does.
  - Nothing read from Windows is kept once the list is drawn. Nothing is written to disk or logged in words, and nothing leaves the PC.
- **Kaleo's own toast**, from the dock's end: a timer that ended, a Focus round, the File shelf, a Smart moment.
  - One at a time. It shows for 6 seconds with a line that runs out. The pointer on it keeps it open ("Kept open") and shows a close button.
  - Up to two buttons. "Dismiss" removes it. Any other button goes back to what posted it.
  - It stays in the list until dismissed. Kaleo keeps its newest 50 while the dock runs.
- **Do Not Disturb**: while it is on, a new Kaleo notification waits in the list without a toast. Turning it off doesn't replay what was missed.
- **The bell**: a dot when Kaleo posted something since the list was last open, the Do Not Disturb mark while it is on.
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
- **The toast**: a window at the dock's end, 12 above it, that shows `<Toast note actions />` (360 wide) and lets the pointer through elsewhere. It must not take focus.
- **Posting from a page**: the Island's Timer done and the Focus widget run in pages. A `post_notification(source, title, body, actions)` command lets them post. The Island would post "Timer done" when its window is hidden (a full-screen app in front).

## Decisions

- **Clear all clears Windows' notifications too.** It is what the button says, and what Windows' own does. A group's close does the same for that app.
- **Access off is checked every time the list opens.** The user can flip the switch in Settings at any moment.
- **A Windows app shows its initial**, not its logo. The listener gives no picture this way. The app's icon from the shell (as the dock has it) could replace it later.
- **Other apps' text is made one plain line** and cut at 80 (title) and 200 (body) characters before it is shown.
- **The Do not disturb line reads "Quiet for now."** Figma's "Quiet until 08:00" needs an end time, which only quiet hours has (Smart moments).
- **A toast's button dismisses its notification.** It has been answered.
