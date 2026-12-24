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
- A Scene can want Do Not Disturb too, and each leaves it to the other. A moment that ends in a Scene that wants it leaves it on, and it is the Scene's from there. A Scene left while a moment still wants it leaves it on, and it is the moment's (docs/architecture.md, Scenes).
- "End Focus" turns it off and leaves that meeting alone. "Keep it on" makes it the user's.
- A meeting that starts inside quiet hours changes nothing and shows no toast.
- The music is only played again if Kaleo paused it and nobody has touched it since. On exit it is left as it is: playing into a call on the way out would be worse.
- Kaleo sends a pause and a play, never the play/pause toggle, and to the player that was playing when the call began, not to whichever one Windows calls current at that moment (KD-223). Each goes out only where it would change something: a pause to a player that plays, a play to one that is paused (`kaleo_core::moments::sends`). A player that stopped by itself as the call began gets nothing, and is not started after the call. Another player that plays and stops during the call, such as a video in the browser, is not "the user played the music again": the music still goes on afterwards. If something else is playing when the call ends, the music is left paused. A pause whose answer doesn't come within two seconds still counts as Kaleo's (round 2B): the player may pause a moment later, and left out it would stay off after the call. The play only goes out if the player is paused by then.
- Every exit puts Do Not Disturb back, a crash or a kill included. That is the Control Center's own journal (`taskbar_guard::quiet`, `Origin::Auto`): Smart moments switch through it and add no exit path of their own.
- Nothing is polled. One thread sleeps until the next start or end and is woken by what the app already hears from Windows. With every switch off it sleeps for good and the calendar is not looked at.
- Nothing goes online. A meeting's title is never logged.

## What is built, and where

| Part | File | State |
|---|---|---|
| The rules: who owns Do Not Disturb, the three moments, the toast's words, what to wait for next, the user's clock | `crates/core/src/moments.rs` | Done, 29 tests, runs on any OS |
| The Settings page: three switches, two "Coming soon" rows, the hours, in the rows every page there has (KD-234) | `src/moments/SmartMoments.tsx` | Done |
| Its Kitset icon (hourglass) | `src/moments/icons.ts`, made by `scripts/gen-moments-icons.mjs` | Done |
| Run time: the thread, the saved switches, the hooks | `src-tauri/src/moments.rs` | Compiled and started (`mod moments;`, `start_moments`). Type-checked for Windows; its rules are the core's tests |
| The microphone and camera watch | `crates/core/src/win/calls.rs` | Type-checked for Windows only. **Not run on a real PC yet** |

## The shared files (in the PR as "For the lead" and "For lane 5" commits)

### 1. The hooks

Each is one line in a shared file, in the PR's "For the lead" commit:

- `crates/core/src/lib.rs`: `pub mod moments;`
- `src-tauri/src/lib.rs`: `mod moments;`
- `src-tauri/src/app.rs`: a `start_moments` helper, called after the calendar starts. It gives a moment's words to Kaleo's toast (see 3).
- `src-tauri/src/tray.rs`: `set_quiet_auto` loses its `bench` gate (Smart moments are its first real caller), and `publish` tells `moments::quiet_changed`.
- `src-tauri/src/now_playing.rs`: tells `moments::music_changed` when the player changes.
- `src-tauri/src/calendar.rs`: tells `moments::calendar_changed` when the calendar was read.
- `src-tauri/src/dock.rs`: tells `moments::woke` when the PC wakes. A wait does not count the time asleep, so without this a meeting that began while the lid was shut is seen late.
- `crates/core/src/win/calls.rs` and its line in `win/mod.rs`: the watch on Windows' own records of who uses the microphone and the camera (`HKCU\...\CapabilityAccessManager\ConsentStore\microphone` and `webcam`). Read only, told by `RegNotifyChangeKeyValue`, no polling. Kaleo never opens either device.

### 2. IPC

| Command | Calls | For |
|---|---|---|
| `moments_switches() -> MomentsView` | `moments::switches()` and whether a calendar is connected | The Settings page, when it opens |
| `set_moments_switches(switches)` | `moments::set_switches(switches)` | Each change on the page |

Both are allowed to the Settings window only. `MomentSwitches` in `ipc.rs` mirrors the core's `Switches`, camelCase: `meetingFocus`, `pauseOnCall`, `quietHours`, `quietFrom`, `quietTo` (minutes after midnight).

### 3. The toast

A moment's words are one of Kaleo's own notifications: `start_moments` in `app.rs` gives them to `notifications::post` with `Source::Moment` and the two buttons, and the toast's answer for that source goes to `moments::button` ("end" or "keep"). No command is needed for the buttons.

A moment's toast shows though Do Not Disturb is on (`Store::post` and `Store::set_quiet` in `crates/core/src/notifications.rs`, with a test). It is the toast that says Kaleo turned Do Not Disturb on, so it must not be the one thing quiet hides. Kaleo's other toasts wait in the list while it is quiet, now that the tray tells the notifications when Do Not Disturb changes (`notifications::set_quiet` in `tray.rs`). An alarm still rings through.

### 4. Settings

The page is `src/moments/MomentsPage.tsx`: the card with the switches as the core keeps them, read when the page opens (`moments_switches`, which also says whether a calendar is connected) and saved at each change (`set_moments_switches`). It is in the Settings sidebar as "Smart moments", after Widgets. The switches are kept in `%LOCALAPPDATA%\KaleoDock\moments.json`, not in the shared settings store, so nothing shared had to change. If the lead wants them in the settings store (export, reset), `moments::start` and `set_switches` are the two places.

### 5. Later, not needed for v1

- "Until 15:00" under the Island's and the Control Center's Do Not Disturb when it is Kaleo's doing: `Moments::until()` has it; it needs a view field.
- `moments::woke()` when the clock or the time zone is set by hand (`WM_TIMECHANGE`), if the shell window hears it. Until then quiet hours catch up at the next thing that happens.

## Decisions

- **A call is the microphone or the camera in use.** Windows has no "in a call" signal. A voice note or a game's voice chat pauses the music too. The switch says "when a call starts"; the doc and the tooltip can say more if the owner wants.
- **The meeting is any timed event in the connected calendar.** All-day events never start Focus. When two overlap, the one that started first is held until it ends, then the other takes over with its own toast.
- **The switches have their own small file**, to keep this lane off the shared settings store.
- **A switch Windows did not take is tried again after a minute, three times**, then waits for the next thing that happens. Windows' Do Not Disturb can stay silent for minutes (docs/research-system-features.md); it is not asked in a loop.
- **A switch made by hand in the same second Kaleo asked** counts as Kaleo's. The tray reports one state, not who made it.

## Do Not Disturb, after the tester's 4,500 random runs (KD-106 to KD-111)

- **A moment that ends before Windows answered to its beginning still ends (KD-106).** Windows takes one Do Not Disturb call at a time and can answer late. Two things hold together. The app's switch (`src-tauri/src/quiet.rs`) keeps the last switch asked for while a call waits, and sends it as the next call once Windows has answered; the tile keeps showing that it waits meanwhile. And the rules (`crates/core/src/moments.rs`) keep only the last wish, and are told which news is the answer to it. An ask waits in the tray's queue before it reaches Windows, and Windows' answers wait in a queue before the rules read them, so an answer can be read after two more asks were made. With three changes before the first answer was read, the rules took a late answer of their own for the user's hand and left Do Not Disturb on (up to 40 of 60,000 of the tester's runs). Now the tray counts Kaleo's own asks made and handed on (`tray::quiet_asks_made`, `quiet_asks_handed`), every piece of news says how many were handed on when it was made, and news from before the last ask is only what Windows had on the way (`Event::QuietOnTheWay`): it is noted, and neither taken for the answer nor for the user's hand. The tray says it again once the last ask is answered. A race test plays 60,000 runs of quiet hours beginning and ending, with asks and answers each waiting in a queue as in the app; Do Not Disturb is off at the end of every one, and without the rule it is left on in 222. The Do Not Disturb CI job has the same case against a Windows that stalls for 60 s (`quiet.ps1 -Stall switch`).
- **"Keep it on" is the user's own switch (KD-108).** It is written down as theirs at that moment, through the same path as the Control Center's tile, so Quit and every other exit leave it on. The guard that writes the journal (`crates/taskbar-guard/src/quiet.rs`) used to return before writing when Windows already showed what was asked, which is always so for "Keep it on"; asked by hand, it now writes the change of owner even with nothing to switch. The Do Not Disturb CI job has the case: Kaleo's own on, "Keep it on" by a cue of the test build that makes the button's call, Quit, and it stays on.
- **Known and left as it is: an ask already with Windows when the dock quits.** The exit puts Kaleo's own change back, and a switch kept or still waiting in the dock is dropped once the dock exits (the lead's guard in `src-tauri/src/quiet.rs`). But a switch that was already handed to Windows and not yet answered can still land after the put-back: the dock is gone by then and nothing takes it back until the watchdog or the next start reads the journal, which still says it is Kaleo's own. It needs Windows to stall across the very moment of the quit. No CI case measures it: one would have to quit about two seconds before a stall ends, and its result would depend on which of the two calls Windows takes first.
- **A switch by hand holds over a restart, for as long as its reason does (KD-110).** The owner's rule: a switch by hand wins until the reason has ended and begun again. `moments.json` keeps, beside the switches, `turnedDown: { meeting, night }` ("turned down" is the owner's word, and the Scenes' file uses the same): the meeting the user said no to, by its start, and the quiet hours they turned down, by the start of that night. At the start each counts only while the same reason still holds: the same meeting is still on, or it is still the same night (two starts within two hours name one night, so a summer-time change in the middle of it changes nothing). The morning after, or at the next meeting, Kaleo acts again. The Scenes keep theirs the same way (lane 5, KD-109).
- **At the start the rules hear the time first**, then how Do Not Disturb stands. The other way round they took midnight for now, and with quiet hours on could switch Do Not Disturb on and off again at any hour.
- **The page keeps a time on Enter or when its field is left (KD-107)**, not at every key, and **says the hours the way the PC's clock does (KD-111)**: "10:00 PM to 7:00 AM" on a 12 hour clock.

## How to test (on Windows 11)

Until the IPC is in, set the switches by hand: quit Kaleo, write `%LOCALAPPDATA%\KaleoDock\moments.json`, start Kaleo. All on: `{"meetingFocus":true,"pauseOnCall":true,"quietHours":true,"quietFrom":1320,"quietTo":420}`.

1. **Quiet hours.** In Settings > Smart moments, turn Quiet hours on and set it to start two minutes from now and end two minutes later. Do Not Disturb turns on at the first minute and off at the second, within a second or so.
2. **Put back on exit.** Inside quiet hours, quit Kaleo. Do Not Disturb is off again. Repeat and end `kaleo-dock.exe` in Task Manager instead: off again within a few seconds.
3. **Switched by hand, it stays.** Inside quiet hours, turn Do Not Disturb off in Windows' own notification centre, then on again. Quit Kaleo. It stays on.
4. **Already on, never off.** Turn Do Not Disturb on by hand before quiet hours start. It is still on after they end.
5. **A meeting.** With a calendar connected and "Focus when a meeting starts" on, add an event that starts in three minutes and lasts five, and wait for the calendar to be read. Do Not Disturb turns on at its start and off at its end. Kaleo's toast shows at the dock's end, though Do Not Disturb is now on, with End Focus and Keep it on: End Focus turns Do Not Disturb off at once; Keep it on leaves it on after the meeting. The log says "moments: switching Do Not Disturb".
6. **Asleep through a start.** Add an event ten minutes ahead, put the PC to sleep, wake it after the start. Do Not Disturb turns on right after waking.
7. **A call.** Play music. Start the Camera app or a voice recording: the music pauses. Stop it: the music plays again. Pause again and play it yourself during the "call": it is left alone at the end.
8. **Idle.** With every switch off, and again with all on and nothing due, Kaleo's CPU stays at 0% and there is no "moments" line in the log until something happens.

What might break it: a time zone change or daylight saving during a meeting (the end time in the toast), two calendars' overlapping events, a PC with no microphone and no camera (the watch says so once in the log and stays off), an app that crashed while it held the microphone (Windows can leave its record open, which reads as a call until that app next runs).

## The end, as others name it

While a moment has Do Not Disturb on, the Island and the Notifications widget say when it ends: the meeting's end, or the next time the clock on the wall shows the end of quiet hours (`Moments::until_ms`, `hours_end`). That moment is looked up on the clock (`wall::moments`), not counted in minutes from now, so it is right on the two nights the clocks change (KD-271); an end the clocks pass over is the moment they do. The moments' thread keeps that time (`moments::quiet_until_ms`) and tells both when it changes; nothing asks on a timer. Set until a time by hand as well (the widget's "30 min"), the earlier of the two is named (`earlier_end`). Do Not Disturb the user had on is theirs: no end is named (KD-262).
