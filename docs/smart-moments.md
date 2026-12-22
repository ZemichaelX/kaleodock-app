# Smart moments, v1

Lane 4. Design: Figma "Smart moments settings" 476:30609 (light 476:30496) and "Smart moment toast" 476:30686 (Meeting starts 476:30610).

## What it is

Small things Kaleo does on its own, one switch each, all off until the user turns one on.

- **Focus when a meeting starts**: Do Not Disturb goes on for the length of a calendar event, then off. A toast says so once per meeting, with "End Focus" and "Keep it on".
- **Pause music when a call starts**: the player pauses when the microphone or the camera turns on, and plays again when the call ends.
- **Quiet hours**: Do Not Disturb between two times (22:00 to 07:00 until changed; they may run over midnight).
- "AI limit warning" and "Renewal reminder" are on the card as "Coming soon" (docs/decisions.md lists them; they are not v1).

The rule they share (docs/decisions.md): a change Kaleo makes on its own is put back when its moment ends, and on exit, **unless the user has switched it by hand since**. From that switch on it is theirs, and Kaleo leaves it alone until the next moment. Kaleo never turns off what it did not turn on.

- Do Not Disturb that was already on when a meeting or quiet hours start stays the user's: nothing is switched and nothing is put back.
- Switched off by hand during a meeting, it stays off for that meeting. Switched by hand after Kaleo turned it on, it is not put back, at the end or on exit.
- "End Focus" turns it off and leaves that meeting alone. "Keep it on" makes it the user's.
- A meeting that starts inside quiet hours changes nothing and shows no toast.
- The music is only played again if Kaleo paused it and nobody has touched it since. On exit it is left as it is: playing into a call on the way out would be worse.
- Every exit puts Do Not Disturb back, a crash or a kill included. That is the Control Center's own journal (`taskbar_guard::quiet`, `Origin::Auto`): Smart moments switch through it and add no exit path of their own.
- Nothing is polled. One thread sleeps until the next start or end and is woken by what the app already hears from Windows. With every switch off it sleeps for good and the calendar is not looked at.
- Nothing goes online. A meeting's title is never logged.

## What is built, and where

| Part | File | State |
|---|---|---|
| The rules: who owns Do Not Disturb, the three moments, the toast's words, what to wait for next, the user's clock | `crates/core/src/moments.rs` | Done, 29 tests, runs on any OS |
| The settings card: three switches, two "Coming soon" rows, the hours | `src/moments/SmartMoments.tsx` | Done, 8 tests, checked against Figma in both tones |
| Its Kitset icons (receipt, sparkle) | `src/moments/icons.ts`, made by `scripts/gen-moments-icons.mjs` | Done |
| Run time: the thread, the saved switches, the hooks | `src-tauri/src/moments.rs` | Written. Not compiled until the lead adds `mod moments;` (it is in the patch). With the patch applied: clippy clean for Windows and Linux, all tests pass |
| The microphone and camera watch | `crates/core/src/win/calls.rs`, in the patch | Type-checked for Windows only. **Not run on a real PC yet** |

## What the lead adds (shared files)

### 1. The patch, in the PR's description

Under "For the lead". The shared files are not touched on this branch, the `pub mod moments;` line in `crates/core/src/lib.rs` among them. Until the patch lands, `crates/core/src/moments.rs` is not compiled, so its tests do not run in CI; with the patch they do, and pass. It was made and checked on `next` at ca818b1 (clippy, both targets, with and without `bench`; `cargo test --workspace`).

- `crates/core/src/lib.rs`: `pub mod moments;`
- `src-tauri/src/lib.rs`: `mod moments;`
- `src-tauri/src/app.rs`: a `start_moments` helper, called after the calendar starts. Its toast only logs for now (see 3).
- `src-tauri/src/tray.rs`: `set_quiet_auto` loses its `bench` gate (Smart moments are its first real caller), and `publish` tells `moments::quiet_changed`.
- `src-tauri/src/now_playing.rs`: tells `moments::music_changed` when the player changes.
- `src-tauri/src/calendar.rs`: tells `moments::calendar_changed` when the calendar was read.
- `src-tauri/src/dock.rs`: tells `moments::woke` when the PC wakes. A wait does not count the time asleep, so without this a meeting that began while the lid was shut is seen late.
- `crates/core/src/win/calls.rs` and its line in `win/mod.rs`: the watch on Windows' own records of who uses the microphone and the camera (`HKCU\...\CapabilityAccessManager\ConsentStore\microphone` and `webcam`). Read only, told by `RegNotifyChangeKeyValue`, no polling. Kaleo never opens either device.

### 2. IPC

| Command | Calls | For |
|---|---|---|
| `moments_switches() -> Switches` | `moments::switches()` | The Settings page, when it loads |
| `set_moments_switches(switches)` | `moments::set_switches(switches)` | Each change on the card |
| `moments_button(id)` | `moments::button(&id)` | The toast's buttons: "end" or "keep" |

`Switches` (`kaleo_core::moments`) is the card's `MomentSwitches`, camelCase: `meetingFocus`, `pauseOnCall`, `quietHours`, `quietFrom`, `quietTo` (minutes after midnight). It needs `specta::Type` where the other IPC types get it.

### 3. The toast

`moments::start` takes how to show a toast: `fn(&AppHandle, &Said)`. `Said` is a title, a body and buttons with ids. Once the Kaleo toasts are in (`lane-4/notifications`), that is `notifications::post` with source "Kaleo Dock" and the two buttons as its actions, and the toast's action handler calls `moments::button`. Until then the patch logs it and the switch still happens.

### 4. Settings (lane 5)

Mount `<SmartMoments value calendar onChange>` (`src/moments/SmartMoments.tsx`) on its page. `calendar` is whether a calendar link is set: without one the first row says so. The switches are kept in `%LOCALAPPDATA%\KaleoDock\moments.json`, not in the shared settings store, so nothing shared had to change. If the lead wants them in the settings store (export, reset), `moments::start` and `set_switches` are the two places.

### 5. Later, not needed for v1

- "Until 15:00" under the Island's and the Control Center's Do Not Disturb when it is Kaleo's doing: `Moments::until()` has it; it needs a view field.
- `moments::woke()` when the clock or the time zone is set by hand (`WM_TIMECHANGE`), if the shell window hears it. Until then quiet hours catch up at the next thing that happens.

## Decisions

- **A call is the microphone or the camera in use.** Windows has no "in a call" signal. A voice note or a game's voice chat pauses the music too. The switch says "when a call starts"; the doc and the tooltip can say more if the owner wants.
- **The meeting is any timed event in the connected calendar.** All-day events never start Focus. When two overlap, the one that started first is held until it ends, then the other takes over with its own toast.
- **The switches have their own small file**, to keep this lane off the shared settings store.
- **A switch Windows did not take is tried again after a minute, three times**, then waits for the next thing that happens. Windows' Do Not Disturb can stay silent for minutes (docs/research-system-features.md); it is not asked in a loop.
- **A switch made by hand in the same second Kaleo asked** counts as Kaleo's. The tray reports one state, not who made it.

## How to test (on Windows, with the patch applied)

Until the IPC is in, set the switches by hand: quit Kaleo, write `%LOCALAPPDATA%\KaleoDock\moments.json`, start Kaleo. All on: `{"meetingFocus":true,"pauseOnCall":true,"quietHours":true,"quietFrom":1320,"quietTo":420}`.

1. **Quiet hours.** Set `quietFrom` to two minutes from now (minutes after midnight) and `quietTo` to four. Do Not Disturb turns on at the first minute and off at the second, within a second or so.
2. **Put back on exit.** Inside quiet hours, quit Kaleo. Do Not Disturb is off again. Repeat and end `kaleo-dock.exe` in Task Manager instead: off again within a few seconds.
3. **Switched by hand, it stays.** Inside quiet hours, turn Do Not Disturb off in Windows' own notification centre, then on again. Quit Kaleo. It stays on.
4. **Already on, never off.** Turn Do Not Disturb on by hand before quiet hours start. It is still on after they end.
5. **A meeting.** With a calendar connected, add an event that starts in three minutes and lasts five, and wait for the calendar to be read. Do Not Disturb turns on at its start and off at its end. The log says "moments: switching Do Not Disturb" and "a toast with no window yet".
6. **Asleep through a start.** Add an event ten minutes ahead, put the PC to sleep, wake it after the start. Do Not Disturb turns on right after waking.
7. **A call.** Play music. Start the Camera app or a voice recording: the music pauses. Stop it: the music plays again. Pause again and play it yourself during the "call": it is left alone at the end.
8. **Idle.** With every switch off, and again with all on and nothing due, Kaleo's CPU stays at 0% and there is no "moments" line in the log until something happens.

What might break it: a time zone change or daylight saving during a meeting (the end time in the toast), two calendars' overlapping events, a PC with no microphone and no camera (the watch says so once in the log and stays off), an app that crashed while it held the microphone (Windows can leave its record open, which reads as a call until that app next runs).
