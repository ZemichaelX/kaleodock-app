**ROUND 2H.** 5 new bugs (KD-293 to KD-297): S1 0, S2 0, S3 4, S4 1. Next free number: KD-298. Tested: the landing branch `claude/group9-wave-1798128063` at cd6a8a6d as one app, [#333](https://github.com/ZemichaelX/kaleodock-app/pull/333) eecbad08, [#328](https://github.com/ZemichaelX/kaleodock-app/pull/328) 6ac361ba and [#329](https://github.com/ZemichaelX/kaleodock-app/pull/329) ab518892, and the site's `claude/light-set-crops` 36fda266, as pushed and once with [#45](https://github.com/ZemichaelX/kaleodock-site/pull/45) 9d75f204 and [#46](https://github.com/ZemichaelX/kaleodock-site/pull/46) 30c8a2c3.

- **Your four messages are delivered,** word for word, to the Lead, lane 5, lane 4 and the Site Builder. There was no need for `rulings-2g.md`.
- **The install fault is real, and #326 mends it.** The installer the owner has now failed 1 of 60 plain installs without a word. With #326, 60 of 60 worked.
- **The landing holds together as one app** on my machine: build, types, page tests, core tests and widget faces are all green. Its Windows run isn't through yet.
- **Rechecks:** KD-276, 287, 288 and 289 PASSED. KD-282 and KD-285 are right by the code, but no Windows run has judged them.
- **The new wallpapers are beautiful but not ready for the hero.** The four dark ones put 31 small texts under 4.5:1, and in Stream the timer's ring disappears.

## PART A: RECHECKS

**The two install runs**

| Run | Installer | Plain installs | With the special Windows setting |
| --- | --- | --- | --- |
| [51620077045](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51620077045) | The owner's build, `next` a7edc704 | **59 of 60.** Install 6 ended after 1.3 s with 0xC0000005 and no program | **Crashed 2 of 2:** clean PC after 0.5 s, over a running dock after 2.2 s. Windows names System.dll, offset 0x1621 |
| [51620093242](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51620093242) | [#326](https://github.com/ZemichaelX/kaleodock-app/pull/326) e1823b6f | **60 of 60** | **Worked 2 of 2,** exit code 0 |

So yes: the old installer crashes and the mended one doesn't. The first run is red, as it should be. If that one run is typical, about 1 in 60 buyers of the present installer would see nothing happen.

**Bugs**

| Bug | Commit | Verdict | Proof |
| --- | --- | --- | --- |
| KD-276 | landing cd6a8a6d | **PASSED** | "Has its links in one colour" now reads the text's colour. It is green with all of group 9 together |
| KD-282 | #333 eecbad08 | **Right by the code, not judged on Windows** | The end and the 30-day check ask every minute whether an app has the whole screen, for four hours at most. A key typed meanwhile cancels the wait. 71 license tests pass here. The License job has a case for it that hasn't run |
| KD-285 | #329 ab518892, in the landing | **Right by the code, not judged on Windows** | The drag is told to the hide rule as the pointer is, on all four edges. 42 core tests pass. The new Windows check says NOT JUDGED where the dock didn't hide |
| KD-287 | #328 6ac361ba, and landing cd6a8a6d | **PASSED** | Real clicks, 3 of 3 on both: the click only closes the menu, the next one opens the app. Esc, letting go elsewhere and a right-click on another app behave too |
| KD-288 | #333 | **PASSED, pages and rules** | "7 days left" at the start, then "ends tomorrow at 10:42" and "ends today at 18:40". All 168 hours are counted in a test. The extra line comes only when the clock had jumped. The toast itself needs Windows |
| KD-289 | #333 | **PASSED** | Dock on: "Kaleo Dock is active on this PC." and Done. Dock off: Start Kaleo Dock. "Your key stays here" is gone |
| KD-290 | #329 | **PASSED** | The document says files and folders only |
| KD-274, KD-281 | in the landing | **Still not judged on Windows** | Run [51625089853](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51625089853) was still going when I wrote this |
| KD-283, 284, 286, 291, 292 | none | **NOT YET** | Nothing pushed. KD-277 comes after the landing |

**The landing as one app**
- **Green here:** types, the build, 3,930 page tests, 1,153 core tests, 113 of the taskbar guard, and the check of 3,370 widget faces for contrast, layout and Windows' high contrast. Lint was green one step earlier, at 8ab3f447. I looked at eight Settings pages in light and dark, and read the license window in 15 states.
- **#333 merges into it without a conflict.**
- **It leaves out ten open PRs with app fixes:** [#242](https://github.com/ZemichaelX/kaleodock-app/pull/242), [#255](https://github.com/ZemichaelX/kaleodock-app/pull/255), [#263](https://github.com/ZemichaelX/kaleodock-app/pull/263), [#267](https://github.com/ZemichaelX/kaleodock-app/pull/267), [#271](https://github.com/ZemichaelX/kaleodock-app/pull/271), [#272](https://github.com/ZemichaelX/kaleodock-app/pull/272), [#278](https://github.com/ZemichaelX/kaleodock-app/pull/278), [#280](https://github.com/ZemichaelX/kaleodock-app/pull/280), [#283](https://github.com/ZemichaelX/kaleodock-app/pull/283) and [#296](https://github.com/ZemichaelX/kaleodock-app/pull/296). #280 mends the week number and "Time until" around New Year, a week from now. See question 1.

## BUGS, WORST FIRST

**KD-293 | S3 | site | The menu runs off a low screen and can't be scrolled**
- **Steps:** Open the home page on a phone held sideways, or on a 1366x768 laptop with the browser at 200 %. Open the menu.
- **Expected (source: the site's `CLAUDE.md`, "fix anything clipped, crowded or misaligned"; `TopNav.tsx`, "Buy lives in the menu sheet"):** Every entry can be reached.
- **Actual:** At 667x375 and 683x384 the list ends after Docs. Buy, Changelog and Roadmap lie below the screen. At 844x390 Changelog and Roadmap are cut. Scrolling moves the page behind it, or nothing.
- **With the keyboard:** Tab does reach the hidden entries, so the focus is somewhere you can't see. After the last one it goes on to the page behind the open menu.
- **Proof:** Real Chromium, 3 sizes, 2 of 2 each. Buy sits at 374 px on a screen of 375. A real browser's own bars leave even less. `docs/tester/2h/01-menu-sideways.png`.
- **Cause (known):** `.menu-sheet` has no highest size and no scrolling of its own, and the bar it hangs on stays put.
- **Test that would have caught it:** Open the menu at 667x375 and scroll to the last entry.

**KD-294 | S3 | site, `claude/light-set-crops` | On the four dark wallpapers small texts are hard to read**
- **Steps:** Put the new crops on the site and switch through the Scenes.
- **Expected (source: the contrast check the site runs on every PR, 4.5:1 for small text; the branch's own list says 0 under 4.5):** No text under 4.5:1.
- **Actual:** 31 texts across five sizes. Focus, Chill and Create are clean at every size.

| Width | Game | Stream | Night | Code |
| --- | --- | --- | --- | --- |
| 390 | "New York" 3.07, "Frost" 3.28 | "7 days, every feature" 4.38, "New York" 4.4 | clean | "Frost" 3.82, "7 days" 4.42 |
| 1366 | "Focus" 3.91, "14-day refund" 4.21, one more; the arrow in the dock 2.82 (needs 3) | clean | "Sunrise" 3.51, one more | "Sat" 3.87 |
| 1440 | "Focus" 4.19, "14-day refund" 4.2, one more | clean | "Saturday 5 December" 2.24, "Solid" 4.05 | clean |
| 1920 | "Focus" 2.98, three more | clean | "Glass" 2.88, one more | clean |
| 2560 | "14-day refund" 3.12, four more | clean | clean | "Pull requests" 4.4, one more |

- **Proof:** The site's own check, Scenes at rest, light system theme, after launch. 1440 run twice with the same result. The same check is green in CI on #45 with the old pictures. `docs/tester/2h/02-text-1440.png` and `03-text-390.png`.
- **What is mine in it:** The branch has only the pictures. I ran the tone and brightness scripts it still lists as to do, and filled in the colours. At 390 the result is the same without my part.
- **Cause (known):** Thin bright lines pass right under small words. The branch's list has 74 texts for Game at 1366, none under 5.34, so it probably measured without the glass (a guess).
- **Test that would have caught it:** The check that exists, before the pictures go in.

**KD-295 | S3 | site, `claude/light-set-crops` | In Stream the timer's ring can't be seen, because its card turns white**
- **Steps:** The same, with the brightness script run. Press Alt+3.
- **Expected (source: the site's `docs/tone.md`, "4.5:1 for text, 3:1 for display text and icons"):** The ring shows how much time is left.
- **Actual:** The Focus card is pale with dark text at 1366, 1440 and 2560. At 1920 the weather card is too. The lime ring on it has 1.05:1 at 1440 and 1.3:1 at 1920, so it all but disappears.
- **Proof:** 4 of 4 wide sizes. On the branch as pushed, with the old brightness numbers, they stay dark. `docs/tester/2h/04-stream-cards.png`.
- **Cause (known):** The site picks each card's look by how bright the picture is under it, which is its own rule. The bright bend of the green light lies right there, and the lime was made for dark cards. One white card between dark ones also looks like a mistake, but that part is taste.
- **Test that would have caught it:** The contrast check also measures the ring.

**KD-296 | S3 | app and site | The secret calendar link stays after an uninstall, and both say accounts are disconnected**
- **Steps:** Paste a calendar link in Next event. Uninstall, and leave "Also remove my settings" empty.
- **Expected (source: `docs/decisions.md`, "its page says what stays"; the app's own note on that link, "whoever has it can read the calendar"):** It goes with the other accounts, or the uninstaller says that it stays.
- **Actual:** `calendar.json` stays in plain text. The uninstaller says "Accounts you connected in widgets are disconnected", the guide says "either way", and neither names the calendar. Whoever gives the PC away believes it is gone.
- **Also not named:** the apps you used in the last 15 days (`usage.json`) and the last songs (`played.json`), if those widgets were out.
- **Proof:** Code: `src-tauri/nsis/hooks.nsh`, and the table in `docs/architecture.md`, which lists the link as kept on purpose. So this is about the words, or about that choice (question 2). Not run on Windows.
- **Test that would have caught it:** After a plain uninstall, list what is left and hold it against the uninstaller's text.

**KD-297 | S4 | app | With a screen reader, a search without results is silent**
- **Steps:** Open Start search and type a word that finds nothing.
- **Expected (source: `docs/dock-behaviour.md`, Narrator reads what search shows; the window switcher in the same app announces "No windows match"):** "No results for …" is read out.
- **Actual:** Nothing on the page asks to be read. Enter does nothing either, so a typo sounds like a search that hangs.
- **Proof:** 4 of 4 with two words, from the browser's accessibility tree, and the same in the landing. `docs/tester/2h/05-search-none.png`.
- **Cause (known):** `NoResults` in `Search.tsx` lacks the `role="status"` that `Switcher.tsx` has.
- **Test that would have caught it:** Type a word without results and look for a status that holds it.

**Held back, no number**
1. **Play sound on, in the Control Center:** the outputs are announced as a choice of one, but the arrow keys do nothing there. Tab and Enter work.
2. **The trial ended:** the window opens with the keyboard on nothing. Whether Narrator then reads "Your 7 days are up" can only be heard on Windows.
3. **#333, the 30-day check while a game holds it back:** open the license window then, and it says "The dock starts by itself when it's done", though the dock still runs.
4. **"To remove all of it, tick Also remove my settings":** a wallpaper you picked for the desktop stays in Pictures\Kaleo Dock. That is on purpose, and only the wallpaper guide says so.
5. **Damaged files are set aside and never deleted.** Each is a few KB, and it takes a crash or a bad disk to make one.

## PART B: THE NEW WALLPAPERS

| Scene | Picture | Crop, 390 to 2560 | Behind the headline and the cards |
| --- | --- | --- | --- |
| Focus | Raked light | Good | Calm. The best of the seven |
| Game | Light turn | Good | The headline stands on black. The light runs under the refund line and the cards (KD-294) |
| Stream | Crosscurrent | Good | The headline is fine. The bright bend is under the cards (KD-295) |
| Chill | Apricot sheets | Good | Fine |
| Night | Long trails | Good | Gold lines cross the headline. It reads, but it is the busiest. Small texts fail (KD-294) |
| Code | Weave | Good. On a phone the brightest band lies under "7 days, every feature, no card" | Fine on wide screens |
| Create | Open fan | Good | Fine |

No crop cuts anything off or shows an edge. Headlines pass everywhere.

## PART C: WHAT A MONTH LEAVES BEHIND
From the code, not from a PC that ran for a month.

| What | Limit | After an uninstall |
| --- | --- | --- |
| Log files | 4 MB, 256 KB and 1 MB | Gone |
| Settings, widgets, Scenes, pins | A few KB. What a removed widget held goes with it | Stay, and it says so |
| Clipboard history | 50 texts, in memory only, never on the disk | Nothing to leave |
| File shelf | 100 links, never the files themselves | Stays, as part of the widgets |
| Screen time and last songs | 15 days, 8 songs. Deleted with the widget | Stay, not named (KD-296) |
| Calendar link | One | Stays, not named (KD-296) |
| Web view profile | None set by us. Its cache has Chromium's own limit (not measured) | Gone, but for what the widgets hold |
| Downloaded wallpapers | None. They stay until the uninstall. Today there are none to download | Gone, fetched again when needed |
| Update files | Tidied after each update | Gone |
| License key | One | Stays, and it says so |
| Connected accounts | One each | Gone |

**Nothing I found grows without a limit in normal use.** With the box ticked the whole folder goes. The site's guide matches the uninstaller but for KD-296 and held back 4.

## PART D: KEYBOARD AND NARRATOR
Names, order and focus from real pages and the browser's accessibility tree. I can't hear Narrator.

| Place | Result |
| --- | --- |
| Dock | 28 stops in the order you see them, each with a full name ("Mail, 1 window"). It stops at the end, as the guide says |
| Start search | Arrows, Enter, the menu key and Tab to the actions work. Rows and sums are read out. No results are not (KD-297) |
| Control Center | 14 stops, all named with their state. Held back 1 |
| Notifications, calendar, hidden icons, language | The first control has the focus on opening. Everything is named |
| Settings | Eight pages walked in the landing: every control has a name, and its sentence where it needs one. Scenes and Wallpapers didn't load with my stand-in for the core |
| License window | Every state can be walked. Errors are read out, and success puts the focus on the button. That comes with [#279](https://github.com/ZemichaelX/kaleodock-app/pull/279), which is in the landing |
| Site, to the checkout | Skip link, Buy as the 9th stop, all named. If the checkout doesn't load, that is read out and the focus stays on Buy. The menu is KD-293 |

## SUGGESTIONS
1. **Arrow keys in the tray after Win+B,** as on Windows' own taskbar. Today only Tab moves on, and the guide says so.
2. **For the wallpapers:** move the pictures of Game and Night so that the lines run below the cards, before touching the site's text colours.
3. **One line in the uninstaller:** "Your calendar link stays too."

## QUESTIONS FOR THE ORCHESTRATOR
1. Should #280 (New Year) and the nine other app PRs wait for the next group? For #280 I'd say no.
2. KD-296: should the calendar link go at an uninstall like the other accounts, or stay and be named? I'd let it go.
3. Who finishes the light set: new positions for the pictures, or stronger shading on the site?

## WHAT I COULDN'T TEST
- **Real Windows, a real Narrator, a real screen magnifier.** The landing's Windows run was still going.
- **Paddle's checkout itself.** Its host can't be reached from here, and I never buy anything.
- **A PC after a month.** A Windows test for it: run the dock for an hour with 21 widgets, and print the size of every folder in `%LOCALAPPDATA%\KaleoDock` at the start and the end. Then uninstall both ways and list what is left. Please don't start it before the landing is through.
- **The wallpapers in a dark system theme, with Prism, Frost and Solid, and on a real graphics chip.**
- **What the Lead or the lanes pushed after 16:35 UTC,** and #46's newest commits (074a91c0), which I haven't read.

## ADDED AT 17:05 UTC: LANE 5'S OTHER TWO PRs
These rows replace "NOT YET" for KD-283, 284 and 292 in part A. No new bugs.

| Bug | Commit | Verdict | Proof |
| --- | --- | --- | --- |
| KD-283 | [#334](https://github.com/ZemichaelX/kaleodock-app/pull/334) 620fa03b | **Right by the code, not judged on Windows** | An update asks for room and free files before the dock closes. The copying is a silent second run, so a failure is exit code 2 and no box. 30 update tests and 40 Settings tests pass here |
| KD-284 | #334 | **Right by the code, not judged on Windows** | By hand the same check says how many MB are missing, or which file is held, and the page stays. If a copy fails, the old files go back and the dock starts again |
| KD-292 | [#335](https://github.com/ZemichaelX/kaleodock-app/pull/335) f599f0d9 | **Right by the code, not judged on Windows** | The toast waits until no app has had the whole screen for 4 seconds, and is saved as said only once it shows. Go back and Not for games do what they say. 69 Scene tests pass here |

**For the Lead: #334 merges into the landing without a conflict, but then the type check fails.** `SettingsWindow.test.tsx` has two update views without the new `refusal: null` (they come with #279). I merged #333, #334 and #335 onto cd6a8a6d to see it. Apart from that, 148 page tests and 173 core tests of these parts pass together.

**Two decisions of lane 5 beyond the ruling on KD-292.** Both look sensible to me:
- If the game is already closed, the toast says "Game was on while you played", with Not for games alone.
- The first Scene brought by an app or a time says why once too, with Go back and Not by itself.

**Suggestion:** these toasts carry the license key's icon. The Scene's own would fit better.

REPORT READY - ROUND 2H
