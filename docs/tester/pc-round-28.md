# PC round for the second build of the 28th

Build: run 52148488616, commit 4ca2e367, artifact 17994985239, 20,020,753 bytes, sha256 60dfdb87c5ef2a1300ca63a74f2cb3dc7e11b863794cc44fe4dd60a05c344376.
**Starts only with KD Tester's word for this build.** 90 minutes at most. Line numbers in brackets belong to [real-pc-list.md](real-pc-list.md).

**Rules for the round**
- No restart, sign-out, lock or sleep. No End task on Kaleo Dock, no restart of Explorer, no uninstall: the build goes over the installed one.
- Change no Scene, no wallpaper and no Windows setting. What the round needs switched in Kaleo is put back at once.
- Open windows of your own for it (Notepad, Command Prompt, an empty browser tab) and close only those. Minimise the others, close none. Rename, move and delete no icon.
- Pictures of this PC never go into a repository. Without personal windows in them, please.
- The log is `%LOCALAPPDATA%\KaleoDock\logs\kaleo.log`, stalls are in `ui-stalls.log` beside it.

**Stop at once, and write to KD Tester, if** Windows' taskbar isn't back 5 seconds after Quit, Kaleo Dock ends by itself or doesn't answer for 5 seconds, the desktop, a window or the wallpaper is changed by something you didn't click, or the license window comes. Way back: start Kaleo Dock and quit it once more; if the taskbar still isn't there, run `kaleo-watchdog.exe --restore` from Kaleo Dock's folder. Then install the build that was on the PC before; both write the same kind of settings (version 19), so nothing is lost by that.

| Min | Do | It has to show |
|---|---|---|
| 0 to 5 | **1. Before.** Compare the installer's digest again. Note: Kaleo Dock running or not, its Scene, dock edge, Hide setting, Glass and tone, "Start with Windows", Kaleo's Alt+Tab on or off. One picture of the whole screen. Keep the installer of the build that is on the PC now within reach | The digest above. The notes are what you compare with at the end |
| 5 to 10 | **2. Install it over the old one.** Click through, change nothing | The old dock goes, Windows' taskbar is there meanwhile, then the dock comes. Every setting is as noted, "Start with Windows" too. No license window |
| 10 to 25 | **3. Five fresh starts**, each time Quit from the dock's menu, look at the bottom edge, start again, watch the bottom edge for 10 seconds: twice with a light window in full size (Notepad), twice with a dark one (Command Prompt), once on the bare desktop (118, 122) | After Quit Windows' taskbar is back within 5 seconds, whole. At the start the dock comes in the tone that reads over that window and doesn't change it. Two bars over each other for a blink only. Then one bar, no strip, no shadow line, no "Start" label left at the edge. **Start time:** note the five `dock_visible_ms` from the log. Test machines have 1.1 to 1.4 seconds |
| | **From the fifth start on: no more Quit. Write down the time, the memory hour begins** | |
| 25 to 35 | **4. The Island over a window in full size, with a song.** Light window first: play, pause, wait ten seconds, play. Then hands off for three minutes, then the first hover. Pointer away. The same over the dark window without the three minutes (100) | Title, artist, times and signs read all the time, also while it opens and right at that first hover. Play and pause show at once. No white card over the dark window, no black one over the light. A click right beside the Island goes to the window under it |
| 35 to 42 | **5. Clear glass on the desktop.** Everything minimised, look at dock, Island and widgets. Open Notepad in the middle, pull it in front of a widget and down to the dock, minimise it (98) | The wallpaper shows through all of them, and nothing looks like a white or grey plate. While the window opens nothing gets more solid that it doesn't touch. After minimising all is as clear as before |
| 42 to 48 | **6. Icon names beside the Island and a widget.** Look at what stands there already, then rest on the Island (116) | An icon beside them changes nothing. No name can be read through a word. In this build a widget **over** icons still gets a nearly solid panel (KD-462): known, please only note it |
| 48 to 58 | **7. Each panel twice:** Control Center, clock, search, notifications, language, hidden icons. Then **Edit dock ten times** from the dock's menu, five over the desktop, five over a window, closed with Esc each time (109, 112) | There at the first press, in one piece, at one size, every word readable. In the log's `panels: shown` lines `ms` is at most 200, for Edit dock at most 250. Known: Edit dock's picture is not all there in its first 0.4 seconds (KD-487) |
| 58 to 66 | **8. Menus and previews over text.** A window full of text down to the dock. Right-click an app, a sign on the right and the dock's empty glass. Rest on an app with one window and on one with three (77, 107, 115) | What lies behind is soft, no letter of it can be read through a menu or preview. Every row reads, the grey ones too. Known: the menu key (KD-489) and the corners |
| 66 to 72 | **9. Alt+Tab with the mouse.** If Kaleo's Alt+Tab is off, switch it on for this. Hold Alt, press Tab, click a card. Again: point at the card of your own Notepad and press its X. Then a quick Alt+Tab, four times (28, 91). Put the switch back | The card is there at once, in the desktop's tone, titles readable over a white window. A click brings that window. The X closes only that one. The quick one goes back and forth between two windows |
| 72 to 83 | **10. CPU.** Song playing, widgets out, everything minimised, nothing touched for ten minutes. Task Manager, Details open before: add up Kaleo Dock, its watchdog and its WebView2 processes (120). Better: note their processor time before and after | Under 1 % of the whole processor on average. If the song's widget or the Island moves more than that, note which. Paused for the last minute it falls to nearly nothing |
| 85 | **11. Memory,** at least an hour after the fifth start, same processes, private memory added up (14) | Under 150 MB. This PC had 80 to 116 MB with the build of the 26th |
| 86 to 90 | **12. The end.** Compare with the notes of step 1: Scene, wallpaper, every setting, Alt+Tab. Look into `ui-stalls.log`. Quit once, then start it again or leave it quit, as it was before the round | All as noted. No line of tonight in `ui-stalls.log` over 250 ms, or send it to me. After Quit Windows' taskbar is back within 5 seconds |

**If time runs short,** leave out in this order: 6, the dark window in 4, the previews in 8. Never 2, 3, 11 and 12.

**Not in this round,** as it needs a restart, a sign-out, a lock or sleep, or a change of Scene: lines 8, 81, 123, 124 and 73 of the list.

**To send back:** for each step right or wrong, the five start times, the slowest `ms` of each panel, CPU and memory, and the tonight part of `kaleo.log` (it holds window titles: to me in the chat, not into a repository).
