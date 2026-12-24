**ROUND 2F.** 7 new bugs (KD-274 to KD-280): S1 0, S2 1, S3 2, S4 4. Held back: 5 small things and open questions, listed after the bugs. Tested: app `next` a7edc704 (the owner's run), [#321](https://github.com/ZemichaelX/kaleodock-app/pull/321) eba1c945, 16 PRs merged onto `next` on my machine, site [#45](https://github.com/ZemichaelX/kaleodock-site/pull/45) 9d75f204, site [#46](https://github.com/ZemichaelX/kaleodock-site/pull/46) d6d6531f, [#254](https://github.com/ZemichaelX/kaleodock-app/pull/254) 7f5d3e94.

- **The owner's run is not through yet.** At 15:04 UTC four jobs were still running. Smoke, taskbar safety on the real desktop, First start and Update passed. Taskbar safety beside TranslucentTB judged nothing, and neither did Scenes, because its silent install left no program. That one decides, so it needs another run.
- **The silent install may have failed twice in this run,** not once. The Island pointer job shows a second install that did nothing. It fits the crash that [#326](https://github.com/ZemichaelX/kaleodock-app/pull/326) mends, and an update installs with the same installer. I'd not give the owner a build without #326.
- **Full screen on Windows is good.** Nothing of Kaleo stood over a full-screen window in the half that counts. Its 5 red lines are all about Do not disturb, which Windows took too long to switch.
- **#321 closes KD-211's two cases with one screen.** With a second screen the dock can still stay on top of some full-screen apps (KD-274).
- **The wave fits together as one app.** Widgets, Settings, Start search, the Island and the panels look like one family in light, dark, at 100 and 150 %, and in all four looks. But merged, its own checks go red twice, and neither time because of the app (KD-276).
- **The fix for faint colours made Game and Chill the same red** in the light look (KD-275).
- **Site:** KD-267 to 270, 272 and 273 PASSED. Also KD-271 in the app, by code.

## FOUND FOR THE OWNER'S BUILD

[Run 51596017160](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51596017160), `next` a7edc704, read up to 15:04 UTC.

| Decides | Result | What it says |
| --- | --- | --- |
| Smoke | **PASSED** | 41 lines ok |
| Taskbar safety, real desktop | **PASSED** | 38 of 38. Quit, End task, crash, both processes killed, Explorer restarted or frozen, uninstall: the taskbar came back each time |
| Taskbar safety beside TranslucentTB | **Judged nothing** | The check itself broke on TranslucentTB's newest release files. [#325](https://github.com/ZemichaelX/kaleodock-app/pull/325) mends the check |
| First start | **PASSED** | 7 starts, never without a dock |
| Scenes | **Judged nothing** | "Installed kaleo-dock.exe not found". The silent install ended without a program and without a word. #326 and [#327](https://github.com/ZemichaelX/kaleodock-app/pull/327) are about that |
| Update | **PASSED** | 36 lines ok |
| Full screen | **Red, not for the dock** | Every look at a full-screen window was ok on all four edges, the dock was back after 0 to 21 ms. 5 lines failed because Do not disturb wasn't switched within 60 s. So the Island after the window is not judged for: right edge, exclusive, video |

Others:

- **Passed:** License, License path, Drag, Glitch watcher (0 of 6 kinds), Popup corners, Clipboard, Starting card, Hide when a window is in the way (20 of 20 in all 8 cases), Window inventory, Do not disturb while Windows stalls, and Memory with suspend (a report only).
- **Passed with gaps:** Apps in the dock has 176 ok and 2 NOT JUDGED: an app that changes its tray picture, and an app that ends without taking its tray icon away.
- **Green, but it judged nothing:** Page process recycle on the real lock screen. It belongs on the owner's own list: lock, wait, unlock.
- **Red because of the check, not the app:**
  - Page recycle on lock: 10 of 10 fine, then the check waits for words the app no longer writes. #325 mends it.
  - A Scene's wallpaper: 1 of 24, it counts the app's own trial notice as one too many.
  - Installer pages: the second Windows account never got to install (240 s).
- **Red, and worth a look: Island pointer.** The pointer itself is right: 288 of 288 and 44 of 44 checks at 4 scales. Then the job installs once more over the installed app, and 2 of 42 checks fail: the installer didn't warm up the page engine, and no warm-up was seen at all. Its log is empty. **Fact:** this silent install did not do its work. **Guess:** it ended at once, as in Scenes, and the old program was simply still there. The exit code isn't written down, so I can't tell. #327 will write it.
- **Still running at 15:04:** Do Not Disturb and Warm screen, Design shots, Dock behaviour matrix, Performance.

## New bugs, worst first

**KD-274 | S2 | app #321, not landed | With a second screen, the dock stays on top of some full-screen apps**
- **Steps:** Two screens. On the one with the dock, (a) a full-screen app that opens a small ordinary window of its own and keeps it, or (b) a full-screen app whose window is maximised without a title bar but with a resize frame, or (c) a window on the other screen that hangs 1 px over onto this one, with a game in full screen here.
- **Expected (source: KD-211 and #321, the dock steps back for a full-screen app; "with several screens the dock's own look decides"):** The dock and the Island step back, as they do with one screen.
- **Actual:** The dock stays on top, for as long as the window is there. In a and b the Island may show too. 3 of 3 cases with two screens. With one screen a and b are right.
- **Proof:** Run of #321's own functions, each case with one and two screens, and with and without Windows' own word. Not seen on Windows: the test machines have one screen.
- **Cause (known):** `crates/core/src/win/cover.rs:417`, `shell_counts()` drops Windows' own word as soon as there are two screens. What is left is the dock's look at the windows, which takes a and b for no full-screen app. The comment beside that rule still counts on Windows' word.
- **Test that would have caught it:** Each case of the full-screen test run once more with two screens.

**KD-275 | S3 | app #319, not landed | In the light look, Game and Chill have the same colour**
- **Steps:** Merge [#319](https://github.com/ZemichaelX/kaleodock-app/pull/319). Light look, Settings, Scenes. Then switch between Game and Chill.
- **Expected (source: app-kickoff.md, "Scene accent colours"; Settings says "Each Scene has its own pinned apps, widgets and accent colour"):** The two can be told apart.
- **Actual:** Game is `#b03214`, Chill `#a93819`. The distance between them is 1.6 (CIEDE2000, where about 2 is the least most eyes see). It was 7.6 before. The next closest pair, Code and Desktop, went from 17.6 to 11.2. The dark look is fine.
- **Proof:** `docs/tester/2f/01-game-and-chill.png`
- **Cause (known):** Each colour was darkened by itself until its contrast was right. Nobody compared the results with each other.
- **Test that would have caught it:** A line in `contrast.test.ts`: any two Scenes' marks are at least 10 apart.

**KD-276 | S3 | app, only when merged | Two of the wave's own checks go red once the PRs are together**
- **Steps:** Merge the wave and run the tests and `node scripts/readable.mjs --contrast-only`.
- **Expected (source: each PR is green alone):** Green.
- **Actual:**

| Together | What goes red | Why it isn't the app |
| --- | --- | --- |
| [#316](https://github.com/ZemichaelX/kaleodock-app/pull/316) + [#323](https://github.com/ZemichaelX/kaleodock-app/pull/323) | `LicenseWindow.test.tsx`, "has its links in one colour (KD-260)". It also stops the readability check before it starts | The test looks for `color:` and finds #323's `background-color: transparent`. The link's colour is right |
| [#312](https://github.com/ZemichaelX/kaleodock-app/pull/312) + #323 | The high contrast check: a pressed Wi-Fi tile "reads at 1.4:1" (3 of 3 runs) | #323 shrinks a pressed button, which lifts it above the glass's edge layer. #312 made that layer count in the check, so it takes the layer for the tile's ground. In a real browser the pressed tile reads well |

- **Proof:** 3,909 of 3,910 page tests pass on the merge. #323 alone passes the contrast check, 0 of 3,291. The merge has 1 of 3,342.
- **Cause (known):** As in the table.
- **Test that would have caught it:** One run of all checks on the merged wave before the first PR lands.

**KD-277 | S4 | app | Lengths of time are still written in several ways (the rest of KD-255)**
- **Steps:** Read the Control Center, Keep awake, Next event and the online widgets.
- **Expected (source: your ruling, "20 min", "1h 40m", "2h"; `src/island/length.ts` calls itself the one way):** One form.
- **Actual:** Only the Island uses it.

| Where | Writes |
| --- | --- |
| Control Center, battery (`control/text.ts:10`) | "5 h 10 min" |
| Agenda (`widgets/agenda.ts:166`) | "In 2 h 5 min" |
| Online widgets (`online/feeds.ts:178`, `online/words.ts:15`) | "1 h 5 min", "3 h" |
| Keep awake's choices, beside "1h 40m" on the same card | "1 h", "2 h" |
| Focus, Keep awake, Deploys, under an hour | "43m" |

- **Proof:** `docs/tester/2f/02-lengths.png`, and the code.
- **Cause (known):** Most of these places have a function of their own.
- **Test that would have caught it:** A search for `" h "` and `}m` outside `length.ts`.

**KD-278 | S4 | app | The same thing has two signs or two buttons**
- **Steps:** Look at one widget in all its sizes, and at Do not disturb in both panels.
- **Expected (source: #312, "One header for every widget"; [#307](https://github.com/ZemichaelX/kaleodock-app/pull/307), "Off, it is a bell"):** One sign for one thing.
- **Actual:**

| Thing | Here | There |
| --- | --- | --- |
| Timer | Hourglass at S and L | Stopwatch at M, with a second "Timer" and an hourglass right under it |
| Session | Stopwatch at S and L | Gamepad at M |
| Do not disturb, off | Bell in the Island | Crossed-out bell in the Control Center |
| "Set city" | Blue on Weather, Wind and the forecasts | Grey on Sunrise and Warm screen |

- **Proof:** `docs/tester/2f/03-timer-and-set-city.png`. The two widgets' signs were like that before the wave.
- **Cause (known):** `TimerWidget.tsx:190`, `SessionWidget.tsx:100`, `ControlCenter.tsx:259`, `SunWidget.tsx:97`, `WarmWidget.tsx:212`.
- **Test that would have caught it:** The header check of #312 also compares the sign across S, M and L.

**KD-279 | S4 | site | The phone menu's button shows a paper plane**
- **Steps:** Open kaleodock.com on a phone.
- **Expected (source: the button's own name, "Open the menu"):** Three lines, or the word Menu.
- **Actual:** An arrow, as for "send" or "my location". On every page, 390 px. It is in `main` too.
- **Proof:** `docs/tester/2f/04-phone-menu.png`
- **Cause (known):** `assets/kitset/mapping.json` turned the old set's "Navigation" icon, which was three lines, into `location-arrow` by its name (`TopNav.tsx:143`).
- **Test that would have caught it:** One look at the bar after the icon swap.

**KD-280 | S4 | site #46 | The wallpaper step's list of files answers 404**
- **Steps:** Launch list, **Upload the wallpaper pack**, step 1, click `manifest.json`.
- **Expected (source: that step, "under the exact names in the app's list"):** The list opens.
- **Actual:** 404. The file is on the app's `next` branch only. It reaches `main` in **Build the installer**, which comes later.
- **Proof:** Asked GitHub for both branches. The same fault with the app's list itself was mended in d6d6531f, this link was missed.
- **Cause (known):** The link says `blob/main`.
- **Test that would have caught it:** Open every link of the list once.

**Held back, no number:**
1. **#321, coming back to a game with no word from Windows.** If Windows says "closed" on Alt+Tab out and then says nothing on the way back, the guard is off and the dock stays on top for good (4 of 4 in my run). I don't know whether Windows ever does that. The owner's test: Alt+Tab out of a borderless game and back, five times.
2. **KD-239 is fixed twice**, in #312 and in [#317](https://github.com/ZemichaelX/kaleodock-app/pull/317), in two different ways. Somebody has to choose. I took #317.
3. **Support tool, `resend`:** a reason with the word "address" or "typed" in it stops it, even when the address is right. The message says what to do.
4. **Control Center's knob is see-through.** [#324](https://github.com/ZemichaelX/kaleodock-app/pull/324) has it.
5. **World clock:** "Same time" has a capital at L and none in Time zones.

## PART A: #321, tried to break

I ran its own functions with a made-up desktop: one and two screens, with and without Windows' own word. The Windows parts are read, not run.

| Case | Dock | Island | Verdict |
| --- | --- | --- | --- |
| Launcher in front of a game | On top while the launcher is there, behind when it closes | The same | Right, 4 of 4. This was a KD-211 case |
| Game starts in a window and grows 10 s later | On top, then behind | The same | Right, 4 of 4. This was the other one |
| Alt+Tab out and back, Windows tells both | On top, then behind | The same | Right |
| The same, Windows tells neither | Behind again | The same | Right |
| The same, Windows tells only "closed" | Stays on top | Away, by its own look | Held back 1 |
| Video in a browser, F11, then out to a maximised browser | Behind, then on top | The same | Right. A small picture-in-picture window doesn't confuse it |
| Game here, click on the other screen | Stays behind | Stays away | Right |
| Film only on the other screen | On top | Shows | Right |
| Window of the other screen hangs over by 1 px | **On top of the game** | Not looked at | KD-274 |
| Game ends by force | Back on top | Back | Right |
| Full-screen app keeps a tool window, or one that is always on top | Behind | Away | Right |
| Full-screen app keeps a small ordinary window | One screen: behind. Two: **on top** | Two: may show | KD-274 |

Its three new Windows cases run only on `next`, never in the PR. So nothing of #321 has been seen on Windows yet.

## PART B: the wave as one app

Merged onto a7edc704: #299, #305, #307, #308, #310 to #314, #316 to #319, #321 to #323.

**Conflicts**

| PR | With | Where |
| --- | --- | --- |
| #305 | #323 | `moments.css`, `notifications.css` |
| #299 | #323 | `Tray.css` |
| #313 | #305 | `QuietWidget.tsx` |
| #314 | #307 | `Island.tsx` |
| #317 | #312 | `LauncherWidget.tsx`, `CurrencyConverterWidget.tsx`: two fixes for KD-239 |
| #319 | #313 | `contrast.test.ts` |
| #312, 313, 317, 318 | each other | `glass/texts.rs`, generated: write it new at the end |

**Tests on the merge**

| Test | Result |
| --- | --- |
| Types, build, lint | Clean |
| Rust, core | 1,093 passed, 0 failed, 3 ignored |
| Pages | 3,909 of 3,910, see KD-276 |
| Laid out alike, 3,342 faces | 0 unlike the rest |
| Drawn alike on desktop, dock and library, 2,724 faces | 0 differ |
| Contrast themes | 1, a false alarm, see KD-276 |

The heads of #314 and #323 moved while I was testing. I read the changes: #314 fixes KD-271, #323 changes three lines.

**Looked at**

| What | How | Verdict |
| --- | --- | --- |
| 107 widgets, S, M, L | Light and dark, most of them; a part of them in Prism, Frost and Solid | One header, one place for the number, one button family. Only KD-277 and 278 stand out |
| Settings | All pages, light and dark, 100 and 150 % | One look. Nothing cut |
| Start search | Light and dark, 100 and 150 % | Fits |
| Control Center, clock, hidden icons, notifications | Light and dark, 100 and 150 % | Fit |
| Island, open | Game in Clear, Chill in Prism, Night in Frost, Code in Solid, light and dark | Fits. `docs/tester/2f/05-island-one-scene-each-look.png` |

**Answer to your question:** yes, they fit. What doesn't match yet are words and signs, not shapes.

## PART C: other people's scars

30 faults with the most reports, from the public pages of [Seelen UI](https://github.com/eythaann/Seelen-UI/issues), [TranslucentTB](https://github.com/TranslucentTB/TranslucentTB/issues), [ExplorerPatcher](https://github.com/valinet/ExplorerPatcher/issues), [Cairo](https://github.com/cairoshell/cairoshell/issues) and [RetroBar](https://github.com/dremin/RetroBar/issues). Steam and Winstep can't be reached from here. **Does 3, could 16, can't 11.** "Can't" is judged from the code.

| # | Fault | Kaleo Dock | Why, and where |
| --- | --- | --- | --- |
| 1 | Bar over full-screen apps, with two screens ([RetroBar 654](https://github.com/dremin/RetroBar/issues/654), [Cairo 350](https://github.com/cairoshell/cairoshell/issues/350)) | **Does** | KD-274, `win/cover.rs:417` |
| 2 | Works on one screen only ([TranslucentTB 209](https://github.com/TranslucentTB/TranslucentTB/issues/209)) | **Does** | Known. The other screens keep Windows' taskbar. It is on the Roadmap now |
| 3 | Apps run as administrator ([Seelen 304](https://github.com/eythaann/Seelen-UI/issues/304)) | **Does, in part** | They are shown. Minimise and close may be refused (`docs/dock-behaviour.md:331`). Bringing one back is asked the same way (`apps/mod.rs:1484`), so a minimised Task Manager may not come back. A guess, for the owner to try |
| 4 | Clicks ignored when a recent file lies on a share that is gone ([Seelen 2121](https://github.com/eythaann/Seelen-UI/issues/2121)) | **Could** | The right-click menu reads Recent on the thread that also handles clicks, and that read has no time limit (`jumplist.rs:203`, called at `apps/mod.rs:1235`). The menu then doesn't open at all (`src-tauri/src/apps.rs:286`) |
| 5 | An extra item, "Non Client Input Sink Window" ([Seelen 1224](https://github.com/eythaann/Seelen-UI/issues/1224)) | **Could** | No rule for it in `is_taskbar_window` (`windows.rs:289`), and it has a title |
| 6 | Gone after sleep or lock ([Seelen 762](https://github.com/eythaann/Seelen-UI/issues/762), [Cairo 147](https://github.com/cairoshell/cairoshell/issues/147)) | **Could** | Handled in `shell_window.rs`, but sleep was never run on a test machine, and the real lock screen judged nothing |
| 7 | State lost after sleep ([TranslucentTB 1126](https://github.com/TranslucentTB/TranslucentTB/issues/1126)) | **Could** | The same |
| 8 | Tray gone or empty ([Seelen 1037](https://github.com/eythaann/Seelen-UI/issues/1037), [507](https://github.com/eythaann/Seelen-UI/issues/507)) | **Could** | It reads Windows' own record. Finds it nothing, a taskbar tile stands in (`tray_icons.rs`) |
| 9 | Tray empty in the Store version ([Seelen 1295](https://github.com/eythaann/Seelen-UI/issues/1295)) | **Can't** | There is no Store version. Remember it if one comes |
| 10 | Wrong pictures for tray icons ([Seelen 544](https://github.com/eythaann/Seelen-UI/issues/544)) | **Can't** | No sure match gives a neutral sign, never another app's (`tray_pictures.rs`) |
| 11 | Hangs with two screens or more ([Seelen 19](https://github.com/eythaann/Seelen-UI/issues/19)) | **Could** | One dock on the main screen makes it less likely. No test has two screens |
| 12 | Crash at launch, or never opens after a start of the PC ([Seelen 69](https://github.com/eythaann/Seelen-UI/issues/69), [1406](https://github.com/eythaann/Seelen-UI/issues/1406)) | **Could** | The harm is caught: with the page engine blocked or hanging, the taskbar is back within 30 s (run today) |
| 13 | Dock not showing ([Seelen 727](https://github.com/eythaann/Seelen-UI/issues/727), [916](https://github.com/eythaann/Seelen-UI/issues/916)) | **Could** | First start passed 7 of 7, on a clean PC |
| 14 | Icons become boxes ([Seelen 1057](https://github.com/eythaann/Seelen-UI/issues/1057)) | **Can't** | Our signs are drawings in the app, not letters of a font |
| 15 | Apps vanish beside a Start menu tool ([Seelen 457](https://github.com/eythaann/Seelen-UI/issues/457)) | **Can't** | The windows are asked from Windows itself, not from Explorer (`windows.rs`) |
| 16 | Writes to the disk all the time ([Seelen 1344](https://github.com/eythaann/Seelen-UI/issues/1344)) | **Can't** | Files are written on a change only (`settings/store.rs:241`). Not measured |
| 17 | 300 % CPU when the screen goes off ([Seelen 1628](https://github.com/eythaann/Seelen-UI/issues/1628)) | **Could** | The pages rest when the screen is dark (`recycle.rs`). CPU with a dark screen isn't measured |
| 18 | Dock flashes every 10 minutes ([Seelen 1327](https://github.com/eythaann/Seelen-UI/issues/1327)) | **Can't** | Pages are renewed only while nobody sees them. 0 glitches in today's watcher |
| 19 | Dock stays hidden after full screen ([Seelen 1811](https://github.com/eythaann/Seelen-UI/issues/1811)) | **Could** | Back after 0 to 21 ms in every case today |
| 20 | Hiding gets stuck ([Seelen 1972](https://github.com/eythaann/Seelen-UI/issues/1972)) | **Could** | 160 of 160 today |
| 21 | Cut off after a start of the PC ([Seelen 2104](https://github.com/eythaann/Seelen-UI/issues/2104)) | **Could** | Scaling 100 to 175 % is right today. A real start of the PC isn't tested |
| 22 | Size wrong after the scaling changes ([RetroBar 151](https://github.com/dremin/RetroBar/issues/151)) | **Can't** | It listens for both changes (`shell_window.rs:360`), run today |
| 23 | The same icon on each screen ([Seelen 1512](https://github.com/eythaann/Seelen-UI/issues/1512)) | **Can't** | One dock. It comes back with docks on every screen |
| 24 | A new Windows build breaks it ([TranslucentTB 537](https://github.com/TranslucentTB/TranslucentTB/issues/537), [672](https://github.com/TranslucentTB/TranslucentTB/issues/672)) | **Could** | It needs the taskbar's window by its name. If that changes, the old taskbar stays beside the dock |
| 25 | Explorer crashes in a loop, no taskbar ([ExplorerPatcher 4957](https://github.com/valinet/ExplorerPatcher/issues/4957), [2111](https://github.com/valinet/ExplorerPatcher/issues/2111)) | **Can't** | Nothing of ours runs inside Explorer |
| 26 | Win+Tab and Alt+Tab stop ([ExplorerPatcher 1687](https://github.com/valinet/ExplorerPatcher/issues/1687)) | **Could** | Our Alt+Tab catches the keys (`shortcut_keys.rs`). There is a switch to turn it off |
| 27 | Weather eats CPU and gigabytes ([ExplorerPatcher 1289](https://github.com/valinet/ExplorerPatcher/issues/1289)) | **Could** | The same engine draws our pages. Memory today: 29 MB of its own after 15 minutes of use |
| 28 | Start opens on the wrong screen ([ExplorerPatcher 1633](https://github.com/valinet/ExplorerPatcher/issues/1633)) | **Could** | The button presses the Windows key, and Windows picks the screen |
| 29 | Windows stuck in the bar after Explorer restarts ([RetroBar 1074](https://github.com/dremin/RetroBar/issues/1074)) | **Can't** | The list is made anew then (`apps/mod.rs:769`) |
| 30 | Takes the keyboard while it hides the taskbar ([RetroBar 536](https://github.com/dremin/RetroBar/issues/536)) | **Can't** | Hiding never activates a window, and it stops for 30 s if another tool fights back (`rehide.rs`) |

**Worth doing before launch:** 1, 4 and 5 in code, 3 and 6 by the owner. For 4 a Windows test is needed: a Recent entry on a share that doesn't answer, then a right-click and a click on another icon.

## PART D: the site and the launch lists

- **[#45](https://github.com/ZemichaelX/kaleodock-site/pull/45) 9d75f204, KD-269:** 27 mixes of width (320 to 430 px), text size (100 to 200 %) and page. The menu button is on the screen each time and opens.
- **Old saved setups keep their wallpaper:** 3 of 3. The guard is on from the first frame and off after 1.2 to 2.1 s.
- **Painted wallpapers at 4.5:1:** 34 of 34 at 1440x900, 1920x1080 and 390x844. No text below.
- **[#46](https://github.com/ZemichaelX/kaleodock-site/pull/46) d6d6531f:** the support tool's own test passed on my database, 45 of 45. `launch-at.mjs` passed 18 of 18.
- **The two lists fit now.** Every step that one list names exists on the other, word for word.

## Rechecks

| Bug | Commit | Verdict | Proof |
| --- | --- | --- | --- |
| KD-211, launcher and late game | #321 eba1c945 | **NOT YET** | Right in the code with one screen, see KD-274 for two. Not seen on Windows |
| KD-211, the Island's four cases | `next` a7edc704 | **NOT YET** | Good wherever it was judged. Right edge, exclusive and video were not |
| KD-267 | #254 7f5d3e94 with #46 d6d6531f | **PASSED** | Steps by title, one hand-over each way, same Node version |
| KD-268 | #46 | **PASSED** | Last year's date and the wrong month are refused. A build in March still passes. It says the moment in UTC and in Nairobi time |
| KD-269 | #45 9d75f204 | **PASSED** | 27 of 27 |
| KD-270 | #46 | **PASSED** | All ten rows are answered. See KD-280 for one link |
| KD-271 | #314 2601a98e | **PASSED** by code | My own nights for New York and Lord Howe (half an hour) end at 07:00, 4 of 4 |
| KD-272 | #46 | **PASSED** | "The key keeps working" while a partial refund waits |
| KD-273 | #46 | **PASSED** | Docks on every screen, and badges, are on the Roadmap |

## Suggestions

1. **Land the wave in one go** on a branch of its own, with all checks once on the whole, then `next`. It saves the machines too.
2. **One file for signs:** which sign stands for which widget, as `length.ts` for lengths.
3. **One evening with two screens** by the owner before launch. Four rows of Part C and KD-274 hang on it, and no test machine has a second screen.
4. **All eight Scenes' colours side by side** in one picture whenever a colour changes, light and dark.

## Questions for the orchestrator

1. KD-239: does #312's short name or #317's two lines win? I take #317.
2. KD-275: may the builder move Chill towards orange in the light look, with Figma following? I take yes, as for KD-226.
3. Scenes judged nothing. May it be run once more alone, after #326 and #327, before the owner gets the build? I take yes.

## What I could not test, and why

- **Windows itself:** I only read logs. Four jobs of the owner's run hadn't ended.
- **Two screens:** no machine has them. KD-274 is from running the code.
- **Sleep, a real lock and a real start of the PC:** no test machine does them.
- **Widgets:** I looked at most cards, not at every one in every look. The checks measured all of them.
- **#45:** the dock on each edge and the film of the first frames were not run again on the new head.
- **Paddle, Loops, Neon and Vercel:** their pages can't be reached or need an account, so the menu paths in #46 are read, not clicked.
- **Not looked at, because they came later or weren't asked for:** #324 to #328, except for what they say about this run.

REPORT READY - ROUND 2F
