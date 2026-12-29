# The tray's "in use" dots and the input language tile

The hidden taskbar was the only place Windows showed two things: that an app is using the camera, the microphone or location, and which keyboard language is active. Kaleo shows both in the dock's tray, from Figma "Dock - taskbar parts" (section 461:27193 in file z9CWaJptH31WsgsGn3m8hi).

Pictures of every state, Light and Dark: `docs/screenshots/tray/in-use-and-language-light.png` and `-dark.png` (top row: text layout; second row: the dock short of room; left column: a dock on a side edge).

## The dots

Design: "Tray privacy" 462:27378 and "Privacy flyout" 462:27415.

- A dot and its icon for each of camera, microphone and location, while any app uses it and for 3 seconds after. With nothing in use there is no tile.
- It is the first tile in the tray, before other apps' icons. Like the bell, it is not one of the tiles the user orders.
- Resting the pointer on it shows "In use now": each sensor with the app that uses it. A click on the tile opens Windows' own privacy settings (`ms-settings:privacy`).

Where it comes from: Windows keeps, for the signed-in user, when each app last started and stopped using each sensor. It is the record Windows' own Settings page reads:

    HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\{webcam,microphone,location}

A Store app is a key named by its package; other programs are under `NonPackaged`, named by their path. An app with a start (`LastUsedTimeStart`) and no stop (`LastUsedTimeStop` is 0) is using the sensor.

Rules:

- Read only. Kaleo changes nothing there or anywhere else for this.
- Event driven. Kaleo asks Windows to say when that key changes (`RegNotifyChangeKeyValue`) and reads it then. Nothing is polled. The 3 seconds are one wait, started when the last app lets go.
- A record left open by a power cut shows no dot. After one, Windows never closes the record of what was in use. A record is taken for that only when both hold: its start looks older than this run of Windows, and its program is not running now. The clock alone is not believed, because a missing dot is worse than one too many: on a PC whose clock was wrong and was then set right, a true record can look older than Windows' start (KD-095). So Windows' start is worked out at every read, from the clock and the uptime of that moment, never kept; and for a record that still looks older, the programs that run are looked at once (their paths; a Store app is found by its package's folder). If that look fails, the record counts.
- App names are shown, never logged. The log has one line per change with the number of dots.
- Names: a program's own description ("Google Chrome"), else its file name; a Store app's name as the Start menu has it, else its package's name.
- No admin rights, nothing online.

Code: `crates/core/src/privacy.rs` (the rules, tested), `crates/core/src/win/privacy.rs` (the read and the watch), `src-tauri/src/privacy.rs` (run time), `src/privacy/` (the tile and the flyout's content).

## The language tile

Design: "Tray language" 462:27428 and "Language flyout" 462:27482.

- "ENG" over "US": the input language of the app in front. It is there only with more than one keyboard layout installed.
- It sits after other apps' icons and before the tiles the user orders.
- A click opens the list of installed layouts, in Windows' order, with a tick on the active one. A pick asks the app the user came from to type in that layout, as the language bar does, and closes the list. "Language settings" opens Windows' own page (`ms-settings:regionlanguage`).
- Windows' own Win + Space is left alone. The tile follows it.

Rules:

- Kaleo installs, removes and reorders nothing. It shows Windows' list (`GetKeyboardLayoutList`) and posts Windows' own request to switch (`WM_INPUTLANGCHANGEREQUEST`) to the app's window.
- Event driven. A hidden window hears the shell say that a window came to the front or that the input language changed (the shell hook), and the layouts are read then. Nothing is polled.
- While one of Kaleo's own windows is in front (the dock was clicked, the list is open), the tile still speaks of the last other app: that is the one the user goes back to, and the one a pick is meant for.
- The log has how many layouts there are and whether one is active. No names.

- The list opens with the active layout in sight: with more than five layouts it scrolls to it (KD-104). A switch made while the list is open moves the tick, not the list.
- In the dock's panel the list follows the bell list's two rules (docs/notifications.md): it is never taller than the room beside the dock (five layouts show, more scroll, fewer on a short screen), and opened from the keyboard the active layout takes the focus once the list is read. Up and Down move between layouts, Home and End go to the ends.

Code: `crates/core/src/language.rs` (the rules, tested), `crates/core/src/win/language.rs` (the read, the switch and the watch), `src-tauri/src/language.rs` (run time), `src/language/` (the tile and the list).

## On a full dock (KD-098)

The dots, the language tile, the bell, the tray's arrow and the clock always stay whole. What gives way when the dock runs out of room is the dock's own rule (lane 2's "More apps", `src/dock/fit.ts`), in this order: the app icons' size, other programs' tray icons over four, apps behind "More apps", the last four tray icons.

Nothing here adds to that rule. The dock measures the tray as one box, the clock in it, gives that box its room first, and watches it for a change of size. The dots, the language tile and the bell are the tray's own children, so they are in that measure, and when a call's dots come on the tray grows, the dock fits again, and the apps give way. They are never among the tray icons that give way (those carry `data-icon-id`). `src/privacy/tray.test.tsx` holds both.

Checked in Chromium with this branch and lane 2's merged, the real dock, a call's two dots and all three coming on and going: at 1366 wide with 24 apps and 6 tray icons, 1024 wide with the same, 1920 wide with 40 apps and 8 icons, and a dock on the left edge 768 tall with 16 apps. In every case the tray, the clock, the bell, the dots, the language tile and the arrow are whole inside the glass, no app overlaps the tray, and with the dots gone the dock is as it was.

## Not yet tried on Windows

None of the Windows calls have run on a real PC. To check first:

1. The dots follow the camera, the microphone and location for a Store app and for a normal program, and go 3 seconds after.
2. The app names in "In use now" read well.
3. The tile's language follows Win + Space and a switch of window.
4. A pick in the list switches the language of the app the user came from. If "Let me use a different input method for each app window" is off in Windows, the switch should hold for every app.
5. A console window: Windows may name no layout for it, and the tile then names the first layout.
