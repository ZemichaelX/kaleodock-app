**ROUND 2E.** 7 new bugs (KD-267 to KD-273): S1 0, S2 1, S3 3, S4 3. Held back: 3 small ones, named in the table of Part A. No new S1; KD-211 (S1) still has its two broken cases. Tested: site [#46](https://github.com/ZemichaelX/kaleodock-site/pull/46) 2d240ef1 (its new head c2dd3623 changes two guide lines, read), site [#45](https://github.com/ZemichaelX/kaleodock-site/pull/45) af78033e, app `next` a7edc704, and the app fixes named in Part C.

- **#46 is good:** 15 of its 16 bugs passed. KD-209 has one gap left.
- **The two launch lists don't fit together** (KD-267). The app's list sends the owner to the wrong steps of the site's list.
- **#45 is good on its present head.** The new head you announced hadn't come by 14:02 UTC, so "old records keep their wallpaper" and "the shade from the first frame" are not tested.
- **What buyers will miss first:** dragging a file onto an app's icon, a dock on the second screen, badges, and events in the clock's calendar.
- **PASSED in the app:** KD-227, 235 to 237, 239 to 242, 246 to 251, 256 to 258, 260 and 262. All on the app's pages, none seen on Windows.
- **Correction taken:** in Full screen, the lines where Windows finds the dock on top of the game are the half that must fail. My row in 2D called them real, and that was wrong. In the clean half only the Island's four cases failed.

## FOUND FOR THE OWNER'S BUILD

**No result yet.** [Run 51596017160](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51596017160) on `next` a7edc704 started at 14:01 UTC, after more than an hour of waiting. At 14:02 it was still building, and no Windows job had begun. [#306](https://github.com/ZemichaelX/kaleodock-app/pull/306)'s own long run was cancelled before Full screen was judged. So **no Windows run has judged the Island's fix for KD-211**.

What I could check without Windows: all 3,690 page tests of a7edc704 pass here.

## New bugs, worst first

**KD-267 | S2 | app and site | The app's launch list points to the wrong steps of the site's list**
- **Steps:** Follow `docs/launch-day-app.md` ([#254](https://github.com/ZemichaelX/kaleodock-app/pull/254), 6068d625) next to `docs/launch-day.md` (site #46).
- **Expected (source: both files say to go from top to bottom):** The step numbers match.
- **Actual:** #46 renumbered its steps and #254 still uses the old numbers.

| App's list | Says | In #46 that step is now | It should say |
| --- | --- | --- | --- |
| Step F, and row 4 of its table | Wallpaper pack is the site's step 1 | Plans | 9 |
| Step J, and row 6 | Publishing is the site's step 2 | Paddle's approval | 10 |
| The end | "step 3, 5, 6, what is left of 7, then launch day, 8 to 10" | 8 redeploy, 9 pack, 10 installer | Launch day is 11 to 14 |

  At the end the owner is never sent to LAUNCH_AT (11), the launch PR (12), the check (13) or the test purchase (14). The two lists also ask for different Node versions, 18 and 20.6.
- **Proof:** Both files read at these commits, checked again at #254's newest head.
- **Cause (known):** #46 was reordered after #254 was written.
- **Test that would have caught it:** Name steps by their title, not by number.

**KD-268 | S3 | site | A launch moment in the past is accepted**
- **Steps:** Set LAUNCH_AT to `2026-01-12T15:00:00Z` (last year's number, easy to type in January) and look at the price on 12 January 2027.
- **Expected (source: launch-day.md, $6.99 for the first 14 days; other wrong forms are refused):** It is refused.
- **Actual:** It is taken, and the site shows $9.99 from the first second. The same with `2026-12-12T15:00:00Z`. 2 of 2 values. Step 13 of the list would show it, but only after launch.
- **Proof:** Run of the real price function at a set time.
- **Cause (known):** `src/lib/pricing.ts` only refuses a moment more than 60 days ahead.
- **Test that would have caught it:** One case with last year's date in `launch-at.mjs`.

**KD-269 | S3 | site | With larger text on a phone, the menu button leaves the screen**
- **Steps:** 390 px wide phone, browser text at 150 or 200 %. Open any guide, Widgets, Changelog or Refund policy.
- **Expected (source: #45's own point, "200% text on phones", KD-191):** The menu can be reached.
- **Actual:** At 150 % the button stands at 344 to 404 px of 390, half off the screen. At 200 % it is at 368 to 448, nearly all gone, and the page can't be scrolled to it. 12 of 12 pages, 2 runs each. The home page is fine. At 320 px the button stays and the launch email button goes. It is in `main` too.
- **Proof:** `docs/tester/2e/01-menu-off-screen.png`
- **Cause (known):** The bar's sizes grow with the text, and the bar can't wrap or shrink (`TopNav.tsx:141`).
- **Test that would have caught it:** #45's check looks at sideways scrolling and the tabs. It should also ask whether every button lies inside the screen.

**KD-270 | S3 | site | Steps in the owner's lists that somebody who isn't a programmer can't finish**
- **Steps:** Read launch-day.md and support.md as the owner.
- **Expected (source: your order for this round):** Each step says where to click and where to keep things.
- **Actual:**

| Place | What is missing |
| --- | --- |
| Steps 3, 4 and 7 | No place is named to keep the key pair and Paddle's webhook secret until step 7. "Your support file's notes" is never explained. The app's list says a password manager |
| Step 4 | Needs Node. How to install it is only in support.md |
| Step 4 and support.md | "In the repo folder" never says how the repo gets onto the PC |
| support.md | Notepad saves `kd-support.env` as `kd-support.env.txt` unless "All files" is picked |
| Step 6 | "Sender domain verified" without how |
| Step 9 | Doesn't say where the pack's files are |
| Step 11 | The example is in UTC. For the owner, 18:00 in Nairobi is `2027-01-12T18:00:00+03:00` |
| Step 12 | "Merge the launch PR", but nobody is named to make it |
| Paddle's website approval and default payment link | Named without a path (the rest of KD-209) |
| "Previews until #40 is merged" | Long done, and it stands before the owner's own list |

- **Proof:** Read at c2dd3623.
- **Cause (known):** Written by and for somebody who has the repo open.
- **Test that would have caught it:** Somebody without the repo reads it aloud and says what they would click.

**KD-271 | S4 | app #314, not landed | "Until" is an hour off on the two nights the clocks change**
- **Steps:** Quiet hours until 07:00, clock set to Berlin, 23:00 on 27 March 2027. The same on 30 October 2027.
- **Expected (source: #314, the Island says when Do not disturb ends):** "Until 07:00".
- **Actual:** "Until 08:00" in March, "Until 06:00" in October. 2 of 2 nights. It puts itself right once the clocks have changed.
- **Proof:** The real `hours_end` run in Rust.
- **Cause (known):** Minutes of a normal day are added to the time now.
- **Test that would have caught it:** One case on such a night.

**KD-272 | S4 | site | The support tool says a partial refund will stop the key**
- **Steps:** Make a partial refund that still waits for Paddle, then ask the tool about the sale.
- **Expected (source: support.md, a license ends "for a full refund or a chargeback"):** It says that the key keeps working.
- **Actual:** "Not changed yet: the refund is made, waiting for Paddle's approval. Once Paddle approves it, the key stops working by itself". 3 of 3 runs.
- **Proof:** Run on my own database with made-up sales.
- **Cause (known):** `licenseSupport.ts` doesn't look at the refund's kind while it waits.
- **Test that would have caught it:** One waiting partial refund in the tool's own test.

**KD-273 | S4 | site | A promised free update isn't on the Roadmap**
- **Steps:** Read the question about more than one monitor on the home page, then open Roadmap.
- **Expected (source: that answer, "Docks on every screen come in a free update."):** It is listed.
- **Actual:** It is under none of the three headings. This is the first thing people with two screens will look for.
- **Proof:** `Sections.tsx:138` against `src/content/roadmap.ts`.
- **Cause (known):** Never added.
- **Test that would have caught it:** None sensible.

## PART A: the site's two PRs

### #46, support tool and launch lists

Its own test on my database passed, `launch-at.mjs` passed 13 of 13, and my own run passed 3 of 3.

| Bug | Verdict | Proof |
| --- | --- | --- |
| KD-188 | PASSED | The guide asks for the right that `refund` needs, and a refusal by Paddle names what is missing |
| KD-189 | PASSED | A table says where each of the five values comes from |
| KD-190 | PASSED | The guide has the 7 free days first, then how to enter the key |
| KD-193 | PASSED | The day of the mail counts, a sale is found by whole key or last 4, `resend --to` works |
| KD-194 | PASSED | All six places changed |
| KD-195 | PASSED as a list | The key's end date and a warning by mail are in. Paddle's own page can't be reached from here |
| KD-196 | PASSED | Neon's paid plan and a spending alert are in step 1 |
| KD-197 | PASSED for the site's own list | See KD-267 for the app's |
| KD-198, 199, 204 | PASSED | With a wrong secret the tool stops before asking and mails nothing. `unsent` lists a sale at Paddle without a license |
| KD-203 | PASSED on paper | Windows may refuse to zip an empty folder: put any small file in it |
| KD-207 | PASSED | The test purchase ends with a refund and says when the key stops |
| KD-208 | PASSED | Vercel Pro is in the list, before the first sale |
| KD-209 | **STILL FAILING, one row** | Website approval and default payment link have no path |
| KD-266 | PASSED | The new lines are only true once [#314](https://github.com/ZemichaelX/kaleodock-app/pull/314) and [#308](https://github.com/ZemichaelX/kaleodock-app/pull/308) are in. Today's `next` still says "Until you turn it off" |

**The three small ones I hold back:**
- `find` by last 4 says "No license" when the secret is wrong, without a warning.
- A sale one second old is already listed as lost.
- `resend` without a new address offers the old one and sends to it, even when the reason says the address was wrong (2 of 2).

**Order of the site's list:** right from top to bottom. The way back after launch is right too: buyers still get their keys.

### #45, the hero (af78033e)

| Point | Verdict | Proof |
| --- | --- | --- |
| KD-191 | PASSED | 100 mixes of page, text size and width: no guide or legal page scrolls sideways. See KD-269 for the menu |
| Saved dock on another edge | PASSED | Left, right, top and bottom, at 1440 and 1920, normal, in a hidden tab and with scripts blocked: 24 runs. The headline is there from the first look and the dock never jumps |
| Painted wallpapers | PASSED | 34 wallpapers at 390, 1440 and 1920: no text under 4.5:1 at rest |
| The film | PASSED | Its own checks: 4 of 4 holding cases, painted pick and older build |
| Old records keep their wallpaper | **NOT YET** | On this head an old record still opens once on the default |
| Shade from the first frame | **NOT YET** | The new head hadn't come |

One small thing against its text: at 390 px with scripts blocked the dock never shows (2 of 2). The PR says it does. The headline is there.

## PART B: what a buyer would miss in the first week

"Place" is in the app's `next`. The last column is what people say in public.

### On the dock's icons

| What | Kaleo Dock | Place | What people say |
| --- | --- | --- | --- |
| Click, minimise, live previews, several windows | Has it | `src/preview/Previews.tsx` | Praised where it works |
| Middle click for a new copy | Has it | `src/dock/Apps.tsx:85` | |
| Jump lists with recent files and End task | Has it. You can't pin a file in the list | `crates/core/src/jumplist.rs` | [GroDock](https://windowscentral.com/software-apps/grodock-windows-11-taskbar-alternative-tested) has them at $4.99 |
| Win+1 to 0, Win+T, reorder, take over the taskbar's pins | Has it | `crates/core/src/taskband.rs` | |
| **Drag a file onto an app's icon** | **Hasn't it** | Only File shelf and Pinned files take a drop: `src-tauri/src/app.rs:756` | Its loss in Windows 11 made people angry ([thread](https://techcommunity.microsoft.com/t5/windows-11/taskbar-drag-and-drop-files/m-p/3171104)), its return was cheered ([PC Gamer](https://pcgamer.com/hell-yeah-drag-and-drop-into-taskbar-is-finally-in-windows-11)) |
| Badges and progress | Hasn't it, by your ruling | | Part of Seelen UI's modules ([GitHub](https://github.com/eythaann/Seelen-UI)) |
| Names beside icons, one button per window | Hasn't it | | The loudest wish for years ([thread](https://techcommunity.microsoft.com/discussions/windows11/windows-11-taskbar-labels/2818862)). Microsoft's own version was [disliked](https://tech.slashdot.org/story/23/09/26/2143211/windows-11s-new-never-combine-icons-feature-is-almost-unusable) |
| Pin an app from search | In part: start it first, then right-click | `src/search/results.ts:222` | |
| Play and skip under a preview | Hasn't it. The music widget does this | `src/preview/Previews.tsx` | |
| Folders that open as a stack | In part, by the Pinned files widget | `src/widgets/local/PinnedWidget.tsx` | Paid at [Winstep](https://winstep.net/comparisonfaq.asp) |
| Own icons, dividers | Hasn't it | | Usual in older docks |

### Screens, desktops, clock, search

| What | Kaleo Dock | Place | What people say |
| --- | --- | --- | --- |
| Dock on the second screen | Hasn't it. Windows' taskbar stays there | `crates/taskbar-guard/src/windows.rs:150` hides the main one only | Several docks cost extra at [Winstep](https://winstep.net/comparisonfaq.asp). MyDockFinder gets [complaints](https://store.steampowered.com/app/1787090/) about the wrong screen |
| Virtual desktops | In part: windows of another desktop are left out, as Windows does. No Task view button. Win+Tab works | `crates/core/src/win/apps/windows.rs:286` | |
| Dock at the side or top, three sizes, auto-hide | Has it | | Windows can move its taskbar again [since this autumn](https://betanews.com/article/microsoft-finally-makes-the-windows-11-taskbar-movable/), so this alone no longer sells |
| Clock with seconds, month, week number | Has it | `src/clock/ClockFlyout.tsx` | |
| Events in the clock's calendar | In part: only in the Next event widget | `src/clock/ClockFlyout.tsx`, its note says they join later | [Missed since Windows 11 came out](https://techcommunity.microsoft.com/t5/windows-insider-program/calendar-events-disappeared-from-taskbar-in-windows-11-insider/m-p/2585327). Microsoft [announced it](https://betanews.com/2025/11/20/microsoft-is-adding-a-much-needed-agenda-view-to-the-windows-11-taskbar-calendar/) |
| Search | In part: apps, windows, commands, sums. Files only in the Search widget. No Windows settings pages | `src/search/Search.tsx` | People want [local results first](https://windowsreport.com/microsoft-to-fix-windows-11-search-with-better-ranking-and-local-first-results/), which Kaleo does |
| Hidden icons, safely remove a USB stick | Has it | `crates/core/src/tray_pictures.rs` | |
| Volume for each app | Has it, in the Volume widget at L | `src/widgets/local/VolumeWidget.tsx` | |
| Right-click on Start for Windows' tools | In part: Win+X still works | `docs/dock-behaviour.md` | |
| Touch keyboard button | Hasn't it | | |

**What other docks are blamed for most is trust, not missing parts:** a dock that stays hidden after a game ([Seelen 1811](https://github.com/eythaann/Seelen-UI/issues/1811)), auto-hide that gets stuck ([1972](https://github.com/eythaann/Seelen-UI/issues/1972)), a dock cut off after start ([2104](https://github.com/eythaann/Seelen-UI/issues/2104)), clicks ignored because a recent file is on a network drive that is gone ([2121](https://github.com/eythaann/Seelen-UI/issues/2121)). KD-211 is of this kind.

### My opinion

**Must be in before launch (4):**
1. **KD-211's two cases.** A dock over a game costs more buyers than any missing part.
2. **Holding a file over an app's icon brings its window forward.** Then it can be dropped in the window. This is the smaller half of drag and drop, and people do it daily.
3. **"Pin to dock" in Start search.** That is where people look for an app they want to pin.
4. **Say plainly what isn't there.** Docks on every screen on the Roadmap (KD-273), and one line that apps' badges don't show on the dock. A refund costs more than an honest line.

**Soon after:**
1. A dock on every screen.
2. Dropping a file onto an icon to open it with that app.
3. Badges and progress.
4. The next events in the clock's calendar.
5. Windows settings pages in search.
6. A Task view button.
7. Names beside the icons.

**Not worth it:** own icons and dividers, play and skip under a preview, Windows' tools on Start's right-click, a touch keyboard button, folder stacks beyond Pinned files.

## PART C: rechecks

| Bug | Commit | Verdict | Proof |
| --- | --- | --- | --- |
| KD-211, small window in front of a game | `next` a7edc704 | **STILL FAILING** | By code: nothing changed in the dock's rule (`cover.rs`) |
| KD-211, game that fills the screen late | `next` a7edc704 | **STILL FAILING** | The same |
| KD-211, the Island after a game | `next` a7edc704 | **NOT YET** | The fix is in. No Windows run has judged it |
| KD-181, 182 | [#280](https://github.com/ZemichaelX/kaleodock-app/pull/280) 0ff8753c | PASSED | Week tests around New Year, 4 of 4 |
| KD-214 | [#299](https://github.com/ZemichaelX/kaleodock-app/pull/299) 67575458 | **NOT YET** | Needs the owner's laptop |
| KD-246 | #299 67575458 | PASSED on pages | The Island's cards stand out from the solid card in light and dark: `docs/tester/2e/02-island-solid.png` |
| KD-227, 235, 236, 237, 239 to 242, and KD-244's music card | [#312](https://github.com/ZemichaelX/kaleodock-app/pull/312) 2a217ff3, seen on [#313](https://github.com/ZemichaelX/kaleodock-app/pull/313) | PASSED | See below the table |
| KD-245 | #312 2a217ff3 | PASSED for the cards I looked at | Word of the day and Weather. **Its two lines in Settings are not checked** |
| KD-247 | #313 1491a072 | PASSED | "Now" says the real time, 4 of 4 times of day |
| KD-248 | #313 | PASSED | Working hours in blue, plain in light and dark |
| KD-249 | #313 | PASSED by its test | All three sizes say "Waiting" |
| KD-250, 256 | #313 | PASSED | Docker M and Week L have their title |
| KD-251 | #313 | PASSED | "9:00 PM", "7:00 AM", tabs fill the bar |
| KD-257, 258 | #313 | PASSED | Clipboard's rows are apart, Contrast S cuts no name |
| KD-260 | [#316](https://github.com/ZemichaelX/kaleodock-app/pull/316) 2325a91b | PASSED by code and tests | The rule that made the link black is gone, 241 of 241 tests |
| KD-262 | [#314](https://github.com/ZemichaelX/kaleodock-app/pull/314) afb607e3 | PASSED by code and tests | A meeting, quiet hours or the widget's time, the earliest one. See KD-271 |
| KD-252 to 255, 259 | [#307](https://github.com/ZemichaelX/kaleodock-app/pull/307) a1c77585 | As in 2D | Only the empty Alt+Tab frame moved to #299 |
| KD-177 | [#273](https://github.com/ZemichaelX/kaleodock-app/pull/273) a9198d61 | **NOT YET** | The Enter and Esc cases have not been judged |
| KD-261, 263, 264, 265 | | Open | No fix has come |

**How #312 was judged:** I measured 321 cards. Header icons are 16 px on 291 of 293 with a header. The titles sit at one height. No card's own words are cut. I looked at pictures of 24 widgets. The chip under a number is now 7 px below it, on `next` it touches (-1). Its own check also says 0 of 3,288 cards are laid out unlike the rest. KD-240 rests on its code and that check: I did not make a note fail to save. KD-244's "Choose folder" button was not checked.

**Also read, no bug found, not run on Windows:** [#308](https://github.com/ZemichaelX/kaleodock-app/pull/308) fbf52ad5 (time fields follow the PC's clock, 67 of 67 tests), [#310](https://github.com/ZemichaelX/kaleodock-app/pull/310), [#311](https://github.com/ZemichaelX/kaleodock-app/pull/311) 7443ef2b (merges with `next` again). [#309](https://github.com/ZemichaelX/kaleodock-app/pull/309) only changes a check, not judged.

## Suggestions
1. Timer at M says "Timer" twice, with two different icons (hourglass and stopwatch). One is enough.
2. In a time field on a 12-hour clock, "12:30" typed over 9:00 AM becomes 12:30 AM. Noon is the likelier wish.
3. `docs/decisions.md` line 11 and `docs/app-kickoff.md` line 23 still list badges and progress. A line "not in v1" stops the next builder from promising them.
4. Let the check of step 11 print the launch moment back in Nairobi time, so a wrong zone is seen at once.

## Questions for the orchestrator
1. Holding a file over an icon: may it be in before launch? I take it as yes, because Windows 11 does it and people do it daily.
2. Who makes the launch PR of step 12? I take it that the Site Builder does.
3. KD-267: which list changes? I take it that #254 follows #46.

## What I could not test and why
- **Real Windows:** none. The owner's run had only just started. Windows verdicts come from code only.
- **#45's new head:** it hadn't come.
- **[#315](https://github.com/ZemichaelX/kaleodock-app/pull/315):** it came at the very end and is a check that is red on purpose, so I left it out.
- **The seven new wallpapers:** they are in no repo yet.
- **Paddle, Vercel, Neon and Loops as the owner sees them:** no account, so I can't say that their menus are named as the lists say.
- **Other docks:** I read about them and ran none. Reddit can't be searched from here.
- **KD-215 to 220 and 224:** still not judged on Windows.

REPORT READY - ROUND 2E
