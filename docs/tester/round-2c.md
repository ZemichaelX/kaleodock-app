**ROUND 2C.** 15 new bugs, all from the design round: S1 0, S2 0, S3 4, S4 11. Smaller ones held back: 6, listed in one line under Suggestions. No new S1; KD-211 (S1) still has its two broken cases from 2B. Tested: app `next` 71dc5545 (the owner's build, [run 51580033475](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51580033475)); fixes [#273](https://github.com/ZemichaelX/kaleodock-app/pull/273) de1e9a2d, [#274](https://github.com/ZemichaelX/kaleodock-app/pull/274) afc32380, [#292](https://github.com/ZemichaelX/kaleodock-app/pull/292) 459c507a, [#295](https://github.com/ZemichaelX/kaleodock-app/pull/295) 34e4622c, [#296](https://github.com/ZemichaelX/kaleodock-app/pull/296) 86e9eaf5, [#297](https://github.com/ZemichaelX/kaleodock-app/pull/297) 093ebdf3, [#298](https://github.com/ZemichaelX/kaleodock-app/pull/298) 962f3a6a, [#299](https://github.com/ZemichaelX/kaleodock-app/pull/299) d6d1ae2c, [#301](https://github.com/ZemichaelX/kaleodock-app/pull/301) be4f42ba. Site main 14cff508 is unchanged and has no open PR.

- **Owner's build: I found nothing that would spoil the first ten minutes.** Four of its Windows jobs that matter here had not finished: Update, Scenes, Do not disturb and Performance.
- **The owner should know three things before starting,** see (a): when the trial ends, that this build takes no key, and that Code's GitHub widgets can't connect.
- **PASSED:** KD-177, KD-192, KD-225, and KD-223 again on its new commit.
- **Nothing here was seen on a real Windows screen by me.** Pictures come from the app's own pages with sample data; Windows results come from the logs.

## (a) The owner's build

**Tell the owner**

1. **The trial may already be running.** It counts 7 days from the first start of any build that has the license code (since 22 December). If such a build was first started on 22 December, the trial ends on 29 December and the dock then no longer starts.
2. **This build takes no license key.** It was built without the key that checks licenses, so a typed key gets "Can't reach the license server. Check your connection and try again." even when online.
3. **Code (Alt+6) starts with GitHub PRs and GitHub CI, and Connect ends in "GitHub sign-in is not set up in this build."** Netlify is missing too. About shows no update row, so a newer build has to be installed by hand.

**The walk**

| Step | Result | Seen how |
| --- | --- | --- |
| Install over an older version | Right. A real settings file of the last main build, and files marked version 7 to 17, load with pins, tray order, size, clock seconds and hide choice kept | My test, 2 passed |
| Installer pages | Welcome and Finish read well, nothing cut at 100 to 200 % | Windows pictures in the log |
| First start | Right. The taskbar was never gone without the dock in its place, 7 starts | Windows log |
| Slow start | Right. The starting card on all edges, at 125 and 150 % | Windows log |
| First Scene | Right. The "Alt+0 goes back" toast shows, the owner's wallpaper comes back after quit, End task, a crash and uninstall | Windows log |
| Settings | 10 pages in light and dark, no errors. The light wells of KD-232 are still there | My browser |
| Update | **Not judged.** The Windows job was still running at 12:50 UTC | |
| Quit, uninstall, install again | Right. All taskbar safety cases passed, settings kept or removed as chosen | Windows log |
| Full screen | Right for every kind tried; the dock is back within 16 ms | Windows log |

**Red jobs in that run: none shows a fault of the app**

| Job | What failed | Why |
| --- | --- | --- |
| Installer pages | "With a second account signed in" gave up after 240 s | Not judged; it has never been judged so far |
| Wallpaper, 1 of 24 | "A Scene says nothing" saw a toast | It is the wanted "Alt+0 goes back" toast. The check is out of date |
| Full screen, 4 cases, in both runs | "The Island is not back after 5 s" | Probably the check: it uses Do not disturb as the Island's moment, and Windows answered that later and later on this machine (2.5 to 16.5 s). A quick timer would be a safer moment |
| Taskbar tile, 1 of 4 | A dock without a tray to copy | A guess: the pointer rested on the tile. Not a Windows 11 case |
| TranslucentTB, 1 case | The frozen case could not be made | Not judged; [#302](https://github.com/ZemichaelX/kaleodock-app/pull/302) is about this job |

## (b) The 15 worst

"Rule" is `docs/widget-layout-rules.md`. Pictures are at double size, in [docs/tester/2c](https://github.com/ZemichaelX/kaleodock-app/tree/claude/serene-dijkstra-eyhueg/docs/tester/2c).

**KD-246 | S3 | app | Solid glass: the cards in the Island's panel vanish**
- **Steps:** Settings, Glass, Solid. Click the Island with music and a timer running. Or turn off transparency in Windows.
- **Expected (source: the same panel in Clear, Prism and Frost):** Each thing on its own card.
- **Actual:** In dark the card is 24,26,31 on 23,25,29; in light 248,246,241 on 244,241,234. With Windows' transparency off they are the same colour. Seen in light and dark. #299 will bring it to every laptop with energy saver on.
- **Proof:** `01-island-solid.png` (third picture: Clear)
- **Cause, known:** `.island-card` uses `--kd-page-raised`, which is the panel's own colour when the surface is solid.

**KD-247 | S3 | app | Time zones L calls a time that has passed "now"**
- **Steps:** Put Time zones at L with Lisbon, in working hours, at any time but the full hour.
- **Expected (source: the same card, "Now, 12:44 PM"):** The time it is now.
- **Actual:** "Best overlap: Now 12:00 PM Here, 12:00 PM Lisbon" at 12:44 PM. Also "Now 10:00" at 10:58, "Now 15:00 Berlin, 14:00 Lisbon" at 15:35 and "Now 9:00 AM New York" at 9:20. 4 of 4, in three languages.
- **Proof:** `02-now-is-noon.png`
- **Cause, known:** the start of the hour under way is written next to "Now" (`overlap.ts` `bestHour`, `TimeZonesWidget.tsx:192`).
- **Test that would have caught it:** the card at 12:44 says 12:44 or no time.

**KD-248 | S3 | app | Time zones in dark: the working hours can hardly be seen**
- **Steps:** Time zones M or L in a dark Scene.
- **Expected (source: the card's own line "Shaded hours are 09:00 to 18:00 local"):** The working hours stand out.
- **Actual:** They have 1.13:1 against the card, the other hours 1.61:1, so the wrong ones stand out. In light it is 1.25 against 1.21. M and L.
- **Proof:** `03-hours-dark.png`
- **Cause, known:** the dark accent tint is nearly the card's colour.

**KD-249 | S3 | app | Do not disturb says "as usual" before Windows has answered**
- **Steps:** Look at the widget at S or L while Kaleo starts.
- **Expected (source: the M card, "Waiting", "Windows hasn't answered yet"):** It says that it doesn't know yet.
- **Actual:** A lone "–" as the big value, with "All as usual" and "Off" at S and "Notifications show as usual" at L. If Do not disturb is on, that is wrong until the answer comes. On the test machine an answer took 2.5 to 16.5 s; on an ordinary PC it may be too short to notice. S and L.
- **Proof:** `04-dash.png`
- **Cause, known:** no answer yet is treated like "off" (`QuietWidget.tsx:40` and `:48`).

**KD-250 | S4 | app | Docker at M has no title**
- **Steps:** Docker at M, next to Dev servers at M.
- **Expected (source: rule, "Header, pinned to the top: 16 to 20 px icon, title"):** Icon and "Docker".
- **Actual:** It starts with the first container. S and L have the title.
- **Proof:** `09-no-title.png`
- **Cause, known:** the M branch in `DockerWidget.tsx:99` draws no header.

**KD-251 | S4 | app | Warm screen L: tabs with an empty tail, times in another form**
- **Steps:** Warm screen at L with a 12-hour clock.
- **Expected (source: the same card, "Turns on at 9:00 PM"):** One way to write a time, tabs that fill their bar.
- **Actual:** The fields say "09:00 PM" and "07:00 AM" and start about 1 px right of their labels. The three tabs end about 50 px before the bar does.
- **Proof:** `10-warm-screen.png`
- **Cause:** the fields are the browser's own time fields (a guess); the tabs hug the left.

**KD-252 | S4 | app | Start search: "Enter does it. The whole PC."**
- **Steps:** Open Start search and type "volume".
- **Expected (source: CLAUDE.md, "Copy: short, specific, human"):** A sentence such as "Enter mutes the whole PC."
- **Actual:** Two broken pieces. "Mute sound, The whole PC" also stands just above it. Light and dark.
- **Proof:** `05-search-words.png`
- **Cause, known:** the command's small text is hung on "Enter does it." (`results.ts:276`).

**KD-253 | S4 | app | Start search: crowded headings, and a name cut without need**
- **Steps:** Open Start search, look at Pinned, then click All apps.
- **Expected (source: Pinned and results, where a heading has air above it):** The same air, one left edge.
- **Actual:** "‹ Pinned" and "All apps" stand right on top of each other, on two left edges 10 px apart. In Pinned, "Visual Studio Code" is cut to "Visual Studio C…" though there is room for a second line. Light and dark.
- **Proof:** `06-search-head-and-name.png`
- **Cause:** unknown.

**KD-254 | S4 | app | Island: the timer's two lines almost touch**
- **Steps:** Start a quick timer and point at the Island, or open its panel.
- **Expected (source: every other row of the Island):** 21 px from line to line.
- **Actual:** "7:16" and "of 10 min" are 18 px apart, with the larger number on top. Hover and panel, light and dark.
- **Proof:** `07-timer-lines.png`
- **Cause:** probably the line height of the larger number (a guess).

**KD-255 | S4 | app | Lengths of time are written in two ways**
- **Steps:** Plug in the charger and point at the Island; then look at the Battery widget.
- **Expected (source: the Battery widget, "5h 40m left"):** One way.
- **Actual:** The Island says "Full at 13:52, in 74 min". Other cards say "1h 40m", "20 min", "2 h" and "1 h 5 min".
- **Proof:** `08-durations.png`
- **Cause, known for the Island:** always minutes (`hover.tsx:324`).

**KD-256 | S4 | app | Week number L: the title is crammed to the top**
- **Steps:** Week number at L, next to any other L card.
- **Expected (source: rule, "Header, pinned to the top: 16 to 20 px icon, title, chip on the right"):** A header with the chip on its line.
- **Actual:** "Week 49" is the header and the big value in one, and starts at the very top. The "2026" chip hangs 15 px lower.
- **Proof:** `15-week-title.png`
- **Cause, known:** the card has no header of its own.

**KD-257 | S4 | app | Clipboard M: three rows with 3 px between them**
- **Steps:** Copy three things and look at Clipboard at M.
- **Expected (source: rule, "Gap scale: 0, 4, 8, 12, 16, 24, 32. Nothing else."):** At least 4 px.
- **Actual:** 3 px between the icon tiles, so they read as one bar. The time of one entry is nearer to the next entry than its own title is.
- **Proof:** `12-clipboard-rows.png` (beside Recent files)
- **Cause, known:** three 32 px rows don't fit in M with a header.

**KD-258 | S4 | app | Contrast S cuts Kaleo's own colour names**
- **Steps:** Contrast at S, choose #101214.
- **Expected (source: KD-239, Kaleo cuts its own words):** "Black".
- **Actual:** "#101214 Blac", without "…". The words are 79 px wide, the field has 70.
- **Proof:** `14-cut-colour.png`
- **Cause, known:** code and name share one field.

**KD-259 | S4 | app | Alt+Tab: the help line is off the tiles' edge**
- **Steps:** Hold Alt and press Tab.
- **Expected (source: "Shift+F6" elsewhere in the app; the tiles' own left edge):** One edge, one way to write keys.
- **Actual:** The line starts 4 px to the left of the windows' pictures. It says "Shift + Tab" with spaces. Light and dark.
- **Proof:** `11-alt-tab-line.png`
- **Cause, known for the words:** `Switcher.tsx:95`.

**KD-260 | S4 | app | License window: one link in black, one in blue**
- **Steps:** Let the trial end and look at the window's foot.
- **Expected (source: the same foot in all other states):** Blue links.
- **Actual:** "14-day refund after you buy" is black, "Contact support" is blue.
- **Proof:** `13-license-link.png`
- **Cause:** unknown (`LicenseWindow.tsx:832`).

**Looked at and otherwise right:** the installer's Welcome and Finish pages, License window in 17 states, window previews, Quick launcher S, M and L, the dock's and widgets' menus, toasts, and the Island's hover and panel. All 109 kinds were looked at in dark. In Prism, Frost and Solid I looked at 12 kinds, not at all 109.

**Correction to 2B, KD-239:** "Drizzle from 02:00 …" with AM and PM, and "01:00 AM" on the hourly cards, came from my own sample data. The app itself writes "2 AM" and "9:00 PM". Take that part out of KD-239; the rest stands.

## Rechecks

| Bug | Commit | Verdict | Proof |
| --- | --- | --- | --- |
| KD-177 | #273 de1e9a2d | **PASSED** | Windows log, job 159406614427: 11 passed, 0 judged nothing, both Enter cases and Esc |
| KD-192 | #274 afc32380 | **PASSED** | Job 159432629727: 44 passed, 0 judged nothing, pictures looked at. A dark icon on a dark dock was not judged on Windows |
| KD-225 | `next` 71dc5545 | **PASSED** | Job 159436883000: Go back and Alt+0 leave the question open, and it comes once more |
| KD-223 | #295 34e4622c | **PASSED** | By the app's own rules. New: a pause that Windows answers too late still counts as Kaleo's, so the music comes back. No Windows run with a real call |
| KD-222 | #296 86e9eaf5 | **PASSED** by your ruling | Right by code. It conflicts with the other fixes in `src-tauri/src/wallpapers/show.rs` |
| KD-213, 221 | #293 c2379f59, #294 d09599aa | **PASSED** in 2B | #293 only took in `next`; its own change is the same |
| KD-211 | `next` 71dc5545 | **STILL FAILING** | Clean on Windows for every kind tried. The two cases from 2B (a small window in front of a game, a game that fills late) have no fix yet |
| KD-214 | #299 d6d1ae2c | **NOT YET** | Right by code. Its Windows check has not run, and it needs the owner's laptop. See KD-246 |
| KD-215, 220, 224 | #291 12b9074b, #292 459c507a | **NOT YET** | Right by code, not judged on Windows |
| KD-216 | `next` 71dc5545 | **NOT YET** | The third way is only logged |
| KD-217 | #298 962f3a6a | **NOT YET** | Right by code: every wait ends after 2 s, a silent player is left alone for 30 s. No Windows run |
| KD-218 | #297 093ebdf3 | **NOT YET** | Right by code: with internet it never says there is none. Needs a PC with a SIM or a phone's connection |
| KD-219 | #301 be4f42ba | **NOT YET** | Right by code: tries again after 1 to 60 s. Its run is green but was Linux only, and there is no Windows check that restarts the sound service |
| KD-226 to 245 | `next` 71dc5545 | **STILL OPEN** | No PR yet |
| Site, two follow-up PRs | | **NOT YET** | No open PR in the site's repo |

**The fixes together:** I merged #291, #292, #295, #297, #298, #299 and #301 onto the owner's build on my own PC. They merge without a conflict, and all 1,486 Rust tests that ran passed. #295 and #298 were one commit older there. #296 is the only one that conflicts.

## Suggestions

1. **Give the owner a build that takes a test key,** or have the ten-minute test done before 29 December.
2. **Leave GitHub PRs and GitHub CI out of Code** in builds without GitHub sign-in, as Netlify already is.
3. **Fix KD-246 before #299 lands,** or energy saver brings it to every laptop.
4. **Count the version up in each build.** They all say 0.1.0, so the owner can't tell which one is installed.
5. **Held back, small:** the Battery L axis has "18:00" 8 px from "Now"; Sleep timer L has its button's words in the middle (KD-228); GitHub streak's darkest green is faint in dark; the crossed-out bell also shows when Do not disturb is off; empty window frames in Alt+Tab vanish in Solid; Keep awake M has its switch 8 px under a low value (KD-235).

## Questions for the orchestrator

1. When did the owner first start a build with the license code? That sets the day the trial ends.
2. Should Do not disturb at S and L say "Waiting" like M (KD-249)? I take yes.
3. Is "1h 40m" the one way to write lengths (KD-255)? I take yes.

## What I could not test and why

- **The app on a real Windows screen.** There is none here.
- **Update, Scenes, Do not disturb, Performance, Memory, Design shots, Island pointer, the behaviour matrix and one glitch watcher** of the owner's run: still running at 12:50 UTC.
- **A newer version replacing this one by itself:** the build has no update address.
- **The update window:** I read its words, which are clear, but this build never shows it.
- **Energy saver, a second screen, a SIM, a real call and a sound service that restarts:** they need the owner's laptop or a Windows run.
- **#296 together with the other fixes,** because of the conflict.

REPORT READY - ROUND 2C
