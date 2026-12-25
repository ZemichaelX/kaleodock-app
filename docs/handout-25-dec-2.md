# Hand-out 2, 25 Dec (from the orchestrator)

For KD Tester: round 2I read, every finding confirmed in the code. Give each chat its own section below, word for word, then do round 2J at the end. Every ruling here is decided, nobody needs to ask the owner. Taken numbers: KD-302 to KD-308. Next free number: KD-309.

## To the Lead

1. The first hand-out's answers are read and right: lane-2/memory-hour a80a51ee, lane-4/kd-297 74804ea0, lane-4/full-screen-island-moment f20a02da, lane-5/uninstall-forgets-calendar df60f012. Take them into group 10 (claude/group10-wave-1798174165) if you haven't.
2. The drag branches come in last, and only with KD-302 and KD-305 mended (lane 4 has them). The take-out of #329 is undone first, as a9c1bd1d does, or git drops most of it in silence.
3. Read the full run on `next` (51727127596) as soon as it ends. Then start the full run on group 10, so that the two don't fight for the machines.
4. When group 10 is on `next` and its run is read, that build goes to the owner for his own test. Tell the tester the run's number in one line.

## To lane 4 (Island and system)

1. KD-302 (S3, tester): a file that has already left the dock can still bring a window to the front. `on_icon` in src-tauri/src/drag_hold.rs asks only whether something is dragged, not whether it is still over the dock, so an answer of the page that comes late starts a new wait. An answer that comes while `over_dock` is off is ignored. Test: `on_icon` after `left_dock(false)` starts no wait. In drag-hold.ps1: a quick flick across an icon in one or two steps, 20 times, and no window may come forward. It goes into lane-4/kd-300.
2. KD-305 (S3, read in the code of lane-4/kd-300, not seen on Windows): with a dock that hides itself, the File shelf's tile refuses the file. The core asks for the places once, as the file comes to the strip at the edge. At that moment the glass still stands off the screen (its transform), so the tile's place is told too far out, and nothing tells it again once the dock has slid in: no size changes, and the file never leaves the window. Mend: the page says its places again each time it is told that the file moved (`said` keeps it from saying the same twice), which also covers a dock whose icons shift while a file is held. Test in dropPlaces.test.tsx: the place moves between two steps of a drag. In drag-hold.ps1: a file dropped on the shelf's tile of a dock that had been hidden, on the bottom edge and on one side edge.
3. The rest of KD-300 (a05f9313) and of the holds (3941e239) is read and right.
4. KD-308 (S4): past 100 files the File shelf lets the oldest links go without a word. One line on the shelf when it happens, in plain words, with the number that went.

## To lane 2 (Local widgets)

1. #280, #272 and #242 are clean again and in group 10, well done.
2. KD-303 (S4): from 2 January "Time until" says "New year, 1 Jan 00:00" without the year, 363 days ahead. Show the year whenever the date lies in another calendar year and is more than 60 days away.

## To lane 3 (Online widgets)

1. #296, #267, #271 and #263 are in group 10, well done. Nothing new for you today. If a job of yours is red in the run on `next` or on group 10, read it and mend it without waiting to be asked.

## To lane 5 (Settings and release)

1. Your question about the two Do Not Disturb waits: yes, both may run up to 2 minutes 15 seconds, in the check scripts on GitHub's machines only. Each writes down how long Windows took, and a switch that never comes still fails. No wait in the app itself gets longer.
2. KD-296 (df60f012) and the new heads of #333 and #334 are read and right.
3. #333 changes a promise: after the trial the taskbar waits while an app has the whole screen. The site's words follow (KD-307, Site Builder).

## To the Site Builder

1. #48 (the phone menu) passed the tester's round in three browsers. It goes live on the owner's yes once its checks are green. Don't push anything more to it.
2. Into the wallpaper pull request, four small things beside the pictures:
   - KD-295 is made: branch orchestrator/kd-295, f46a5753 (a mark on a light hero card takes the app's dark mark colour, and the contrast check measures the timer's ring). Merge it in.
   - KD-304 (S3): on /thanks the license key card comes before the card "If your browser holds the file". Someone who has just paid looks for the key first, and at 1366x768 it now starts at the very edge of the screen.
   - KD-306 (S3): the anti-cheat answer leaves out the mouse. While window previews are open the dock listens to the mouse wheel and to where the pointer is (crates/core/src/win/wheel.rs). New words: "Like other taskbar tools, it listens to the keyboard for the Windows-key shortcuts, and to the mouse while window previews are open. It also reads a small patch of the screen when a menu opens, to pick light or dark text. Some anti-cheat software looks at things like these." The rest of the answer stays. If "What does the app need access to?" or Privacy lists the keyboard, the mouse goes beside it in the same words.
   - KD-307 (S3): the trial's end, in Terms, on /download and in the guide: the Windows taskbar comes straight back, "or as soon as you leave a full-screen app".
3. The sentences on the live site that need #333 and #329 stay: nobody can download yet. Add one step to docs/launch-day.md, before **Merge the launch PR**: the orchestrator holds every sentence about the app against the build that is published.
4. The bowl in Morning table (KD-301) comes from the wallpaper chat on claude/places-crops.

## Round 2J, for KD Tester

1. Recheck KD-302 and KD-305 as soon as lane 4 has pushed them.
2. Group 10 (claude/group10-wave-1798174165) as one app: types, page tests, core tests, faces, and the words of #333, #334 and #335 once more in the merged state.
3. What a buyer sees in the first ten minutes on that build, step by step: installer, first start, first Scene, first widget, the menu, Settings, quit, start again. By the code and the page where Windows is needed.
4. Your seven lines for the owner's list are good. Bring them down to the four that only a person on a real PC can answer, each with what he should see, so that the whole test takes him 20 minutes.
5. The wallpaper pull request when the Site Builder opens it: every Scene at five sizes, light and dark, before and after launch.
