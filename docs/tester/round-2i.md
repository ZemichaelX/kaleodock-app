**ROUND 2I.** 1 new bug (KD-302): S1 0, S2 0, S3 1, S4 0. Next free number: KD-303. Tested: site [#47](https://github.com/ZemichaelX/kaleodock-site/pull/47) b230a88f, KD-293 at e75a8a7a (now [#48](https://github.com/ZemichaelX/kaleodock-site/pull/48)), [#329](https://github.com/ZemichaelX/kaleodock-app/pull/329) 5eb728b9, [#280](https://github.com/ZemichaelX/kaleodock-app/pull/280) 0ff8753c merged onto `next`, [#333](https://github.com/ZemichaelX/kaleodock-app/pull/333) a609511c with [#334](https://github.com/ZemichaelX/kaleodock-app/pull/334) 620fa03b and [#335](https://github.com/ZemichaelX/kaleodock-app/pull/335) f599f0d9, and `next` a7cda47b as one app.

- **`next` holds together as one app on my machine.** Its Windows run was still going when I finished, so nothing here is proven on Windows.
- **The site's menu (KD-293) PASSED** in Chromium, Firefox and WebKit, with three gaps named below.
- **New Year is right** in every widget I read, from 28 December to 4 January, with the week starting on Monday and on Sunday. #280 should land before the 28th, but two of its tests need a small change first (part 4).
- **KD-302:** a file that only brushes the dock can still bring a window to the front a moment later. It belongs with KD-300, which lane 4 is changing now.
- **#47 went live during this round,** and it promises a few things that `next` doesn't do yet. They are listed in part 1.

## PART 1: SITE #47
`main` (eaedd7c5) has exactly the files I tested.

**Layout:** /download, and /thanks in five states (no purchase, ready, waiting, refunded, unknown), at 1366x768, 1440x900, 1920x1080 and 390 wide. No sideways scroll, nothing cut, no cards on top of each other, no page errors. The weakest text on /thanks is about 4.6:1, above the 4.5:1 it needs.

**Sentences:** I read all the pages before launch. I compared the texts #47 changes, the install, license and File shelf guides, Privacy, Terms and Refunds with `docs/decisions.md` and the app. I didn't look up every other sentence again.

| The site says | In the app |
| --- | --- |
| A reminder with 2 days left, one on the last day, and the hour on the last day | Not on `next` yet. True with #333 |
| "Or Done if the dock is already running" (installing) | Not on `next` yet. True with #333 |
| Drop files on the File shelf | Not on `next`: #329 was taken out. True for the dock's tile once it is back in. The desktop widget needs the rest of KD-298 |
| Terms: when the trial ends "your Windows taskbar comes straight back" | True today. With #333 it waits while an app has the whole screen, so the Terms need a few more words then |
| Anti-cheat: nothing is put into the game, no driver, only the keyboard shortcuts and a small patch of the screen's colour | True by the code, except for one thing it leaves out (question 2) |

## PART 2: THE MENU

| Bug | Commit | Verdict | Proof |
| --- | --- | --- | --- |
| KD-293 | e75a8a7a (#48) | **PASSED** | All five sizes, before and after launch. The sheet ends 12 px above the screen's edge and scrolls to the last entry, and the page behind stays still. Tab goes round, Escape closes and gives the focus back |

| Browser | Touch | Wheel | Keyboard |
| --- | --- | --- | --- |
| Chromium | Right, 5 sizes | Right, 5 sizes | Right, 5 sizes, both ways |
| Firefox 162 | **Not judged** | Right at 667x375, 683x384, 844x390 | Right at 5 sizes before launch and 4 after (320 not reached) |
| WebKit 2.52 on Linux | **Not judged** | Right at 667x375, 683x384, 844x390 | Tab and Escape right at the same three sizes. **Shift+Tab not judged** |

My touch tool doesn't scroll in Firefox or WebKit, WebKit on Linux reports Shift+Tab as another key, and its window can't be narrower than 447 px. So 390 and 320 are not judged in WebKit. A real iPhone would settle all of it.

Pictures: `docs/tester/2i/02-menu-667-after-launch.png`, `docs/tester/2i/03-menu-firefox-667.png`.

## PART 3: DRAGGING A FILE OVER THE DOCK (#329)

| Case | By the code |
| --- | --- |
| A folder | Fine. The shelf keeps a link and calls it "Folder" |
| Many files | The shelf holds 100. See suggestion 2 |
| A network drive | Parking is fine. How long the list takes when the network is gone is on the owner's list |
| A program run as administrator | The code can't say. On the owner's list |
| Cancelled with Escape | Works, except KD-302 |
| Two screens | Fine. The dock is on the main screen only, and screens to the left or above are counted right |
| The dock hidden | Fine. On Windows it came out in 119 to 152 ms on all four edges ([run 51698611372](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51698611372): 52 passed, 0 unjudged) |

Also fine: the file is never moved, no path is written to the log, and long and foreign file names work.

**For the Lead:** the plain merge of 5eb728b9 loses most of #329 without a word, because `next` holds its take-out (60c7d83a). You and lane 4 already found this. I checked the same way round it, undoing the take-out first: nothing is missing, 0 type errors, and the 43 page tests of this part pass.

**For the owner's list, one line each:**
1. Put a few files from a network drive on the shelf, unplug the network, open the shelf: how long until the rows show?
2. Drag a file from a program run as administrator onto the dock: is it taken?
3. Rest a file on the icon of an app run as administrator, then drop it in its window.
4. Drag a file out of a 7-Zip or WinRAR window onto the shelf: does it say "Moved or deleted" later?
5. Press Escape while the file is over an icon, over a preview, and over a dock that had been hidden.
6. A second screen with another scale to the left of the main one: drag a file from there onto an icon.
7. Hide and show the dock, then leave the PC alone for an hour: does the dock still take a file each time?

## PART 4: NEW YEAR (#280 on `next`)

| What | Monday first (UK) | Sunday first (US) |
| --- | --- | --- |
| Week number | 53 until 3 Jan, 1 from 4 Jan | 1 from 27 Dec, 2 from 3 Jan |
| "Time until" New Year | Counts to 1 Jan, then to 1 Jan 2028 from midnight on | The same |
| Date, month, the week's list and today's list | Right on every day | Right on every day |
| Holidays | Boxing Day (observed) on 28 Dec, New Year's Day, then Good Friday | New Year's Day, then Martin Luther King Jr. Day on 18 Jan |

- **ISO week numbers** against my own count for 40 years, 2020 to 2059: 0 wrong.
- **The page that stays open past midnight, or sleeps through it,** shows the same as a fresh one: 107 widgets in 3 sizes, both countries. What differs is only sample data that starts when the page opens.
- **Alarms** ring on the right days over New Year, also one set at 23:30 on the 31st for 00:15.
- **Calendar links:** weekly, every second week, monthly, yearly and "until 31 December" events land on the right days, as do an event past midnight and one of several days.
- **The clock's calendar** is right for weeks that start on Saturday, Sunday and Monday.
- **Merging, for the Lead: two of #280's own tests go red on `next`.** `WeekNumber.test.tsx` expects "Week 53" as the big number, but `next` now writes "Week" in the header and 53 below it. The widget is right, the test is old. With the 15 values changed in my copy it passes. The other 3,927 page tests and 73 core tests of this part pass on the merge. The only conflict is the generated `texts.rs`.

The stand up and break reminders I only read in the code: they count minutes, not dates.

Picture: `docs/tester/2i/04-new-year-uk.png`.

## PART 5: #333, #334 AND #335 TOGETHER
No conflicts. The type check has only the two errors you know (`refusal` missing), and they are mended in the group 10 wave. With that line in my copy: 0 type errors, 3,934 page tests and 1,153 core tests pass.

**What a buyer reads**

| Moment | Words | Verdict |
| --- | --- | --- |
| Last day | "ends today at 18:40", "ends tomorrow at 10:42 AM" | Good |
| The trial has ended | "Your 7 days are up. Your Windows taskbar is already back. Buy a license, or enter the key you have, and the dock returns just as you left it." | Good |
| It ended during a game | "Your Windows taskbar comes back once no app has the whole screen." | Good |
| The 30-day check waits for a game | "The dock starts by itself when it's done", while the dock is still there | Known. Lane 5 is changing it |
| An update without room | "There isn't enough room on the disk for the update. It needs 120 MB more." (the number is an example) | Good |
| An update with a file held | "Another program is using Kaleo Dock's files, maybe a virus scanner. Try again in a moment." | Good |
| Game comes by itself | "Game turned on by itself. It does that with a full-screen game. Alt+0 goes back to your desktop." | Good. The Scene's own icon is on its way (lane 5) |
| The game is already closed | "Game was on while you played. It turns on by itself with a full-screen game." | Good |

I read the license window in 21 states. The update and Scene words I read in the code and its tests, not on a real toast.

## PART 6: `next` a7cda47b AS ONE APP

| Check | Result |
| --- | --- |
| Types, lint, build | Clean |
| Page tests | 3,925 passed |
| Core tests | 1,146 passed, 3 left out by design |
| Taskbar guard | 113 passed |
| 3,368 widget faces: contrast, layout, Windows' high contrast, same look everywhere | 0 faults |
| Settings, nine pages, light and dark | Nothing cut, no errors. Wallpapers didn't load with my stand-in for the core |
| Installer for license testing, on Windows | Built |
| All other Windows jobs ([run 51727127596](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51727127596)) | **Not judged.** The build was still going at 05:14 UTC |

Since the landing I tested in 2H, the pages have changed only by #329 being taken out. The rest is in the core and the Windows checks.

## BUGS, WORST FIRST

**KD-302 | S3 | #329, `lane-4/drag-over-icon` | A file that has already left the dock can still bring a window to the front**
- **Steps:** Drag a file quickly across an app's icon in the dock and out again, or press Escape just as it touches the icon.
- **Expected (source: `docs/dock-behaviour.md` in the branch, "Leaving the dock cancels it."):** Nothing happens.
- **Actual:** About 600 ms later the app's window comes to the front, in the middle of what you are doing.
- **Proof:** The branch's own code in a small program, 2 of 2 runs. If the page's answer comes before the file leaves: nothing. If it comes after: "window notepad-1 brought to the front". The code is the same in f5eb7755, the merge meant for the wave, and in `lane-4/kd-298-holds`.
- **Not known:** how often it happens on a real PC. The file must leave within the moment the page needs to answer. I haven't seen it on Windows.
- **Cause (known):** `left_dock` in `src-tauri/src/drag_hold.rs` ends the wait but leaves `dragging` on unless the file was dropped. A late `on_icon` then starts a new wait, and nothing stops it, because the page sends nothing when a file leaves. `due()` doesn't ask whether the file is still over the dock.
- **Test that would have caught it:** `on_icon` after `left_dock(false)` starts no wait. The Windows case "quick pass" rests 250 ms on the icon, too long to see this.

## HELD BACK, NO NUMBER
- From 2 January "Time until" says "New year, 1 Jan 00:00" without the year, at 363 days. The rule in the code shows the year only from 364 days on.

## SUGGESTIONS
1. **/thanks at 1366x768:** the license key now starts at the very edge of the screen, because the new "If your browser holds the file" card stands above it. Someone who has just paid looks for the key first. Put the key above that card (`docs/tester/2i/01-thanks-key-below-fold.png`; the red line is the bottom of the screen).
2. **File shelf:** past 100 files the oldest links go without a word. One line when it happens would help.

## QUESTIONS FOR THE ORCHESTRATOR
1. Can KD-302 go into lane 4's KD-300 branch? It is the same file, and #329 is about to land with it.
2. The anti-cheat answer names the keyboard and a small patch of the screen, and says some anti-cheat "looks at exactly those two things". While window previews are open, the dock also listens for the mouse wheel (`crates/core/src/win/wheel.rs`). Should the answer name it?
3. The site is live with sentences that need #333 and #329. No one can download yet, so I'd leave them, as long as both land before launch. Is that right?

## WHAT I COULDN'T TEST
- **Real Windows.** The app parts are judged by code, page tests and logs.
- **Finger scrolling in Firefox and Safari, and Safari at 390 and 320.**
- **A real purchase, a real toast, a real update that can't go on.**
- **How often KD-302 happens.** A Windows test for it: flick a file across an icon in one or two steps, 20 times, and count how often the window comes forward. Please don't start it before the run on `next` is through.
- **Whatever was pushed after 05:14 UTC,** and the group 10 wave (0a932438).

REPORT READY - ROUND 2I
