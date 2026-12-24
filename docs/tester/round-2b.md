**ROUND 2B.** 20 new bugs, all from the design round: S1 0, S2 0, S3 7, S4 13. None held back. No new S1; KD-211 (S1) is not closed yet. Tested: app `next` 10389aec with group 9 merged on top of it on my own PC, [#286](https://github.com/ZemichaelX/kaleodock-app/pull/286) 7385e428, [#290](https://github.com/ZemichaelX/kaleodock-app/pull/290) 41bf4ce7, [#288](https://github.com/ZemichaelX/kaleodock-app/pull/288) 0a4906a0, [#291](https://github.com/ZemichaelX/kaleodock-app/pull/291) f8db729d, [#292](https://github.com/ZemichaelX/kaleodock-app/pull/292) 459c507a, [#293](https://github.com/ZemichaelX/kaleodock-app/pull/293) c583eaf2, [#294](https://github.com/ZemichaelX/kaleodock-app/pull/294) c2a96d07, [#295](https://github.com/ZemichaelX/kaleodock-app/pull/295) 1805a535, [#282](https://github.com/ZemichaelX/kaleodock-app/pull/282) d492aafa, [#274](https://github.com/ZemichaelX/kaleodock-app/pull/274) 277986ab; site main b99cf414.

- **KD-211 is much better, but one case still puts the dock on top of a game for good:** a small window that comes in front of the game and goes again.
- **PASSED:** KD-213, KD-221 and KD-223, by the app's own rules with my cases.
- **KD-177:** both Enter cases were really judged and passed. The Esc case judged nothing, so it stays open.
- **The app looks good as a whole.** Nothing shifts between 100 and 200 %. The faults are mostly one thing drawn in two ways.
- **Nothing here was seen on a real Windows screen.** Pictures come from the app's own pages with sample data.

## (a) KD-211: trying to break the fix

Tried with the app's own full-screen rule (`FullscreenWatch`, `fills`, `ordinary_maximised`) on 7385e428, and in the code. #290 now has this commit in it.

| What I tried | Result |
| --- | --- |
| Maximised app with its own title bar (thick frame, no caption), dock hidden automatically | Right now. At f7a9e2c2 it counted as full screen |
| Clear overlay over an ordinary window | Right, if Windows itself marks it as clear (layered and click-through) |
| Picture in picture over a game | Right, the game still counts |
| Alt+Tab out and back | Right, when Windows says so both times |
| Game that changes the resolution | Right if it fills the new size within about a second: the dock comes up, asks again and goes back |
| Game that crashes | Right by code: the closed window is noticed, or the next look within 500 ms |
| Video in full screen on another screen | The dock is right. **Toasts and Island: see 3** |
| **1. Small ordinary window in front of a game, then gone** | **Broken.** One look finds the small window, the watch stops, and the dock stays on top of the game until Windows says something new. A 1 x 1 helper window does the same |
| **2. Game that fills the screen later than about a second after Windows' notice** | **Broken.** The looks come after 250, 500, 750 and 1,000 ms, then no more. Same after a slow change of resolution |
| **3. Full-screen video on another screen** | **Probably wrong for toasts and Island (a guess).** They also ask Windows' own word, which is about the whole PC (`fullscreen_on(screen).any()`), so they can stay away from the dock's screen. #290's own "How to test" 4 says they should show |
| **4. Maximised window with neither caption nor frame, or an overlay that only paints itself clear** | **Counts as full screen:** toasts and Island stay away and the dock goes behind. I know no app by name that does it |

- **1 and 2 are only saved where Windows' own word says "busy".** On the CI machine it never did.
- **Fix that would cover both:** as long as the dock has stepped back, or came back over a window that filled the screen, look once more when the window in front changes.
- **Missing in the Windows check:** a small window over the game, a change of resolution, a late game, a second screen. #290 has added the maximised window without a title bar.
- **No Windows run of the fix has finished its full-screen part yet.**

## (b) The 20 worst, by when the owner would see them

"Rule" is `docs/widget-layout-rules.md`. All of them are in light and dark, unless it says otherwise. Pictures are at double size, in [docs/tester/2b](https://github.com/ZemichaelX/kaleodock-app/tree/claude/serene-dijkstra-eyhueg/docs/tester/2b).

**KD-226 | S4 | app | The mark under the active app is crammed against the dock's edge**
- **Steps:** Open any app and look at the dock.
- **Expected (source: the owner's list for this round, "crammed against an edge"):** Air on both sides of the mark.
- **Actual:** 2 px to the edge at M, 1.6 at S, 2.5 at L, and 3 px to the tile. Dock S, M and L, at 100 and 150 %.
- **Proof:** `01-dock-mark.png`
- **Cause, known:** drawn that way on purpose (`Apps.css:237`, "3 px outside the slot"). The dock has 9 px there for a gap, the mark and a gap.

**KD-227 | S4 | app | Widget titles sit at two heights**
- **Steps:** Put two widgets side by side, one with a chip or switch at the top right.
- **Expected (source: rule, "Header, pinned to the top"):** One line.
- **Actual:** The title is 3 px lower with a chip. It also jumps when a chip comes or goes: 35 kinds at M, 65 at L, 9 at S move 3 px or more between their own states.
- **Proof:** `02-title-heights.png`
- **Cause, known:** the header is as tall as what is in it, 16 or 22 px.

**KD-228 | S4 | app | Wide buttons have their words stuck to the left**
- **Steps:** Water at L, next to Sleep timer at L.
- **Expected (source: the app itself, Sleep timer and toasts):** Words in the middle.
- **Actual:** 37 buttons on 27 cards are left, for example "Add a glass", "Add alarm", "Join", "Pause" and "Stop".
- **Proof:** `03-wide-buttons.png`
- **Cause, known:** `.kd-wbtn` never says where its words go (`widgets.css:1445`).

**KD-229 | S3 | app | Control Center: the line shows through the handles**
- **Steps:** Open the Control Center and look at volume and brightness.
- **Expected (source: every other slider in the app, such as the dock's and the Volume widget's):** A solid handle.
- **Actual:** The blue line runs into the handle.
- **Proof:** `04-control-handles.png`
- **Cause, known:** the handle's colour is 72 % (`ControlCenter.css:336`).

**KD-230 | S3 | app | Control Center: nothing answers the mouse**
- **Steps:** Move over the tiles and buttons, and press them.
- **Expected (source: `widgets.css:1463`, "Hover lifts 12%, pressed darkens 12%", Figma 59:44):** A look for both.
- **Actual:** 12 of 12 buttons stay the same, pixel for pixel. The month arrows in the calendar have no such look either.
- **Proof:** `05-control-no-hover.png`, taken with the mouse on Bluetooth.
- **Cause, known:** `src/control` has no hover or pressed rule at all.
- **Also without a hover look:** the switches in widgets, and the tabs in Keep awake and GitHub PRs.

**KD-231 | S3 | app | Control Center: a tile called "Kaleo …"**
- **Steps:** A PC where Windows' own Do not disturb can't be switched. Open the Control Center.
- **Expected (source: `ControlCenter.tsx:271`):** "Kaleo Dock quiet".
- **Actual:** "Kaleo …", every time. The one word that matters is gone.
- **Proof:** `06-kaleo-cut.png`
- **Cause, known:** the second button in the tile takes the room.

**KD-232 | S3 | app | Settings, light: the wells can't be seen**
- **Steps:** Settings, Dock, light look, over a light window or wallpaper.
- **Expected (source: the same page in dark):** A track around "S M L" and "Never, Always", a fill on the chosen page, a picture for each dock position.
- **Actual:** 1.01:1 over white, 1.07:1 over a coloured wallpaper. "Left" and "Right" are loose black bars. The same well vanishes in light Solid on the Quick launcher.
- **Proof:** `07-settings-wells.png`
- **Cause, known:** a near-white fill (`--kd-fill-well`) on a near-white page.

**KD-233 | S4 | app | Two kinds of "off" switch in Settings**
- **Steps:** Settings, Dock, "Show seconds". Then Smart moments.
- **Expected (source: the owner's list, "two sizes where one is meant"):** One switch.
- **Actual:** Dock's is 36 x 22 with no outline and 1.3:1 against the page. Smart moments' is 36 x 20 with a clear one. Widgets and Notifications have 36 x 22 with an outline.
- **Proof:** `08-two-switches.png`

**KD-234 | S4 | app | Settings, Smart moments is built unlike every other page**
- **Steps:** Click through the pages.
- **Expected (source: the other nine pages):** Rows across the full width, 680 px.
- **Actual:** A 520 px card inside a card, 160 px empty at the right, and its own insets.
- **Proof:** `09-smart-moments.png`

**KD-235 | S4 | app | The big number sits at nine heights**
- **Steps:** Memory, CPU, Weather and Battery health at M, together.
- **Expected (source: rule, "Body, right under the header, aligned to the top"):** Right under the title.
- **Actual:** Its top is anywhere from 33 to 91 px. Lowest, against the rule: Battery health, Stars, Weather, Claude Code, Screen time, UV index and Week number.
- **Proof:** `10-hero-heights.png`

**KD-236 | S4 | app | Header icons in two sizes**
- **Steps:** Weather next to Wi-Fi.
- **Expected (source: rule, "16 to 20 px"; one row should pick one):** One size.
- **Actual:** 20 px on 17 cards (Wi-Fi, Sunrise and File shelf at all sizes, Wind S and L, Week number S and M, Weather S, others), 16 on all the rest. The title starts 4 px further right.
- **Proof:** `11-header-icons.png`

**KD-237 | S4 | app | A chip glued to the number above it**
- **Steps:** Battery health or Stars at M.
- **Expected (source: rule, 8 px above a chip under text):** 8 px.
- **Actual:** -1 px between the number's line and the chip. GitHub PRs S is the same.
- **Proof:** `12-chip-gap.png`

**KD-238 | S4 | app | Hidden icons: an empty column at the right**
- **Steps:** Open the hidden icons with four or more.
- **Expected (source: the owner's list, "uneven gaps"):** Even sides.
- **Actual:** Three icons (136 px) in 184 px of room, so 48 px are empty. A fourth fits exactly.
- **Proof:** `13-hidden-icons.png`
- **Cause, known:** three to a row is set on purpose (`HiddenIcons.css:58`).

**KD-239 | S3 | app | Our own words are cut**
- **Steps:** Currency at M as it comes. Base64 at M, empty.
- **Expected (source: the owner's list, "text cut off"):** Whole words.
- **Actual:** "US Do…" and "British Pou…". In Base64 the lower part of "Type or paste text" is missing: 12 px of room for a 16 px line, at 100, 125, 150 and 200 %.
- **Proof:** `14-own-words-cut.png`
- **Smaller ones:** "Microsoft E…" in Quick launcher L, "Drizzle from 02:00 …" in Hourly forecast S with AM and PM.

**KD-240 | S3 | app | "Not saved yet" covers the note's own line**
- **Steps:** Quick note at S while saving fails.
- **Expected (source: rule, 16 px inset):** Room for both.
- **Actual:** It lies over "Stays on this PC" and 8 px outside the inset, in three lines.
- **Proof:** `15-note-notice.png`
- **Next to it:** [#283](https://github.com/ZemichaelX/kaleodock-app/pull/283) brings such words to more widgets. Look at S there.

**KD-241 | S4 | app | Circles that don't agree**
- **Steps:** Breathe next to Sleep timer at S. Headphone battery at M and L.
- **Expected (source: rule, rings 88 at S and M, 120 at L "in every widget"):** One size, one place.
- **Actual:** Breathe is at the left, Sleep timer in the middle. The headphone ring is 64 and 80, and set in by 12 and 8 px.
- **Proof:** `16-circles.png`

**KD-242 | S4 | app | The clock hangs too high in its card**
- **Steps:** Analog clock S without a city.
- **Expected (source: the owner's list, "uneven gaps"):** In the middle, there is nothing else on it.
- **Actual:** 17 px above, 39 below.
- **Proof:** `17-clock-low.png`

**KD-243 | S4 | app | "Clear all" in two looks, and a file that floats**
- **Steps:** File shelf's panel, then Notifications.
- **Expected (source: the owner's list, "two sizes where one is meant"):** One button.
- **Actual:** File shelf: darker, 14 px. Notifications: lighter, 12 px. In the shelf the file starts 28 px in, with room for a grip that only shows on hover, and the count is there twice ("1 file", "1 file here").
- **Proof:** `18-clear-all.png`

**KD-244 | S3 | app | "Choose folder" in two lines in a one-line button, and a crowded music card**
- **Steps:** Export progress S before a folder is chosen. Now playing S with a song.
- **Expected (source: the owner's list, "crammed against an edge"):** One line, and air under the artist.
- **Actual:** The two lines need 36 px in a 32 px button. In Now playing S the bar starts 1 px under the artist's name.
- **Proof:** `19-export-music.png`
- **How sure:** seen in the card's own test states, not on the running page.

**KD-245 | S4 | app | One word alone on the last line**
- **Steps:** The places below.
- **Expected (source: the owner's list):** At least two words.
- **Actual:** 25 cards, such as "yet." (Game library S), "tide." (Word of the day S) and "out." (Clipboard L). In Settings: "address." (Wallpapers), "online." (About).
- **Proof:** `20-lone-words.png`

**What I looked at and found right:**
- **Scale:** 1,998 widget cards at 100, 125, 150 and 200 %. No difference in line breaks or cuts.
- **Styles:** the 12 kinds I looked at in Clear, Prism, Frost and Solid, light and dark, keep one layout.
- **Pages and panels:** toasts, notifications, calendar, search, language, tooltips, the Island, Keyboard, License and General.
- **On purpose:** the empty space at the bottom of tall cards is the rule.

## Rechecks

| Bug | Commit | Verdict | Proof |
| --- | --- | --- | --- |
| KD-213 | #293 c583eaf2 | **PASSED** (the app's own rule) | Same steps with 3, 6 and 9 widgets, five days in a row, with restarts: 0 moved. 19,999 random layouts through up to five screens: all back, none off the screen, and one moved by hand on the small screen stays where it was put |
| KD-221 | #294 c2a96d07 | **PASSED** (the app's own rule) | The folder is looked for after 1, 2, 4, then every 8 minutes, also with "never". 16 of 16 tests |
| KD-222 | #294 c2a96d07 | **NOT YET**, one part left by choice | The right cut comes at the next Scene and downloads once. With a wide screen plugged in while a Scene is on, the old cut stays until the next Scene. `docs/wallpapers.md` now says so. If that is fine for you, it passes |
| KD-223 | #295 1805a535 | **PASSED** for both cases | Case 1: a stopped player gets no press. Case 2: the music comes back after the call. 55 tests and 5 of mine. Next to it: see below |
| KD-220 | #292 459c507a | **NOT YET**, only Windows is missing | Right by code: menu and panel close when the screens or the scale change. A Windows case was added, its run was in progress. Alt+Tab's cards and the window previews aren't closed there |
| KD-224 | #292 459c507a | **NOT YET**, only a real laptop is missing | Right by code: the screen on after a minute or more counts as a wake. The timer behind it [runs on during sleep](https://learn.microsoft.com/en-us/windows/win32/sysinfo/acquiring-high-resolution-time-stamps) |
| KD-211 | #286, #290, #288 | **NOT YET** | See (a) |
| KD-215 | #288, #291 | **NOT YET**, only Windows is missing | License, "couldn't be read" and starting cards and the nudge's sound now ask the same question. Right by code |
| KD-216 | #286 7385e428 | **NOT YET** | Restart of Explorer and a dock that starts under a full-screen app are covered by code and tests. If Windows refuses to register the dock, it is still only logged |
| KD-225 | #282 d492aafa | **STILL OPEN** | "Go back" makes it ask again without counting, so it can ask for ever. Your "at most twice" isn't built, and Alt+0 or running out of time isn't asked again. Its checks failed, see below |
| KD-177 | #273 2043ab35 | **NOT YET** | Run 51572850327, scratch branch 81b47552, Windows Server 2022: both Enter cases were judged and passed, 10 cases passed, 0 failed. **"Esc with a menu open" is NOT JUDGED:** the right click opened no menu the check knows |
| KD-192 | #274 277986ab | **NOT YET**, only Windows is missing | Its checks passed. Now also an edge in contrast themes. A Windows run was in progress |
| KD-214, 217, 218, 219 | none | No fix to test | |
| Site follow-up | none | No PR | [#43](https://github.com/ZemichaelX/kaleodock-site/pull/43) is still d21e742c |

**Next to KD-223, from the code and one run each:**
- A player that needs more than 2 seconds to pause is counted as "not paused" (`now_playing.rs:92`). The pause still arrives, and the music stays off after the call.
- A call that is over before the player has said "paused" also leaves the music off. It did so before the fix too.

**Checks that failed for another reason:** #282, #288 and [#254](https://github.com/ZemichaelX/kaleodock-app/pull/254) stop at "a widget's own test failed", the busy-PC fault that [#284](https://github.com/ZemichaelX/kaleodock-app/pull/284) is for. #286's run 51572836927 stopped there too, so its full-screen check may not start. Landing #284 first would help all of them.

## Suggestions

1. Fix three shared parts first, they carry most of the list: one header height and icon size (KD-227, 236), one wide button (KD-228, 230, 244), one switch and one well for Settings (KD-232, 233).
2. A page check that fails when a word of our own ends in "…" or a line is taller than its box. It would have caught KD-231, 239 and 244.
3. The same check for hover and pressed: every button must change. It takes seconds and would have caught KD-230.
4. Brightness M has the same sun at both ends of the slider. A small and a large one say more.

## Questions for the orchestrator

1. KD-226 and KD-238 are drawn that way in Figma. May the builders change them? I assumed yes, because the owner's eye decides.
2. KD-222: is "the right cut at the next Scene" good enough? I assumed yes for launch.
3. KD-177: no case can judge Esc on this Windows as it stands. Shall the check find the menu in another way, or does the owner try it once on the laptop? I assumed the check comes first.

## What I could not test and why

- **Everything on real Windows:** no machine, and no run started. Real blur, real icons and real fonts can look different from my pictures.
- **KD-211 in Windows:** no full-screen run with the fix had finished. Point 3 rests on what Microsoft writes about [that question to Windows](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ne-shellapi-query_user_notification_state), which says nothing about several screens.
- **The four styles on all 109 widgets:** I looked at every kind at S, M and L in light Clear, and at 12 kinds in the other styles and in dark.
- **Movement:** I looked at still pictures, so text that jumps was only measured between states (KD-227).

REPORT READY - ROUND 2B
