**ROUND 2D.** 6 new bugs (KD-261 to KD-266): S1 0, S2 1, S3 1, S4 4. Held back: 1 small one, under Suggestions. No new S1; KD-211 (S1) still has its two broken cases from 2B. Tested: app `next` 71dc5545; site `main` 14cff508; fixes [#305](https://github.com/ZemichaelX/kaleodock-app/pull/305) 31cbb29f, [#307](https://github.com/ZemichaelX/kaleodock-app/pull/307) 2f847cd7, [#308](https://github.com/ZemichaelX/kaleodock-app/pull/308) 4e76ee64, [#273](https://github.com/ZemichaelX/kaleodock-app/pull/273) a9198d61, [#306](https://github.com/ZemichaelX/kaleodock-app/pull/306) 80ac568e, [#267](https://github.com/ZemichaelX/kaleodock-app/pull/267) cf256960, [#278](https://github.com/ZemichaelX/kaleodock-app/pull/278) 9976ade9, [#283](https://github.com/ZemichaelX/kaleodock-app/pull/283) 0b67cb61, [#294](https://github.com/ZemichaelX/kaleodock-app/pull/294) 054f75b0. Last look at GitHub: 13:25 UTC, 24 December.

- **The owner's new build had not started,** so I read the older run of the same `next` instead.
- **Site against app:** one promise isn't kept in full (KD-261, file search). One more guide sentence is wrong today (KD-266), and one will be wrong when #308 lands.
- **Long use:** I found nothing that grows without end.
- **Glass styles:** all text is readable in Prism, Frost and Solid. Coloured marks are too faint in Create and Chill (KD-263).
- **PASSED:** KD-228, 232, 233, 234, 252, 253, 254, 259, and KD-255 for the Island only.
- **I saw nothing on a real Windows screen.** Pictures come from the app's own pages with sample data. Windows results come from the logs.

## FOUND FOR THE OWNER'S BUILD

**The new run on `next` with update on had not started at 13:25 UTC.** [#306](https://github.com/ZemichaelX/kaleodock-app/pull/306), the Island's fix, was still open and not in `next`.

What `next` is today, from the older [run 51580033475](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51580033475) of 71dc5545: 6 jobs failed, 3 were still running (Do Not Disturb, Dock behaviour matrix, Performance), the others passed or were skipped. Smoke, Taskbar safety, Update, License, First start and Scenes passed.

| Failed job | What failed | What it means |
| --- | --- | --- |
| Full screen | The Island is not back 5 s after the full-screen window has gone, in 4 kinds. With a borderless window and the dock at the bottom, Windows also finds the dock where the game should be | **Real: KD-211.** #306 is meant to fix the Island part. The dock over the game has no fix yet |
| The Windows taskbar tile | "The taskbar stays hidden while nobody points at the tile" fails, the other 3 cases pass | **Not settled.** #273's newest commit moves the pointer away first, but its own run skipped this job |
| Design shots | With the dock on the right edge at 125 %, the glass is 8 px from the edge and not 10. Light and dark | **Real, tiny: KD-265** |
| A Scene's wallpaper | "With no wallpapers in the build a Scene says nothing" fails on the Alt+0 "how to go back" toast. The other 24 cases pass | **Looks like the check's fault:** you ruled that toast in |
| Taskbar safety beside TranslucentTB | The case "Explorer frozen for 10 s" could not be set up on that machine | **Not judged.** Not a lost taskbar |
| Installer pages | The second account's install ran out of time after 240 s | **Not settled.** #303 adds the logging to find out |

## New bugs, worst first

**KD-261 | S2 | app | Search misses files on a PC with more than 40,000, and doesn't say so**
- **Steps:** Put 45,000 photos in Pictures\Camera Roll and a file at Documents\Work\2026\Budget final.xlsx. Type "budget" in the Search widget.
- **Expected (source: the Widgets page, "Search apps, files, settings and the web from your desktop."):** The file is found.
- **Actual:** No hit, 2 of 2 runs. With 30,000 photos it is found, 2 of 2. Files at the top of Documents are still found. Nothing tells the user that the search was cut short.
- **Who it hits:** only PCs with more than 40,000 files in Desktop, Documents, Downloads, Pictures, Music and Videos together.
- **Proof:** the app's own search code, run on Linux over made-up folders. Not run on Windows.
- **Cause, known:** `src-tauri/src/local/find.rs:15` stops at 40,000 names, nearest folders first, and at 8 folders deep. Reading 40,000 took about 75 ms here, so there may be room for more.
- **Test that would have caught it:** 45,000 files next to one deep file.

**KD-262 | S3 | app | The Island says "Until you turn it off" when Do not disturb has an end**
- **Steps:** In the Do not disturb widget press "30 min". Look at the Island.
- **Expected (source: the widget at the same moment, "On until 21:49, 22 min left"):** The same end time.
- **Actual:** The Island always says "Until you turn it off", light and dark, 2 of 2. By the code it says the same during a meeting and in quiet hours. The guide even explains it: "The Island says 'Until you turn it off'. A meeting or quiet hours still end it on time."
- **Proof:** `01-island-end-time.png`
- **Cause, known:** fixed words in `src/island/sources.tsx:244`, and again in `hover.tsx`. The core knows the end (`quiet_until`). When it is fixed, that sentence in the guide has to go.
- **Test that would have caught it:** the Island's words with an end set.

**KD-263 | S4 | app | Create and Chill, light: switches, bars and chosen buttons are too faint**
- **Steps:** Scene Create or Chill, light look, glass Clear, Prism or Frost. Look at Alarm, Sound output and Now playing.
- **Expected (source: `src/styles/contrast.test.ts`, "3:1 for rings, marks and controls"):** At least 3:1.
- **Actual:** Under 3:1. Middle value over 77 spots on each light wallpaper:

| | Clear | Prism | Frost | Solid |
| --- | --- | --- | --- | --- |
| Create, switch that is on | 2.17 | 2.34 | 2.47 | 3.05 |
| Create, bar against its track | 1.72 | 1.85 | 1.95 | 2.39 |
| Create, chosen radio button | 1.79 | 1.93 | 2.03 | 2.49 |
| Chill, switch that is on | 2.54 | 2.74 | 2.90 | 3.56 |
| Chill, bar against its track | 2.02 | 2.17 | 2.29 | 2.79 |
| Chill, chosen radio button | 2.10 | 2.26 | 2.39 | 2.91 |

  In Create the switch in Clear, Prism and Frost, and the bar and radio button in all four, are under 3:1 at every spot. Desktop and Focus mostly pass (switch 3.9 to 4.3, bar 3.0 to 3.5).
- **Proof:** `02-scene-colour-marks.png`
- **Cause, known:** marks take the Scene's light colour (`--kd-accent-base`), text takes a darker one. The test only measures the Desktop Scene over a nearly solid ground.
- **Test that would have caught it:** the same test in every Scene over real wallpaper colours.

**KD-264 | S4 | app | A game played while the clock was a year ahead stays "Today" for a year**
- **Steps:** Set the PC's clock a year ahead, play a game, set the clock right. Play another game.
- **Expected (source: the app's widget library, "The games you played last, ready to start."):** The game played last comes first.
- **Actual:** The first game stays on top and reads "Today" until the year has passed. Playing it again doesn't help. My test kept the future date.
- **Proof:** a test of the app's own code on Linux. The word "Today" I read in the code.
- **Cause, known:** `src-tauri/src/local/games/mod.rs:216` keeps the later of two dates, and `games.ts:167` calls every future date "Today".
- **Test that would have caught it:** a last-played date later than now.

**KD-265 | S4 | app | Dock on the right edge at 125 %: 2 px too close to the edge**
- **Steps:** Display scale 125 %, Settings, Dock, Position Right.
- **Expected (source: the Design shots check, 8 px at 100 %, so 10 at 125 %):** 10 px, as at the top and left.
- **Actual:** 8 px, and the glass is 79 px deep where top and left are 78. Light and dark, 2 of 2. At 100 % it is right.
- **Proof:** Windows log, job 159436883077.
- **Cause:** unknown. Rounding is my guess.

**KD-266 | S4 | site | Guide "Smart moments and Do not disturb" names a tile that doesn't exist**
- **Steps:** Read "The tile says Kaleo quiet" at the end of the guide.
- **Expected (source: the app, `ControlCenter.tsx:271` and `QuietWidget.tsx:36`):** "Kaleo Dock quiet".
- **Actual:** "Kaleo quiet", 1 of 1 place.
- **Proof:** the live guide and the widget's page.
- **Cause, known:** a word left out in the guide.

## PART A: the site's word against the app

I checked the live texts against the code and the app's own pages. I didn't click through them on Windows.

### The 16 guides

| Guide | Verdict | Note |
| --- | --- | --- |
| Install Kaleo Dock | **Yes** | Not judged: the 30 seconds, the SmartScreen box |
| Enter your license key | **Yes** | Not judged: a real purchase and its mail |
| Move to a new PC | **Yes** | "On 2 of 3 PCs" is what the window writes |
| Uninstall Kaleo Dock | **Yes** | Online it frees the PC's place, offline it doesn't, as the guide says |
| Get your taskbar back | **Yes** | |
| Scenes and Alt+1 to 7 | **Yes** | |
| Scenes that come on with an app | **Yes** | |
| Scene wallpapers, and yours back | **Yes** | |
| Smart moments and Do not disturb | **No, 1 name** | KD-266. Its line about the Island is true only because of KD-262. "Tries again after a minute, up to three times" is true for Smart moments; Control Center tries after 2 s, 15 s and 2 min |
| The bell and notifications | **Yes** | |
| Hidden icons | **Yes** | |
| When the dock is full | **Yes** | |
| The File shelf | **Yes** | |
| Move or hide the dock | **Yes** | |
| Keyboard shortcuts | **Yes** | |
| Privacy | **Yes** | The addresses in the code match the list |

**Will be wrong soon:** #308 takes the "Done" button out of Smart moments. The guide says "Click the time to change it, then press Done." Change it in the same release.

### Home, Widgets, Scenes, Download, FAQ, Terms, Refund, Privacy

| Claim | Verdict | Why |
| --- | --- | --- |
| Search finds files | **No, not all** | KD-261 |
| 69 wallpapers in 13 sets | **Yes** | The app has 73 in 14, so more than promised |
| Scenes' widgets, apps, wallpaper and Do not disturb (Stream, Night) | **Yes** | |
| 25 min timer in Focus and Create | **Yes** | |
| Code: pull requests and CI on the desktop | **Depends on the build** | Needs a GitHub sign-in ID. By your ruling they are left out where the build has none |
| GitHub and Netlify widgets | **Depends on the build** | The same, and Netlify needs its own ID |
| Dock and Island stay away from full-screen games | **No** | KD-211, already known |
| Volume by scrolling, UUID copied on a click, stopwatch laps | **Yes** | |
| Calendar read every 15 min | **Yes** | |
| Weather only from api.met.no | **Yes** | |
| Goes online only in the "five cases" | **Yes** | By the addresses in the code |
| No account, no telemetry | **Yes** | I found none in the code |
| Update check once a day, can be switched off | **Yes** | |
| 7-day trial with every feature, 3 PCs, one payment | **Yes** | By the code and the app's words |
| Windows' taskbar comes back when it quits | **Yes** | Taskbar safety job passed; the one frozen-Explorer case was not judged |
| Under 1 % CPU | **Can't be judged** | The Performance job was still running, and that machine isn't a normal PC |
| Works on Windows 10 | **Can't be judged** | No Windows 10 machine |
| GPU temperature, controllers, headphones, brightness, call detection | **Can't be judged** | Needs real hardware |
| Wallpapers download from the app | **Can't be judged** | I have no access to where they are stored |
| 14-day refund, payment, mails | **Can't be judged** | Needs a real sale |

## PART B: long use

**Ran** (the app's own code on Linux, with made-up time and data)

| What | How long | Result |
| --- | --- | --- |
| Screen time | 400 days, 10 h a day, 70 apps | Stays at 3,005 entries and 64 KB. Slowest look 0.84 ms |
| Activity | More than a day | Keeps 24 h, at most 51 stretches |
| Game library | 400 days, 150 games | 8 sessions and one date per game |
| App log | 1 million lines | At most 4 MB in 4 files |
| Clock a year ahead, then right again | Game library | **KD-264** |
| File search | 30,000 and 45,000 files | **KD-261** |

**Only read**
- **Limits I found in the code:** clipboard 50 and 10 pinned; notifications 50; file shelf 100; pinned files 24; screenshot previews 24; feeds 30, stories 200, read marks 1,000; read later 100; battery log 366 days; watchdog log 128 KB. Finished to-dos go the next day. Icon pictures are kept once per app. Old update and wallpaper parts are tidied up.
- **Clock that goes back:** handled, with tests, in the license, update, notifications, activity, screen time, alarms, calendar and seven other places.
- **PC that only sleeps:** on waking, the dock hides the taskbar again and looks at once at Keep awake, wallpapers, Smart moments and the time. Alarms, warm screen and the end of Do not disturb look again within a minute. The license and update checks go by the clock.

**Not done:** a year of Water, Stand up and Focus timer data, and a real sleep and wake.

## PART C: Prism, Frost and Solid

**Measured:** all 109 kinds at S, M and L (1,967 cards), light and dark, over 77 spots on each of seven light wallpapers. "The seven" isn't written down anywhere, so I took Four petals, Glass sunrise, Focus's own, Chill's own, Sea balcony, Create's own and Sunny studio.

- **Text: nothing under 4.5:1** in any of the six looks. The one exception is on purpose: Contrast checker shows the colours the user picked.
- **Marks:** KD-263. Dark look over light wallpapers in Prism: bars 2.1 to 2.8, switch and chosen tab 2.55 to 3.4.
- **Solid, light:** on `next` the calculator's keys, alarm days, clock face and file rows can't be seen (1.03:1). #308 fixes that (see KD-232).
- **Not measured:** widgets on the dock, and popups.

## PART D: rechecks

| Bug | Commit | Verdict | Proof |
| --- | --- | --- | --- |
| KD-211, two cases | none | **STILL FAILING** | No new commit for the small window in front of a game or the game that fills late |
| KD-211, Island comes back | #306 80ac568e | **NOT YET** | Its first run skipped the Full screen job. [Run 51589436363](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51589436363), started by hand, was still building |
| KD-177 | #273 a9198d61 | **NOT YET** on this commit | Only the check changed, so the pass on de1e9a2d stands for the app. The tile job was skipped. Land it only after both Enter cases and Esc were judged |
| KD-228 | #305 31cbb29f | **PASSED** | 52 wide buttons, none more than 3 px off centre (37 before). `03-recheck-305-307.png` |
| KD-233 | #305 31cbb29f | **PASSED** | One kind of switch on all Settings pages. `04-recheck-308.png` |
| KD-232 | #308 4e76ee64 | **PASSED** | Settings 1.20:1 (was 1.02), Solid widgets 1.17:1 (was 1.03). One Wi-Fi row is still 1.06:1. `04-recheck-308.png`, `05-solid-wells-before-after.png` |
| KD-234 | #308 4e76ee64 | **PASSED** | Rows 680 px wide like the other pages. `04-recheck-308.png` |
| KD-245, Settings part | #308 4e76ee64 | **NOT YET** | I didn't look at those two lines. The cards are not in this PR |
| KD-252 | #307 2f847cd7 | **PASSED** | "Enter mutes the whole PC." |
| KD-253 | #307 2f847cd7 | **PASSED** | "Visual Studio Code" in full, headings on one left edge |
| KD-254 | #307 2f847cd7 | **PASSED** | Timer lines spaced like the other rows, light and dark |
| KD-255 | #307 2f847cd7 | **PASSED** for the Island | "Full at 14:29, in 1h 14m". The other cards are still open |
| KD-259 | #307 2f847cd7 | **PASSED** | "Shift+Tab", and the help line starts at the pictures' edge |
| Bell crossed out while off (held back in 2C) | #307 2f847cd7 | **PASSED** | Plain bell when off |
| KD-163, 180, 221 | #283 0b67cb61, #278 9976ade9, #294 054f75b0 | Earlier verdicts stand | They only took in `next`; their own change is identical. Same for #267 |
| KD-214 to 220, 224 | no new commit | **NOT YET** | Right by code, not judged on Windows |
| KD-226, 227, 229 to 231, 235 to 244, 246 to 251, 256 to 258, 260 | no new commit | **STILL OPEN** | |

The PASSED ones were judged in a browser, not on Windows.

## Suggestions

1. **Wait for the Full screen job on #306 and the taskbar tile job on #273 before they land.** Both have a green run with exactly that job skipped. #306 has a second run going, #273 has none that I found.
2. **Let Search say when it didn't read every file,** even if the limit goes up.
3. **Let the wallpaper check allow the Alt+0 toast.** Its log line also says "Trial" as the source, which misleads.
4. **Look at the new time fields in Smart moments (#308) on a PC with a 24-hour clock.** Here they showed "10:00 PM" next to "22:00", probably because of my browser's language.
5. **Held back, small, only read:** a download that stops while the clock is set back reads as still going until the clock catches up (`files/mod.rs:159`).

## Questions for the orchestrator

1. Which are "the seven light wallpapers"? If you meant others than mine, I measure again.
2. KD-261: raise the limit, or say on the site what Search covers? I take: raise it, and tell the user when it is reached.

## What I could not test and why

- **The owner's new build:** it had not started.
- **The app on a real Windows screen:** there is none here.
- **Do Not Disturb, the behaviour matrix and Performance** of the older run: still running at 13:25 UTC.
- **KD-261 and KD-264 on Windows:** I ran the same code on Linux.
- **Pictures from the Windows runs:** the download host is blocked here, so I read the logs.
- **Real sleep, a year of real use, Windows 10, real hardware, a real sale.**

REPORT READY - ROUND 2D
