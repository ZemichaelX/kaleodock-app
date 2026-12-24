**ROUND 2G.** 10 new bugs (KD-282 to KD-291): S1 0, S2 0, S3 5, S4 5. Next free number: KD-292. Tested: app `next` a7edc704 with [#321](https://github.com/ZemichaelX/kaleodock-app/pull/321) 06b6099b, [#326](https://github.com/ZemichaelX/kaleodock-app/pull/326) e1823b6f, [#327](https://github.com/ZemichaelX/kaleodock-app/pull/327) b0eac618, [#328](https://github.com/ZemichaelX/kaleodock-app/pull/328) 58169cf5, [#329](https://github.com/ZemichaelX/kaleodock-app/pull/329) 67ff4c23 and [#330](https://github.com/ZemichaelX/kaleodock-app/pull/330) 091df574 merged on my machine, and site [#46](https://github.com/ZemichaelX/kaleodock-site/pull/46) 30c8a2c3.

- **Rechecks:** KD-275, 278, 279 and 280 PASSED. KD-274 and KD-281 are right by the code but no Windows run has judged them. Half of KD-276 is still open.
- **The trial ends in the middle of whatever you do.** The day 5 reminder waits for a full-screen game or a slide show. The end itself doesn't, and the app never says at what time it comes (KD-282, KD-288).
- **#326 is better than what it replaces, but an update still stops at a box nobody expects** when a file is in use, for up to ten minutes without a dock (KD-283).
- **Buyers meet two walls the site doesn't mention:** the browser may hold the download back, and Smart App Control on a new Windows 11 PC has no "Run anyway" (KD-286).
- **The owner's build is light:** Performance PASSED. 28.6 MB after the start, 75.8 MB at most with 21 widgets and a panel open (limit 150 MB), idle CPU 0.05 to 0.65 % (limit 1 %).

## PART A: RECHECKS

| Bug | Commit | Verdict | Proof |
| --- | --- | --- | --- |
| KD-274 | #321 06b6099b | **Right by the code, not judged on Windows** | My table with two screens: a game that keeps a small window, and one that is maximised without a title bar, now send the dock behind and the Island away. A film on the other screen leaves the dock where it is. 1,094 core tests pass on the merge |
| KD-275 | [#319](https://github.com/ZemichaelX/kaleodock-app/pull/319) 3df7f7ce | **PASSED** | My own sums: Game and Chill are 13.4 apart (1.6 before). The closest of all 28 pairs is Code and Desktop, 11.2. The eight are equally dark |
| KD-276 | [#312](https://github.com/ZemichaelX/kaleodock-app/pull/312) 63c89fc3, [#316](https://github.com/ZemichaelX/kaleodock-app/pull/316), [#323](https://github.com/ZemichaelX/kaleodock-app/pull/323) | **STILL FAILING, one of two** | I merged #312, #316, #323 and [#324](https://github.com/ZemichaelX/kaleodock-app/pull/324) onto `next`. The contrast check is mended: 3,296 faces, 0 faults. `LicenseWindow.test.tsx`, "has its links in one colour", is still red (1 of 223). It finds `background-color: transparent`. The app is right |
| KD-277 | none | **NOT YET** | After the landing, as you ruled |
| KD-278 | #312 63c89fc3 | **PASSED** | Timer is an hourglass and Session a gamepad at every size. Do not disturb, off, is a bell in the Control Center. "Set city" is blue everywhere. The new sign check over 3,296 faces on my merge: 0 faults. Read and checked by its tests, not looked at in pictures |
| KD-279 | site #46 30c8a2c3 | **PASSED** | Three lines at 390, 768 and 820 px, a cross while open. The change is on #46, not on [#45](https://github.com/ZemichaelX/kaleodock-site/pull/45) |
| KD-280 | site #46 | **PASSED** | The link opens the file on `next` |
| KD-281 | [#331](https://github.com/ZemichaelX/kaleodock-app/pull/331) d8378d5b | **Right by the code, not judged on Windows** | The list is read on a thread of its own, the menu opens without it after 250 ms, a file on a share is never asked about. Its Windows check hasn't run |

**The last four jobs of [run 51596017160](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51596017160)**

| Job | Result | What it says |
| --- | --- | --- |
| Dock behaviour | **PASSED** | Every scenario 20 of 20, no crash |
| Do not disturb and Warm screen | **21 passed, 1 not judged** | It is red for "switched in Windows, is kept on Quit". Windows' own quiet-hours service didn't start on that machine (0x80080005), so the switch never happened. Not the app |
| Design shots | **Red, 3 lines** | Two are KD-265: 8 px from the right edge at 125 %, where 10 are asked. The third is the More apps menu at 150 % text, which didn't come within 5 s. The log doesn't say why. [#325](https://github.com/ZemichaelX/kaleodock-app/pull/325) makes it say so |
| Performance | **PASSED** | Starts in 0.7 s, 1.8 s the very first time. Memory 30.7 MB after ten minutes, 52.8 MB with 21 widgets, 75.8 MB with a panel open as well. Idle CPU 0.05 to 0.17 %, with 21 widgets in sight 0.65 %. A test machine without a graphics chip, so real PCs differ |

**Also read:** the red [full-screen run on #326](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51607390706). Four red lines, all four because Windows took over 60 s to switch Do not disturb. The half with the old fault put back was caught, as it should be.

## BUGS, WORST FIRST

**KD-282 | S3 | app | The trial's end cuts into a full-screen game, film or slide show**
- **Steps:** Start the trial. Seven days later, at the same hour, play a full-screen game or show slides.
- **Expected (source: site FAQ, "steps aside when a game goes fullscreen"; `license.rs:774`, the reminder: "Not over a full-screen app or while Do Not Disturb is on"):** The end waits until the full-screen app closes.
- **Actual:** The dock quits at that very minute. A new copy opens "Your 7 days are up" above everything and takes the keyboard. In a slide show the audience reads it. A paid PC that was offline for 30 days gets "Connect once to check your license" the same way.
- **Proof:** Code, plus my test: one minute before the end the plan is "wait 60 s", at the end it is "End", with no other condition. Not run on Windows. `docs/tester/2g/03-trial.png`, second picture.
- **Cause (known):** `watcher()` handles `Next::End` with `restart()` straight away. Only `remind()` asks `cover::fullscreen_in_front()`. The window is always on top and `sized()` calls `take_foreground`.
- **Test that would have caught it:** `plan` with a full-screen app in front at the trial's end gives "wait", not "end".

**KD-283 | S3 | app #326 | An update stops at a box when a file can't be written, for up to ten minutes without a dock**
- **Steps:** Let the installer run as an update does (`/P /UPDATE`) while `kaleo-watchdog.exe` can't be written, for example held by a virus scanner. Then again with a program missing from it.
- **Expected (source: #326, "a silent install or an update ends with exit code 2"):** It ends by itself, and the old version comes back.
- **Actual:** The first case shows "Error opening file for writing: … Click Retry to try again, or Cancel to stop the installation." The second leaves the installer's window open with only Cancel. Both were still there after 25 s. The dock is closed meanwhile. Only after ten minutes does the update's guard give up and bring the old version back. The Windows taskbar is there all the time.
- **Proof:** Run in Wine with #326's own lines, both cases. With `/S` both end with exit code 2, as promised. `docs/tester/2g/01-installer.png`, left.
- **Cause (known):** `/P` isn't silent for NSIS, so its own file boxes still come. The ten minutes are `Patience.install` in `crates/core/src/update.rs`.
- **Test that would have caught it:** The Update job holds `kaleo-watchdog.exe` open and expects the old version back within a minute.

**KD-284 | S3 | app, installer | A full disk leaves half an install, and the box doesn't say the disk is full**
- **Steps:** Install by hand over an older version with too little room on the disk.
- **Expected (source: #326, "What an update does when the installer fails: It puts the old programs and files back". By hand nothing does):** It says before it starts that there isn't enough room, and the old version stays.
- **Actual:** `kaleo-dock.exe` is new, `kaleo-watchdog.exe` is cut off at 888,832 of 3,000,000 bytes, and the old one is gone. The box says "Extract: error writing to file kaleo-watchdog.exe" and OK. Windows' list still has the old version. The dock was closed and isn't started again.
- **Proof:** Run in Wine on a small disk, once silent (exit code 2) and once by hand. `docs/tester/2g/01-installer.png`, right. An update by itself is safe: it copies the old version first and stops if that fails.
- **Cause (known):** NSIS checks the room on its folder page, and our installer has no folder page.
- **Test that would have caught it:** An install onto a small virtual disk over an older version.

**KD-285 | S3 | app #329 | A file dragged to a hidden dock doesn't bring it out**
- **Steps:** Set the dock to hide. Drag a file from Explorer to the dock's edge and hold it there.
- **Expected (source: guide "Move or hide the dock", "Rest the pointer on its edge … and it slides back"; guide "The File shelf", "Drag files or folders … onto the shelf's tile in the dock"; `docs/dock-behaviour.md`, "As on the Windows 11 taskbar"):** The dock slides out and takes the file.
- **Actual:** It stays hidden, so neither the app's icon nor the shelf can be reached.
- **Who:** Not only those who chose it. A PC whose Windows taskbar hides itself starts Kaleo with a hidden dock (`settings.rs`, `like_the_taskbar`), and that is common on small laptops.
- **Proof:** Code only. The dock comes out when its page hears the pointer (`Dock.tsx`, `onPointerEnter`). `docs/dock-behaviour.md` says itself that "the page hears no pointer while another program drags", and `drag_hold.rs` never calls the reveal.
- **Test that would have caught it:** #329's Windows check once more with "Always" on.

**KD-286 | S3 | site | The two hardest walls of the first five minutes aren't mentioned**
- **Steps:** Press Download free on a new Windows 11 laptop with Edge. Follow the page.
- **Expected (source: the card on the download, install and thanks pages, "Two clicks and you're through."):** After More info and Run anyway the installer opens.
- **Actual:**
  - Edge can hold a file it doesn't know yet: "isn't commonly downloaded". The way on is [three dots, Keep, Show more, Keep anyway](https://www.ghacks.net/2022/07/02/how-to-deal-with-microsoft-edges-isnt-commonly-downloaded-warning). Until then there is nothing to open.
  - Smart App Control, which Windows 11 can have on after a clean install, stops an unknown unsigned app. Microsoft says there is [no way round it for a single app](https://support.microsoft.com/windows/smart-app-control-faq-285ea03d-fa88-4d56-882e-6698afdb7003).
- **Proof:** The download page, the thanks page and every guide: 0 mentions of either. The app's own `docs/code-signing.md` names Smart App Control. Not tried on a real PC.
- **Cause (a guess):** The page was drawn from SmartScreen alone.
- **Test that would have caught it:** One download on a clean Windows 11 PC with Edge, by somebody who follows only the page.

**KD-287 | S4 | app #328 | A click that should only close the pin menu starts an app**
- **Steps:** In Start search, right-click an app. With "Pin to dock" open, click on another app's row.
- **Expected (source: #328, "A press elsewhere or Tab closes the menu", and its test, "a press elsewhere chooses nothing"):** Only the menu closes.
- **Actual:** The menu closes and the other app starts.
- **Proof:** Real clicks in Chromium, 3 of 3: `search_choose {"kind":"open"}`. `docs/tester/2g/02-pin-menu.png`.
- **Cause (known):** The menu closes on the press, and the click that follows still reaches the row. The PR's test sends only the press.
- **Test that would have caught it:** The same test with a whole click.

**KD-288 | S4 | app | The trial is counted a day short, and nobody is told when it ends**
- **Steps:** Look at Settings, License, or the license window on the first and the last day.
- **Expected (source: site terms and download page, "7 full days (7 times 24 hours)"):** 7 days left at the start, and the hour of the end on the last day.
- **Actual:** In the first minute it says "6 days left". On day 5 the reminder says "2 days left" with three full days to go. On the last day it says "Every feature works until the end of day 7", which reads as midnight. It ends at the hour of the first start, say 10:42.
- **Proof:** My test at eight moments, and `docs/tester/2g/03-trial.png`, first picture.
- **Cause (known):** `days_left` is 7 minus the day's number, and `ends_ms` never reaches the pages.
- **Test that would have caught it:** A test that compares the words with the hours really left.

**KD-289 | S4 | app | Right after paying, the window speaks as if the dock weren't running**
- **Steps:** Buy during the trial, enter the key.
- **Expected (source: the license window during the trial, "Enter a key any time to keep going"):** "You're all set", and that's it.
- **Actual:** "When the dock starts, your taskbar tucks away" and a big button "Start Kaleo Dock", while the dock is right there. The button only closes the window. "Your key stays here" has the same weakness: without a connection the key isn't saved, and closing the window loses it.
- **Proof:** `docs/tester/2g/03-trial.png`, third and fourth picture. `start_dock()` calls `close()` when the dock runs. `activate()` returns "offline" before it keeps anything.
- **Cause (known):** `Success` in `LicenseWindow.tsx` doesn't look at `gated`.
- **Test that would have caught it:** The success page once with the dock on.

**KD-290 | S4 | app #329, documents | "Anything else another program drags" isn't true**
- **Steps:** Drag an attachment out of Outlook, or a picture or link out of a browser, over a running app's icon.
- **Expected (source: `docs/dock-behaviour.md`, "a file (or anything else another program drags)"):** The app comes forward.
- **Actual:** Nothing.
- **Proof:** Code only: the drag library (`wry`, `drag_drop.rs`, `DragEnter`) reports a drag only if it has file paths.
- **Test that would have caught it:** A drag of plain text in #329's Windows check.

**KD-291 | S4 | app and site | On a small laptop the date leaves the dock although there is room**
- **Steps:** Screen 1366 px wide, 12 apps, 2 icons beside the clock.
- **Expected (source: guide "When the dock is full", step 1, "Battery, Wi-Fi and Sound show as icons only", and "the clock, the bell and the tiles beside the clock always stay"):** The date stays, or the guide says that it goes.
- **Actual:** The date is gone with 230 px free. Windows' taskbar shows it at any width.
- **Proof:** 40 sizes measured: the date is gone in 5, with 48 to 230 px free. `docs/tester/2g/04-date.png`.
- **Cause (a guess):** The date goes in the same step as the three tiles, which together free about 240 px.
- **Test that would have caught it:** The step order, with "date" as a step of its own.

**Held back, no number**
1. **KD-274, what is left:** with a film on one screen and a game with a small window on the other, the dock stays over the game. The other way round, a player on the second screen that keeps a small window makes the dock step back here. Both are rare.
2. **A pin from Start search goes to the end** of the dock, on a full dock behind "More apps", and search doesn't say so.
3. **Two Start entries of one program:** "Pin to dock" does nothing for the second. Rare.
4. **#326 with #327 and #321:** the last two meet in `scripts/ci/full-screen.ps1` when merged.
5. **Under red-green colour blindness** the light look's marks of Chill, Night, Stream and Game are 1 to 4 apart. The Scenes have names and numbers, so nothing is lost.

## PART B: WHAT HELD

| PR | Tried | Result |
| --- | --- | --- |
| #326 | Fresh silent install, a file in use, a program missing, all with `/S` | Exit 0, 2 and 2, as promised |
| #326 | Uninstall, second Windows account | Read only: the same function is mended there, and only this account's programs are closed |
| #327 | Read | Every silent install in the scripts now says its exit code and stops if a program isn't there. Nothing found |
| #328 | App already pinned, Store app, file, undo | No double pin. Store apps pin. Files have no such menu. "Unpin from dock" undoes it |
| #329 | Several windows, a minimised one, a widget under the pointer, letting go on the way | By the rule and its tests: previews open, it comes back, nothing, nothing |
| #329 | An app run as administrator | Not run. By Windows' rules it may come forward, but it refuses the drop, with any taskbar |
| #330 | Read | Old processes go only after every page answered. Nothing found. No test of its own but the Windows job, which hasn't run |

## PART C: THREE BUYERS' FIRST HOUR
From rendered pages and code, not from a real PC.

**1. The student: 1366x768, 8 GB, on battery**

| Order | What happens | Why it hurts |
| --- | --- | --- |
| 1 | Edge holds the download, or Smart App Control blocks it | KD-286. A new cheap laptop is exactly where this happens. They leave before they saw anything |
| 2 | The taskbar hid itself before, so the dock hides too, and a file can't be dragged to it | KD-285 |
| 3 | The date goes, and the battery shows no percent, with 12 apps | KD-291. "It shows less than Windows did" |
| 4 | Settings says "6 days left" an hour after the start | KD-288 |

- **Looks broken but isn't:** the "+3" tile and "More apps", where things go when there is no room. The guide is good, the dock itself doesn't explain it.
- **Money back:** "It didn't even install", or a shorter battery life. The idle figures are good, but nobody has measured a battery.
- **The one change:** put the browser's box and Smart App Control on the download page.

**2. The office worker: two screens, VPN, network drives, Teams and Outlook**

| Order | What happens | Why it hurts |
| --- | --- | --- |
| 1 | A right-click on Word does nothing after the VPN dropped | KD-281, mended in #331. It should be in the first build that is sold |
| 2 | Teams and Outlook show no unread number on their icons. The bell's number counts only Kaleo's own | The guide and the Roadmap say so. But the home page's dock shows a bell with a red 3, and that is what they expect |
| 3 | The second screen keeps Windows' taskbar | The FAQ says so, the page with the price doesn't |
| 4 | Meetings show only through an iCal link, which a company may not allow | The FAQ says so |
| 5 | An attachment dragged out of Outlook onto Word does nothing | KD-290 |
| 6 | The trial ends during their slides | KD-282 |

- **Looks broken but isn't:** an empty bell until access is turned on in Windows. The list explains it well.
- **Money back:** "I missed messages". Unread numbers are the first thing they miss, and they come after launch.
- **The one change:** one line beside the price: "The dock runs on your main screen. Unread numbers on app icons come later, free."

**3. The player: 1440p at 165 Hz, Steam, Discord, OBS, anti-cheat**

| Order | What happens | Why it hurts |
| --- | --- | --- |
| 1 | "Will this get me banned?" | No page says a word about anti-cheat. By the code Kaleo puts nothing into other programs. It does listen to the keyboard for the taskbar's Windows-key shortcuts, as such tools do |
| 2 | The first full-screen game turns on the Game Scene. Alt+Tab shows another wallpaper and other icons | Nothing says why. The first Scene by key gets a note with Go back (`scenes/win.rs`, `HINT`), one that comes by itself gets none |
| 3 | On two screens the dock stood over some games | KD-274, right by the code in #321 |
| 4 | The trial's end takes the keyboard away in the middle of a match | KD-282 |

- **Looks broken but isn't:** Alt+1 to Alt+7 do nothing for Kaleo in a game. That is on purpose, the game gets them.
- **Money back:** one lost match through a window in front is enough.
- **The one change:** the note of the first Scene by key also for the first Scene that comes by itself, with "Go back" and "Not for games".

**Over all three, worst first:** KD-286, KD-281, KD-282, the silent Game Scene, unread numbers.

## PART D: THE TRIAL'S END, IN THE WORDS THE BUYER READS

| When | Words | Judgement |
| --- | --- | --- |
| Day 5, once | "2 days left in your free trial. Every feature keeps working until then. Buy a key to keep the dock after day 7." Buttons: Buy a license, Enter license key | Clear, a day short (KD-288). Waits for a game, film or Do not disturb |
| Last day, once | "Last day of your free trial. Every feature keeps working until it ends. Buy a key to keep the dock." | No hour (KD-288). The download page names only day 5 |
| Last day, license window | "Free trial: last day. Every feature works until the end of day 7. Enter a key any time to keep going, nothing to reinstall. Day 7 of 7" | Reads as midnight (KD-288) |
| The minute it ends | "Your 7 days are up. Your Windows taskbar is already back. Buy a license, or enter the key you have, and the dock returns just as you left it." Below: "14-day refund after you buy" | The best text of all. Comes at the worst moment (KD-282) |
| Offline, trial | The same. The trial needs no connection | Right |
| Each later start | The same window. Close quits Kaleo | Right. Start with Windows is off unless they chose it. Nothing says how to uninstall |
| Paid, key typed offline | "Can't reach the license server. Check your connection and try again. Your key stays here." | It stays only while the window is open (KD-289) |
| Wrong key | "That key didn't work. Check it against your email and try again." | Good |
| Key with a character no key has | "Keys never use 0, 1, I, L, O or U." | Very good |
| Fourth PC | "This key is already active on 3 PCs. Release a PC in its Kaleo Dock Settings, then try again. If you don't have that PC any more, write to us: support@kaleodock.com" | Good, as in the guides |
| Server busy | "The license server is busy. Try again in a minute." | Good |
| Paid, clock far ahead, dock on | "This PC's clock is wrong. Set the date and time, and Kaleo Dock activates your key within an hour. Your trial goes on until then." | Good |
| The same, dock off | "This PC's clock is wrong. Set the date and time, then Kaleo Dock starts by itself." | Good |
| Disk full | "Kaleo Dock can't save your license. Check that the disk isn't full." | Good |
| After paying | "You're all set. Kaleo Dock is active on this PC. When the dock starts, your taskbar tucks away. Quit Kaleo Dock and it comes back." Button: Start Kaleo Dock | Wrong while the dock runs (KD-289) |
| Paid, 30 days offline | "Connect once to check your license. Kaleo Dock hasn't been online for a while. Connect to the internet once and check this PC's date, so Kaleo Dock can check your key. The dock starts by itself when it's done." | Good text, no warning before it (KD-282) |
| Refunded | "Your license was refunded. Its key no longer works. Enter another key to use Kaleo Dock here." | Good |

**A dual boot with Linux:** Windows' clock is off by the time zone until it corrects itself.
- **West of London, up to 10 hours ahead:** a trial in its last hours ends up to that much early (my test of the core). Nothing says why.
- **A paid PC:** nothing happens. A key's check lasts 30 days.
- **A clock that was once a year ahead** ends the trial for good, with "Your 7 days are up" on day 2. See question 2.

## SUGGESTIONS
1. **On the last day, say the hour:** "Your trial ends today at 18:40."
2. **Hold the end while something is full screen,** at most a few hours, then show the window.
3. **One FAQ line for players:** what Kaleo does and doesn't do beside anti-cheat. Lane 4 should confirm the facts first.
4. **Order the certificate before launch, not after.** It doesn't remove KD-286 at once, but the blue box then has a name.
5. **Start an update by asking for room and for free files,** before the dock closes.

## QUESTIONS FOR THE ORCHESTRATOR
1. May the trial's end wait for a full-screen app? I took yes, as the reminder does.
2. Should "Your 7 days are up" mention the clock when it had jumped? One line would do: "If that's too early, write to us."
3. Does the home page's red 3 on the bell stay, when the app's number doesn't count other apps?

## WHAT I COULD NOT TEST
- **Nothing here ran on real Windows by my hand.** The installer ran in Wine, pages ran in Chromium, the rest is code and job logs.
- **Not judged on Windows yet:** KD-274, KD-281, #329's drag, #330's recycle. All four need one run each.
- **Battery life, a real graphics chip, and 8 GB with much open.**
- **A real purchase, mail, VPN, anti-cheat, OBS, Teams or Outlook.**
- **The browser's box and Smart App Control** are from Microsoft's and others' pages, not seen with our installer.

REPORT READY - ROUND 2G
