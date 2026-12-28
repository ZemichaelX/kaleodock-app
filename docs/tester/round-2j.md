**ROUND 2J.** No new bugs: S1 0, S2 0, S3 0, S4 0. Next free number: KD-309. Tested: group 10 at 7bc80292 (`claude/group10-wave-1798174165`), with some checks at 13c7af6d or 9ceb6183, one or a few commits earlier (marked below).

- **Two of the five parts couldn't be done yet.** Lane 4 hasn't pushed KD-302 or KD-305, and there is no wallpaper pull request. Both were still so at 05:51 UTC.
- **Group 10 holds together as one app on my machine.** There has been no Windows run on it yet, so nothing here proves it on Windows.
- **KD-303 PASSED.** Lane 2's fix came into group 10 while I was testing.
- **The first ten minutes read well,** and I found nothing broken. But a build made like today's lacks four things a buyer would have. The owner should know that before he tests (part 3).

## PART 1: RECHECKS

| Bug | Commit | Verdict | Proof |
| --- | --- | --- | --- |
| KD-302 | `lane-4/kd-300` is still a05f9313 | **NOT JUDGED** | The mend isn't pushed. `on_icon` still asks only whether something is dragged |
| KD-305 | same | **NOT JUDGED** | The mend isn't pushed. The page still says its places only when asked, on a resize, or when a place comes or goes |
| KD-303 | 7bc80292 ([#350](https://github.com/ZemichaelX/kaleodock-app/pull/350)) | **PASSED** | "Time until" in S, M and L, UK and US, on the same New Year days as last round plus two around the 60-day line. 2 January 2027 now says "1 Jan 2028". 61 days ahead shows the year, 59 days ahead doesn't. Nothing is cut |

## PART 2: GROUP 10 AS ONE APP

| Check | Commit | Result |
| --- | --- | --- |
| Types | 7bc80292 | 0 errors |
| Lint (`src`) | 7bc80292 | 0 errors in the folders I ran, which is nearly all of `src` |
| Page tests | 7bc80292 | 3,993 passed, 0 failed |
| Core tests | 7bc80292 | 1,174 passed, 0 failed, 3 ignored |
| Taskbar guard tests | 7bc80292 | 114 passed. These are the ones that run without Windows |
| Widget faces | 9ceb6183 | 3,429 drawn. None unreadable in the 4 contrast themes, none laid out unlike the rest |

**The words of [#333](https://github.com/ZemichaelX/kaleodock-app/pull/333), [#334](https://github.com/ZemichaelX/kaleodock-app/pull/334) and [#335](https://github.com/ZemichaelX/kaleodock-app/pull/335), merged (9ceb6183):**
- **License window:** 21 states and 20 answers to a key, all clear.
- **The gap from round 2I is closed.** When a full-screen app holds back the 30-day check, it now says: "The dock stays until no app has the whole screen. If your key isn't checked by then, your Windows taskbar comes back until it is."
- **Toasts:** a Scene's toast now shows that Scene's own icon. With the app's real words nothing is cut, light or dark (drawn again at 7bc80292). Picture: `docs/tester/2j/01-toasts.png`.
- **Update refusals and installer messages:** each says what is wrong and what to do.

**One thing to look at on Windows: the uninstaller's text (KD-296).** It grew from two lines to about three (245 characters). By my reckoning the box holds three lines, so it probably just fits. Nobody has seen it, and `installer-pages.ps1` measures the text on other pages but not on this one. Not a bug so far.

## PART 3: A BUYER'S FIRST TEN MINUTES
"Page" means I saw it drawn with a stand-in for Windows. "Code" means I only read it. "Windows, `next`" means a job of run [51727127596](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51727127596), which is `next` without group 10.

| Step | What happens | Seen in |
| --- | --- | --- |
| Installer | Its pages read well, for one account and for two | Windows, `next` |
| First start | The dock copies the taskbar's pins. The taskbar hides only after the dock has drawn twice | Code. The first-start job was still running |
| Trial | "Free trial: 7 days left", day 1 of 7 | Page |
| First Scene | The toast shows the Scene's icon and says "Alt+0 goes back to your desktop." The Scene's empty widgets say what to do: "Set your city to see the weather", "Nothing playing, Play music in any app" | Page |
| First widget | Pick one, choose S, M, L or Dock, then "Add to the desktop". The text says where it goes and that you can drag it | Page |
| The dock's menu | Has "Scenes" beside "Widgets" now, with Quit Kaleo Dock at the end | Code |
| Settings | All ten pages, light and dark: nothing cut, no errors. Scenes and Wallpapers for the first time, at two window heights | Page |
| Quit | The taskbar comes back. The user's own wallpaper came back after every way out (24 of 24 cases) | Windows, `next` |
| Start again | The Scene that was on comes on again with its picture and Do Not Disturb. Its focus timer doesn't restart, on purpose | Code |

I couldn't judge what GPU temperature, CPU, Next event and the GitHub widgets show on day one: my stand-in gives them no data.

**What the owner's test build may lack.** The build log of `next` shows four things missing. All wait for the launch steps, so they aren't bugs. Group 10's build will lack them too unless the settings change first:
1. **No wallpaper library.** Scenes change everything except the picture.
2. **No license public key.** A license key can't be activated.
3. **No update address.** About shows no update row.
4. **No GitHub or Netlify sign-in.** Connect in the GitHub widgets says it isn't set up.

## PART 4: FOUR THINGS ONLY THE OWNER CAN ANSWER (20 MINUTES)
**Before he starts:** all four need a build with lane 4's drag work in it. He needs a second screen, 7-Zip or WinRAR, and a folder on a network drive. If he lacks one of these, he skips that line.

1. **Two screens (5 minutes).** Put the second screen to the left of the main one and give it another scale in Windows' display settings. Drag a file from a window on that screen onto an app's icon in the dock and hold it there. Then do the same onto the File shelf.
   - *He should see:* the icon under the file reacts, not the one beside it. The app's window comes to the front after a short rest. The shelf takes the file.
2. **A program run as administrator (5 minutes).** Start Notepad with "Run as administrator". Drag a text file from File Explorer onto its icon in the dock, rest there, then drop it in the window. Then start 7-Zip as administrator and drag a file from it onto the shelf.
   - *He should see:* Notepad's window comes to the front. Windows itself may refuse the drop into it, and the drag from 7-Zip, with a "no" sign. That is fine. The dock must not freeze, and the next normal drag must work.
3. **A file out of an archive (4 minutes).** Open a zip in 7-Zip or WinRAR, drag one file onto the shelf and open it from there. Close the archive program and look at the shelf again.
   - *He should see:* the file opens. Afterwards it either still opens or its row says "Moved or deleted". A row that looks fine but does nothing is wrong.
4. **A network drive that goes away (6 minutes).** Put three files from the network drive on the shelf, unplug the network, then open the shelf.
   - *He should see:* the shelf opens at once and the dock keeps moving. The three rows may take a moment, then say "Drive not connected" or "Moved or deleted". He should note how many seconds it took. Plugged in again, the files should open.

**Left out:** Escape during a drag, and a dock that was hidden for an hour. Lane 4's Windows checks cover most of both.

## PART 5: THE WALLPAPER PULL REQUEST
**Not open yet, so not tested.** The only open site pull request is [#48](https://github.com/ZemichaelX/kaleodock-site/pull/48), the phone menu, which waits for the owner's yes.

## THE RUN ON `next` (51727127596)
At 05:51 UTC 15 jobs had passed and none had failed. The rest were still running or waiting, among them taskbar safety, first start, Scenes, full screen, update, performance and memory.

**One case judged nothing:** Escape with a taskbar menu open, in the taskbar tile job (10 passed, 0 failed, 1 judged nothing). Don't count it as passed.

## HAND-OUT
All six sections were delivered word for word, lane 4 and the Lead first. No chat is stopped waiting for the owner. Only #48 needs his yes.

## NOT TESTED
- Anything on real Windows by me, and group 10 on Windows at all
- KD-302, KD-305 and the wallpaper pull request, as above
- The drag branches together with group 10
- A real purchase, license key or update

## SUGGESTION
Let `installer-pages.ps1` measure the uninstaller's text as it does on the finish page. That settles the KD-296 question in the next run.

## QUESTIONS FOR THE ORCHESTRATOR
1. Should the owner's test wait until the wallpaper library is in the build? Without it he can't judge Scenes the way a buyer sees them. My advice: yes, or tell him first.
2. KD-302, KD-305 and the wallpapers are still to do. Send me one line when each is pushed, and I'll test it.

REPORT READY - ROUND 2J

---

## LAST PART, 25 DECEMBER: THE WALLPAPER PULL REQUEST (site #49 at 632447c6)

[#49](https://github.com/ZemichaelX/kaleodock-site/pull/49), built twice (before launch and as on launch day), drawn in every Scene at 1440x900, 1920x1080, 1366x768, 1536x816 and 390x844, light and dark, against `main` at 7207fad3. 408 pictures at b287848e. The second push changes one source file; its three places, the band, Lamplight and the late card were checked again at 632447c6.

### Passed
- The seven glass signatures are Scene picture 01 again: no file under `public/wallpapers` differs from `main`.
- The light set is each Scene's 05. A saved wave picture falls back to the Scene's 01. No broken address, no sideways scroll, no newly cut or overlapping text.
- The gallery says 70 wallpapers in 13 sets and shows 70. Lamplight is there; the four old places are gone.
- Whiter glass over Shallow water, Clearing and Stairs to the sea: the Timer's ring is 4.33 to 4.58 against the glass and 3.38 or more against its track, at all four desktop sizes. A phone shows no ring there.
- KD-295 (a mark on a Dark card), KD-304 (the key at 558 px, was 794), KD-306 and KD-307.

### Found
| Number | Level | What | Seen |
| --- | --- | --- | --- |
| KD-325 | S3 | The first time a Scene shows a painted picture in a visit, a card can turn from Dark to Light 1.1 to 1.7 s later. Crosscurrent in Stream: the Focus card, and "of 25 min" reads 3.79 to 4.02 until then. The same delay is on `main` with other painted pictures. | 3 of 5 sizes, every first showing, never on the second; also after picking it by hand |
| KD-326 | S3 | Lamplight at 1920x1080: the hero's line runs over a lit window. "k a m" in "Pick a mood" reads 2.03. The survey counts this picture as 0 failing. | 6 of 6 |
| KD-327 | S4 | After launch, the new shade behind Download free and Buy ends in straight sides, so it shows as a box, clearest on Raked light and Clearing. Never on the Scenes' own pictures. | 33 of 60 picture and size pairs |

### The app
- KD-324's mend (c8787ff3, in group 11): over 42 pictures and every widget in S and M, on Clear and Auto, 73 of 220 widget sizes have marks it judges. Of their Light spots 19% turn Dark, and 12% stay Light with more glass. That is KD-328, S3: the ruling was more glass.
- KD-320 passed on Windows: run 51777594914, the dock's own message after 0.2 s, in front, no other box before it, the taskbar never away.

### Not tested
- #49 in a real browser on Windows, Frost and Solid glass over the new pictures, and screens wider than 1920
- KD-324's mend on Windows, and Large widgets

---

## RECHECK, 25 DECEMBER: APP #377 AT 90b74dc1

[#377](https://github.com/ZemichaelX/kaleodock-app/pull/377), against group 11 at 8ab5ca4b and the app before KD-324's mend (73f88362). The app's own rule, 42 pictures at 1920x1080, all 110 widgets in S and M, Clear and Prism, tone on Auto: 877,800 looks per build.

- **KD-328 PASSED by the count.** No Light spot turns Dark for a mark any more. It was 11,287 on Clear and 13,604 on Prism at 8ab5ca4b. Those spots stay Light with more glass, most at 60 to 64%.
- **KD-331 PASSED by the count.** 2,520 made-up desktops of six widgets each: none has two tones. Before it was 915 on Clear and 875 on Prism.
- **KD-330 PASSED in the browser.** With Stream on, the Wallpapers page opens on Stream. It stays where the user goes, and the other tabs say when a pick will be seen.
- **KD-332 PASSED in the browser.** The bar takes 8 px instead of 15, and the library has four columns instead of three at 960 by 658.
- **KD-329 NOT JUDGED.** Only Windows can show it: the new case in `wallpaper.ps1` in tonight's full run.

What the shared tone costs: 17% of the widgets on those desktops get more glass than before, and 47 of 15,120 need 80% or more. A widget moved across the screen turned all six in 42 of 2,100 tries, one moved by 40 px in 2. Working out six widgets takes about 1 ms here.

---

## RECHECK, 25 DECEMBER: SITE #50 AT a07c2117

[#50](https://github.com/ZemichaelX/kaleodock-site/pull/50), built before launch and as on launch day, against 632447c6. #49 is merged (aa9d6227); `main` is file for file what was tested.

- **KD-325 PASSED.** No card changes tone after a switch: 0 in 50 switches (the 05 pictures at 1366, 1440, 1536 and 1920, and seven other painted ones at 1440). The old build beside it still did, at 1455 ms. The checker's phone case, dark, Lamplight to Raked light, went from 180 failing to 0.
- **KD-326 PASSED.** Lamplight at 1920x1080: the hero's line reads 4.92 or more, was 2.03. The other 59 picture and size pairs are still right.
- **KD-327 PASSED.** The shade behind Download free fades on all four sides.
- **Next to it:** the Scenes' own pictures take the same tones as before at 1440 and 390. The first switch has no more long tasks than before. The checker finds 0 failing at 390 dark and 1920 light, after launch.
- **The uninstall guide** says what the uninstaller on `next` does. Read in its code, not run.

Not tested: a real phone, and #50 on the live site.

**One red in #50's CI.** The kd job failed on `kd031` (run 51794704545): "Edit open, Alt+1: dock items kept moving after the switch landed", 9 moves. Here it passed 12 of 12 at a07c2117 and 12 of 12 at 632447c6, 5 of each at a quarter of the speed. The last 17 finished kd jobs before it were green. #50 changes nothing in the dock, so it is most likely the check's timing. Not proven: the job has to run again.

---

## EVERY HERO CROP OF EVERY SCENE, 25 DECEMBER (site main aa9d6227)

432 files: 108 crops of 31 wallpapers. In each crop all sizes and formats show the same picture. All 108 looked at by eye, the eight built-in pictures also in the live page.

A new check finds a wallpaper's subject again in each of its crops and says how much of it lies inside the picture. It judges 19 wallpapers and gives NOT JUDGED for 12 that have no single subject. A second one measures how much of the subject the page's own UI covers.

| Number | Level | What |
| --- | --- | --- |
| KD-340 | S2 (the orchestrator's) | Stream's 1536 crop: the discs aren't found, 0%. The only desktop crop like it; every other one has its whole subject. |
| KD-341 | S4 | Phone, Night and Chill: the sculpture is cut through. Night shows the moon's lower tip and, apart from it, a gold speck at the right edge beside the email form. Chill shows 31% of its stone. `decisions.md` (round 25c) says a sculpture that doesn't fit is cropped out and its light stays. Seen at 360, 390 and 430 wide (Night). |
| KD-342 | S4 | Focus at 768x1024 and 1024x768: 75 to 78% of the stones lie behind the email form. Round 30 made that square crop so that no sculpture sits under the UI. The other Scenes lie behind it by up to 26% there. |

**By the written rules, so no finding:** Game's phone crop has no crystals, only their light. Eight more gallery pictures show little or nothing of their subject on a phone.

**Two decisions pull against KD-340.** Round 32b describes Stream's 1536 crop as "a tail of discs at the right edge", and round 25c says UI never sits on the sculpture. With exactly the 1920 framing, about a fifth of the discs would lie under the dock at 1512 by 803, by calculation.

**Not judged:** 2560x1440, and the page after launch, where the email form is gone.

---

## KD-343, READ AHEAD OF ITS PULL REQUEST, 25 DECEMBER (next 935af6e0)

Popups and the license window over a black blur. Read in the code, and measured on the Design shots of run 51778400579. No fix exists yet, so nothing here is passed.

1. **The Design shots show the black license window too.** All three Light states: card #191919 with dark text, as on the owner's PC. The check printed "not judged, this machine draws the blur black". The tester had not reported it.
2. **Why there:** `license.rs` calls `popup::blur_behind` itself. The popups go through `dock::popup_blur`, which keeps to `KALEO_BLUR=off`.
3. **After the trial** `app.rs` returns before `solid::start`, so the license window never turns solid, not even where the app would find that no adapter draws the blur.
4. **The accent call alone doesn't explain it.** Settings makes the same `blur_behind` call, `ACCENT_DISABLED` included. Microsoft's page on `DWMWA_USE_HOSTBACKDROPBRUSH` says nothing about it.
5. **Settings' cover carries the license's texts.** Least text contrast, by calculation: Light over black 6.6 (now 1.0), Dark over white 4.9 (now 1.2). Accent marks at least 4.4, all Scenes.

| Popup, solid, 16 px cells | Cells that are bare fill, within 4 |
| --- | --- |
| Menu | 53 to 56% |
| Search | 59 to 81% |
| Previews | 33 to 45% |
| Control Center | 31% |
| Start's tooltip | 25 to 39% |

A bar of 40 percent gives no verdict in the Control Center or a tooltip. Previews can mislead it: a dark terminal, #0C0C0C, is within 4 of Dark guard over black, and the pictures fill about 43% of the card.

**Not judged:** whether a new glass brings a real blur. The Windows 11 runners draw it black, so only a PC with a graphics card can show it.

---

## EVERY WINDOW IN THE PICTURES, 25 DECEMBER

**Broken in the pictures. Does a real PC do this too?** The license window (black, KD-343), Settings in Light (grey, KD-343), Alt+Tab (empty pictures, and pale text on grey), menus and previews (sharp text behind their own text), Do not disturb (grey, "Waiting for Windows").

478 pictures looked at by eye: 402 of the design run [51778400579](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51778400579) and 76 of the full run [51793807572](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51793807572). Light and Dark, 100 and 125%, text up to 200%.

| Number | Level | What | On a real PC? | Mends it |
| --- | --- | --- | --- | --- |
| KD-344 | S2 | Alt+Tab in Dark over a light window can't be read | Yes, by the code | Lead |
| KD-345 | S2 | Alt+Tab shows no pictures of the windows | Yes, by the code | Lead |
| KD-346 | S2 | With a clear overlay already on screen, the dock and the Island stay over a full-screen window | Likely. List, line 41 | Lane 4 |
| KD-347 | S4 | License window: a white Windows scroll bar | Yes, by the code | Lead |
| KD-348 | S3, open | Menus, previews and names: what is behind shows sharp through them | Not known. List, line 22 | Lead |
| KD-349 | S4, open | Control Center: "Do not disturb, Waiting for Windows" in every picture | Probably not. List, line 27 | Lead |

**KD-344.** Pictures `100-dark-switcher-a, b, c` and the same at 125%, 6 of 6. Titles #F4F1EA on #CFCFD0: 1.4 to 1. The help line and "Backspace to edit" are fainter still. The rule is 4.5. `switcher.rs` takes Windows' Light or Dark and always sends `guard: 0`. It is the only popup that never looks at what is behind it. A working blur over a white window stays white, so it won't help. By calculation Light over a dark window is as bad. Alt+Tab is off until someone turns it on.

**KD-345.** Pictures `switcher-a` and `-b`, Light and Dark, 8 of 8: a plain box where each window should be. Expected: `Switcher.css` calls it "Where the window's live picture is drawn", as in Figma 689:64838. Nothing draws it: the only code that asks Windows for window pictures is the dock's previews and Peek. The previews show real pictures in the same run. No check looks inside the boxes.

**KD-346.** Full screen job, 1 of 1 for this case, 3 lines red. A clear, click-through overlay covers the screen first, as NVIDIA, Discord or a recorder keep one. Then a borderless window fills the screen. At a dock tile Windows finds Kaleo Dock, and the Island still showed 3.3 s later. Without the overlay all four edges are right. The first half of KD-333's case is right too: with only the overlay there, the dock and the Island stay for 10 s. The dock's log says nothing of a full-screen app. **Guess:** Windows gives no second notice while the overlay counts as full screen, so the dock never looks. Source: "A fullscreen game gets the whole screen" (home, FAQ). It is the second half of KD-333. **Read in the code since:** at a start with nothing seen the watch stays Off, and Off never looks at windows again. That fits the guess.

**KD-347.** `text-200-small-screen-license`. `license.css` has no rule for the bar. Settings had the same and has its own bar since KD-332.

**Two known ones seen again:** after glass is turned off and on, or Energy saver goes off, the dock stays Dark in a Light Windows. Those two reds are with the Lead already.

**Looked wrong, is right:** Clock and Search open Light over a white window in Dark. Widgets stand over desktop icons because the test puts them there. Installer pages, previews, tray, hidden icons and all widget cards: nothing cut or crowded.

**Never in a picture, so never seen by me:** nine Settings pages in Light and seven in Dark, the update window, the bell's list, the Island opened, the thank-you after a key. All are in the list.

## FULL RUN 51793807572, UP TO 14:50 UTC

- **KD-329 PASSED on Windows.** "A saved wallpaper that left the library: nothing changes by itself." 26 of 26 wallpaper cases passed.
- **Full screen: 3 red,** all KD-346.
- **NOT JUDGED, now in the list:** a second screen (43), a tray icon's new picture, a white icon, an app that dies (35), Esc with a menu of the taskbar open (34), a real lock (11), a real update (65).
- **Still going:** Design shots, Scenes, Do not disturb, Island pointer, behaviour matrix, Glitch watcher, Performance, First start, the memory jobs.

## KD-343, THE MEND READ ([#386](https://github.com/ZemichaelX/kaleodock-app/pull/386), b9a0ced0)

Read only. Nothing of it had run on Windows when this was written, so KD-343 is **not passed**.

- **As agreed:** 20 percent of the cells and at least 6, previews and Alt+Tab not judged, the license window through `dock::popup_blur`, the black case with `glass-anyway` and no `KALEO_BLUR`, the license pictures judged at 4.5 to 1.
- **KD-350, S2, new with this commit. The license window can get lost behind the browser.** It is no longer on top of other windows. It is also a tool window (`frameless.rs`, `EX_STYLE`), so it has no taskbar button and isn't in Alt+Tab. After the trial there is no dock either. Press "Buy a license", the browser opens over it, and the person comes back with a key and finds no window. Starting Kaleo again doesn't help: `app.rs`, `listen`, only pulses the dock, which isn't there. Read in the code, not seen on a PC. During the trial the dock's menu brings it back.
- **KD-351, S3, open. On a PC where the blur stays black, every start begins black again.** It takes two looks, each 0.9 s after a menu or panel is up. Previews and Alt+Tab are not looked at, and a tooltip rarely decides. So a person who only rests on icons, or closes menus within a second, keeps the black ones. The verdict is forgotten at quit. Read in the code. It matters only if glass made on screen doesn't mend the black.

**Sent on 25 December, 15:00 UTC.** KD-347, 350 and 351 go into #386. KD-344 and 345 go to the Lead: both in and green by 27 December 18:00 (UTC+3), or Kaleo's Alt+Tab and its lines in the app and on the site go away for launch. KD-346 is lane 4's and stands for KD-333's second half too.

## KD-352, FOUND WHILE CHECKING LINE 58

**KD-352, S3. The Network widget in L calls a mobile network "Ethernet".** Read in the code of `next` 935af6e0, not seen on a PC. `local/network.rs` only tells Wi-Fi from everything else. `NetworkWidget.tsx` then writes "Ethernet", the network's name and "Cable" with a speed for everything else. The Control Center does know: it says "Cellular". A VPN that Windows counts as the internet connection would get the same words; that part is a guess. S and M make no such claim. Wanted: "Ethernet" and "Cable" only for a real cable, else "Mobile network" or just the name, and a dash for what isn't known.

## KD-346, THE MEND READ ([#387](https://github.com/ZemichaelX/kaleodock-app/pull/387), dbf5efce)

Read, and the 38 core tests of `cover` run here on this commit: all green. Not run on Windows, so KD-346 is **not passed**.

- **All four points are in it:** it guards from a start under an overlay, it guards again after Windows' closing notice, the script has a second game and an overlay that comes after the dock, and the looks are off the UI thread.
- **Guarding by the overlay alone, not by "busy": right.** The red run's own word from Windows was "quiet time". A maximised window with a title bar or a resize frame still doesn't count as full screen, so a longer guard doesn't send the dock away for it.
- **A dragged window no longer makes looks: right.** A window that grows to the full screen still makes one.
- **KD-353, open, a risk read in the code and never seen. One lost answer ends all looks.** `fullscreen_looked` runs through `with_dock`, which drops the call when the dock is busy ("dock controller busy; event skipped"). Then `fullscreen_look_out` stays at Out, and every later look returns at once, until Kaleo starts again. A notice from Windows only marks it Stale, which doesn't free it. If it happens while a game under an overlay has the screen, the dock may stay away after the game, with the taskbar hidden. Before this commit a lost look stopped the timer, but a change of window still made a look. The line isn't in the CI logs of the last two big runs, but those print the dock's log only for red cases. Wanted: the look is freed also when its answer can't be taken.
- **Not measured: the cost.** NVIDIA's overlay can stay all day, and each window that hides, closes or comes to the front anywhere makes a look on a new thread. The budget is under 1% at rest. No performance case has an overlay.

## #386 AGAIN, WITH KD-347, 350 AND 351 (9f7e8c59)

Read against what was asked, and run here on this commit: the 58 core tests of `glass` and the 85 of the license window, all green. Not run on Windows, so KD-343, 347, 350 and 351 are **not passed**.

- **KD-350, as asked.** With no dock running the license window has a taskbar button and is in Alt+Tab, for every reason the dock is off, because it goes by `gated()`. In every state a second start brings it to the front with the cursor in the key field, and a click on it activates it. After Buy it stays open and goes to the key field. During the trial it has no taskbar button, because Windows' taskbar is hidden then.
- **KD-351, as asked.** `blur.json` in the app's own folder holds the version, the Windows build and each graphics driver. The next start is solid from the first popup, and any change has it judged anew. A screen that went dark around the popup gives no verdict, so a film that fades out isn't written down.
- **KD-347, as asked.** Settings' bar, by the code. The picture will show it.
- **The new Windows cases test the right things:** the taskbar button, Buy, a second start, Alt+Tab, a real paste each time, a half covered window, and the restart with and without another version. They cover the end of the trial and the trial itself, not a key that was turned off or released.
- Nothing new found in it.

## THE HERO CROPS AGAIN ([site #50](https://github.com/ZemichaelX/kaleodock-site/pull/50), 6ba112f)

Built here with the email form, looked at before and after launch: Stream at 6 sizes from 1280x720 to 1599x900, Focus at 6 from 768x1024 to 1194x834, Night and Chill at 360, 390 and 430 wide.

- **KD-340 PASSED.** The discs are found whole in the 1536 crop (before: not found) and stand clear of the text, the form, the chips, the widgets, the keys, the hint and the dock at all six sizes. Tightest at 1280x720: 12 px from the chips, 9 px above the dock.
- **KD-341 PASSED.** No cut moon, no gold speck, no cut stone at 360, 390 and 430 wide. The horizon's glow and the sunbeams stay.
- **Text on the new pictures:** the site's own contrast check through all Scene changes at 390x844, 360x780 and 1280x720, Light, before launch: 14966 measurements, 0 failing. Slower steps and a faster machine than in CI, whose own 40 contrast jobs were still queued.
- **KD-342 PASSED** at the two sizes it was reported for, 1024x768 and 768x1024: nothing lies over the stones.

| No. | Severity | What | Count |
| --- | --- | --- | --- |
| KD-354 | S4 | Stream's short crop: the left end of the discs looks cut out. The pane behind the front disc ends in a straight upright edge, and the half disc in front of it stops in a haze. The 1920 picture has the same pane, but there its light runs on into the background; the short crop's background is plain, so the edge shows. | every size from 1280 to 1599 wide |
| KD-355 | S4 | Focus on an upright iPad: the stones are cut by the screen's right edge, 86 to 87% are in. New with this commit: before, they were whole, behind the form. The new check looks only at 768x1024 and asks for 90%. | 820x1180 and 834x1194; whole at 810x1080 and 768x1024 |
| KD-356 | S3 | The upright Glass choice lies over the clock card and cuts its "Alarm 07:00" to "Alarm 07". Not from this pull request: the live site does it too. | every width tried from 1024 to 1279, and live at 1194; not at 1280 |

## KD-357, FROM LANE 5

**KD-357, open, no severity yet.** After a start, the dock's first look at the wallpaper hung for over 10 seconds, once, on the test machine (job 160133229281, read by lane 5). Until such a look ends, the dock keeps the ink of Windows' own light or dark setting, which can be hard to read on the wallpaper. The cause isn't proven. The orchestrator accepts that red as one slow look of the runner. It is line 73 of the real PC list, so a real PC decides. [#388](https://github.com/ZemichaelX/kaleodock-app/pull/388) writes down which half was slow.

## PICTURES OF RUN 51793807572 (job 160133229568, `next` 935af6e0), POINTED OUT BY LANE 4

- **KD-359, S3. The dock is dark in Light Windows after a start.** At 125% the dock is dark grey with light text over the light wallpaper, 1 to 2 seconds after its start, in 2 of 3 pictures (`125-light-tray-a-tiles`, `125-light-tray-d2-wired`). The third was taken two minutes after its start and is light. At 100% it is 0 of 11, and in two older runs 0 of 24. The text can be read. Does a real PC do this too? Line 73.
- **KD-360, open, no severity yet. A widget's title reads through the Island.** `100-light-widgets-island-launched`: the Stopwatch widget's title stands across "Launched". The runner draws no blur, so a real PC decides. Line 74.

## KD-353, THE MEND READ ([#387](https://github.com/ZemichaelX/kaleodock-app/pull/387), 1dc9f799)

Read, and the 40 core tests of `cover` run here on this commit: all green. Not run on Windows, so KD-353 and KD-346 are **not passed**.

- **As asked.** The look is kept beside the dock's controller, so it is freed also when the dock is busy, and the dock looks again as soon as it is free. The new core test covers all three states a look can be in.
- **No Windows case, and none needed for launch.** The dock can't be made busy on cue. It now says so in its log.
- **Left as it was:** the one question asked at a start can still be lost while the dock is busy. Nothing stays stuck then, but the dock wouldn't guard until the next notice.

## KD-344 AND KD-345, THE MENDS READ ([#390](https://github.com/ZemichaelX/kaleodock-app/pull/390), 6a3760ad)

Read only, nothing run. The design run is 51806930680. **Not passed.**

- **KD-344, as asked:** it looks at what is behind it as every popup does, takes the tone and the guard, and turns solid with the others. The cases measure titles and help line at 4.5 over white and over black.
- **KD-345, as asked:** Windows' own live pictures, as in the previews. A minimised window has its icon at 40 px. The cases check the colour in the boxes and that the pictures move with the filter.
- **KD-358, S3. With many windows Kaleo's Alt+Tab is cut at the bottom.** Said in the pull request itself, and it was so before. There is no scrolling, so the last rows and the help line are off the card, and a window there can be chosen unseen. By calculation from the 13th window at 1920x1080 and 150%, and from the 17th at 125%.

## KD-352, THE MEND READ ([#392](https://github.com/ZemichaelX/kaleodock-app/pull/392), 6fda271a)

Read, and run here on this commit: 1,390 page tests of the local widgets and 8 Rust tests of its network reading, all green. Not run on Windows, and the test machine has neither a mobile network nor a VPN, so KD-352 is **not passed**. Line 58 stays open and now has the VPN in it.

- **As asked, by the code.** Wi-Fi, "Ethernet" and "Cellular" as in the Control Center. "Cable" and its speed only for a real adapter. A VPN had the wrong name too; now the widget names the Wi-Fi or cable under it, else "Internet".
- **The one difference left is no fault:** with Wi-Fi on but unused and the PC online by mobile network, the Control Center's first tile is the Wi-Fi switch and says "Not in use", the widget says "Cellular". Both are true.

## 25 DECEMBER, 18:50, THE ORCHESTRATOR'S WORD

- **Given out:** KD-354 to 356 and square crops for Stream and Chill to the Site Builder, for a small pull request after #50; KD-358 to lane 3; KD-359 with KD-357 to lane 5. KD-360 is judged on the owner's PC, line 74.
- **KD-361, S4, open, found by the orchestrator, with the Lead.** Page process recycle, lock (job 160133229595, `next` 935af6e0): all ten recycles are right, the last step is red. A new page process that crashed within seconds of a recycle was logged as "page process ended beside a recycle" (reason 3, exit code -1) for the dock, the Island and the popup, and not counted as a crash. The page came back. Read in the log by me too. Wanted: a page process that is the new one counts as a crash, whatever the clock says.
- **Closed by [#377](https://github.com/ZemichaelX/kaleodock-app/pull/377), and right in the log:** after transparency effects or Energy saver go off and on, the dock comes back in the very colour it had (job 160133229568: #F4E4C6 twice over the light wallpaper, #7B5C2B over the dark one). KD-359 is another case: the first seconds after a start.

## KD-358, THE MEND READ ([#390](https://github.com/ZemichaelX/kaleodock-app/pull/390), 9be43c63)

Read, and run here on this commit: the 22 core tests and the 9 page tests of the switcher, all green. And a test of my own on its page: 13, 20 and 30 windows, with room for 1 to 5 rows, forwards past the end, twice round backwards, and while a filter leaves fewer and fewer. The chosen window always shows, never more rows than fit, and a picture box only for windows that show. Not run on Windows, so KD-358 is **not passed**.

- **As asked, by the code.** It shows whole rows only, always with the chosen one, and the help line says which ("5 to 16 of 17"). Popups don't grow with Windows' text size, so the count of rows holds there too.
- **The design case** has 18 windows at 100% and 125%, in Dark. 150% is only covered by a core test of the rows, so it goes to line 28.
- The switcher takes no mouse, and nothing of ours says it does.

## KD-359, THE CAUSE AND THE MEND ([#394](https://github.com/ZemichaelX/kaleodock-app/pull/394), 7fc39318)

**My words were wrong in one point: it isn't about the first seconds after a start.** Lane 5 found the cause, and the code fits it. Where neither tone could be read as it was, the dock took the one that needed less extra glass, and that is nearly always Dark. That began as soon as the tray reached a dark spot in the wallpaper: at 125% from 762 px on. So one more tray icon can turn a light dock dark at any time, on a real PC too, and it stays dark. Why the third picture was light isn't proven; its tray was probably shorter.

The second commit, f388f59b, changes only the design case; count from that one.

Read, and the 45 core tests of `glass` run here on this commit: all green, among them one with every tray length and one with an unread wallpaper. Not run on Windows, so KD-359 is **not passed**.

- **As asked.** The tone comes from the wallpaper along the whole dock, or from Windows' own light or dark setting where it can't be read. The tray and the widgets only make the glass thicker.
- **The design case** looks for five seconds from the dock's first picture, at 100, 125 and 150%, and has a wallpaper on which the tray grows over a dark band. It says NOT JUDGED if the tray never reaches it.
- **KD-357 isn't mended by it.**

## THE WAVE OF GROUP 12: SMOKE IS RED (run [51807930879](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51807930879), e0f6b731)

The build, the checks and both Taskbar safety jobs are green. Smoke, Apps in the dock and the Glitch watcher are red. All three were green in the last full run, [51793807572](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51793807572). The rest was still running when I read it.

- **KD-362, S3. Settings can end up behind another window.** With Settings open, a choice of Settings, Widgets or Scenes in the dock's menu has to bring it forward. In 4 of 6 tries it wasn't in front at the library within 5 s: 1 of 3 in Smoke (160187519500), 3 of 3 in Apps in the dock (160187520000). In the last full run it was right 6 of 6 times. A real PC can do it too, by the code. Around it: move or minimise the window that covers it.
  - By the code: the closing menu gives the keyboard back to the program that had it, on another thread, while Settings comes forward. That was so before. [#383](https://github.com/ZemichaelX/kaleodock-app/pull/383) (KD-337) now looks whether that program is in front and, if not, switches to it a second way, so it covers Settings. That this is what happened in these runs isn't proven: the log lines that would show it weren't printed.
  - The mend is in draft [#396](https://github.com/ZemichaelX/kaleodock-app/pull/396) (948227d9), and [#397](https://github.com/ZemichaelX/kaleodock-app/pull/397) (dd368023) on top makes the second switch give way. Read, and the 15 core tests of the tracker are green here at dd368023. Not run on Windows, not passed.
- **KD-366, S3, not proven. A dark strip on the old edge as the dock changes edge.** Glitch watcher (160187519849): in 1 of 11 changes, Bottom to Top, the job reports 48 px on the old edge and 70 px of dock on the new one in the same frame. The two pictures it kept don't show both at once: one has the strip and no dock at the top, the next has the dock and no strip. So it is either one frame of something dark on the old edge or a slip of the check. The strip has the dock's own colour (#16171C), without the shadow a resting dock has. Does a real PC do it too? Line 76.
- **KD-367, S3, found by lane 5 in the code, not seen.** With Settings in front, closing the dock's menu or the Control Center with Esc gives the keyboard to the program behind, which then covers Settings. Mended in #397. Line 75.

## SITE #51 ([#51](https://github.com/ZemichaelX/kaleodock-site/pull/51), d4f7aab)

Built here and looked at in 80 views: 10 sizes from 768x1024 to 1512x803, before and after launch, the desktop, Focus, Stream and Chill.

- **KD-356: PASSED.** In all 48 views from 1024 wide the Glass choice touches nothing, and "Alarm 07:00" is whole. The other four Scenes only by the Site Builder's own check. The live site keeps the fault until #51 is merged.
- **KD-355: PASSED.** Focus's stones are whole at 820x1180 and 834x1194, and at the other sizes.
- **The square crops for Stream and Chill: PASSED** for being whole, on screen and clear of texts, widgets and dock. At 768x1024 and 810x1080 the corner of their box meets the last chip; in the 768x1024 pictures nothing of them is covered. On landscape tablets the Scenes hint lies over part of Stream's discs and Focus's stones, and over Chill's stones where it still shows there.
- **KD-354: STILL OPEN, S4, much better.** The upright edge is gone. A slice of the half lens is still there at the left end, inside the front disc's rim and cut straight. It shows at 1512x803 and 1280x720, and at the right end of the new square crop.

New, all older than #51 but the second:

- **KD-365, S4.** The hint "That's Scenes. Alt + 0 brings your desktop back" lies over the end of the Scenes keys, and "Alt + key" is gone: 65 px at 768x1024, 25 at 810x1080, 16 at 820x1180, 2 at 834x1194. The live site has it too, at the same four sizes.
- **KD-364, S4.** Chill's stone in the square crop has a pale rim around it, like something cut out, plainest at its upper right. The larger crops don't have it.
- **KD-363, S3. Four texts below 4.5:1 (3:1 for large ones) at tablet sizes, also once the Scene has settled.** CI doesn't run these sizes. #50's build has the first two rows as well; I didn't run the third there, the Site Builder did.
  - 1194x834 before launch, Night: the Weather card's "64°", "New York" and "Partly cloudy". They read 1.68, 2.52 and 4.49, during the switch from Chill and after it. Three runs, the same each time. The Site Builder's list doesn't have this one.
  - 1024x768 before launch, Code: the chip "Windows 10 and 11" (3.90) and the dock's "ENG" (4.43).
  - 820x1180 after launch, Game: "14-day refund, no reason needed" (2.11).

Not looked at: #51's CI (it is a draft), its preview on Vercel, Safari and a real tablet.

## 25 DECEMBER, 19:55

- **Two numbers changed places.** KD-362 is the Settings window that ends up behind another, KD-365 the site's Scenes hint over the keys. The sections above are changed.
- **KD-362** is with the Lead and lane 5, with three asks: the check in two halves with a picture and a log line, a reading of what can cover Settings or lose its page, and Smoke three more times on e0f6b731. The wave doesn't land on `next` before it is read.
- **KD-346: PASSED on the test machine**, at e0f6b731 (Full screen job 160187519957, its log read). Under a clear overlay, on before the dock or after it, nothing of Kaleo or of Windows' taskbar was over the full-screen window in 47 or 48 looks, and dock and Island were back within 22 ms. The job goes red with the fault put back. **Line 41 stays open:** a real overlay on a real PC. A second screen was not judged.
- **KD-337** was not judged in this run: its Task Manager case needs line 33.

## KD-368, THE MEND READ ([#399](https://github.com/ZemichaelX/kaleodock-app/pull/399), d7ac328c)

S1, found by the orchestrator. A menu with a black blur was open and the dock never noticed, so the solid card of KD-343 never came. **I read #386 twice and missed this.**

- **The cause fits the log** (Design shots of #390, 160179408138, case 100-black-blur): the menu read its look at 16:13:37.267 and the Island at 38.194, and there is no `popups: blur` line in the whole job.
- **One word is too strong.** The Island doesn't look once a second. It looks as it shows and when the window under it changes: in that log 0.05 to 10 s apart. So the check of the blur is lost where that falls before the check ends, about a second after the menu opens, and not nearly always. How often on a real PC isn't known.
- **The mend does what it says.** Of all that reads the screen, only the menu, the panels, the previews, the tooltip and the dragged icon use the popups' window, and only they end the look now. The Island, a toast and Settings return before anything is changed. I found no other caller and no hole.
- It compiles for Windows with its test. The test itself only runs on Windows, so it has not run here. **Not passed:** case 100-black-blur has to be green, then line 15.

## THE SECOND WAVE (run [51820677478](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51820677478), b9e338bf)

From e0f6b731 with #399, #396 (b0943538), #397 (6ef75088), #394, #393, #398, #388 and #391. I merged the same eight here before the Lead did: no conflict, the 1,231 core tests are green, and the app compiles for Windows with its tests.

- **KD-362:** lane 5 found that it is the window and not the page: "Widgets, then Settings" fails too, and it never changes the page. The log line that would prove the cause comes with this wave. Lane 5 would call it S2.
- **KD-366** is lane 2's: the check's own backdrop moved with the work area (#398). Open until a run with #398 is clean and line 76 has shown no strip.
- **The first wave's other reds, logs read:** recycle, lock (160187519995) is KD-361 again. Popup corners (160187520115) has 0 of 72 corners off, and only the upload of the pictures failed.

## KD-369, S3: A FOREIGN WINDOW'S TEXT RUNS THROUGH THE LICENSE WINDOW

**Does a real PC do this too? Not known: line 77.** Pointed out by lane 5. Seen by me in 4 pictures of #390's design run (job 160179408138), plainest in `100-dark-license-c-trial-over`: under "Your 7 days are up" the sentence of a Windows message box behind the card runs through "Your Windows taskbar is already back". The Dark ones are the worst; in Light it is fainter. `docs/architecture.md` ("What can be read decides") says popups lie on Windows' own blur; here there is none.

- **The contrast check can't see it.** It measures ink against the ground, and by lane 5's reading the faintest text has 6.26:1. Two lines of text on top of each other are still hard to read.
- **Why on the runner (corrected 21:00):** the test switches the blur off for these pictures itself (`KALEO_BLUR=off` in `design.ps1`), because this machine draws it black. So the pictures prove no fault of the app. My first text said Windows did it. S3 holds only if line 77 shows it on a real PC.
- **Why it could still reach a buyer, a guess:** by the code the check of the blur only knows black. Glass with no blur at all counts as real (`judge` in `glass/blur.rs`), so nothing turns solid. And the license window's own blur isn't looked at. Which PCs have no blur with transparency effects on isn't known.

**[#400](https://github.com/ZemichaelX/kaleodock-app/pull/400) (0bd6b69e, lane 5), read:** the license card's check sets its own scale and tone, which mends the red "440 wide" in #390's design run, and a look at the blur that is dropped is logged with its reason. As asked, no change to what the app does. It merges with the second wave (b9e338bf) without a conflict and isn't in it. In that wave the "440 wide" case can be red once more for that reason alone.

**The second wave has a new run: [51821602055](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51821602055) at 7a367518.** The Lead landed #400 on top and cancelled 51820677478 before any job had started. Between b9e338bf and 7a367518 only #400's two files differ, so what I tested for the wave still holds, and "440 wide" should be gone.

## #390 AND KD-370, 25 DECEMBER, 20:50

**The four calendar reds in #390's design run come from one refusal.** The check reads its calendar from GitHub's file server, which answered 503 at 16:51:43.846. The link was never kept, so the three looks after it had no calendar either. Neither #390 nor the test machine is to blame.

**KD-370, S4: a calendar's server is down, and the widget blames the link.** Found by lane 3, confirmed in that log. At a 503, Next event says "That link did not load. Check that it ends in .ics and is the secret address", though the link may be fine. Mend: [#401](https://github.com/ZemichaelX/kaleodock-app/pull/401) (a58016c2). Read: at 429 and 5xx it now says the server has a problem and to try again in a few minutes; 4xx and a redirect still point to the link. 2,418 widget tests are green here, and the app compiles for Windows with its tests. Not run on Windows, so not passed.

**[#390](https://github.com/ZemichaelX/kaleodock-app/pull/390) at 8897750d.** Lane 3 found two faults by looking at its pictures: a white window had no edge on the light card, and a card under a resting pointer lit up beside the chosen one. Both mends read, 10 switcher tests green. To be judged by the pictures of run [51820434339](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51820434339), the first with 18 windows, still queued. How the blur looks behind the switcher is NOT JUDGED: line 28.

**It no longer merges with the second wave (7a367518).** One conflict, in `popup_blur.rs` against #399. "switcher" has to go into both lists there, BLURRED and the new IN_WINDOW. Lane 3 knows.

## THE FIRST WAVE'S DESIGN SHOTS, 25 DECEMBER, 21:00 (job 160187519930, e0f6b731)

404 pictures. I opened all at 100%, the text size ones of Settings and the license window, and all that differ from the design run I read in round 2J. Not opened again: most widgets, tray, edge and 125% pictures, which differ by less than 3%.

**KD-371, S4: Settings in Light is grey, not off-white. Does a real PC do this too?** Not known: line 60. In all 7 Settings pictures the ground is #D9D8D6 where the token is #F8F6F1 (`--kd-page-raised`). Before KD-343's mend it was #A6A5A3. Every text can be read.

- **Cause, by the code:** Settings' 85% cover lies over a black blur, and nothing turns Settings solid where the blur stays black, as the menus and panels do since #386. It is the only one of these windows that ignores the test's switch, so it alone shows the black.
- **Who could see it:** a PC that draws the blur black, as the owner's did behind the license window. Lane 5 offers the mend.

**Red, both known:** `100-black-blur` is KD-368 (#399). "The card is 440 wide" was the check's own fault (#400). So KD-343 and KD-351 are still not judged on Windows.

**NOT JUDGED: 151 popups,** while the job's last line said "0 judged nothing". That line was wrong. Lane 5 mended it in #400 at 6a897f9c, which is later than the second wave's 7a367518, so the running job will say 0 again. Place: the owner's PC, lines 15 and 77.

**Still there:** Kaleo's Alt+Tab in Dark over a light window can't be read (KD-344) and its boxes are empty (KD-345). #390 isn't in the second wave either. It is off until the user turns it on.

**Never in a picture:** Settings in Dark, and the license window in Dark at 125% and at larger text sizes. A gap, not a pass.

**Decided by the orchestrator (25 December, 20:42).** Lane 5 mends KD-371 in a pull request of its own, not in the running second wave. Settings and the license window get the check the popups have. Where the blur is black both go solid, and one black blur found anywhere settles it for all and is remembered. Where it is real, nothing changes in the look. The missing pictures come with it: Settings in Dark, the license window in Dark at 125% and at text sizes 150% and 200%.

To check when it comes: a look at Settings or the license window must not drop the one at an open menu, or KD-368 is back. #401 (KD-370) lands with the next wave. #390 waits for run 51820434339 and for "switcher" in IN_WINDOW.

## #390 WITH THE SECOND WAVE IN IT (c9d25475), 25 DECEMBER, 20:45

**The merge is right.** Against a plain merge of 7a367518 and 8897750d only `popup_blur.rs` differs: "switcher" stands in both lists, and #399's test names it. On this commit 4,056 page tests and 1,233 core tests are green, and the app compiles for Windows with its tests. Not run on Windows, so KD-344, 345 and 358 are **not passed**: run 51820434339 on 8897750d is the first to show pictures.

## KD-371, THE MEND CHECKED ([#402](https://github.com/ZemichaelX/kaleodock-app/pull/402), 391078e5), 25 DECEMBER, 21:00: STILL FAILING FOR SETTINGS

**Settings stays grey.** I built the page and opened it in Chromium with the core answering "solid" for these windows, over black:

| Window | Not solid | Solid | Should be |
| --- | --- | --- | --- |
| Settings, Light | #D9D8D6 | **#D9D8D6** | #F8F6F1 |
| Settings, Dark | #0D0E12 | **#0D0E12** | #181A1F |
| License, Light | #D9D8D5 | #F8F6F1 | #F8F6F1 |
| License, Dark | #0C0E11 | #181A1F | #181A1F |

- **Cause:** `settings.css` counts on the "solid" rule coming later. In the build it comes earlier, because the stylesheet of Settings is loaded after the main one. Both weigh the same, so the 85% cover wins. `license.css` shuts its own rule off when solid and is safe.
- **Older than this mend:** with Windows' transparency effects off or Energy saver on, Settings keeps the 85% cover as well, while its Glass page says "everything is solid".

**Right, by the code:** each window has a look of its own and none ends another's, so KD-368 doesn't come back. One black blur found anywhere is shared, written down, and turns what is open solid. No verdict while another window is in front.

**The two limits lane 5 chose, measured:** Settings and the license window only decide where a fifth of what is behind and half of what is around is brighter than about 150 of 255; a menu does from 14 on. A real blur is called black only at 13 or darker under light spots. So a wrong "black" is very unlikely. The price: over a dark wallpaper these two stay undecided until a menu finds it.

203 page tests, 63 glass tests, the types and the Windows compile are green. Not run on Windows.

## KD-371 RECHECKED ([#402](https://github.com/ZemichaelX/kaleodock-app/pull/402), 1e58ab82), 25 DECEMBER, 21:10

**The page half holds.** Same steps on both commits: Settings now draws #F8F6F1 in Light and #181A1F in Dark when solid. Not solid, the license window and high contrast are all unchanged. 325 page tests green, one of them new: it fails on the old stylesheet. Between 391078e5 and 1e58ab82 only the stylesheet and that test changed, so what I read in the app's own code still counts.

**Not passed yet:** nothing of #402 has run on Windows. Needed: Design shots `100-black-blur-by-settings` and `100-black-blur-by-license`, then line 60.

**KD-372, S4: Settings stays see-through with Windows' transparency effects off or Energy saver on.** Its Glass page says then that "everything is solid". Older than #402, same cause as above, shown in the built page and not on Windows. #402 mends it in the page. No Windows test has this case, so it is NOT JUDGED: line 61, lane 5.

**KD-372's Windows case (#402, 8cabaf71), read: it would be red without a fault of the app.** Only `design.ps1` changed since 1e58ab82. The case opens Settings over black in Light and over white in Dark. But Settings picks its tone from what is behind it: run here on this commit, it is Dark over black and Light over white, in either Windows theme. The case then compares with the wrong colour. Lane 5 knows, with two ways out. The new pictures of Settings in Dark need the same look: is the window really Dark there? KD-372 stays NOT JUDGED.

**Mended at 078631bd, read.** Only `design.ps1` changed. The case now sets Kaleo's own tone before the dock starts, checks in the log which tone Settings opened in, and goes back to Auto afterwards. The Dark pictures of Settings do the same. By reading, no hole left. Not run on Windows: KD-371 is not passed, KD-372 is NOT JUDGED.

## THE FIRST WAVE IS OVER ([51807930879](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51807930879), e0f6b731), 25 DECEMBER, 21:15

Its logs read by me: Scenes 160187519439 green, 20 of 20. Do Not Disturb and Warm screen 160187519496 green, 22 of 22, none unjudged.

**Cancelled on the orchestrator's word, so NOT JUDGED in this run:** Performance (160187520088, 51 minutes in: hover after 3 minutes idle, the hang detector, the owner's memory check and memory with widgets waiting for room never ran) and the Dock behaviour matrix (160187519899). Place: the second wave's run, 51821602055.

## THE SECOND WAVE'S FOUR JOBS ARE GREEN ([51821602055](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51821602055), 7a367518), 25 DECEMBER, 21:45

Logs read by me: Smoke 160232837018, Taskbar safety 160232837182 and alongside TranslucentTB 160232837199, Apps in the dock 160232837813. Quit, End task, End process tree, both processes killed, trial over and uninstall while running: the taskbar comes back each time. Page process recycle with the lock (160232837584), red in the first wave, is green.

**Not judged in Apps in the dock, 3:** a new picture of a tray icon, a white tray icon's well, an app that ended without taking its icon away. This Windows doesn't tell of them.

**Red: A Scene's wallpaper (160232837172), 1 of its cases.** "Go back leaves the question open". The log says the toast was shown after 624 ms with its size laid out. The test's one look at it took 5.4 s, longer than the 5 s it allows, and found no button. The toast was still up. The user's own wallpaper came back in every other case. The same case passed in the first wave (160187519474): once in two runs. So the case is NOT JUDGED here, and the test should look a second time while the toast is up, as the tile case does. Place: the next run. Owner: lane 3.

## #390's PICTURES (run 51820434339, 160217454966, on 8897750d), OPENED BY ME

- **KD-358 FAILS.** With 18 windows, at 100% and at 125%, Windows' own Alt+Tab is in the picture, not Kaleo's. 2 of 2. Kaleo's wasn't up within its 250 ms.
- **KD-344 and KD-345 PASSED on the runner:** titles and help line are easy to read over white and over black, each window has its picture, in the 28 other pictures. The card has an edge on a white window and only the chosen card is lit.
- **NOT JUDGED:** the blur behind the switcher. The pictures are made with the blur off. Line 28.
- **The mend, 9b735c78, read:** pictures are asked for after the switcher shows, and only for cards in sight. It compiles for Windows here. The cause is read from the code, not measured; the next run prints the times. Not run on Windows.
- **A red of the test's own:** `100-license-found-trial-over a-second-start: the card is 440 wide (440 px)`, here and in the first wave. The card is right. The test still divides by the 125% of the case before it.

## KD-373, KD-362, AND THE INSTALLER'S PICTURES (second wave, 51821602055)

- **KD-373, NOT JUDGED:** "Go back leaves the question open" in A Scene's wallpaper, as above. [#403](https://github.com/ZemichaelX/kaleodock-app/pull/403) at 0910b146, read: it starts UI Automation on the desktop before the first toast, and times it. Then the next run says whether the start or the toast is slow. It changes only test scripts. Both slow looks so far were a script's first one. Not proven: the first wave's first look at the same place wasn't slow. Owner: lane 5. Line 78.
- **KD-362, green in both jobs that test it:** Settings in front at its page 10 of 10 in Smoke and 10 of 10 in Apps in the dock, the other program got the keyboard 0 of 20 times, and in Smoke Settings kept its place after Esc 10 times (KD-367). NOT PASSED yet: the three further Smoke runs asked for, then line 75.
- **Installer pages 160232837227:** all 29 pictures opened by me: 100 to 200%, elevated, uninstall, no WebView2. Nothing cut, black, grey or hard to read. The three Settings pictures of Smoke are right too, all in Dark.
- **Line 5 stays open:** #389's case isn't in this wave.

## THE THIRD WAVE, TRIED HERE BEFORE IT STANDS (25 December, 21:55)

Decided: from 7a367518 with [#402](https://github.com/ZemichaelX/kaleodock-app/pull/402) 078631bd, [#401](https://github.com/ZemichaelX/kaleodock-app/pull/401) a58016c2, [#390](https://github.com/ZemichaelX/kaleodock-app/pull/390) 9b735c78 and [#403](https://github.com/ZemichaelX/kaleodock-app/pull/403) 0910b146 once green. Checks, Windows build and Design shots only.

- **#402 and #390 clash in `popup_blur.rs`.** Taking one side whole would leave an open switcher see-through over black, or undo #402. The Lead has the way to join them. Joined so, it compiles for Windows and 4,064 page tests and all core tests are green here.
- **KD-358 has to come up as Kaleo's switcher with 18 windows at 100, 125 and 150%** before 27 December 18:00, or the switch goes away for launch. The case has no 150% yet; lane 3 was asked.
- **KD-373:** the red is accepted as one slow look of the runner. #403's timing is first seen in the full run on `next`, since this wave has no Scenes jobs. Line 78 stays.
- **#390 at 668d476b, read:** the 18 windows at 150%, Dark, added in `design.ps1` alone, with the same checks as at 100 and 125%. Only the case is new, so what was tried on 9b735c78 still counts. Run 51830855714 is on 9b735c78 and shows 100 and 125% only.
- **The third wave's merge at f0918dba is right** (7a367518 with #402, #401 and #390 at 9b735c78): the same tree as my own merge of these commits, so the results above count for it. #403 and 668d476b still to go on. Not run on Windows.

## SITE #52 ([#52](https://github.com/ZemichaelX/kaleodock-site/pull/52), b34fcdc, on top of #51), 25 DECEMBER, 22:00

Built here. 80 views as for #51 (10 sizes, before and after launch, the desktop, Focus, Stream and Chill), and the contrast tool at tablet sizes.

- **KD-365: PASSED.** At 768x1024, 810x1080, 820x1180 and 834x1194 the hint stands 16 px above the Scenes keys and reads whole. Nothing overlaps in any of the 80 views.
- **KD-354: PASSED.** The pale slice is gone. The front disc ends on its own curve at 1512x803 and in the square crop; its far edge is soft when enlarged, and at real size it reads as a disc.
- **KD-364: PASSED.** Chill's stones have no pale rim.
- **KD-363: three of the four texts PASSED, one STILL FAILING.** All Scenes, 0 failing at 820x1180 before and after launch, 768x1024 after and 1194x834 before. The chip at 1024x768 passes. What is left is the dock's "ENG" over Code at 1024x768: 4.43 where 4.5 is asked, the same before and after launch. The text already has the brightest ink, so only a darker ground helps. As a remainder S4.

Not looked at: 1194x834 after launch and CI's five sizes for contrast, the preview on Vercel, Safari, a real tablet.

**The third wave's run is [51832824294](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51832824294) at be772329:** f0918dba with 668d476b (the 150% case) and #403 at 0910b146. Checked: only test scripts differ from f0918dba, and both are in whole. Checks, Windows build and Design shots only.

## MORE OF THE SECOND WAVE (51821602055), 25 DECEMBER, 22:05

- **KD-374, NOT JUDGED: Performance is red (160232837618), and most of it never ran.** After 45 s with 21 widgets the script looked once for the dock's network tile, through UI Automation, didn't find it and stopped. No picture shows whether the tile was there. The same look passed in the first wave: once in two runs. It is the script's first look through UI Automation, as in KD-373, so the look is the likely reason, not proven. The script should look again for some seconds, and keep a picture when it finds nothing. Not judged because of it: memory in use, ten minutes after the start, hover after 3 minutes idle, the hang detector, the owner's memory check. The first wave was cancelled before most of these. Place: Performance run again on 7a367518, or the full run on `next`. Owner: the Lead.
  - Judged in the same job and clean: idle CPU 0.05 to 0.14 % for the plain dock, 0.09 % with 21 widgets; memory with widgets waiting for room 52 to 75 MB (limit 150), the waiting ones add 4.1 MB at most (limit 5); no UI stall over 250 ms.
- **KD-366: the clean reading is there.** Glitch watcher 160232837835 is green: "refused 7 moves, stood elsewhere 0 times", 0 frames with the dock on the wrong edge. PASSED on the runner, line 76 stays open for a real PC.
- **KD-346: PASSED on the runner, the second time.** Full screen 160232837742 is green: under a clear overlay the first game, the second after it, and an overlay that started after the dock. A real overlay is line 41. Not judged there: a second screen.
- **KD-337 and #391's lost ask:** neither came up in this run (0 lines each in the logs), so nothing new. Line 33 stays.
- **The Windows taskbar tile 160232837738:** 10 passed, 1 not judged (Esc with a taskbar menu open).
- **Glitch watcher, popup corners 160232837590:** green.
- **KD-374's mend, [#404](https://github.com/ZemichaelX/kaleodock-app/pull/404) at 82eedbcc, read:** the script looks again for up to 10 s, says how long it took, and with no tile it is still red, with a picture and the names it saw. Check scripts only. Not run on Windows.
- **A second mend for KD-374, [#405](https://github.com/ZemichaelX/kaleodock-app/pull/405) at ec2a012b by lane 5, read, and the better one:** it goes on measuring everything else and is red at the end, and it asks again only while the page has given no button at all. Wanted with it: a picture in the log when the tile isn't found. The Lead decides which of the two goes on. Not run on Windows.
- **#405 goes on, now at 2a6d65d4; #404 is closed.** Read: at the first answer without the tile it takes a picture of the dock and prints it into the log. The mend holds as read, not run on Windows. KD-374 stays open until the readings it took along are judged.

## ISLAND POINTER IN THE SECOND WAVE (160232837688), 25 DECEMBER, 22:15

- **KD-375, NOT JUDGED: the gap between two capsules at 175 %.** The job is red for it. The test switched Do Not Disturb on to make the second capsule, and the Island didn't show it within the 30 s the script waits. Windows' own answer to that switch took 121 s, as it did at the other scales in both waves, where the capsule still came within the 30 s. Once in two waves, on the same product code (nothing in Do Not Disturb, moments, the tray or this script differs between e0f6b731 and 7a367518). In the log the dock was still waiting for Windows, and it shows only what Windows has confirmed. So the runner's slow Windows is the likely reason, not proven. The wait of 2 min 15 s for Do Not Disturb is approved, so the script should wait as long, and say how long it took. Place: the job again on 7a367518, or the full run on `next`. Owner: lane 4.
- Judged and clean: 288 checks beside the Island at 100, 125, 150 and 175 %, 33 in the gap at 100, 125 and 150 %, 42 as a program not run as administrator. No UI stall.
- Known, by hand only: the pointer over an administrator's window.

## THE SECOND WAVE'S DESIGN SHOTS, 25 DECEMBER, 22:30 (job 160232837642, 7a367518)

Red: 2 failed, 3 not judged. 430 pictures. I looked through the popups, the edges, search, Alt+Tab, tray, widgets, Island, toast and text size ones, small, on sheets.

- **KD-368: PASSED on the runner.** With a menu open over a white window the blur is found black, the glass is made anew, found black again, and the popups go solid while the menu is still open. Menu, app menu, previews, tooltip, Control Center, clock and Alt+Tab read at 7.64 to 1 or more, and look clean in the pictures. **KD-343's safety net** is proved there too. The real thing is line 15.
- **KD-351: PASSED on the runner for what it asks.** The finding is written down with the app's version, Windows' build and the graphics driver, and the next start says "blur stayed black at an earlier start so popups are solid". That start's first popup was never seen, see KD-376.
- **KD-371, still there as expected:** the license window grey beside the solid popups (#D7D7D4, 5.72 to 1), Settings grey in all its pictures. #402 is in the third wave.
- **KD-376, S4, lane 5.** `100-black-blur-again`: the first popup of the second start never came. The pointer went onto Mail before "popups ready" and moved only once. Found by the orchestrator.
- **KD-377, S4, lane 5. The dragged icon's label keeps the tone it got at the dock.** The label's Light or Dark is read once, when the drag leaves the dock (`ghost` in `flyout.rs`), and the area read still holds a piece of the dock. After that only its place changes.
  - Seen three times in this run: Light over a black window (`100-popup-d`, 6.25 to 1), Dark over a white window (`100-dark-k`, 4.59 to 1), Dark half over a white one (`100-light-k`).
  - In the first wave it was Dark over black with a guard of 55 %, so the area was mixed there as well. Which side wins hangs on where the pointer was at that moment. Nothing in the tone or the label's code changed between the waves, so it isn't #394.
  - By the code it can get worse than seen: with a clear label picked over a dark wallpaper and then dragged over a white window, nothing guards the text. Not seen, not measured.
- **KD-359: still NOT JUDGED.** The dock's first picture is Light and stays so at 100, 125 and 150 %, but the case that matters, a tray that grows after the start, never reached the dark band. Lane 5.
- **KD-378, NOT JUDGED: how a popup looks with Windows' real blur.** 158 lines say "drawn: not judged, this machine draws the blur black", and the job's last line counts only the 3 of KD-359. The runner can't judge it. Place: the owner's PC, lines 15, 28 and 77. The last line should count them. Lane 5.
- **Known and still there, the mend is in the third wave:** Alt+Tab in Dark over a white window can't be read (KD-344) and its boxes are empty (KD-345).
- Nothing else broken. The sharp see-through glass is the test's own switch, and widgets lie over desktop icons because the test puts them there.

## KD-375, THE MEND READ ([#406](https://github.com/ZemichaelX/kaleodock-app/pull/406), 3b9104a1)

Now at f02f7a67, check script only. Each of the three switches waits up to 2 min 15 s for the answer of Windows, then 30 s for the Island. The log says how long each took, and a timeout stays red either way. The answer counts only with "on=true" and "pending=false", as asked. Not run on Windows, so KD-375 stays open.

## SCENES AND THE BEHAVIOUR MATRIX IN THE SECOND WAVE, 25 DECEMBER, 22:28 (7a367518)

- **Scenes 160232837058: PASSED on the runner,** 20 of 20 cases, nothing skipped or unjudged. In them: the keys, the first Scene's toast with Go back, settings that can't be read at the start, full screen without a known game (KD-211), KD-117, KD-118 and the three of KD-292.
- **Behaviour matrix 160232837601: PASSED on the runner,** 50 scenarios, each 20 of 20. Win+T and Win+B opened Start by accident 0 of 80 times. This was cancelled in the first wave, so it is the first reading on these changes.
- No UI stall over 250 ms in either.
- Only Do Not Disturb (160232837013) is still running.

## LANE 5'S ANSWERS ON THE DESIGN SHOTS, READ, 25 DECEMBER, 22:35

- **KD-359: PASSED on the runner.** The check looked for the wrong words. The log has the tray over the dark band in all three cases (Light, guard 70 %), and the dock stays light in 40 to 41 looks each. `125-light-tray-a-tiles` and `-d2-wired`, the pictures it was found in, are light now. The real PC is line 73. The check's mend is [#407](https://github.com/ZemichaelX/kaleodock-app/pull/407) at 62d98194.
- **KD-376: the app's fault too, mend read.** [#408](https://github.com/ZemichaelX/kaleodock-app/pull/408) at dc7c82c9: a rest on an app in the first second is kept and opens the previews once they are ready, unless the pointer left, the app was clicked, a menu opened or 10 s passed. Compiles for Windows with its tests. Two new cases in Apps in the dock. Not run on Windows, so not passed.
- **KD-377 is S3, not S4.** The label keeps its look for the whole drag. Calculated from the app's own colours, not seen on Windows:

| Label picked | Then dragged over | Ink to glass |
| --- | --- | --- |
| Dark, plain glass | a white window | 1.38 to 1 |
| Dark, 55 % | a white window | 3.73 to 1 |
| Light, plain glass | a black window | 1.01 to 1 |

  Who meets it: a dark wallpaper, an icon pulled off the dock and on over a white window. Then "Let go to cancel" can't be read. #407 mends only the check. Sent back to lane 5 with the wish for 4.5 to 1 wherever the label goes.
- **KD-379, S4.** An app's name tooltip in the dock's first second is lost the same way as KD-376's previews, until the pointer moves to another app. Found by lane 5 in the code. The orchestrator decides whether it waits until after launch.
- The pictures not opened before (125 % tray, widgets and dark edges, Hidden icons, solid, first tone) are opened now: nothing new.

## KD-377 AND KD-378, THE MENDS READ, 25 DECEMBER, 22:40

- **KD-377, [#409](https://github.com/ZemichaelX/kaleodock-app/pull/409) at 4a87229a, on #407:** the label "Let go to cancel" is solid in every glass style. Drawn here with the app's own styles over black, white and grey, in Clear, Prism and Frost, both tones, with and without a guard: 11.98 to 1 at worst. It differs from Figma 682:56984, which has it in Clear glass, and the docs say so. The check now carries the label from black to white and back and measures the ink where it ends. Not run on Windows, so not passed.
- **KD-378, #407 at 5a5b20c0:** the last line counts the surfaces whose real blur wasn't judged, with the reason and lines 15, 28 and 77. It doesn't turn the job red. The gap itself closes only on a real PC.

## THE NIGHT'S FULL RUN, TRIED BEFOREHAND, 25 DECEMBER, 22:55

The orchestrator's plan (22:48): the second wave, the third wave's PRs and #405 to #409 land on `next` tonight, then one full run with memory, long memory and update. No re-run of the second wave's failed jobs.

Put together here in that order: the third wave be772329 (it holds the second, 7a367518), then #405 2a6d65d4, #406 f02f7a67, #407 5a5b20c0, #408 dc7c82c9, #409 4a87229a.

- No merge conflict in any of the five. The files come out as tree 1fbe09e5.
- It compiles for Windows with its tests. 1235 core tests, 4064 page tests and the type check pass.
- Not run on Windows, that is what the night is for.

KD-379 waits until after launch, see [after-launch-list.md](after-launch-list.md).

## THE SECOND WAVE'S DO NOT DISTURB, 25 DECEMBER, 23:00

Job 160232837013: 21 passed, 1 failed, 0 not judged. With it the second wave has ended.

**KD-380, S3. After the dock is killed, Do not disturb can stay stuck, and Kaleo can't put it back.**

- **Steps:** press 30 min in the widget, end the dock's task. The watchdog should put Do not disturb back to off.
- **Expected:** off again. The project's rule: "changes Kaleo makes on its own are put back".
- **Actual:** 13 s after the first try, a second one failed too, and Kaleo's note of what it owes was still there. Windows and what it saved both gave five stray characters (`a92d a7fa 8df6 e442 0005`) in place of a name.
- **What the log and the code show:** Windows saved the stray characters in the same second as the watchdog's put-back (18:57:39). The code sends only a real name and keeps it alive for the call, so the fault looks like Windows' own. What Kaleo does wrong: it stops there. It knows the right name and doesn't send it again. By the code the next start stops at the same place, until the user switches it in Windows.
- **How often:** 1 of 22 cases in this run. The code names one earlier run with the same stray answers (51529172648). Not known: how it is on a real PC, and whether Windows holds notifications back while it is stuck.
- **Place:** line 45 of the real PC list. Mend: lane 5, when the orchestrator says so.

## THE LANDING WITH THE FOUR MISSED PULL REQUESTS

#392 6fda271a, #395 45159482, #389 36d60aaf and #384 7c101d52 merge onto the third wave with #405 to #409, no conflict: tree 1252d776. It compiles for Windows, 1235 core tests, 4070 page tests and the type check pass. #392 has no open point; KD-352 stays not passed until line 58.

**Also in no wave:** the last commit of [#385](https://github.com/ZemichaelX/kaleodock-app/pull/385), d32a1959. It makes the panels' check red when a case judged nothing. One line, no conflict (tree 56739d9f), and in the second wave that check had 0 not judged. #400's last commit isn't needed any more, #407 does the same.

## 25 DECEMBER, 23:00

The rest until 11:00 is cancelled, all lanes work on tonight. KD-336 goes to lane 2 tonight. KD-357 goes from lane 5 to lane 4. Its cause isn't proven: a run's log, a failing test or line 73 of the real PC list has to show it before a mend. Lane 5 works on KD-380. Site #50 is live (535af3cf), its files are the same as 6ba112f, the commit checked here.

## THE LANDING CHECKED, 25 DECEMBER, 23:05

The Lead's side branch at df6ed5ce is byte for byte the plain merge of both waves and #405 to #409, plus one mark in the generated `texts.rs`. #392, #395, #389 and #384 aren't in it yet. On df6ed5ce #392 conflicts in `texts.rs`; on 7898ac9a, one step earlier, all four merge clean. With them the file has sha1 976ada75.

## KD-336, THE MEND READ AND MEASURED ([#410](https://github.com/ZemichaelX/kaleodock-app/pull/410), 30f2ef42)

Old code against new in a browser: four edges, S, M and L, 100 to 200 %, 17 and 30 pins, with mic and camera in use, two languages and the bell. 96 cases.

- **It holds:** no slot under 34 px, no icon under 20 px (14.5 before), nothing outside the glass, the apps end before the tray. 322 dock tests pass. Not run on Windows, so not passed.
- **What it costs:** fewer pins in sight at the side when the tray is full. The rest is behind "More apps".

| Side dock, 17 pins, full tray | Pins in sight before | Now |
| --- | --- | --- |
| S, 150 % | 9 | 5 |
| M, 100 % | 17 | 12 |
| M, 150 % | 6 | 3 |
| L, 150 % | 2 | 1 |
| M or L, 200 % | 0 | 0 |

Picture (left dock, 150 %: M before, M now, S now, L now, and M at 200 % now): `docs/tester/2j/kd-336-side.png`.

## KD-357, THE CAUSE, FIRST STEP ([#411](https://github.com/ZemichaelX/kaleodock-app/pull/411), 677c01ba)

Lane 4 searched the 33 jobs of the second wave: one first look at the wallpaper took 1.1 s, and all of it was reading the picture, not asking Windows (11 ms). That doesn't prove the long look of job 160133229281 was the same. #411 changes nothing the user sees: the log line names each step with its time, without a path or a file name. Read here, and it compiles for Windows on top of tonight's landing. KD-357 stays open until such a line names the slow step.

## KD-380, THE MEND READ AND TESTED ([#412](https://github.com/ZemichaelX/kaleodock-app/pull/412), 9f912553)

Read, 47 tests of the Do not disturb rules pass here (one of them mine), it compiles for Windows and merges clean on tonight's landing. Not run on Windows, so not passed.

- **It does what was asked:** while Windows has only garbage after Kaleo's own switch, the name goes out again, three times at most. If the note says the last change was Kaleo's, it also goes out at the next start. After a switch by hand nothing is sent.
- **If Windows never takes the name:** Kaleo waits 1.8 s in all (my own test), just inside Quit's two seconds with 0.2 s left for Windows. It then leaves the note for the next start, so nothing is lost.
- **Limit, said in the pull request:** a switch in Windows' own settings that Windows garbles while Kaleo isn't running can't be told from Kaleo's own.

## LAUNCH REHEARSAL, FIRST HALF (lane 5, 74731ce4)

Everything before the Windows build is gone through. It wasn't repeated here. The rest needs two release builds. `release.yml` isn't on `main` yet, so no tag builds anything until the pull request for 1.0.0 brings it.

**KD-381, S4, site. "About 30 seconds" to install doesn't hold for a PC without WebView2.** The home page's Install step and the thank-you page before launch say it (read on main, 535af3cf). On such a PC the installer first fetches about 300 MB: about 1 minute at 50 Mbit/s and 4 at 10 Mbit/s, by lane 5's sums. Windows 11 has WebView2 already; an older Windows 10 may not. The install guide already says that the installer downloads WebView2 first, but not that it takes longer. Wanted: "That can take a few minutes." after that sentence.

## THE LANDING, SECOND TRY, 25 DECEMBER, 23:15

20c5d204 is right: the plain merge with the four extra pull requests (tree 1252d776) and the one generated line, the same file as made here. #412, #411 and #385's last commit merge clean on top (tree 70889e7c) and wait for the orchestrator's yes. Two of the four long memory runs have ended green, two are still going.

## GO FOR THE LANDING, 25 DECEMBER, 23:20

The orchestrator said yes to #411, #412, #385's last commit and #410, and doesn't wait for the last two memory runs.

- **The whole landing is green here:** tree 321825cc compiles for Windows, 1235 and 120 Rust tests, 4071 page tests and the type check pass.
- **Memory, 330 minutes each:** left alone 83.4 MB at most and no growth, in use 92 MB at most and +0.01 MB a minute (both logs read by me). In use with recycles 108.4 MB at most, by lane 2.
- **KD-382, not judged, lane 2.** That the page recycle holds over 5.5 hours in the layout the app ships with. The runs so far used three page processes instead of one, and the check saw only the last recycle, because the app starts a new log at 1 MB. #395's newer commit 52fec23c mends both checks; read here, it holds. Place: the two recycle runs of tonight's full run.
- **Site:** no pill behind ENG. A little more cover on the dock's glass in Code until ENG has 4.5 to 1. KD-381's sentence goes into the install guide. Both in #52.
- **Release:** the rehearsal's second half comes after the full run is read. Nothing gets published, no 1.0.0 tag, no `release.yml` on `main` before the owner says launch.

## LANDED, 25 DECEMBER, 23:22

`next` is 37b40b97, tree 321825cc, the same files as tried here. The full run is [51842860755](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51842860755). At 23:22 it hadn't started: it stands in one queue with the old memory run 51793807572, whose last job ends about 23:56. #395's newer commit 52fec23c (KD-382) isn't in it yet. The Lead knows that it can still go on without losing time.

**23:24:** #395's 52fec23c is on `next` too. `next` is 33dcbd6a, tree d7f9e4f7, the files tried here. The full run is now [51843048295](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51843048295), it starts about 23:56. The runs before it are cancelled. Its two recycle runs can judge KD-382.

## SITE #52, THE LAST TEXT ([#52](https://github.com/ZemichaelX/kaleodock-site/pull/52), deb278e5), 25 DECEMBER, 23:50

- **KD-363: PASSED, all four texts.** All Scenes in Light, a frame every 0.1 s: 1024x768 before launch (4,989 measured) and after (6,307), 1280x720 (7,188) and 1279x820 (7,524) before launch, 0 failing. "ENG" was 4.43 of 4.5 before. In Code the dock's glass is a little darker, still glass, no pill; seen in pictures at 1024x768 and 1440x900.
- **KD-381: PASSED.** The install guide says "That can take a few minutes." after the WebView2 sentence.
- With KD-354, 364 and 365 from 22:00, everything #52 was made for has passed. It waits for #51.
- **KD-383, S4, Site Builder.** The site's contrast check knows five sizes. With another one it finds nothing to measure, says "0 failing" and passes; seen here with three runs. No tablet size is in the site's CI. Wanted: a run that judges nothing is red and says why, and the Scenes at 1024x768 and 820x1180. In a pull request of its own after #52.

**KD-383: PASSED** ([#53](https://github.com/ZemichaelX/kaleodock-site/pull/53), 8c55b5c5, a draft on #52). Tried here: an unknown size, also beside a known one, options that match no job, and a merge that is empty or measured nothing all end red. A good merge stays green. The Scenes at 1024x768 and 820x1180 are in the CI's plan. Its first CI run hasn't happened yet.

## THE THIRD WAVE'S DESIGN SHOTS (job 160265803949, be772329), 25 DECEMBER, 23:55

466 pictures: 36 new and 141 changed since the second wave, all opened. The other 289 are the same as those opened then. 12 checks failed, 3 judged nothing.

**KD-358, STILL FAILING at 125 and 150%, lane 3.** With 19 windows Windows' own switcher comes instead of Kaleo's. Limit: 250 ms.

| Scale | Page told | Laid out | On screen | |
|---|---|---|---|---|
| 100% | 103 ms | 136 ms | 210 ms | Kaleo's, all cases good |
| 125% | 158 ms | 183 ms | 304 ms | Windows' |
| 150% | 156 ms | 179 ms | 394 ms | Windows' |

- The pictures aren't the reason any more, they add 2 to 4 ms. Two steps cost most: the look at the screen for Light or Dark (99 to 153 ms), and placing, rounding and the shadow (74 to 215 ms). How much of that is the test machine's slow graphics isn't proven.
- With 2 to 4 windows it takes 173 to 202 ms. 150 of those are on purpose: a quicker Alt+Tab switches at once and shows nothing.
- Nobody is left without Alt+Tab: Windows' own takes the keys.

**Passed on the test machine:** KD-344 (Alt+Tab reads over white and black), KD-345 (pictures of the windows), KD-371 (Settings and the license window are off-white, not grey, where the blur is black), KD-372 (Settings turns solid with transparency off and with Energy saver, and back). Lines 15, 28, 60 and 61 stay for a real PC.

**KD-384, S4, lane 5: two checks asked for the wrong thing.** The menu after a black blur was held against Settings' colour. And the dock's first picture was judged while Windows' taskbar still lay under it. Both bars at once at the start is meant so: the taskbar goes only when the dock is drawn, 21 to 37 ms later in four starts of the second wave. Mend: [#413](https://github.com/ZemichaelX/kaleodock-app/pull/413) (f5dbdfa9), read, right. Not in tonight's full run, so the menu line will be red there once more.

**Red as expected, mends not in this wave:** the previews of the second start (KD-376), the dragged icon's label (KD-377). The three unjudged band cases are the known log line (#407).

**Looks broken, and does a real PC do this too?** Text behind menus, panels and Alt+Tab shows sharp and runs through ours, worst in Alt+Tab over a terminal. The test switches the blur off for these pictures. With real blur it should be soft: KD-378, lines 15, 28 and 77.

## KD-358'S SECOND MEND ([#414](https://github.com/ZemichaelX/kaleodock-app/pull/414), 233866e7), 26 DECEMBER, 00:10

Read and tested here, it holds. Not run on Windows, so KD-358 stays open.

- **The shadow** is worked out only at its corners and repeated between them. 1,078 shadows of my own choice (seven scales, all corner sizes, both tones) are the same as the whole drawing, pixel for pixel. The largest took 7 ms here instead of 65.
- **The look at the screen** takes its values from a table: the same for all 256.
- Kaleo keeps the keys as soon as the card is on screen, before its shadow is drawn.
- 1,237 core tests pass, it compiles for Windows and merges clean with #413.
- To look at in its pictures: the shadows round the dock and the panels, since they use the same code.

## THE LAST OLD MEMORY RUN (160133230067): RED

Left alone for 330 minutes, with the page process restarted eight times. No crash, 92.3 MB at most (limit 150). After a restart the page should settle within 3 MB of its first 84.4 MB. Four of eight didn't: 90.9, 92.0, 90.9 and 88.6 MB. It goes up and down and doesn't climb. Second reason for the red, seen by the orchestrator and missed here at first: private bytes grew by 10.3 MB from minute 15 to 330, where 10 are allowed, and levelled off in the last 110 minutes. The run had three page processes, the app ships with one, so it doesn't settle KD-382. Tonight's full run does. If it's red there too, it's a fault of the app or the limit is wrong.

**KD-385, S4, lane 2: memory jobs that measured nothing ended green.** Found by lane 2: the long recycle jobs of 24 and 25 December before today ran for seconds, because memory wasn't asked for, and still showed success. By lane 2's count the restart has passed one of its four real long runs. Corrected by lane 2: only the four 5.5-hour rows could end like that, because `long_memory` was off; the shorter memory jobs of those runs did run. Such a job has to be red or skipped. **The mend, [#415](https://github.com/ZemichaelX/kaleodock-app/pull/415) (b370d976), holds as read:** the four long runs are a job of their own that shows as skipped when it isn't asked for, with the same steps as before. Its new test is green, and red on the old file. Not run on GitHub yet. From now on no green memory job counts here without its running time.

**The full run 51843048295 has started.** At 00:05 the Windows build was running.

**Decided by the orchestrator (26 December, 00:08):** that red is read and accepted, since the app doesn't ship with three page processes. KD-382 is judged by the full run's own recycle runs. #414 (233866e7) and #413 (f5dbdfa9) are passed by the code here and get a branch of their own on 33dcbd6a and one run of the Design shots, about 02:30, when the full run's short jobs are through. If KD-358 is green at 100, 125 and 150%, both land in the morning together with the mends for the full run's reds. No other new runs tonight.

## THE FULL RUN 51843048295 (33dcbd6a), FIRST PART, 26 DECEMBER, 02:00

44 of 53 jobs that had to run have an end: 42 green, 2 red. I read the logs of the green ones for lines that failed or judged nothing, and opened every new or clearly changed picture of the Design shots (474 in all). Still running: Performance, four shorter memory runs and the four long ones.

### Red

**KD-386, S3, the Lead: "End task" in an app's menu does nothing.** Dock behaviour matrix 160302005165, 0 of 20; 20 of 20 in the six earlier runs I opened, and nothing in it has changed since. The dock's log: `pids=1 ended=0 kept=1 refused=0`.
- The dock keeps every process that has the dock among its parents. The test app was started by the script, not by the dock, so it should have been ended.
- Likely cause (a guess, the log has no numbers): the rule follows parent numbers without asking whether that parent is still the same process. Windows gives old numbers out again. Run here with such a chain, the function answers "ours".
- **Does a real PC do this too? By the code yes, and every day:** an app opened from the dock has the dock as its parent, so End task never ends it. Not run on Windows. The row only shows with Windows' own End task setting on. A way around: Close window, or Task Manager.
- No test ends an app that was opened from the dock. On the real PC list as line 79.

**KD-384, S4, lane 5:** the wrong check, as expected. Its mend #413 is in tonight's design run.

### Passed on Windows

- **KD-380: PASSED.** After End task with a name of Do Not Disturb that can't be read, it is sent again and the user's own state is back.
- **KD-376: PASSED.** A rest on an app right after the start opens its previews, whole and solid.
- **KD-377: PASSED on the runner.** The label of an app dragged off is easy to read over black and white and carried from one to the other, slowly and straight up, 15.7:1 at least.
- **KD-359, the band wallpaper:** one tone from the first picture on at 100, 125 and 150%. The tray reached the band each time.
- **KD-362, 367:** Settings in front 10 of 10 times. First of the three Smoke runs wanted.
- **KD-373:** UI Automation's first use took 0.9 and 2.5 s and is over before the first message. Both jobs green. Line 78 stays.
- **KD-371, 372** again right in the pictures.

### Not passed though green

**KD-358, S3, lane 3:** without #414 our card came at 125% after 249 ms and at 150% after 250 ms, where 250 are allowed (100%: 216). A quicker machine, not a mend. The design run with #414 decides.

### New

**KD-387, S4, lane 4: the Island says "Notepad, Launched" with a plain screen glyph in place of the app's icon.** At 100 and 125% here, and at 125% in the third wave, where I missed it. The dock tells of the app first and makes its icon after that; the Island asks once and gets nothing. **A real PC does this too, by the code:** the first time an app that isn't pinned is opened after the dock started. The next times are right.

### Still not judged

- KD-337: its case did not come up again. KD-375: Windows was quick, so the long wait did not run; nothing got worse.
- A real lock and unlock (the runner can't), a second screen, a window with higher rights than the dock, a tray icon that changes, Esc with a taskbar menu open: as before, on the real PC list.
- Blur: this machine draws none, 179 surfaces, lines 15, 28 and 77.
- A message of the runner's own Windows (a paging file) covers part of the widgets, license and Settings pictures. Not Kaleo's. The covered cards were whole in the third wave. It lies over text-live-100-license, text-live-100-settings and text-live-200-settings, so those three were not fully seen here.
- Lane 5 read the same job by itself, with the same results, and came to the same two causes for KD-386.

### Memory so far

Six probes and the hour in use clean: at most 93 MB of 150, all levelled off.

### KD-386's mend and two more, 26 December, 02:10

- **KD-386, [#416](https://github.com/ZemichaelX/kaleodock-app/pull/416) (e3360e61), holds here, not run on Windows.** Only the dock, its web view and its watchdog are kept now; any other app is ended, whoever opened it. Tried with a reused number too. Open: no Windows check opens an app from the dock and ends it. Asked of the Lead. Until then line 79 is the only place.
- **KD-388, S4, the Lead: the dock didn't answer for 537 ms, once,** in Glitch watcher 160302005388, inside WebView2 (own budget 250 ms, the check fails at 1 s). None in the three earlier runs of this job I opened. To watch: a second one makes it real.
- **Line 5 of the real PC list: PASSED** on the test machine with a real second account.
- **#416 again, now 1dc0c4ba: holds.** A parent counts only if it started before its child, and the log says why a process was kept and its number, no names. It compiles for Windows, its tests pass, it merges clean with #413 and #414. At d5a3f670 the matrix also has a case that opens an app by a click on its pin, checks that the dock is its parent and ends it (`end-task-opened-from-dock`). Read here, right. It judges line 79 on the test machine once it runs.
- **KD-387, [#417](https://github.com/ZemichaelX/kaleodock-app/pull/417) (fb1c0c7b): STILL FAILING in one case.** The Island now hears when an icon is made and takes it. But if its first question is answered with "none" after that, the answer wipes the icon and the plain glyph is back. Shown by a test of mine on that commit. Back with lane 4.
- **KD-387, #417 again, now 05c36b28: holds.** A late answer neither takes the icon away nor swaps it, and a second app never shows the first one's picture (my own test). Not run on Windows. It closes when the launch pictures at 100 and 125% show the icon.

### The full run, second part, 26 December, 02:20

- **Performance 160302005520: green, whole.** Idle 0.03 to 0.17% CPU for the plain dock, 0.17% with 21 widgets as installed; start 0.60 to 0.73 s, 1.56 s with a cold web view. **KD-374: PASSED**, everything it used to miss was measured.
- Its log says "3 stalls, longest 800 ms". Not a finding: two are made by the test on purpose, one came before the dock was on screen. KD-388 stays at one case.
- **Four shorter memory runs: clean,** 60 and 90 minutes each by their own readings. 94.9 MB at most of 150, no stall. The storm runs held flat. **The hour in use was close:** 160302005538 grew by 0.095 MB a minute of private bytes over its last 40 minutes, limit 0.1 (144 to about 149 MB in the hour). It passed, but only the 5.5-hour run in use (160302005554) can say whether it levels off. Corrected: this line first said "no growth"; lane 2 pointed at the number.
- Count: 47 green, 2 red (KD-386, KD-384), 4 running.
- Left: the four long memory runs, two of them for KD-382. They started at 00:39 and end at about 06:20.

## KD-357, A SLOW FIRST LOOK, THE CAUSE IS SHOWN (26 December, 02:45)

- Memory job 160302005491 (33dcbd6a): the first look at the wallpaper took 1171 ms, 1169 of them reading its pixels. The dock was on screen 749 ms after its start, so by lane 4's times its text had the ink of Windows' theme for about 0.9 s and then changed. The second wave had one such look too (1090 ms). One in 45 jobs of this run.
- The 17 s of job 160133229281 is **not** explained by this. It stays open, with line 73 of the real PC list.
- No mend yet. Lane 4's idea is to start with the ink picked last time, which means a new saved value. The orchestrator is asked whether that comes before launch. My advice: after, unless line 73 shows it on the owner's PC.
- The Design run for KD-358 and KD-384 is 51864548801 (9f03fc95), started 02:30.
- **A mend came after all, [#418](https://github.com/ZemichaelX/kaleodock-app/pull/418) (e6be923c, draft, the Lead asked for it): NOT READY.** It keeps the last ink in `tone.json` with everything it was picked for; the wallpaper's path stands there only as a hash, and uninstall takes the file away. Compiles for Windows, 32 tone tests pass, merges clean.
  - The hole, by the code and not run: a window being made at the moment the kept ink is handed out misses it, and the first look no longer gives every window its tone when it only confirms. The widgets could then stand in the wrong ink until the next change. The Island's window was being made at just that moment in job 160302005491. Back with lane 4, with the Windows case it needs.
  - b63513fd adds a Windows case (`Test-KeptInk`, four starts). Read: right for the dock, and it says NOT JUDGED where the machine shows no change of ink. It looks at no widget and not at the Island, so it would be green with the hole still open. The app part is unchanged, #418 stays NOT READY.
  - **b4191e33: the hole is closed, by the code.** The first look gives every window its tone again, and a window takes its tone once more right after it is made. The Windows case now has two widgets out and ten starts. Compiles for Windows, merges clean. Not run on Windows. When it lands is the orchestrator's; my advice stays after launch, since it changes every start.

## THE DESIGN RUN 51864548801 (9f03fc95: 33dcbd6a with #413 and #414), 26 December, 04:15

- **KD-358: PASSED on the test machine.** With 18 windows Alt+Tab is Kaleo's own at every size: 176 ms at 100%, 166 at 125%, 165 at 150% (limit 250; 216, 249 and 250 before). With few windows 152 to 169 ms, of which 150 are waited on purpose. The three pictures opened: cards filled, the right window chosen, corners and edge whole. Still for a real PC: the blur behind it (line 28).
- **The shadows are unchanged** by #414's quicker way: 190 pictures with the same surroundings, no difference in the frame.
- 2236 checks green, 1 red, 180 NOT JUDGED, all the known blur lines (KD-378), none new.
- **KD-384: half.** The menu check is right now. **The red is #413's own new line**, "the Windows taskbar goes once the dock is drawn" at 100%, dark: it saw the taskbar gone after 39 ms and shown again in the next look. By the code that is Explorer showing it once more while it lays out the screen, which the app answers. Not seen by a buyer: no taskbar in the pictures, 42 looks over 5 s all the same. The check looks once and should want it gone for a while. With lane 5. #413 lands with that commit.
- The other changed pictures differ by the order of the windows, the clock and what lies behind. The Island's Notepad has its icon in this run, without #417: timing, as KD-387 says.
- Watch only: one start of the installed app in this job showed the dock after 1076 ms (322 ms inside WebView2), limit 1000. The Performance job's starts took 604 to 733 ms.
- **#413 again, now 27feaa21: right by reading.** A look at the dock counts only with the Windows taskbar gone before and after it, a taskbar seen after 3 s is red, and the dock's own lines about it are printed. Not run on Windows.

### The morning's batch, tried as one, 26 December, 04:25

#413 27feaa21, #414 233866e7, #415 b370d976, #416 d5a3f670, #417 05c36b28 and #418 b4191e33 on 33dcbd6a: no conflict, compiles for Windows, 4073 page tests, 1366 core and guard tests, type check and workflow test pass. Only #414 has been judged on Windows. My advice: #413 to #417 in the morning, #418 after launch. The orchestrator decides.
- **KD-389, S4, Lead, NOT JUDGED: does Windows' taskbar flash under the dock at the start?** The log of matrix job 160302005165 has Windows showing it again five times in 30 ms right after the dock hid it, and three times in about 100 ms at another moment; the dock hid it each time. By lane 5 the First start job's 40 to 47 pictures a second never show it back in 7 starts. That can miss a flash of a few ms. Line 80 of the real PC list.
- The Lead has built both batches, checked here: 9232f258 is #413 to #417 (tree c4da4751), 57ad3d1f the same with #418 (tree 9ce73546). Both are the trees tried above and go onto `next` 33dcbd6a without a merge. Neither is on `next`; the orchestrator says which.

## THE LONG MEMORY RUNS OF 51843048295, 26 December, 06:15

Three of four have ended, green, each about 5 h 30 min long by its own times. The plain one at rest (160302005618) still runs.

- **KD-382: PASSED on the test machine.** One page process, as the app ships: restarted 6 times at rest (160302005563) and 11 times in use (160302005529). All 17 settled again within 3 MB of the first at rest and within its limit in use, in 221 to 467 ms, and the page process stayed under its ceiling. No crash, no stall. At rest +1.5 MB of private bytes in 315 minutes, 10 allowed.
- In the run in use one round of 642 missed its previews and its menu. The plain run in use missed none of 659. Whether that round fell on a restart isn't in the log; lane 2 is asked.
- **In use the growth levels off** (160302005554): 0.011 MB a minute of private bytes over the last 110 minutes, against 0.095 in the hour's run. In all 143.5 MB at minute 15 and 153.6 at minute 330, most of it in the first three hours. Task Manager's Memory 92.8 MB at most.

### KD-357, how often: corrected

"Once in 45 jobs" is wrong, and so is my word "rare". Lane 4 withdrew the count: the jobs print only the end of each log. Counted anew here from the 22 starts of this run whose logs hold both lines: in 16 the ink was right before the dock was drawn, in 2 it came 33 ms after, in **4 it came 398, 540, 591 and 888 ms after**. All 4 with Windows Light over a wallpaper that asks for dark, where the change can be seen. So about one start in five on the test machine. **07:35:** the last job, 160302005618, adds one more, 751 ms after, by 1239 ms of pixel reading (found by lane 4, checked here): 5 of 23 starts, 398 to 888 ms late. How often on a real PC isn't known: line 73.

- [#419](https://github.com/ZemichaelX/kaleodock-app/pull/419) (58420eb5) prints the count in every job and judges nothing. Read, right.
- My advice on #418 changes with it: not in the morning's five, but one Design run of its own (57ad3d1f, it brings ten starts) and then the orchestrator's decision, not simply after launch.
- #419 is at 516ff5c5 now: it also counts the starts whose ink came after the dock was drawn, with each gap. Read, right, merges clean. Test scripts only, so it can go with the morning's five.
- **KD-390, S4, lane 2, NOT JUDGED: does the first menu after a page restart work?** Lane 2 found that the round of 160302005529 with the two misses stands at a restart: the previews were asked for while the page restarted (02:10:16 to 02:10:20 UTC), the menu right after, which isn't explained. Of the recent runs only the two that use the dock during restarts missed anything (2 menus of 657 in 160133230009; 1 menu and 1 preview of 642 here). The shipped app restarts its page only with the screen dark or the dock covered and the PC untouched for 30 minutes (lane 2), so a buyer meets it at most right after unlocking. No check opened a menu there. Line 81 of the real PC list.
- [#420](https://github.com/ZemichaelX/kaleodock-app/pull/420) (3fdccf5b, check scripts only) opens and closes the menu after each of ten restarts, and a missed round says when, why and how near a restart. Read, right, merges clean. Not run on Windows.
- #420 is at 9f3da38a now and covers the moment of the miss too: five more restarts in the `lock` job, the menu opened 0, 300, 600, 1000 and 2000 ms after the page drew. A restart that didn't happen is red. Read, right, merges clean. Not run on Windows.

## THE FULL RUN 51843048295 HAS ENDED, 26 December, 06:28

On 33dcbd6a: **51 green, 2 red, 5 skipped.** Both reds are known and have a mend waiting: the dock's end-task case (KD-386, #416) and one line of the Design shots (KD-384, #413).

- The last job, 5.5 hours at rest without restarts (160302005618), is green: 81.0 MB of Task Manager's Memory at most (limit 150), +5.7 MB of private bytes from minute 15 to 330 (limit +10), no crash, no stall. With restarts it was +1.5 MB, so the restart takes that growth away.
- Green doesn't close what is NOT JUDGED: KD-337, 357 (line 73), 359, 360 (74), 366 (76), 369 (77), 373 (78), 375, 378 (15, 28, 77), 386 (79 until its mend has run), 389 (80), 390 (81).
- **The seven are ready as one batch:** a6c0bf9f (`claude/land-mends7-1798256102`), tree fd408ac1, a fast-forward from `next` 33dcbd6a. It holds #413 to #417, #419 and #420 at the heads read here, #418 isn't in it. Against 9232f258 only four files of test scripts differ, the app is the same. The tree is the one merged here on its own. One push starts every job these need; no dispatch on top.

## THE ORCHESTRATOR'S WORD, 26 December, 08:40

- a6c0bf9f is on `next`, run [51903778429](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51903778429), started 08:35 by the push. It is the build for the owner's PC, in place of 33dcbd6a.
- #418 has its Design run: [51903775679](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51903775679) on 57ad3d1f. If it is green, it lands with what the PC test brings.
- Both reds of 51843048295 are read the same way by the orchestrator.
- [real-pc-list.md](real-pc-list.md) has the walk of 45 minutes at its top.
- **Site [#51](https://github.com/ZemichaelX/kaleodock-site/pull/51) is merged and live** (fee63f72, 08:37), the same files as passed here. Live since 08:39. Home page at 1440, 1100 and 390 wide: no error, nothing wider than the screen, the Glass row stands clear of the clock card (KD-356).
- **KD-391, S4, Site Builder: on tablets the hero's chips lie over the glass petals of the Desktop picture.** Live at 768x1024, 820x1180, 1024x768 and 1100x800: "7-day free trial" lies over the petals, upright also "Windows 10 and 11" and the form's corner; at 1100x800 the weather card covers a petal's top too. Clear from 1280 wide. Source: docs/decisions.md, round 25c, "UI never sits on the wallpaper's sculpture". Not from #51. `check-crop-subjects.mjs` can't see it: it goes through the seven Scenes and never looks at the Desktop, the first picture everyone sees. The words can be read by eye, their contrast wasn't measured at these sizes.
- #52 (deb278e5) and #53 (8c55b5c5) have `main` as their base, heads unchanged, full checks running.

## THE BUILD FOR THE OWNER'S PC: 51903778429 on a6c0bf9f, 26 December

- Windows build green 09:07, Smoke green 09:14.
- **KD-392, S4, lane 5, a check's fault: Installer pages is red** (160483554311). The case with a second account signed in reads the list of programs that start with Windows (`HKCU\...\Run`), and this runner's account had none, so the script stopped (`two-accounts.ps1:141`). Kaleo only ever deletes its own entry there, never the list. All checks before it passed. The case judged nothing this time; it passed whole on 33dcbd6a, and nothing in the installer changed since.
- **KD-357, now S3: it looks like the ordinary first start after signing in.** #419 counts every start now: 97 starts in 16 jobs, 11 with the text colour late, by 166 to 1236 ms (lane 4, counted again here). Never more than one in a job, however many starts it had (1 of 29, 1 of 13), and 4 of the 5 jobs with a single start had it. So most likely it is the first start on a machine that just came up; which start it was, the logs do not print. It shows where the wallpaper is dark and Windows Light, or the other way round. #418 matters more than I first said.
- The recycle job behind a real lock is green in its colour and NOT JUDGED in its words: the runner can't unlock itself. Line 81, the owner's own hands.
- The orchestrator's order of 08:45 for the site: only #53 is checked and merged, KD-391 goes into it, its push waits until the app's jobs are through.
- #421 (3a603964, KD-392) and #422 (ef53e6a3, says which start was the late one, KD-357) are read and right, test scripts only. Both wait until after the PC test. No test machine can show the start right after signing in; the owner's restart does, with #418 installed.
- **KD-391's mend, [#54](https://github.com/ZemichaelX/kaleodock-site/pull/54) at b687cb1: the place is right, the picture isn't.** Nothing of the hero lies over the petals any more at 768, 820, 1024, 1100, 1194 and 1279 wide, before and after launch, Light and Dark, 24 pictures opened.
- **KD-393, S3, Site Builder: the new square picture of the petals is damaged.** Where they meet there is a hole with wall in it, the glass round it is washed to white and blue, the green petal's outline is partly gone, in Light and Dark. It goes back and is not to be merged like this. The live squares of Focus, Stream and Chill were compared and are fine.
- **KD-393, second try (c1dd3fab): Light PASSED, Dark not yet, now S4.** The petals are whole in both looks. In Dark a brown block of light stands right of the red petal with a straight top edge and a corner (1100x800, 1279x820): in the file at x 0.852 it goes from 42,39,48 to 76,60,56 between y 0.721 and 0.735, where the live picture takes from 0.70 to 0.86. Back to the Site Builder; #53 waits for my word either way.
- **The orchestrator's word, 09:56:** #53 goes ahead without KD-391's mend if the new picture isn't right when the app's jobs are through, then #54 comes on its own. The picture is made from the original, cropped or moved as a whole, never painted over at the join. The other Scenes on tablets (KD-394) wait until after launch, see [after-launch-list.md](after-launch-list.md).
- **Run 51903778429, eleven more green jobs read (lines, not only colours):** page restart hidden and locked, 10 of 10 each, least of the dock seen 100%. **KD-390's new cases ran: a menu 0, 300, 600, 1000 and 2000 ms after the restarted page drew, 5 of 5 right, each menu shown and in the keyboard's hands in about 35 ms.** It stays open on line 81 until a real PC with a real lock has shown it. Do Not Disturb with a stalled Windows: start, switch and quit, 5 of 5 cases. The glitch watcher finds all of the owner's four on the old build and 0 on this one, in 8 kinds; popup corners 48 of 72 off on the old build, 0 of 72 on this one. Drag magnify: no stall over 250 ms. License path: green, its cases read by name only. Suspend beside recycle: figures only, no limit. Island pointer: 42 checks; the case under an administrator's window is NOT JUDGED there as before.
- KD-357 in these jobs: in all eight that start the dock over a wallpaper with another tone, one start had its ink late, 430 to 1236 ms, and never a second one in the same job. That fits the cold first start.
- **The six jobs the PC test waited for are green and read, 26 December 10:12:** Windows build, Smoke, both Taskbar safety jobs, Apps in the dock, and Dock behaviour (51 scenarios, 20 of 20 each, 62 starts, no stall over 250 ms). **KD-386 PASSED on the test machine:** end-task 20 of 20, end-task-opened-from-dock 20 of 20. A program from outside the Store on a real PC stays in the walk, step 7.
- **Design shots red: KD-395, S4, Lead, the check's fault.** GitHub's file server answered 503 to the first address the calendar case asks for; the app said "The calendar had a problem. Try again in a few minutes.", which is right. The check retries a busy server only in its second step, so 4 checks fell. The Next event widget with an event in it is NOT JUDGED in this build; its code is the same as in the build before, #418's Design run covers it again. All 2,299 other checks passed; the glass of 179 surfaces is NOT JUDGED as before (lines 15, 28, 77). Of its 472 pictures I opened 277, every kind of window, Light at 100% and Dark at 125%, and all pictures outside those four sets: nothing new. KD-384 is not red any more.
- **KD-393 and KD-391 PASSED on ca7c33c1** (third try): both looks beside the original at full size, and on the page at six tablet sizes. The Site Builder has my word to bring it onto #53 in one push. Contrast through the Scenes at 1024x768: 0 failing. For the orchestrator: on landscape tablets the Scenes hint covers about the lower half of the petals until it's closed or used.
- **The orchestrator's word, 10:10: the owner said yes, the walk runs on their PC with a6c0bf9f now.** Findings come in one list after it. Each lane has its task from the orchestrator until 11:00.
- **Scenes green, 22 of 22 cases read** (33 starts, no stall). **Performance green:** at rest 0.10 to 0.13% CPU and 19 to 29 MB private, 94 to 121 MB working set; 21 widgets on the desktop 0.85% CPU (limit 1%) and 53 MB private, 162 MB working set; one minute after a start 42.4 MB. First hover after 3 minutes idle 17 ms at most. Two stalls over 250 ms, both made by the test itself.
- Crop check on ca7c33c1, my own run: 306 pairs, 0 failing.
- **KD-395's mend, [#423](https://github.com/ZemichaelX/kaleodock-app/pull/423) (lane 3, f54a63ae), read and right:** a busy server is tried again and then counted as NOT JUDGED, anything else is red at once. It waits until after the PC test and closes once the case has run whole on Windows.
- Lane 5's rehearsal, second half, has my word to start its one run, on the orchestrator's order of 10:10: throwaway keys, nothing published. I read the workflow first.
- **KD-357, lane 4's answer to the orchestrator's question, checked against #418 (b4191e33).** The time goes into one step: the whole wallpaper file is read and decoded for the first time since the PC came up. A real sign-in can be slower than the 1.2 s seen here, since everything else starts too; by how much nobody can say from here. In that time the dock's text has Windows' ink: 2.88 to 1 in the logged starts, faint but there, app icons are right. Nobody sees it with a middle-toned wallpaper, a plain colour, or a wallpaper that fits Windows' mode. **#418 mends the ordinary sign-in with a fixed wallpaper.** It stays late once at the very first start, once after each update, once after the wallpaper or screen changed, and mostly with a slideshow or Windows Spotlight.
- #418's Design run is on 57ad3d1f, a trial merge without #419 and #420. The Lead's new branch takes #418 at b4191e33.
- **Line 35 of the real PC list was wrong and is corrected:** on Windows 11 a tray icon's picture stays as it was, by how the app is built, and the site's guide says so. Judge the white icon and the ended app there. Found by lane 2. An ended app's icon that stays writes nothing at INFO: the log shows it by the missing "tray icons: changed" with one icon fewer.
- **Line 14 can't be read from the log;** it needs Task Manager by eye (lane 2).
- **Lane 5's sentences, part 1 of 3, the 16 guides against a6c0bf9f:** two aren't true. **KD-396, S4, Site Builder:** "Apps get smaller, down to half their size" (the app stops at the S dock's size, about three quarters). **KD-397, S4, Site Builder:** "The tile says Kaleo Dock quiet" (it says "Kaleo quiet"). Both checked in the code. Four sentences need a real PC: Edge's and SmartScreen's words, icons back within half a minute after Explorer restarts, the taskbar back right away after End task, Win+1 bringing a hidden dock back.
- **KD-398, S3, lane 3, NOT JUDGED (line 28, walk step 14): Alt+Tab as the first thing after a start could be unreadable on a PC with a black blur.** Kaleo looks for a black blur at the menu, the panels and the tooltip, not at the switcher. Dark titles would stand on a near-black card, 1.01 to 1, until a menu has been open for a second. Read in the code by lane 3 and me, seen by nobody. The owner's PC had the black blur (KD-343). Not touched: a PC with a real blur, and one with transparency off.
- **Alt+Tab over text, lane 3's reading:** the sharp letters in the test's pictures come from the test's own switch that takes the blur away. With a real blur the titles keep at least 6.4 to 1 and the help line 4.9 to 1 in the lane's model of a blur.
- **KD-387 PASSED on the test machine at 100% Light:** the Island's launch message shows Notepad's own icon (lane 4 enlarged it, I saw it small). No picture at 125%.
- KD-385 closed: the memory rows show as skipped.
- **KD-399, S3, the Lead, read in the code by lane 2 and me, seen by nobody: Windows' taskbar could stay up under the dock.** Kaleo hides it on one thread and starts listening for its return on another. If Windows shows it in between, nobody hears it and nobody looks again. Every check that watches the taskbar has found it hidden so far. Line 80's film would show it: a bar that stays, not one that flickers.
- **Line 80 can't be read from the usual log:** the line that names each return is written at DEBUG only.
- **KD-393 PASSED at 8e0b6a9f, and this one replaces ca7c33c1:** the petals, their join, shadow, caustics and floor light are moved from the 16:10 original as one piece. Compared with the original at the same size, Light and Dark, and seen on the built page at four sizes: no block, no edge (at most 0.7 levels from one pixel to the next where the light ends). #53 may take it.
- **#418's Design run, job 160490350264 on 57ad3d1f, read whole: red, two FAILs, both the check's own fault. KD-401, S4, lane 4.** The check measures the brightness of the glass at once after a start, and Windows' light taskbar is still behind it then (picture of the second start: the dock's text is right from the first moment). Start 3 failed the same way by its numbers, with no picture. Seven more starts (4 to 10) kept one ink, none was corrected. The first start's late ink didn't show on this machine, so the pictures alone don't prove the mend: NOT JUDGED, line 73 and the restart on the owner's PC. Of 484 pictures 75 were opened, all 14 new ones and most of the strongly changed: nothing new.
- **The Next event widget with an event is judged there,** Light and Dark at 100% and 125%. In the app's own code that commit differs from a6c0bf9f only by #418, so KD-395's hole is filled for this build.
- **KD-400, S4, Site Builder:** the FAQ on anti-cheat says Kaleo reads a patch of the screen "when a menu opens". It does so for the Island, notifications, previews and the switcher as well.
- **Lane 5's rehearsal:** its one run is 51915065107, started 07:23 UTC on 87adc4fd, which holds a6c0bf9f (throwaway keys, nothing published). It has to show: the real release build, its install and update, WebView2 with it, the build's time. Update and WebView2 were skipped in 51903778429: the last green ones are 160302005390 (33dcbd6a) and 160069276037 (5189bec3). Line 82.
- **My own check of 8e0b6a9f's pictures:** 306 picture and size pairs, 0 failing.
- **The Lead's branch with #418 and #421 on a6c0bf9f, ff0674a5, checked:** made again by me from the three commits, the same tree to the byte (30488981). No app file differs from 57ad3d1f, the commit of #418's Design run; only six CI files do. Not on next, no run. It gets lane 4's mended check (KD-401) next; the Lead's own local tests weren't run again by me.
- **KD-396, KD-397, KD-400: the mends are right** (site b472d3ee, read; the wording matches the app). PASSED once live. Their PR opens after #53's checks.
- **KD-402, S4, Site Builder: #53's tour-walls (160508156741) is red by the check's browser, not by the page.** 13 FAILs, all "the hero's chips". CI now gets Chrome 161 through a newer Playwright that starts it with hinted text: each letter of small text is rounded to a whole pixel, and the row of chips grows by about 23 px. Reproduced with the same Chrome on 8e0b6a9f, to the percent. With --font-render-hinting=none it gives the old widths, and the whole check runs clean in that Chrome (306 pairs, 0 failing). The Site Builder's first reading, fonts not loaded yet, gives other numbers. Windows' Chrome places letters by fractions of a pixel, so a buyer should not see this (my knowledge of it, not measured on a Windows PC).
- **KD-401's mend is right: #418 at ce1b434b, read whole.** A look at the glass counts only once Windows' taskbar is gone, every start has its picture, too few looks are NOT JUDGED. It has not run on Windows.
- **KD-399's mend, #425 at 08853e3e, read whole: right, waits as a draft.** On quit, crash and sign-out the hook goes before the taskbar comes back, so the new look can't hide it again. Asked: its log line can also appear when Kaleo's own hide is still on its way, so it proves nothing yet. Its Windows tests compile here and have not run.
- **KD-398's draft, #424 at 63202605, read:** a PC with a real blur looks as today. On a PC with a black one Alt+Tab turns solid by itself, by the lane's estimate after 0.15 to 0.25 s the first time and from the first frame after that. It conflicts with #421 in one line of the installer's hooks. Not run on Windows; the Lead reads it too.
- **The branch for after the PC test is now 91bfc617** (a6c0bf9f + #418 at ce1b434b + #421 at 3a603964), made again by me from the three commits: the same tree. The Lead started its Design run, 51917035381; the order had said no run. ff0674a5 is superseded.
- **#53 is at 42a8442d** with the mend of the subject check only; its new run is 51917089709.
- **Do Not Disturb and Warm screen (160483554365, a6c0bf9f), read whole: 23 cases passed, 0 failed, 0 judged nothing**, no UI stall over 250 ms. That was the last job of 51903778429: every job is read.
- **KD-413 (first written as KD-403), S4, lane 5, the check: the launch rehearsal's update step is red (160514579155), so the update is NOT JUDGED on this build.** The check right-clicks halfway between the last app and the tray and takes that for empty glass; this test has a clock tile there, so the tile's own menu opened ("Unpin from dock") and there was no "Settings". Seen once. Why the Update job on 33dcbd6a got past the same point is not explained yet; until it is, "only the check" is a reading, not proof. Before it stopped: 1.0.0 installs in 11.6 s, looks after 121 s, names neither version nor PC, downloads 1.0.1, installs nothing by itself, and the taskbar is back after Quit.
- **The rest of the rehearsal (51915065107) is green:** release.yml builds 1.0.0 in 16 minutes and 1.0.1 in 11, five files each. The installer without WebView2 passed every check (160514579100); its four pictures opened, nothing wrong.
- The Lead's Design run 51917035381 was cancelled after a minute; nothing was judged.
- **KD-413's cause is found, and it is the check:** the older build that the usual Update job starts from couldn't pin the Analog clock, so its glass was empty there; 1.0.0 can. Mended in #426 (74349e38), read: it takes the first widget's tile as the end of the empty glass and fails with a clear line if there is none. Not run on Windows.

## The PC test on the owner's PC, 26 December, a6c0bf9f (orchestrator, 10:15 to 10:40)

**Passed there:** lines 15, 77, 60 in Light, 75, 76; Scenes with Alt+1, 5, 7 and 0; quit and start (Windows' taskbar back in 0.8 s with its auto-hide, the dock drawn after 2.8 s). **Not done:** 80, 35, End task from Task Manager, 79. **KD-357 is real there:** the text colour came 0.35 s after the dock.

Each finding held against the code of a6c0bf9f:

| Number | Severity | What | What the code says | Where it goes |
| --- | --- | --- | --- | --- |
| KD-403 | S2 | Light, a window black above and white below: the menu opened from the tray half has no grey card, five of nine rows can't be read, 9 of 11 times, 2 white ones | NOT JUDGED. The orchestrator's reading: a small light window over that corner, left out of the pictures. That fits only if the picture tool leaves it out by itself. A window that hides from capture reads as black for Kaleo too (crates/core/src/win/screen.rs), and then the menu should have had its card | Owner's PC, line 83. No lane |
| KD-404 | S2, blocks the launch | With Hide on Always or In the way the dock lies over windows and its text is black on black | Sure for the dock: tone.rs asks the wallpaper only, and coming in at the edge (dock.rs, slide) reads nothing. The Island does read the screen behind it, at each show and when the window behind changes, so black text there needs its own look | Lane 4, line 84 |
| KD-405 | S2 | The dock lay under Paint though the log said it stays on top | Fits the code, not proven: set_topmost throws away what SetWindowPos answers (crates/core/src/win/appbar.rs:310), nothing reads back whether the dock is on top, and coming in at the edge never puts it there | Lane 2, line 85 |
| KD-406 | S3 | 195 to 201 MB two minutes after the start, 241 MB after eight, Task Manager | The Performance check counts the same number, every process of Kaleo added up. On the test machine: 18.9 MB idle after the start, 30.1 MB ten minutes after, 78.9 MB at most in use. So the way of counting is right and the PC differs; which process holds it is not known | Lane 5, line 14 |
| KD-407 | S3 | Alt+Tab goes by which window lies on top, not by last use | Sure: SwitchList takes the windows in z-order. (Corrected: the one in front is not moved first, open() passes none. So with one always-on-top window the second is the window in front itself, with two it is the other always-on-top one.) The apps' tracker already knows each window's last use | Lane 3 |
| KD-408 | S3 | File Explorer's "New window" and middle click open nothing new with a Home window open | Sure, and seen on Windows (run 51919082792, Windows 11 24H2's kind, build 26100): with one window open, File Explorer started by its app id again stays at 1 window, explorer.exe gives 2. The same fault with Control Panel and Windows Tools. Notepad, Paint, Calculator, Terminal and Edge open a second one | Lane 3 |
| KD-409, 410, 412 | S4 | The last of 21 icons over the arrow; running apps between Create's pins; letters for a second | See the after-launch list | After launch |
| KD-411 | S4 | Names of desktop icons show through the dock with Hide on Always | Part of KD-404's mend | Lane 4 |

**The owner's own look, 26 December, 10:42 to 10:53, with a video:**

- **KD-405, S2, is real, and its cause is found (orchestrator, from the log; held against the code).** With Hide on Always the dock keeps no room, so an ordinary maximised window fills the screen and Windows says "busy (full screen)". shell_says_fullscreen (crates/core/src/cover.rs) takes that word when no overlay runs, and the test on line 706 asked for it. For two minutes the dock came in under the window. The Windows check has this very window (full-screen.ps1, Test-Frame) and was green because the test machine's Windows doesn't say busy there: a hole in our check. To be looked at with the mend: a Store app in full screen, which may look like an ordinary maximised window; not proven.
- **KD-404, S2, is confirmed:** clock, tray, Island chip and timer dark on dark over a dark window, and the window's words sharp through the dock.
- **KD-414, S3, before launch, new:** the dock leaves 0.8 s after the pointer, measured twice in the video; decided: 0.3 s. The slide of 0.2 s and the return after a window has gone stay.
- **KD-403** stays NOT JUDGED until the next look at the owner's PC.
- **Go-aheads:** the rehearsal once more (lane 5), #418's Design run once more on 91bfc617 (the Lead). The next landing: KD-404, 405, 414, #418, #421, then a build for the owner's PC.

**KD-406, memory, 26 December, lane 5's reading (no mend yet), [#428](https://github.com/ZemichaelX/kaleodock-app/pull/428) at 032718e5, not run on Windows:**

- **Known:** 241 MB is more than all our processes ever reserve on the test machine (158 MB at most), so about 80 MB on the owner's PC is something the test machine doesn't have. Six processes, the same as there.
- **A hole, held against the code:** the low-memory level is set 10 s after the pointer leaves the dock and by nothing else (src-tauri/src/memory.rs, one caller besides the start). What a Scene change by key brings back stays until the pointer visits the dock again. How much that is has not been measured, and it can't be the 80 MB alone.
- **A guess:** WebView2's graphics process with a real graphics card.
- **The script for the owner's PC** (memory.ps1 -Steps, about 5 minutes) reads figures only and sends nothing. At 53271bf7 it also reads after the pointer has been over the dock once: what falls there is the hole, what stays is held by a process. About 6 minutes, with the owner now, in lane 5's chat.

**KD-407's mend, [#429](https://github.com/ZemichaelX/kaleodock-app/pull/429) at c9e1e8ea, on top of #424:** read, right. The order goes by when each window was last in front, then windows not used since the start, minimised ones last. kaleo-core's 1,246 tests pass here. Not run on Windows; its new scenario alt-tab-always-on-top lets Windows' own Alt+Tab take the same steps first. Open: the PC test saw the always-on-top window chosen, which the old code does only with two of them.

**The orchestrator, 26 December, 11:09, and the mend for KD-405 so far:**

- **The next landing:** KD-404, 405, 414, #418, #421, with #424 (the Lead reads it first), #425, #426 and #429; KD-406 and KD-408 only if I have read them by 14:00. KD-404, 405 and 414 wait for nothing.
- **KD-404 is the dock only:** clock, tray, the Now playing and Focus tiles, over Claude in full size, tone on Auto. The Island reads well there and stays as it is. Its log shows it gone from 10:42:21.8 to 10:44:20.2 and from 10:47:34.5 to 10:47:41.9, both through KD-405.
- **KD-415, S4, after launch, new:** the Island stayed a light card for 2.4 s over a dark window that had just come up.
- **KD-407:** two always-on-top windows were open in the PC test, so the cause we read fits; no second one.
- **KD-406:** lane 5 mends it now; the check on the owner's PC waits for the next build.
- **[#430](https://github.com/ZemichaelX/kaleodock-app/pull/430) at 4b1748d6 (KD-405), not run on Windows:** the read-back is right (asks again on a reveal, on placing and when a window comes to the front; at most ten times in five seconds; no polling). **It doesn't mend the owner's fault yet:** the rule for "busy" is unchanged, and while the dock counts as stepped back every new look ends at once. That, its check with the busy word given, and KD-414 are still to come.

**KD-404's first part, lane 4, lane-4/kd-404 at 9243feb5, read, not ready, not run on Windows:** the dock reads the screen at its place while it is away, before each slide in, and takes its ink from that; while it shows, another window behind it gives the glass that reads over anything. No polling. Sent back, all three from the code:

1. **Frost gets the wrong ink.** With Frost the dock draws a still picture of the wallpaper and lets no window through, so it has to be judged on the wallpaper. Judged on a dark window it would take light ink on a light picture. That would be a new fault.
2. **A new wallpaper or Scene while the dock shows** leaves the ink of the old one, until the dock has been away once.
3. **The words behind still show.** Over a flat dark window with text no thicker glass comes; the order asks that the dock's text reads and the words behind it don't (with KD-411's icon names).

**KD-408's mend, lane 3, [#432](https://github.com/ZemichaelX/kaleodock-app/pull/432) at 16fe8df0:** read, right (the Lead read it too). Only a wish for another window goes through explorer.exe, for File Explorer, Control Panel and Windows Tools; a plain click, administrator starts and pins to a folder of their own stay as they are. 30 tests of the part pass here. Its scenario explorer-new-window hasn't run on Windows; a second Windows Tools window has been seen nowhere yet.

**KD-405 and KD-414, lane 2, read and right, neither run on Windows:**

- **[#430](https://github.com/ZemichaelX/kaleodock-app/pull/430) at b23eb461 (KD-405):** "busy" no longer counts when only ordinary maximised windows or clear overlays fill a screen; a game, F11 in a browser, or nothing that can be named still counts. The read-back stays as the net under it. The new Windows case gives the word "busy" itself, over a maximised window with its own title bar, and has to go red with the old rule put back.
- **NOT JUDGED there:** a Store app in full screen (Media Player, F11). Lane 2 added a guard by a guess: a Store window that ends exactly at the screen's edges still counts. The log line "Windows' own full-screen answer" now says what fills the screen, so one film on the owner's PC settles it (line 85).
- **[#433](https://github.com/ZemichaelX/kaleodock-app/pull/433) at d8bc837a (KD-414):** 300 ms in place of 800, the return stays at 800. An app's menu can take up to 650 ms to open, so the right click now holds the dock until the menu is there. Two new cases, icon to menu and icon to previews.
- The two together: 94 tests of these parts pass here.

**KD-406's mend, lane 5, [#434](https://github.com/ZemichaelX/kaleodock-app/pull/434) at 4582f0d8:** read, right, not run on Windows. Every use of a Kaleo window counts now (shown or hidden, a key, a press, the wheel, the pointer, a Scene switched), and memory is given back 10 s after the last one. Nothing is given back while a menu, panel, search or previews are open, the pointer is on the dock, or a drag is on. One timer from the last use, no polling. It lands with #428, which measures it. It can't bring the owner's PC under 150 MB alone if the graphics process holds the rest: that is still a guess, and the 6-minute check after the next build answers it.

**26 December, 11:30:** #424 at 364b611a (the doubt file is deleted off the main thread) read, right. #432 at a43b722c sent back: it takes for granted that Windows' own File Explorer pin has no target of its own. I found no proof; if it has one, "New window" on the usual pin would do nothing again. 16fe8df0 stays in the landing until then. The landing branch is claude/landing-after-pc-1798272911, at 284e3d0d with #418, #421, #425, #426, #429 and #432; #424, #428, #430, #433 and #434 are named to the Lead.

**26 December, 11:36:** #432 at 2c4fce5f read, right (20 apps tests pass here, builds for Windows, not run there). It asks the shortcut for its arguments, so it works whichever way Windows made the usual File Explorer pin. It takes 16fe8df0's place in the landing. The orchestrator's go in advance (11:31): one full Windows run on the landing branch once KD-404 is in and read, the checks for KD-404, KD-405 and KD-414 first.

**26 December, 11:45, the last heads for the landing:**

- **KD-404, lane 4, [#431](https://github.com/ZemichaelX/kaleodock-app/pull/431) at a1b603da:** read, right, with my three points in. Frost stays read on its wallpaper picture; a new wallpaper while the dock shows is no longer read as the old one; where there are words behind the dock, a window's or the desktop's icon names, it takes the Island's stronger glass. 57 glass tests pass here, and it builds for Windows. Not run there. Lane 4 also found that over a dark app the dock could stay a light bar; mended with it.
- What stays open of KD-404 after the run, on a real PC: the very first frames of the slide, and icon names where the dock took no glass. The words behind are left faint (about 2 to 1), not gone. After a start with "in the way", the dock is read on the wallpaper until it has been away once.
- **KD-406, lane 5:** #428 at f5f9ce3b has a line that is red when memory isn't given back after Scene changes by key alone; #434 at 76c20cb7 holds it. Both read, right.
- All eleven mends are named to the Lead. Nothing has run on Windows yet.

**26 December, 11:54, the owner's second video. The full run is on hold.**

- **KD-405 is not done with #430.** The orchestrator's cause was half right, and I passed #430 as right on that cause. The owner's log shows two more moments in which the dock stays away: while Snipping Tool picks or records, and with the bare desktop in front. #430 leaves both. Lane 2 goes on.
- **KD-416, S2, new, before launch:** the notification panel opens small, with Kaleo's own notes, then jumps to the long list, and for one frame the small card stands at the top of the new place. 5 of 5 openings in the owner's video, by the orchestrator's count. Seen in the code by me: `LIST_WITHIN_MS` is 300 and Windows took 486 to 640 ms there, and `sized()` in panel.rs moves the window before the page has drawn again. Lane 3.
- Asked of lane 2 beside that: the guard for a game that starts under a clear window (KD-346) has to hold for a recorder's window too.
- The run starts when both are in and read. The long memory jobs stay out.

**26 December, 11:59:** the landing branch at 7b572040 is read: all eleven mends in their last versions, three merge conflicts resolved right, KD-404's check first in its job. 1,697 Rust tests and 4,077 page tests green at the Lead's, nothing on Windows. It waits for KD-405's rest and KD-416.

**26 December, 12:12: KD-405, lane 2's second mend, [#430](https://github.com/ZemichaelX/kaleodock-app/pull/430) at 6deb55e6.** Read. Windows' "busy" now counts only for a solid window that fills the screen and isn't an ordinary maximised one, never with the desktop in front, and not while the person works in another program's window there. A game under a recorder's window is still guarded. 97 tests pass here, not run on Windows. One gap sent back: a full-screen tool window that isn't clear by its style would still count, and Snipping Tool's may be one; nobody has read its styles yet.

**26 December, 12:15:** the gap is closed, #430 at 691b98ea: a tool window never counts, however it is drawn. Read, right; 98 tests pass here, a fifth case for it in the Windows check. Named for the landing. Only KD-416 is missing.

**26 December, 12:35:** KD-416 (the notification panel) read at c7f0a61d, #435, right in the code; not run on Windows. The panel's window now takes the whole room beside the dock and stands still; only the card in it changes size, and glides. Notifications opens at once at its last size with heading, switch and quiet rows; Windows' list fades in when it comes.
- Checked here: it builds for Windows with its tests, the page tests for every panel pass, and no conflict with the landing branch.
- Filmed here in Chromium with the answer 600 ms late, nine cases (first opening, long, short, growing, no access, dock at the top and at the side, Dark, animations off): the edge at the dock moved in no frame, the old size was held until the app had made room.
- Not shown yet: Windows' own first frame, glass and shadow in step with the card. The new check films 15 openings on Windows; what it can't tell is red.
- If Windows never answers, Kaleo's own notes show after 5 s (lane 3's addition).
- **Not in yet.** The Lead wants the glide without animating the card's height, or one step for now and the glide later. One step isn't what was ordered, so that is the orchestrator's decision. The run waits for the new head.

**26 December, 12:40:** the orchestrator decided: KD-416 goes in as it is, with the glide. If the film on Windows shows the glide dropping frames, this build takes the one-step size change. The film doesn't measure that yet; lane 3 is asked for one line of numbers, in the check script only. The run doesn't wait for it.

Site, pull request 53 at 42a8442d: **PASSED.** Every check is green and its log read, 0 failing measurements in all 40 contrast jobs, 306 of 306 wallpaper cases right. Not covered: tablets where text or cards lie over the sculpture (after launch). To do once it is live: a look at the live page.

Site, pull request 55 at 68e007c4 (copy: KD-396, KD-397, KD-400; the checks' browser pinned: KD-402) is read and right: three sentences, no other change a visitor sees. Its checks run; PASSED only after them. It stands on 53 and goes in after it.

**26 December, 12:50: two new pieces before launch, in the build after this one.** KD-417 Edit dock (lane 2) and KD-418 Alt+Tab, wider and with the mouse (lane 3). Brief: docs/edit-dock-and-alt-tab.md on branch orchestrator/edit-dock-and-alt-tab (17efc1c8). Passed on to the Lead and both lanes. Pictures first, then the orchestrator's word, then the wiring. Goal: read and green on Windows by 28 December, 18:00; so finished heads by the evening of the 27th. For the owner's PC: lines 90 and 91. Next free number: KD-419.

**26 December, 12:55: KD-416, c7f0a61d taken back.** Its own Checks job (160552090203) is red for a real fault: the grey waiting rows can come out in the accent blue, depending on the order the stylesheets load. My film loaded only some of them and didn't show it; I named the head before that job was through. From now on no head is named before its Checks job is. Lane 3 mends it with the glide as it is. The one-step version (bc6bc35a) stays ready, not used.

**26 December, 13:00: site pull request 53 is live and looked at.** Four of its pictures compared with main, the same files; the start page opened at eight sizes, Light and Dark, and five more looks at Scenes (Chill, Stream, Code). Nothing cut at the side, no failed request. At 1024x768 the key hint lies over the lower half of the petals (tablets, after launch).

**#418's Design run 51917987095 (91bfc617) is green and read.** 0 failed.
- **KD-401 PASSED:** every start's first picture is there, looks count only once Windows' taskbar is gone. Starts 2 to 10 took the kept ink before the dock was drawn and kept it (34 at first, 34 at the end).
- **Still NOT JUDGED:** the first start after the PC came up (KD-357, line 73, lane 4: two restarts), and the glass of 179 surfaces, as in the runs before (lines 15, 28, 77).
- **Pictures:** 496. Compared with next's run by program: 322 the same, 24 new, 150 differ. The new ones and the largest differences opened: other wallpaper blots, clocks and windows behind; nothing new broken.

**KD-416, the version that lands: de4fc68a, read, right.** c7f0a61d's glide unchanged; the waiting rows no longer match the widgets' accent rule; glitches.ps1 prints how the card grows, frame by frame. 153 page tests and the type check pass here, no conflict with the landing branch. Not run on Windows; GitHub's Checks job was still running when this was written.

**KD-417, pictures at 3d3b2ee5 (lane 2, branch lane-2/edit-dock), all 16 opened:** sample data only, nothing cut or unreadable, nothing wired yet. On a small dock at the side the minus lies over a corner of the widget's glyph. Open question for the orchestrator: does a widget added here go only into the dock, or on the desktop too? In today's code a dock widget is always a desktop widget (`pin`, `unpin` in widgets.rs). To check in the finished head: the list leaves out Vercel and Netlify deploys as the library does; an older build reads the new saved layout without losing widgets.

**26 December, 13:02: KD-417 may be wired up,** with four changes from the orchestrator, passed on to lane 2 word for word: the minus sits on the icon's top right corner (16 px on S, never over a widget's glyph); the Scene's name regular and secondary; hits that begin with the typed letters first; the Widgets tab under the category headings of Settings. After that the same pictures from Windows and the film. Still open: only into the dock, or on the desktop too; lane 2 builds "only into the dock" in its own commit until there is an answer. KD-416 at de4fc68a: the readable-text check passes here too.

**26 December, 13:04: KD-417, the open question is answered.** A widget added in Edit dock goes only into the dock, the minus takes it away; one that is on the desktop too stays there. Two conditions: what is written or set in it (notes, to-dos, a running timer, an alarm) comes back whole with Undo, and again when the widget is added later; and a settings file from the build before opens with every widget where it was. Adding from Settings, Widgets stays as it is. Lane 2's four defaults are approved. Passed on word for word, with six checks for the finished head; line 90 has the note's case.

**26 December, 13:15: KD-418, lane 3's pictures (branch lane-3/alt-tab-wide-pictures, 26c88ab7), all 24 opened:** sample data only, nothing cut or unreadable, the sizes are the brief's. Not wired up. 19 windows fit in three rows on 1536 x 960; on 1280 x 720 "11 to 19 of 19" shows.
- **Time, today's card only:** 24 openings in the Design run 51917987095: shown after 179 ms at most; with 12, 16 and 18 cards 159, 172 and 161 ms. The new card has not been measured on Windows: that needs a run of its own.
- **Can't be done:** round corners on the live pictures; Windows draws them itself, as rectangles.

**26 December, 13:20: KD-416 is on the landing branch, dc4b8eef,** read, right: c7f0a61d plus the Lead's own fix for the blue rows (`data-ghost`). Still to come on top: lane 3's measuring line (de4fc68a, one test script). The one run waits for that and for the Checks job of pull request 435.

**Lane 4's question from #418's pictures: desktop icons shine sharp through a widget's text.** No new number: the test puts the widget there and switches the blur off; new widgets fill from the top right, where Windows has no icons at first. How it looks with the real blur is NOT JUDGED: line 49 has the case now.

**26 December, 13:06, the orchestrator's word, passed on to the Lead and lanes 3, 4 and 5:**
- **KD-418:** may be wired up, with the count while typing and the four differences; on narrow windows the picture goes to the left, under the icon. The picture run for the time with 19 windows has the go, after the full run.
- **KD-420, S2, lane 5, before launch:** the Island shows a song that isn't playing, with Spotify's logo as the cover. Seen by the owner once, on a6c0bf9f. Two causes are sure from the code (the first picture is kept; one read per word from Windows), which one it was is not known. Line 92.
- **KD-419, lane 4, before launch:** the Island steps aside when a window is under it; a setting Automatic, Always, Off. Line 93.
- Brief for both: docs/island-and-music.md on branch orchestrator/edit-dock-and-alt-tab (6de42b1c). The checks must be red on a6c0bf9f first. Goal: read and green on Windows by 28 December, 18:00. Next free number: KD-421.

**26 December, 13:09:** Alt+Tab (KD-418): typing chooses the first match that isn't the window you come from, that one only if it is the sole match; today it is always the first match. The red runs of KD-419 and KD-420 on a6c0bf9f have the go, after the full run and once the checks are read. The full run has my "read, go" for tree 51df7f5a (dc4b8eef plus de4fc68a); pull request 435's Checks job is green.

**KD-420, lane 5's first report (13:08): all eight points can be built, finished head by the evening of the 27th.** Five differences from the brief, agreed by me: it reads on while the song is still the old one; the manager is fetched anew only after two more reads; the window's title counts only if the session is the one that lags; the red run for "word missing" needs a switch in the measurement build; the logo is told by its look, for Spotify only, and a real black and white cover must not be hidden. The Island gets a song number that goes up only with another song.

**KD-419, lane 4's first report (13:08): all of it can be built, finished head by the evening of the 27th.** Agreed, with four points from me: a quick press at the top edge must reach the window below (the planned 2 px strip would have taken it); times are kept by the app, since a page hidden for five minutes may be woken only once a minute; a new song is told by lane 5's song number; "no flicker" is judged with the glitch job's recorder. Line 93 has the quick press and the second screen.

**26 December, 13:10: the one full run has started: 51932711557** on 45e270eb, tree 51df7f5a, the one I gave the "read, go" for: 3cc52847 with KD-416 (pull request 435 at 770c124f) and its measuring line. update=true, no memory jobs.

**13:12, new dates from the orchestrator:** KD-420, 418, 419, 417 (in this order) finished in code today by 19:00; who won't make it says so by 16:00. The Lead puts them on one branch in the evening, the Windows run goes overnight. Passed on to the Lead and all four lanes.

**26 December, 13:17: KD-420 in two steps.** Step 1 by 14:30 (reading until it is settled, after our own press, the cover replaced, a fresh manager, the log), for the owner's PC with Spotify in the afternoon; step 2 by 19:00 (the window's title, the player that plays, the check). Lane 5: both hold. The Lead's small run for step 1 (branch claude/kd420-try-1798280147, a34ccc3d, `safety_only`: checks, Windows build, the two taskbar safety jobs) read, right.
- **The check 6450c014, read:** 19 cases on three surfaces, 57 verdicts, the judge tries itself first. One hole, sent back: in "logo first, cover later" the cover of the song before has the same colour, so the case could pass with the fault in. Its red run on a6c0bf9f comes after the full run.
- **The Lead on 19:00:** works; the evening branch starts from 45e270eb.

**26 December, 13:29: the owner's wallpaper video.** KD-421 (S3, after launch): on the after-launch list. **KD-422 (S3, before launch): the dock's text follows a new wallpaper too late,** 1.7 and 2.3 s after the click by the owner's log on a6c0bf9f, more than a second after the picture. Read in 45e270eb:
- KD-404 changes nothing here. With Hide on Never it reads nothing off the screen, and the way from a wallpaper to the ink is the same as in a6c0bf9f.
- The order: Windows is given the picture; Kaleo waits until Windows names it on every screen (`taskbar-guard/src/wallpaper/windows.rs`, `show`); only then the tone thread is woken (`wallpapers/show.rs`, `serve`). It opens the full file and shrinks it to 256 pixels (`win/wallpaper.rs`, `read`), opens the same full file again for the texts at the screen's size (`glass.rs`, `read_at`, Clear and Prism), and then the dock changes.
- A guess, not measured: the two reads of the 5120 x 2880 file are most of it. GitHub's machines took 44 to 172 ms for the second read alone, of whatever picture they had. The log has a line "tone: slow to read the wallpaper" when the first read takes over a second.
- A Scene change goes the same way. No check judges the time: `wallpaper.ps1` gives the tone 5 seconds, with small pictures. Line 94.
- **Step 1 read, 644bea69 (draft pull request 436), sent back once.** Right: the later readings, a fresh manager at most once in 20 s, the logo, the log without names. One hole, shown with two tests of my own in its made-up player: after two quick presses the first of the two songs ends the readings, and the second never comes if Windows' word stays out. That is the owner's own case. The mend: always read to the end (3 readings after a word, 4 after a press) and never stop early, against the brief's "stop as soon as two agree"; decided by me.

**13:44, the orchestrator:** KD-422 goes to the Lead for tonight's branch, behind the four pieces and the Spotify build. The colour is worked out before Windows gets the picture, from a small copy; the check gets pictures of 5120 x 2880 and 0.3 s, red on 45e270eb first. KD-421's copy may come along, the fade not. KD-420: always finishing the looks is the rule now.

**13:48: KD-418 read, abafe01f (draft pull request 437), one small hole sent back.** Code, checks and page read whole; 16 page tests, 74 core tests and the type check pass here. Right: typing, the resting pointer, a click while Alt is held, the close button, the steps between rows. The hole, shown with a test: after a hang in which Alt's release was missed, the card goes, but the next Alt+Tab does nothing. Added by the lane and kept: a choice that Kaleo gets to over a second late is dropped, and Alt is looked at twice a second while the card is open. The time with 19 windows (250 ms), the mouse and a hung or killed Kaleo are judged on Windows overnight.
- **KD-422:** the Lead starts now on a branch of their own; by 19:00, else its own head the next morning.

**26 December, 13:55: KD-420 step 1's second commit, f0d167a8: read, right.** The second of two quick presses is no longer lost; ten quick presses with a late last song come out right too (made-up player). The Lead starts the Spotify build when its Checks job is green.

**KD-418, 85f9b17e: read, right.** The first Alt+Tab after a hang opens Kaleo's again. Goes to the Lead when its Checks job is green.

**KD-419, lane 4's first whole head 4b02208c (draft pull request 438): read, four faults sent back.** Lane 4: yes to 19:00, the check with the recorder at risk, word on that by 16:00.
1. Called again while it is still fading, the Island comes back cut off at the top and stays so until it closes. Page test: 0 to 150 ms into its going it rests 44 px too high; at 400 ms it is right.
2. By the code: with a window's edge just beside it, a wide Island can come and go without end.
3. As its page starts it can show over a window for a moment (page test).
4. By the code: a window that goes in the first moment of the watch can be missed.
- Decided: a pointer that happens to lie where the Island comes does not hold it until it has moved by 4 px, as in Alt+Tab. The other checks may run with the Island on Always; idle CPU and memory are measured on Automatic.
- Still to come in it: the quick press at the top edge, times kept by the app, lane 5's song number, the row in Settings.

**Full run 51932711557: the Windows build is green (13:50). Installer: artifact 17906929001, kaleo-dock-installer.** The owner gets it once both taskbar safety jobs are green.

**26 December, 13:57: KD-417 Edit dock, lane 2's whole head 2210d8a7 (draft pull request 439): read, one condition missing.** Lane 2: yes to 19:00, word by 16:00 if it slips. 2930 page tests, 167 core tests and the type checks pass here; the orchestrator's four changes are in the pictures. The Windows check films every step and judges every frame; it has not run yet.
- **Missing:** what is written or set in a widget that is only in the dock is gone for good after minus and Done, after a crash with the panel open, when it is pressed again in the panel, and with "Unpin from dock". The orchestrator's condition of 13:04 asks that it is there again; that message had not reached the lane. Lane 2 is on it, with tests for each way.
- Decided: a timer or an alarm that was taken out is silent once the panel has closed; back again, the alarm is set as it was.
- For the orchestrator: "Add to desktop" in the menu of a tile that is only in the dock. It is not in the brief; without it the weather's city, an alarm or the to-dos can't be set up.
- For the merge: one small conflict with KD-418 in popup.json, both sides stay. None with KD-419 and KD-420.

**26 December, 14:03: the Spotify build has the go.** f0d167a8 read, its code checks green (160577687179). The Lead starts the Windows build and both taskbar safety jobs for it.

**Site, pull request 55: not passed yet.** contrast (21) and (22) are red with one and the same thing (**KD-423, S4**): the bell in the Before and after dock measures 2.53 where 3 is wanted, but only in a frame where the window's lower edge leaves 5 px of it, mostly its red number. Whole, it passes; live today it is the same. The check gets mended, not the page: a cut icon is left out of that frame, counted, and red if it is never seen whole. The rest of the run is green so far.

**26 December: KD-418 (Alt+Tab) has the go for the evening branch.** 85f9b17e read, its code checks green (160578081871). Not judged on Windows yet: that is tonight's run, with the time for 19 windows (under 250 ms).

**26 December: the Spotify build's head is 36bda0cb** (try branch, f0d167a8 on top of the landing head; merge looked at, right). The Lead has the go for the run.
- Open, not explained: the Lead's first local test run ended with 72 failed, the next two passed in full (1,709), and the output of the first is lost. The song's own tests don't depend on time (read). The first run had 1,736 tests, the others 1,709, so it wasn't the same build; probably KD-422's work was in it. If it comes back, the output is kept.

**26 December, 14:02: the full run's first taskbar safety job is green and read** (160579124625, build 45e270eb): every case judged, no fault, one crash and that one caused on purpose. The second (next to TranslucentTB, 160579124633) still runs; the installer 17906929001 waits for it. The Spotify build's run is 51938321792 on 36bda0cb.

**26 December, 14:04: both taskbar safety jobs of the full run are green and read** (160579124625, 38 cases; 160579124633 next to TranslucentTB, 40 cases; none NOT JUDGED; one crash in each, caused on purpose). The owner can have the installer **17906929001** (45e270eb). Smoke is green too. Still open in this run: KD-404, 405, 414 and 416, and the pictures.

**KD-420 step 2, 9a717d55 (draft pull request 440): read, right but for one small thing.** The player that plays is shown, and Spotify's window title is the second witness. 46 media tests and the type checks pass; not run on Windows. Sent back: a player that says "changing" for a moment while it skips counts as paused, so with a video playing as well the Island could jump to that and back.
- Known limits: Next and then Previous within a second may show the song in between for a moment; with Spotify closed to the tray there is no title to help.
- The red run on a6c0bf9f uses b3389534 (22 cases, 66 verdicts).

**26 December, 14:07, the orchestrator's decisions.** "Add to desktop" stays; a row that opens the setting directly (the weather's city, an alarm, the to-dos) comes with it if it is little work, otherwise it is **KD-424**, after launch. The owner gets the Spotify build, not 17906929001, unless that turns red. Order for the machines: Spotify run, full run, the lanes' own runs, the site.
- Site, pull request 55: its run was cancelled to free machines. contrast (26) was red with the same bell as 21 and 22 (KD-423), in Dark. The Site Builder pushes the mend when I say so; the next run has to be whole.

**26 December: the full run's full-screen job is red** (160579125042, 45e270eb). KD-405's mend itself works on Windows: nine cases pass, among them four of the five busy ones, and with the faults put back all seven that could be judged went red.
- **KD-425, S3, lane 2, before launch:** with Hide on Always, when another program has taken the dock's place on top more than ten times in five seconds, the dock rests for 30 s, and in that time the screen's edge doesn't bring it back over a maximised window. Seen once in one run. By the code the strip that hears the pointer lies under the window as well, and nothing looks again after the 30 s; not proven. a6c0bf9f never took its place back at all, so this is no step back.
- **NOT JUDGED:** Windows says "busy" with the bare desktop in front. The test machine's own terminal lay there. Lane 2 mends the check.
- Snipping Tool opened no window there, so it stays on the real PC list (KD-405).
- Green and read for reds only: popup corners, Windows taskbar tile (one case NOT JUDGED: Esc with a menu of the taskbar open), first start, Do Not Disturb.

**26 December, 14:11: site, KD-423's mend 218f442d read, right.** Icons and single lines that the window's edge cuts to under half are left out of that frame and counted; one never judged is red. The bell with too light an ink on purpose is still caught. It was pushed before my word to wait had arrived; the Site Builder is asked to cancel that run until the Spotify run has its machines. Not passed until a whole run is green.

**26 December, 14:14: KD-420 step 2, 2bef499b, now c7623b81 (only ci.yml differs): read, right.** The player shown keeps its place while it changes songs, for at most 2 s, so a video beside it no longer takes it over. It goes to the evening branch once its code checks are green. The red check is 8ea77a95 (23 cases, 69 verdicts). Nothing of step 2 has run on Windows yet.
- Tonight's run of the evening branch (claude/evening-1798-1798282946, 471c80a1 so far: 45e270eb and KD-418) starts with the songs check beside the full tier. Once it is green, that check stays in the full tier.
- Asked: next stays on a6c0bf9f until the overnight run is green, since 45e270eb's own full run is red (KD-425).
- KD-420 step 2, decided: a song that is known only from the title of Spotify's window also goes into the Recently played list (a file on the PC, only while that widget is out, never logged or sent). Limits: no cover there, and seldom one song twice under two spellings.

**26 December, 14:25: the full run 51932711557, dock over windows (job 160579124866): red, by a fault of the check. KD-404 and KD-411 are NOT JUDGED on Windows.**
- **KD-426, S3, before launch, lane 4.** 59 checks passed, 22 failed, 23 judged nothing. The test machine draws no blur, so the dock was solid from the start, as it should be there, and the check expected glass. Its measurement of the words behind also lay exactly in the gap between two lines of text. All 61 pictures are extracted, eight cases opened: a solid light dock with dark text, readable over dark and light windows. Asked for: glass without the blur, a stop at once if the dock isn't glass, a better place to measure, and one short solid case.
- **Seen right:** the solid dock in every case, and with Hide on Never nothing is read. The read before the dock comes in took 8 to 33 ms, about 18 in the middle.
- **A window in the way (same job): right.** Ten cases, 20 of 20 each, no crash, no stall over 250 ms.

**26 December, 14:30: KD-417, new head 10f0d710 ([#439](https://github.com/ZemichaelX/kaleodock-app/pull/439)): the kept contents read, right. Not named yet.**
- A widget taken out of the dock is noted by its number in the same save. The next of its kind has that number again, and with it the note, the to-dos, the timer, the alarm or the picture, from Edit dock and from Settings, Widgets. After Done it is silent. A new Windows case takes four of them out and has them back, by Undo and after a restart.
- **Decided:** the Island (KD-419) keeps settings version 18, Edit dock takes 19. Both had 18 with different fields.
- Still to come: a test each for "Unpin from dock" and for End task with the panel open, and the pictures and film from Windows.

**26 December, 14:35: the full run 51932711557, four more jobs green, logs read.** Apps in the dock (40 pictures opened), drag magnify, memory suspend beside recycle, Do Not Disturb while Windows stalls (quit).
- **NOT JUDGED, three, as before:** a mirrored tray icon that changes its picture, its white well, and an app that ended without taking its icon away. This Windows tells nothing of them (real PC list).
- **KD-427, S4, a fault of the check, with the Lead.** The picture early-click-control-center is empty: only the desktop, no Control Center. The script takes it in the moment the window counts as shown, without waiting for its fade in. The log says it was drawn and opened. Asked for: a short wait and a look at whether the panel is really in the picture.
- KD-417 at 10f0d710, run here: 4,124 page tests, 207 core tests, the types and the Windows code check pass.
- Site, KD-423: the Site Builder's own numbers on 218f442d, light, light after launch and dark: 96 frames each, none failing; a bell made too light is caught. Both site runs are cancelled until their turn.

## 26 DECEMBER, 14:31, THE ORCHESTRATOR'S WORD

- **next stays on a6c0bf9f** until the overnight run is green.
- **KD-425 is real, KD-426 is the check.** KD-404 is not proven on Windows yet: the mended check goes into the overnight run, and the owner's PC with the Spotify build is the first real look, as line 1 of what he tries.
- **Settings versions 18 (Island) and 19 (Edit dock) are right.** The evening's build gets a test that opens a file of version 17 and one that opens a file of version 18. Passed on to the Lead.
- Confirmed: KD-425 comes first in lane 2.

**26 December, 14:40: the full run, Glitch watcher (job 160579125296): red, six finds, all in the new cases of KD-416. Everything older is clean.**
- **KD-416, the owner's fault is gone here:** 14 of 15 openings have one size from the first frame, and head, foot and shadow are never drawn off. The first opening of the notifications grows from 480 to 642 px, as built. Whether that glide drops frames is **NOT JUDGED** (KD-429).
- **KD-428, S3, new, before launch, lane 3: panels come late.** 5 of 15 openings came 176 to 193 ms after the press on film (allowed: 100 and one frame of 50), none under 112. The app's own log, click to shown, six openings: 88 to 112 ms. 38 to 56 ms of it is the read of the screen for the panel's colours, the rest the page, one after the other. The test machine has no graphics card; a real PC is not measured yet.
- **KD-429, S4, new, the check's fault, lane 3:** the glide can't be told from the light ground behind it, and the picture of the waiting rows is taken a second in, when the list is already there.
- Pictures: 15 opened. The waiting rows are in none of them.

**26 December, 14:45: KD-420 step 2, c7623b81, named for the evening branch.** Its code checks (160587142652) are green, the head is unchanged. Not run on Windows yet: that is tonight's songs check. Named so far for tonight: KD-418 (85f9b17e), KD-420 step 1 (f0d167a8) and step 2.
- **Update job of the full run (160579125120): green, log read.** From an older build to this one with every setting kept, back again from one that doesn't start, a locked program file, a full disk. No crash.

**26 December, 14:50: KD-426, lane 4's first mend e8a4f7e3 read, right, not named yet.** Glass without the blur, the words behind in two columns so that a line always crosses the place measured, no limit softened. Still asked for: a stop at once if the dock isn't glass, and one case with the solid dock whose text colour is judged too. The Lead's clean numbers for the evening branch at 471c80a1: 1,722 Rust and 4,087 page tests, none failing.

**26 December, 14:55: KD-425, lane 2's mend 47d02110 (pull request 441) read, right, not run on Windows.** While the dock rests after another program kept pushing in front, its strip at the edge still goes back on top, once a second at most, and the pointer at the edge always brings the dock in. The rest itself stays, no polling. No conflict with KD-417, 418, 419 or 420. New cases in on-top.ps1: the strip during the rest, the edge after the rest with nothing else happening, a dock on screen; the bare desktop case puts every window away first. It is named for tonight once its code checks (160596841847) are green, and counts as mended once tonight's run has judged those cases.

**26 December, 15:00: the evening branch is at 9bf99d31:** 45e270eb with KD-418 and both parts of KD-420, nothing else in it (checked by me). The Lead's numbers: 1,762 Rust and 4,089 page tests, none failing. My run of KD-425 (47d02110): 13 of its tests pass, the Windows code check is clean.

**26 December, 15:05: KD-422, 202c4a58, read, right, not named yet.** The picture's file is read once, beside Windows putting it up, and the text's colour changes only once Windows names the picture. Only the newest pick is read, one nobody used is let go after 10 s. Its three tests pass here, the Windows code check is clean, no conflict with the evening branch. Missing: a Checks job (it has no pull request), the check seen red on 45e270eb, and the text's colour judged after ten quick Scenes. A risk that only a real PC shows: the colour is ready sooner now, so it must not come before the picture (line 94).

**26 December, 15:10: KD-417, e5f548b2, read, right, not named yet.** The three missing ways are tested (Unpin from dock, pressed again in the panel, End task with the panel open), the settings are version 19, the minus shows the pointer over it. Opening the setting straight from "Add to desktop" is not little work: KD-424, after launch. It is named once its code checks (160598006017) are green. NOT JUDGED on Windows: all of it, the script, the pictures and the film run tonight.
- **The Spotify build is made:** artifact 17909303860, head 36bda0cb. Both safety jobs run.

**26 December, 15:15: the full run, Island pointer (job 160579125300): green, log read.** Clicks, double-clicks, drags, finger and pen beside the Island reach the window behind at 100, 125, 150 and 175%, no row short. One stall of 504 ms, none over a second.
- **KD-430, NOT JUDGED, lane 4:** the same over a window that runs as administrator. On the test machine nothing separates the two, so only a real PC can show it. It stood in the log of every run and on no list; now it is in line 33.

**26 December, 15:25: KD-419, 36d426d4, read. My four faults are mended (seen in my own page tests), one small new one sent back.** Nothing of it has run on Windows; its check, 14 cases, has never run.
- **KD-431, S4, new, lane 4, by reading:** the clock the app keeps for the hidden Island starts a sleeping thread for every moment asked for and never ends the old one, up to 6 hours. With an event later in the day every song leaves one behind. One waiting thread is enough. With it: the wait isn't asked for again after 6 hours, and whether it counts the time the PC sleeps is open.
- It is named for tonight once that is in, with the new head of KD-426's check, and its code checks are green. The red run on a6c0bf9f waits for the machines.
- What the test machine can't judge is in line 93: a real player, two screens, a dock at the top, 125%, no animations, both looks, F6, sleep.

**26 December, 14:50: KD-422, new head 1edd880a (pull request 442), read, right.** Only the check changed: after ten quick Scenes the dock's text must fit the picture that stays, with the big pictures. Named once its code checks (160598822668) are green. The branch for the red run holds 45e270eb's app unchanged and the new check only; the Lead starts it after the full run and the Spotify run.
- **The full run, Scenes (job 160579124615): green, log read,** nothing NOT JUDGED, no stall. My own run of KD-419 (36d426d4): 99 core tests and 192 page tests pass, the Windows code check is clean.

**26 December, 14:53: KD-426, the mended check a8a80a87, read, right.** It stops with one red line if the dock isn't glass; words behind that don't cross the place measured are a FAIL of the check; two cases at the end judge the solid dock, its text colour included. Named once its code checks (160599499606) are green. KD-419 has a new head, f84f1e5a, the same plus this check; KD-431 is still to come.

**26 December, 14:56: KD-428 and KD-429, lane 3's ab257029 (pull request 443), read, right, not run on Windows.** Kaleo reads the screen for a panel's colours while the page draws it, no longer one after the other. The panel shows once both are done and it is drawn in the colours that were read, so a wrong guess is never seen. Lane 3 expects 42 to 61 ms where it was 88 to 112; that is an estimate. The glitch watcher now also holds the 100 ms by the app's own log, looks for a wrong colour while a panel fades in, films the first opening of the list over blue so that its glide can be judged, and takes the picture of the waiting rows by the clock. Named once its code checks (160600984155) are green.

**26 December, 15:00: the Spotify build, run 51938321792 on 36bda0cb, is green and read. Installer 17909303860.** Code checks, build and both taskbar safety jobs: 40 cases passed beside TranslucentTB, 38 without it, none failed, nothing NOT JUDGED, no stall. Each job has one crash in its log and it is the test's own ("A panic restores the taskbar"). It holds 45e270eb, whose own full run is still going, and step 1 of KD-420, nothing else. KD-404 and KD-405 meet the owner's PC with it for the first time.

**26 December, 15:03: KD-425 is named for tonight's branch: 47d02110, read, code checks green.**

**KD-432 (S3, before launch, lane 5's own find): two rows are missing in Settings, General.** "Next event on the Island", decided on 23 December, can't be switched off anywhere, and "Remove calendar" is only there inside a widget: the commit that puts both in place was never landed. The mend is a5786905 (pull request 444), read, right: the two rows and the two permissions they need, no conflict with tonight's pieces. Named once its code checks (160602420161) are green.

**KD-433 (S3, before launch, lane 4, by reading): with Island on Off the calendar is still read for it.** `island.rs` (259 and 386) asks for the calendar by the Next event switch alone. Settings says "It's read only while something shows your events", so Kaleo would go online for nothing. Asked for with KD-431, by 16:00 UTC.

**26 December, 15:06: the full run, Design shots (job 160579124891): green, log read, pictures opened.** 498 pictures. Beside the last run I read (57ad3d1f): 294 the same, 131 changed, 58 a pixel larger or smaller, 15 new. Opened: every new one, every one that changed clearly, and the tray, switcher, widgets, panels, black blur and dock edges in Light and Dark at 100% and 125%. No fault from the new work. 186 lines are NOT JUDGED: 184 are Windows' own blur, which this machine draws black (KD-378, the owner's PC), two are the kept text colour at a cold start (KD-357, the owner's PC).

**Named for tonight's branch:** KD-425 47d02110, KD-417 e5f548b2, KD-426's check a8a80a87, KD-422 1edd880a (goes in last). Code checks of all four green. Open: KD-428/429, KD-432, KD-419 with KD-431 and KD-433.

**KD-434 (S4, the test's fault, lane 2): a page test of Edit dock fell once in 15 runs here** (a whole run on a busy machine; `Edit.test.tsx`, "says whose dock it is, and has the keyboard in the search field"). It asks for the focus as soon as the panel is in the page, and the focus comes a moment later. The app is right.

**Suggestion, KD-435: the weather of a city far away shows this PC's hours and doesn't say so.** Seen in the pictures and in the code (`WeatherWidget.tsx`, the hours have no time zone of their own): for Nairobi it says 72° at 7 AM while it is 3 PM there. Right for travel plans, odd for a glance. After launch, unless the orchestrator wants it earlier.

**26 December, 15:10: KD-419's last head b3dc34af, read, right.** KD-431 is mended: one thread waits for the newest moment only, goes by the PC's clock and looks again after sleep and after the clock is set (four new tests). KD-433 is mended in the same commit: with the Island on Off the calendar isn't read for it. Named once its code checks (160603577586) are green. KD-434 is mended too, 6eb33027, the test only, and goes in after KD-417.

The evening branch stands at 3c2c9fde: compared, 9bf99d31 plus KD-425 and nothing else.

**26 December, 15:15: the full run, behaviour matrix (job 160579124953): RED in two of its 53 scenarios, log read. The other 51 are 20 of 20, no stall, no crash.**

**KD-436 (the check, lane 3; behind it KD-407 is NOT JUDGED): alt-tab-always-on-top, 0 of 20.** It falls each time in its first half, with Windows' own Alt+Tab: Windows brings the minimised window forward, where the check expects the always-on-top one. Kaleo's own half has therefore not run once. It also means that "minimised ones last, as Windows has it" isn't shown: with a window minimised from outside Windows does it differently; how it is when the user minimises it is open. Asked for: the steps judged on their own, the minimised one as a scenario where Kaleo has to do what Windows just did. Real PC: line 87.

**KD-437 (S4 if it is the check, S3 if it is the menu; lane 3): "New window" in File Explorer's menu, 0 of 2.** A second window came and was in front, but by the log another row had been pressed, the second pinned folder. Either the check got the row's old place, or the rows still move half a second after the menu shows. Lane 3 finds out which. The three other ways for File Explorer and all ways for Control Panel are right. Real PC: line 88.

**26 December, 15:20: the evening branch stands at 1bcf5979, compared, right.** Three merges on 3c2c9fde: KD-417 (e5f548b2), KD-434 (6eb33027) and KD-426's check (a8a80a87). The one conflict, the popup window's permissions, has everything of both sides and nothing more.

**26 December, 15:25:** KD-428/429 (ab257029) named for tonight, code checks green. KD-419: lane 4 pushed once more (128260b8: with the Island on Off the calendar isn't read at the start either), which cancelled the checks of b3dc34af. Code read, right; one sentence in Settings goes out again, as it isn't true with the Island on Always. A new head follows.

**26 December, 15:30: KD-437 is the check's fault, KD-438 is new.** Lane 3 drew the menu again: in the window of the shorter menu opened just before, "New window" stands where the finished menu has the second pinned folder, and that is where the check clicked, both times, 60 to 76 ms after the menu showed. A hand isn't that quick.

**KD-438 (S3 until filmed, NOT JUDGED, before launch, lane 3): a taller menu after a shorter one may show for a moment laid out for the shorter one, then jump.** The page says it is drawn without checking that it has its new window; panels have waited for that since KD-416. Whether it is ever on the screen, no log says. Asked for: a film check, red first on 45e270eb's app, and a small mend. The mend goes on tonight's branch if I have read it by 16:00 UTC.

**26 December, 15:35:** the evening branch stands at 6d60ff75, compared: 1bcf5979 plus KD-428/429 and nothing else. KD-432 (a5786905) is named, code checks green.

**26 December, 15:20:** the evening branch stands at 3ae71a58, compared: 6d60ff75 plus KD-432 and nothing else. Still to come: KD-419 (new head), KD-422 last, lane 3's checks.

**26 December, 15:25: KD-419 now carries the evening branch (16e46f15), read, the merge is right.** Settings version 19 holds the Island's choice (18) and Edit dock's (19). **The orchestrator's two settings files are covered:** `every_file_since_v12_loads_whole` opens a file of 17 and one of 18 with version 19; nothing in them is lost, in use or on the disk, the Island is Automatic for 17 and the file's own choice for 18, and a second start finds the same and writes nothing. One sentence in Settings still goes out; my own run of the tests is under way.

**26 December, 15:30:** KD-419's last head is 77b9b009, the sentence is out; read, my tests pass (281 page tests, 106 of the Rust ones, the Windows code compiles), its code checks run. The Lead's settings check (c19fe9cb, test only) is read and right: every older file is saved as version 19, and none before 19 has widgets taken out of the dock. It goes on right after KD-419.

**26 December, 15:35: the full run, Do Not Disturb and Warm screen (job 160579124577): green, log read.** 23 cases passed, none failed, none judged nothing, no stall. After Quit, after a crash and after an uninstall while running, what the user had set is back, and the warm screen is gone after Quit and after a crash. Only Performance is still running.

**26 December, 15:40: lane 3's three pieces, read, right; their code checks run.**

| Piece | Hash | What |
|---|---|---|
| KD-436, KD-437, checks only, [#445](https://github.com/ZemichaelX/kaleodock-app/pull/445) | 6957731e | Windows' and Kaleo's Alt+Tab judged each on its own. New scenario alt-tab-minimised: Windows goes first, Kaleo has to bring the same window. Every menu case now clicks a row only once the page itself has that row under the pointer, and compares it with the app's log |
| KD-438, mend, [#446](https://github.com/ZemichaelX/kaleodock-app/pull/446) | f69b1969 | A menu shows only once its page has its own window, 150 ms at most. The log says how long it took |
| KD-438, red first, never to land | 10380195 | The film of a tall menu after a short one, on the app without the mend |

**To expect tonight:** alt-tab-minimised is red if Windows goes by last use also for minimised windows. Then Kaleo's rule is what is wrong, not the check, and the line in its log decides the mend.

**26 December, 15:45: the evening branch didn't build for Windows at 6d60ff75 and 3ae71a58, mended in d4713421, read, right.** KD-417 and KD-428 each fit alone; together a panel's request lacked the time of its click. The Lead found it. I had called both heads right after comparing their contents, without building them for Windows; from now on I build each head for Windows first. Nobody got a build of them.

**26 December, 15:50: KD-419 (77b9b009) named for tonight, its code checks are green.** My trial of d4713421 with KD-419 and lane 3's two pieces: no conflict, all 4,185 page tests pass, the strict code check for Windows is clean. The Rust tests are the Lead's, after each merge. Not run on Windows yet.

**26 December, 15:50: the owner's PC with the Spotify build (36bda0cb), log of 15:27 to 15:36, read by the orchestrator.**

- **KD-439, S2, new, before launch, lane 3: Kaleo's Alt+Tab is too slow on the owner's PC.** 13 windows at 125 %, ten openings: 178, 199, 199, 203, 210, 219, 239, 271, 282 and 385 ms. Three times the 250 ms ran out, Windows' own came, and Kaleo's flashed up 20 ms later and went. That is still the narrow card. 131 to 256 ms go before the card is laid out.
  - Sure, from the code: the flash is a race. The part that gives Alt+Tab to Windows and the part that shows the card don't ask each other.
  - Sure, from the code: the card never shows before 150 ms, on purpose, so that a quick Alt+Tab shows nothing. "Under 120 ms" can therefore only mean ready, not on screen, unless the 150 go down.
  - A guess: the read of the screen for the card's colours takes much of it. The next log is to name each step.
- **KD-420: the lag didn't show itself, its cause is not known, stays open.** 24 of 24 presses brought another song, 18 in 176 to 262 ms, 6 in 617 to 1401 ms. All 27 songs and covers right at the first read.
- **KD-405, partly shown:** seven times Windows said busy for a clear window over the screen, the dock stayed on top each time, and the edge brought it 16 times. Not shown: F11 and the two films.
- **KD-428, first real numbers, without its mend:** hidden icons 114, Wi-Fi 184, battery 73, notifications 145, 72, 68 ms. The first opening of each kind is the slow one.
- **KD-404** (the dock over a dark window) isn't in this log; the owner's own look decides it.

**26 December, 15:55: the evening branch stands at 438733a4, compared and built for Windows, right.** d4713421 plus KD-419 (77b9b009) and the settings check, nothing else. Lane 3's two pieces and the wallpaper text (KD-422) are still to come.

**26 December, 16:00: the owner's video and words on the Spotify build (36bda0cb), checked by the orchestrator against log and code.**

| Number | S | Lane | What |
|---|---|---|---|
| KD-440 | S2, before launch | 3 | Kaleo's Alt+Tab puts every minimised window last. Windows, filmed seconds apart with the same 13 windows, goes by last use, minimised or not. The browser used a moment ago and minimised stood at the very end. Windows also shows pictures of minimised windows, Kaleo a white box with an icon, 10 of 13. Answers KD-436 |
| KD-441 | S2, before launch | 4 | The Island's look. On the bare desktop in a dark Scene it opens dark and then turns into a nearly solid white card (5 of 13 openings). After a Scene change it keeps the look of the Scene before, 26 seconds in the log |
| KD-442 | S3, if little | 4 | Over a window with words, the words show too sharply between the dock's tiles (guard 67 to 72, wanted 80 or more) |

**Passed on the owner's PC:** KD-404 over dark windows; KD-416, the notification panel: one size, grey rows, then the list. The owner says the songs are instant now; KD-420 stays open, as its cause isn't known.

**Seen in the code (438733a4):** while the Island shows, it reads a strip just under itself, not what is behind it. Open, that strip lies across the names of the desktop's icons. Its watch hears windows only, no new wallpaper; the notes that pop up use the same watch.

**26 December, 16:05: the full run 51932711557 (45e270eb) has ended, every job read.** Performance (160579125194) is green: idle CPU 0.12 % (limit 1 %), memory 19 MB idle after the start and at most 110 MB in use (limit 150 MB, no graphics card there), the first frame after 15 seconds of rest 11 ms. The two stalls in its log, 350 and 800 ms, are the check's own test freezes.

**KD-406 on the test machine:** after four Scene changes by the keys alone Kaleo gave the memory back by itself after 7.4 s. On the owner's PC the 6 minutes are still to be done.

**The run is red in four jobs, each with its lane:** full screen (KD-425, mended tonight), the dock over a dark window (KD-426, the check, mended tonight), the glitch watcher (KD-428, KD-429, mended tonight) and the behaviour matrix (KD-436, KD-437, checks mended tonight; KD-440 behind the first).

**Started or free to start now:** KD-422 red first (the Lead), KD-420 red first (lane 5), KD-438 red first (lane 3), KD-419's and KD-426's checks on the old app (lane 4, only if it costs nothing today). KD-436 and KD-437 (6957731e) are named for tonight, code checks green.

**26 December, 16:02, from the orchestrator.** KD-439's goal: the card ready under 120 ms after the Tab, on the screen between 150 and 170; the 150 ms stay. KD-420: the six slow presses on the owner's PC (617 to 1401 ms) weren't Kaleo's: it read the new song about 40 to 50 ms after Windows' word each time, the rest was Spotify and Windows. Nothing to mend there.

**26 December, 15:50.** The evening branch stands at e6a50365, compared: 438733a4 plus KD-436 and KD-437's checks. Runs on the old code, meant to be red: KD-422 [51949517774](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51949517774), KD-420 [51949606261](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51949606261).

**[#447](https://github.com/ZemichaelX/kaleodock-app/pull/447), lane 5, b74a8291, a check only, read, right.** After an uninstall that keeps the settings, the three files with what the dock found out by itself about the PC's blur and the wallpaper's ink are gone. The uninstall deletes them already, nothing had looked. Goes on tonight once its code checks are green.

**26 December, 16:00: the evening branch stands at 7c086c50, compared and built for Windows, right.** KD-422 (1edd880a) is on, earlier than planned, because KD-441 builds on it. The only joined lines are two imports in tone.rs. KD-438's mend (f69b1969) is named, its code checks are green; the uninstall check (#447) follows.

**26 December, 16:15: a new blocker, KD-443, and KD-444.** The orchestrator's brief is docs/clear-glass-and-wallpaper.md on orchestrator/edit-dock-and-alt-tab. KD-442 is withdrawn.

**KD-443, blocker, lane 4, one piece with KD-441.** On Clear glass the dock is nearly solid over the bare desktop. Proven with a test of my own on the rule in the code (6f355595; 125 plain colours and five busy pictures; looks above 30 % glass):

| Clear glass, no window behind | Auto | Light | Dark |
|---|---|---|---|
| dock, names of icons behind it | 401 of 500 | 431 of 500 | 470 of 500 |
| dock, plain wallpaper, no names | 90 of 250 | 174 of 250 | 166 of 250 |
| widgets, plain wallpaper | 10,403 of 35,375 | 20,736 | 25,035 |
| wallpaper can't be read | all, 80 to 88 % | | |

Also: the names turn the dock's tone in Auto (20 times in Clear, 38 in Prism). At 30 % the main ink reads on every plain colour in the right tone (5.4 to 18 to 1), but not in a tone picked against the picture (Dark on white 1.8, on beige 2.6, Light on black 2.0). The help at the text belongs to the same piece.

**KD-444, S2, lane 2, before launch.** A new wallpaper comes 1.0 to 1.95 s after the click, the look follows 0.5 to 1.3 s later. Tonight at least the log line with the time of each step. It takes KD-421 in.

**The overnight run waits for KD-443 and KD-441, until 21:00 at the latest.** Before that a try build for the owner's PC with KD-443's first part.

**The evening branch stands at c22cf836, compared, right:** plus KD-438 (6f355595, built for Windows) and the uninstall check (#447). **[#448](https://github.com/ZemichaelX/kaleodock-app/pull/448), lane 3, 2d672e3c:** KD-440's order and KD-439's flash, read, right, built for Windows; code checks running.

**26 December, 16:12, KD-444's log line, lane 2, ecbab008, read, right, built for Windows.** One line per wallpaper change with the time of each step, from the click to the look. Not run on Windows yet. For the try build tonight if its code checks are green in time, so the owner's PC gives the real times. The mend itself comes tomorrow.

**KD-445, S3, lane 2, new, found by lane 2 in the code, not seen on a screen yet.** A wallpaper picked for the desktop while the one before is still coming up is lost: Settings shows the second, the screen keeps the first. Goes into KD-444's mend, test red first.

**26 December, 16:25: the evening branch stands at fe8b0497, compared and built for Windows, right.** On it now KD-440's order and KD-439's flash (#448). **[#449](https://github.com/ZemichaelX/kaleodock-app/pull/449), lane 3, 87a121ff, KD-439's speed, read, right, built for Windows:** the page is told first and the screen is read beside its work; the log has every step from the key. For the try build if its code checks are green in time, so the owner's PC gives the real numbers. A red of the 120 ms on the test machine is that machine's number, it has no graphics card.

**The six pictures for KD-443:** drawn here with our own dock and widgets on real Scene wallpapers, looks from the rule in the code. They give the owner's own numbers (55, 62, 67, 70, 72). Held at 30 %, Light on a dark picture loses song, clock and date in the dock; that's what the second part has to help.

**26 December, 16:35: from now on the look round comes first** (docs/tester/look-round.md: the rule, the score, the rounds). First one on fe8b0497, before the mend: not passed, KD-443, and new **KD-446** (S3, lane 4: a light window's words run through the open Island). The try build starts only when its own round is clean.

**26 December, 16:40: [#449](https://github.com/ZemichaelX/kaleodock-app/pull/449) (KD-439's speed) is green and named, before the try build.** What it could make worse: for a moment Alt+Tab lays its cards out in the look it had last time; only a real PC shows whether that is ever seen. **KD-444's mend with KD-445, lane 2, [#451](https://github.com/ZemichaelX/kaleodock-app/pull/451), a36216d2: read whole, right, built for Windows, not run there.** Windows gets a copy in the size of the screens; the last pick stays. Four points sent back, none a blocker (memory and CPU while the copies are made, the look after a failed change, one picture kept too long, sharpness before and after). Not tonight: it handles the user's own wallpaper; first tomorrow, its own run may start behind the overnight run. The log line alone is [#452](https://github.com/ZemichaelX/kaleodock-app/pull/452), for the try build once its checks are green.

**26 December, 16:50: the look round stops the owner's try build** (docs/tester/look-round.md). KD-443's first part ([#454](https://github.com/ZemichaelX/kaleodock-app/pull/454), d6de5c73) makes Clear clear, my rule tests are green, it builds for Windows with the evening branch. But with a tone picked against the picture the small texts nearly vanish; the help at the text comes first now, before KD-441 and KD-446. New **KD-457** (S3, lane 4: the open Island is nearly solid on the desktop). Meanwhile a build for the machines only, never for him: 87e38786 + #452 + #454, and lane 3's look round on Windows has its first trial.
**The red runs on the old code:** KD-422 (51949517774) and the songs (51949606261) prove nothing, both scripts were at fault, not the app: a terminal lay over the spot that was read, a wallpaper's button was pressed the wrong way, and the song check could write no verdict (69 NOT JUDGED). Both go once more with mended scripts; [#455](https://github.com/ZemichaelX/kaleodock-app/pull/455) is read and right. **[#450](https://github.com/ZemichaelX/kaleodock-app/pull/450)** (KD-440, pictures of minimised windows, 3e4a962a): read, right, green, built for Windows; could make worse: with many minimised windows Alt+Tab asks Windows for each picture before it opens, a few ms each; the case with 19 windows shows it tonight.

**26 December, 16:55: the orchestrator went through 36bda0cb on the owner's PC.** Good: panels in 49 to 85 ms, Settings in Dark, Prism, Frost, Solid, all dock edges and sizes, Control Center, calendar, keyboard list. New, passed on:

| Number | What | Lane | When |
|---|---|---|---|
| **KD-447, S2** | Win+D and our own Show desktop make all widgets vanish; seen twice | 2 | before launch; tonight's branch if read by 21:00 |
| **KD-448, S3** | Three tones on one desk in Auto. Ruling, in place of the old one: what opens from the dock takes the dock's tone, what opens from the Island the Island's; if it can't be read, more glass, never the other tone. One desk, one tone | 4 | before launch, after KD-443 and KD-441 |
| **KD-449, S3** | Settings stays Light in Auto over dark Scenes | 5 | before launch |
| **KD-450, S3** | Focus' timer can't be ended and runs on in other Scenes | 4 | before launch if small |
| KD-451, S4 | The preview keeps the old app when the pointer jumps to the next icon and rests | 3 | only if tiny |
| KD-452, S4 | The widget library: real town and time, made-up sunset | 2 | only if tiny |
| KD-453, S4 | Chrome's menu lists New window twice | 3 | only if tiny |
| KD-454, S4 | Dock left or right and hidden: the Island isn't in the middle | 4 | only if tiny |
| KD-455, S4 | Search marks the first pinned app as if chosen, its foot says otherwise | 3 | only if tiny |
| KD-456, S4 | The Wallpapers page doesn't show at the top which one the Scene has when it comes from another group | 5 | only if tiny |

KD-441 seen again: after four of seven Scene changes the Island had the old tone. KD-444 there: 0.75 to 1.1 s for the built-in pictures, 1.3 to 1.4 s for downloaded ones.
**The try build no longer waits for the Windows round:** drawn round clean, both taskbar jobs green, then the run's number goes to the orchestrator, who installs it.

**26 December, 17:00:** the Island's piece (03bef857, lane 4: KD-441, KD-446, KD-457) is read and right in the pictures; its own Windows check runs now, it goes into the try build with the text help, which lane 4 expects by 18:15. The machines-only build (run 51956526859) and the first look round on Windows (51956555218) are running. #452 has green checks.

**26 December, 16:58:** the song check (lane 5, 821e6982 and the same check on the old code, d3a94013) is read and right; its red run gets the next free machine. **KD-449, decided:** on Auto, Settings takes the desk's tone from the wallpaper, as its own line says ("Light on a bright wallpaper, dark on a dark one."), and follows it while it is open. Not the dock's own tone, which goes by the window behind the dock. Tomorrow, with measured texts and before and after pictures.

**26 December, 17:01:** lane 3's whole look round on Windows read (run 51956555218, an older build). New: **KD-460, S2, lane 5:** a wallpaper changed outside Kaleo isn't noticed; texts of dock, widgets and Island can't be read until the next Scene change. Details in look-round.md.

**26 December, 17:07:** #450 (KD-440) and #452 (KD-444's log line) are on the evening branch, c615f611, compared and built for Windows, right. #455 is green and may land. **KD-447, lane 2, [#457](https://github.com/ZemichaelX/kaleodock-app/pull/457), 274a2375: read, right in code, built for Windows alone and with tonight's other pieces.** The widgets' window goes up with the desktop on Win+D and down with it, by Windows' own events, without polling. What it could make worse: on the way back the widgets could lie over a window for a frame or two; the check films that. It goes on tonight's branch only once Windows has shown it, with the pictures opened. NOT SEEN by any machine: two screens, and a wallpaper program with a window of its own.

**KD-461, S3, lane 2, new, found by reading, not seen yet:** after Win+D the Island, and a dock that hides, still take a window that lies under the desktop for one behind them. `behind::under` and `windows_in_the_way` never ask whether the desktop lies over it. By the code: thicker glass than Clear allows on the desktop, the tone of a window nobody sees, and with "In the way" the dock and the Island stay away though the desktop is free. The build on the owner's PC has it too. Red first on Windows; tonight only if read by 21:00, else tomorrow.

**KD-438's film can't show the jump (run 51950487078, the app without the mend):** 0 of 6 openings, where it should have been red. The film has one picture every 50 ms, a shorter jump falls between two. KD-438 stays NOT JUDGED (line 96); the mend stays as harmless. Lane 3 makes the case sharper later. The 7 frames of late panel content in that run are KD-428 and KD-429, known.

**26 December, 17:10, the orchestrator's answers (17:04):** the dock that turned light over the city had no window behind it; it read the bare screen with the icon names in it (Dark 59 from the wallpaper, Light 70 at the reveal). With d6de5c73 the wallpaper alone decides. **KD-462, S2, lane 4, blocks the try build:** there is no blur behind dock and widgets in Clear, on no PC; names run through the texts, so each text gets a soft backing where one lies behind it (look-round.md, 17:08). **KD-460:** besides Windows' own event Kaleo looks at each reveal whether the picture is still the one it knows. KD-449 (the desk's tone) and KD-458 (before launch) are confirmed. The machines-only build may go on the owner's PC for judging and is replaced in the evening. New on the after-launch list: "Show dock on".

**26 December, 17:20: KD-461's mend, lane 2, [#460](https://github.com/ZemichaelX/kaleodock-app/pull/460), fc508704: read whole, right, built for Windows.** Only windows over the desktop count now, for the Island, for a dock over windows and for "In the way". It holds KD-447's mend; one run judges both. Both join tonight's branch after the try build is cut, if that run is green and its pictures are right. Could make worse: the dock may be seen over the returning window until it has slid away.

**KD-463, new, lane 2 by reading, S2 until Windows shows otherwise, before launch, not tonight:** with a borderless app or a video in full screen, Win+D shows the desktop, but the dock stays back as if the app still had the screen, so the user stands there without a taskbar. `cover::app_fills` asks as KD-461's places did. Red first on Windows, with the full-screen cases of KD-211, 274, 333 and 346 beside it.

**Lane 3, for tomorrow:** [#459](https://github.com/ZemichaelX/kaleodock-app/pull/459) (KD-451, 453, 455; decided: the mark in the search stays, its foot names the app Enter opens) and [#461](https://github.com/ZemichaelX/kaleodock-app/pull/461) (a film for KD-438 that can go red). Not read yet.

**26 December, 17:27: KD-460's mend, lane 5, [#462](https://github.com/ZemichaelX/kaleodock-app/pull/462), ff9e27e4: read whole, right.** Windows' own change notice on the user's desktop settings, no polling; and as the dock slides in one look whether the picture is still the one Kaleo knows, which the dock never waits for. A picture whose file was deleted isn't taken for another one. Checked by five ways: another program, the same with a Scene on, a slideshow, Explorer's "Set as desktop background", and the dock coming in with the notice switched off. It conflicts with tonight's branch (the same places as KD-444's log line), lane 5 merges it. NOT JUDGED on Windows, both runs are ordered.

**26 December, 17:35: KD-464 is the bar's corners as a setting** (a wish, lane 5, tomorrow after the bugs, never holds the launch up). The milkier widget in Focus, first noted as KD-464, is **KD-465**. The look round for the corners: Slight, Rounded (default) and Pill, at S, M and L, on all four edges, in all four glasses, plus the change while the dock shows; the tiles at 10 with Slight and pills otherwise; the shadow, the clicks and Frost's cut at every corner; an older settings file gets Rounded.

**26 December, 17:38: the song check on the old app (run 51957783128, d3a94013): red where it should be.** 32 passed, 34 failed, 3 NOT JUDGED, over 23 cases on the Island, the tile and the widget. With Windows' word missing or late the old app shows no song or the one before for the full 5 seconds, in every such case. So the check catches KD-420 and may judge tonight. Two cases are the check's own fault, lane 5 mends them: the Island announces a freshly opened player for 2.5 s before its song (false red), and Windows makes the other player its current one while a skip is on its way (nothing judged). Open question KD-466, a guess until shown: whether a real skip in Spotify, with a video playing beside it, makes the dock jump to the video.

**26 December, 17:42: KD-464 has a fourth choice, Custom, lane 2 may start it tonight on its own branch.** A slider from almost square (4) to Pill; the bar changes live, the slider catches lightly at the three named ones, a double-click goes back to Rounded, arrow keys work. The radius is one number in the core, Custom kept as a share of the bar's height. The file is written when the slider is let go. Two commits, the three choices first, so they can ship alone. Look round on top of the one above: both ends, two values between, dragged fast while music plays, let go and Kaleo started again, S, M and L with the same Custom. The tiles under Custom follow the bar smoothly: almost square at the low end, 10 at Slight, pills from Rounded up.

**26 December, 17:57: the machines-only build, run 51956526859 (9c595397): all jobs green,** both taskbar jobs too (37 cases, and the same with TranslucentTB beside it). Its installer is artifact 17917558102. For the orchestrator's look at glass and Alt+Tab only; it has faint texts and the old Island and is replaced by the try build tonight.

**26 December, 18:04: KD-447's check on the old app (run 51958826395): red where it should be.** After Win+D, the strip at the dock's end, "Show desktop" and Win+M there is bare desktop where all five widgets were. Two of the eleven reds are the machine's: a message of Windows about its paging file lies over two widgets, seen in the pictures. Lane 2 writes a step that closes such windows before every desktop check. Win+comma NOT JUDGED: this Windows shows no desktop for it.

**26 December, 18:18: KD-460 with the mend on Windows (run 51960276581): NOT JUDGED yet.** Kaleo now hears every way: a program (18 ms), a slideshow, Explorer, and at the next reveal. The dock's text couldn't show it: the check sets its pictures with Fit, on this 4:3 screen there is a black bar behind the dock, and light text is right on black. Five reds from that, a sixth from a new log line. Lane 5 mends the check; the same bar is in the check on the old app, so that one proves nothing either.
KD-422 in the same run: the text changes in the same moment as the picture, 0 ms, by Settings and by Alt+number, 2 of 2 each (the owner's PC still has to show it).

**26 December: KD-467, four fixes for the home page** (site repo, docs/four-fixes.md at 4b8495f5) passed on to the Site Builder. My part when the PR is up: before and after pictures of every changed section at 1440 and 390; the hero's clock at 00:05, 07:30, 13:00 and 23:50 in Tokyo, New York and Addis Ababa, every Scene, also AM and PM; the two cards to the pixel at 1920, 1440, 1366, 1280 and 1024. Long checks only once the try build's runs are through.

**26 December, 18:35: Win+D with the mend on Windows (KD-447, KD-461; run 51960852804).** Pictures opened.
- PASSED on the test machine, red without the mend: all five widgets stay with Win+D (2 of 2) and the strip at the dock's end (2 of 2), and take a click and a typed word; a new window opens over them; a Scene and back; the app's button in the dock (2 of 2). The desktop's own icons can be clicked beside them.
- Not proven yet: Win+M, Explorer starting again (Windows' own message lay over two widgets) and going back by the dock's menu (the check took the menu for a window). Lane 2 mended the check, ea345366, read, right, and it builds; the desk step closes the message. Both run overnight.
- NOT JUDGED: Win+comma; Windows shows no desktop for it there.

**KD-460's check on the app without the mend (run 51960301995):** the same black bar, so four of its five reds prove nothing. One does: with a Scene on, a dark picture set by a program, the text stays dark.

**26 December, 18:41: the dock over windows with and without the Win+D mend (runs 51960852804 and 51960916912).** The dock goes out of the way 20 of 20 in all ten cases in both. One red in both: after Win+D, with Hide on In the way, the dock had 67 % glass on the bare desktop, because Windows Server's own words stand there. That app is from before KD-443; tonight's branch keeps the desktop's look there (read in the code, `dock_look`). Lane 2 keeps the case, so the overnight run proves it.
NOT JUDGED: KD-461 for the dock. It needs a window that stays open under the shown desktop, and Windows minimised the check's window each time. Lane 2 tries one without a minimise box.

**26 December, 18:47: KD-460 PASSED on the test machine.** With the mend (run 51968228953) the text follows a wallpaper set in Windows, by Explorer, by a slideshow and by another program with a Scene on, 0 ms after the picture; on the old app (51968249811) all five are red. The one red left in both is there by design: their installers are older than the log line's change. Open for a real PC.

**26 December, 18:47: the Island's own check, run 51957914611, is RED, and lane 4 is reading it.** It is the first time KD-419's check ran on Windows.
- A: with a window in full size, a timer that starts, a paused song that goes on and ten songs in 5 s don't bring the Island. The first song after a start does, in 43 ms, and it leaves after 4.2 s. Not known yet whether the app or the check is the reason. Three more reds there look like the check's own: its window never got under the Island.
- B: a light window comes under the open Island. After it closes, the Island stays dark; its texts read.
- C: 15 of 288 clicks right after a page recycle, at 125, 150 and 175 %, never at 100 %.
- Good: ten openings over icons, never light, never a plate; ten Scene changes, the Island followed each within 0.52 s; Always and Off keep their word over restarts.
The try build has this code. The overnight run waits for lane 4's answer.

**The try build is run 51969551483**, commit c2327eff: the tree of the 18:36 round plus the workflow file only. Named for tonight's branch: #462 (838f0536), #460 (f72520d3), lane 4's d3416193.

**26 December, 18:49: the orchestrator's look at 9c595397 on the owner's PC, a real graphics card.**
- Right: Clear in Auto is clear in all seven Scenes and on the desktop; a picked Dark on the light wallpaper and a picked Light in Game stay glass and read (KD-443, line 98). A quick Alt+Tab takes 27 ms. Memory 89 MB for all six processes, CPU 0 %.
- **KD-470, S2, lane 2, before launch:** a window that comes behind the dock while it shows leaves it in the desktop's tone with 72 % glass. Cause read in the code: `Behind::Unread` keeps the desktop's tone and only thickens the glass; a reveal reads the screen again. The mirror case is as wrong. Tonight only if its head is clean by 20:30, else first tomorrow. Line 104.
- **KD-469, S3, lane 2, before launch:** with an overlay up, the dock can't be brought out over an ordinary window as big as the screen that isn't maximised. `ordinary_maximised` asks for maximised first. Line 105.
- KD-444, the owner's real figures: a Scene change takes 0.79 to 1.45 s, 0.53 to 1.28 s of it Windows' own call; back to the desktop 1.8 s, 0.47 s of it reading the picture. Pictures of 5120 x 2880 on a screen of 1920 x 1200. KD-444 with KD-445 stays first tomorrow.

**26 December, 18:55: the red Island check (run 51957914611) was the check itself, in all three places. Nothing of it counts as passed or failed now.** Lane 4's reading, checked by me in the script and the log.
- A: the script kept its search word and its answer under one name (PowerShell doesn't tell `$SHOWN` from `$shown`), so after the first case it looked for the wrong line. Its greens from there on are worth nothing either: "43 ms", "stayed 4,179 ms", "no Island for a pause". The pictures do show Always and Off right.
- B: the machine drew solid surfaces, as it has no graphics card and the script didn't ask for glass. So "ten openings over icons, never light, never a plate" says nothing of glass.
- C: the point beside the pill lay on the opened card's "Turn off", and the check pressed it. Open: why the card took longer than 1.2 s to open the first time after a page reload.
- **Taken back:** what I reported as working from this run, but for the ten Scene changes, which hold for the solid look only.
- Mend 582e3327 read, right. It runs next, alone, on the try build's own installer. The overnight run waits for that.

**26 December, 18:58: KD-406, memory on the owner's PC, 9c595397** (the orchestrator, Task Manager, all six processes): 89 MB a minute after heavy use, 116 MB with a Focus timer in the Island, 80 MB a minute after pausing it, 100 MB after six minutes with nobody at the PC. All under 150 MB, so no fault. Open, with lane 5, not for tonight: why the test machine says 19 MB at idle, and whether it rises by itself at rest. Until then our 19 MB is no figure for a real PC, and the site gets none.

**26 December, 18:57: the last merge for tonight, 1c95c067, compared:** my tested tree with the desk step and six renamed search words, nothing else. I had missed that the two scripts together no longer parse; the Lead's check caught it. The Island check runs on the try build first; its Win+D case must be red there, as the try build lacks KD-461's mend.

**26 December, 19:00: KD-406, lane 5's answer, from finished runs (51932711557, 51843048295).** Like for like the owner's PC takes about twice the test machine's memory, not four to five times.
- The 19 MB is 45 s after the start, no widgets, just after the browser engine was told to let go. With 7 widgets the same machine says 53 MB, and 70 to 72 MB at two minutes (corrected by lane 5 at 19:06, it first said 21; with 21 nobody has read it after two minutes). The page process alone, reserved: 40 MB there, 76.8 MB on the owner's PC.
- **At rest it does rise there too, with widgets out:** 53 to 71 MB between 45 s and two minutes, nobody touching anything. Where it stops hasn't been seen. Without widgets it stays at 29 to 33 MB for an hour, and 30 to 32 MB over 5.5 hours but for one reading of 38.
- Read in the code: Kaleo gives memory back once, 10 s after the last use. What a widget's own redraw, the weather or a song brings back stays until the next use.
- Next, S3, not for tonight: a script that watches 30 quiet minutes per process, one job on the test machine tomorrow, a log line without a timer, and the Performance table says what its 19 MB is.

**26 December, 19:10: KD-467, the four fixes for the home page, [ZemichaelX/kaleodock-site#56](https://github.com/ZemichaelX/kaleodock-site/pull/56) at 03f8b231. Not passed yet, three things to mend.** Built before and after here, looked at in Chromium.
- **Right:** the clock in 24 of 24 cases (00:05, 07:30, 13:00, 23:50, three time zones, 12 and 24 hours, on 31 March 2027); no time in the first paint, no jump, nothing in the console; the two cards 0.00 px apart at five widths (before: 8 px, 32 at 1024); titles and layouts as in the brief at eight widths.
- **To mend:** (1) the privacy page still says that the clocks show New York on a Saturday evening; (2) the hero's toast says "started at 21:23" beside the real time; (3) in "Try the dock here" the dock shows the real day and the Today card above it 5 December.
- S4: "Alarm 07:00 tomorrow" on phones is wrong after midnight; the four promises don't start on one line.
- NOT SEEN: Safari and Firefox, a real phone, a language other than English.

**26 December, 19:16: KD-467, the orchestrator's own look at 03f8b231, four more points, with the Site Builder.** Clock, cards and titles are right.
- The dock writes 7:15PM without a space, and the date touches the thin line on its right. The card has 7:15 PM and "Alarm 07:00" side by side.
- New title: "It stays light on your PC". No wide empty box while there are no measured figures.
- **My miss:** the first two stood in my own pictures and I passed them as right. For the second look: every time in one picture is written the same way, and the room on both sides of a text is compared, on the widest cases (12:58 PM, WED 30 DEC, also at 1366).
- The privacy sentence is approved. The owner hasn't answered on the titles. CPU and start time are measured by the orchestrator with tonight's try build.

**26 December, 19:32.**
- **KD-470:** passed in the look round (look-round.md), read, built for Windows without a warning. On the evening branch tonight once its own Checks are green.
- **KD-469:** a mend is up ([#474](https://github.com/ZemichaelX/kaleodock-app/pull/474)), for tomorrow. It waits for the whole log line from the owner's PC.
- **KD-454:** [#473](https://github.com/ZemichaelX/kaleodock-app/pull/473), read tomorrow. **KD-448:** [#471](https://github.com/ZemichaelX/kaleodock-app/pull/471), read and drawn tomorrow; Settings goes by the wallpaper's tone (KD-449).
- **KD-468:** a mend is up too, tomorrow.
- **The two Island runs of the afternoon (51960916912, 51960852804):** they show the same faults of the check as 51957914611, and a crash of the check itself. None of it counts for or against the app; all four are mended, and the run on the try build judges anew.

**26 December, 19:50: the first try build's two taskbar jobs (51969551483).**
- The plain one: all green.
- Beside TranslucentTB: 38 of 39. The red case is "Explorer frozen for 10 s when the dock ends", because the machine kept the taskbar on screen while Explorer was frozen, twice, so the case could not be made. **Not judged there, not a lost taskbar;** the same case passed in the plain job on the same installer. Seen before in rounds 2c and 2d, but the last four builds could make the case, so it is **open under KD-389 with the App Builder:** does the taskbar come up again between the hiding and the freeze? Red again on the second build makes it a finding against the app. It is on the safe side either way: the taskbar was there.
- KD-470 is on the evening branch (089d466e). The second try build stands on it plus the mend for KD-471.
- **KD-467:** my five points are mended on 9a2abae; the second look comes on the head that has the orchestrator's four as well.

**26 December, 19:58: KD-471, the call is mended** (ca060502, [#476](https://github.com/ZemichaelX/kaleodock-app/pull/476), run 51978257483). On Windows Kaleo now finds all 11 icons at the first question, hears of a new one and of its going; the old code got no answer in the same job. **Not passed yet:** the pictures of the widgets and the dock come with the second try build, 51978301638. To look at there: a patch just under the lowest icon name, as a place reaches two lines further down than the name does.

**26 December, 20:20: the Island on Windows, run 51976023189, on the first try build.** Pointer checks green. Stepping aside: 31 passed, 2 red, 4 not judged. Look: 11 passed, 2 not judged.
- **Looks broken:** the open Island over the desktop, with Firefox's icon and name running through the timer. A real PC shows that too on that build. The mend (d3416193) is in the second build; the same place is looked at there.
- The two reds are the check's own by the log: the song came while "opened just now" still stood. **So a song that starts is NOT JUDGED on Windows,** with or without the pointer resting there. Pause and play again is judged and right: the Island came back, stood 4.2 s and went once.
- Win+D green, but the window there was really minimised, so #460's fault wasn't made. Not judged for that (line 105).
- KD-473 can happen on a real PC, says lane 2; mend [#478](https://github.com/ZemichaelX/kaleodock-app/pull/478), to read tomorrow, not in the second build.

**26 December, 20:25: KD-467, the home page at fa4a46a** ([kaleodock-site#56](https://github.com/ZemichaelX/kaleodock-site/pull/56)). My five points and the orchestrator's four are in and right: clock 24 of 24 cases, all times in a picture written the same way, 7 px or more on both sides of the dock's clock and date from 1280 to 1920, the cards level at five widths, all titles as the owner said yes to, no wide empty box. **Not passed yet:** the split date of Terms and Privacy, the first-paint film and the long checks. The merge waits for the owner's own yes.

**26 December, 20:35: KD-474 (S3, before launch), found by lane 4 from the Island check:** a song that starts while the Island shows a message loses that time. After "opened just now" it stood 3.5 s in place of 4, and under "Charging" (6 s) it never shows, by the code. Mend [#481](https://github.com/ZemichaelX/kaleodock-app/pull/481), not run on Windows, tomorrow. The mended check ([#479](https://github.com/ZemichaelX/kaleodock-app/pull/479), a script only) goes into tonight's run, so a song that starts with nothing up is judged for the first time.

**26 December, 21:15: KD-475 (S1), the second try build hangs.** The Island's first look asked glass for its settings while it held glass's own lock (`src-tauri/src/island/look.rs`), so the whole app stood still. Start check on that build (run 51987444232): 0 of 5 starts sound; dock, Island and widgets go silent in the same second. Correction: not at every start, but as soon as the Island first shows. With music after five seconds Kaleo answered until then. The taskbar came back all five times. Both taskbar jobs of that build were green. Mend 1af4a437, read and built, in the night run 51987494719. NOT PASSED until the start check is green on it.

**26 December, 21:15: the same kind of fault elsewhere,** lane 4 through the whole app, by reading and a script that finds the known hang. No second one like it. By number:
- KD-476 (S3, before launch): dragging a parked file off the File shelf asks the disk on the main thread and under a lock. If its share went away, the whole dock stands still until Windows gives up, up to about 21 s. Read by me too, not made on a PC.
- KD-477 (S4, before launch): the dock is asked under the drag's lock in `drag_hold.rs`. No fault today, a hang if the hide rule ever moves the dock at once.
- Not read through yet: the watchdog and `hang.rs` line by line, code that runs when things are dropped, callbacks kept in structs, about a dozen files only by script.

**26 December, 21:20: the start check is proven.** Red on the build that hangs, and on the first try build (run 51987519203) all five starts answer: each window asked 60 to 63 times, never silent, longest answer 39 ms, all Scene changes and hovers done, taskbar back each time. Its only red there is KD-471, as expected.

**KD-478 (S3, before launch), found by lane 3 in that check, pictures seen by me:** Kaleo starts while a light window full of words is there in full size, and the window's lines run through the dock's texts with nothing behind them. By the code the place behind the dock is read only when the dock slides, and the first show is no slide. So the night build should have it too, and a real PC as well. Seen once, in one start. Lane 2, tomorrow.

**26 December, 22:25: the night run 51987494719 on 1af4a437, STOPPED for the owner's PC, KD-480.**
- **KD-475 PASSED:** start check 5 of 5 on Windows (run 51994165869), each window asked about 60 times a start, never silent.
- Taskbar jobs green, 38 and 40, the frozen Explorer beside TranslucentTB too.
- **KD-480 (S1 for this build), found by the full run and read by the orchestrator, the App Builder, lane 3 and me:** every panel opens a second late, 992 to 1023 ms. The page sends its look without the field `help`, the app refuses the call, a timer shows the panel. Two mends right alone (KD-428, KD-443), wrong together, in all three try builds; I had passed both. Lane 3 mends it; the panel check goes into the start check.
- **KD-481** (S3, lane 4): song after 2 s behind its word stands 5 s late on Island, tile and widget; a replaced session leaves the Island empty for 1032 ms. **KD-482** (S3, lane 2): the clock widget flashes over a window after Win+M (55 ms) and Show desktop (1075 ms). **KD-483** (S4, lane 5): the log names a wallpaper change where there are no wallpapers.
- Smoke's four Settings reds are the check's own: it waits for an old sentence of the General page. Three cases not judged because of it.
- **Look round, two of seven sets seen:** no patches over bare desktop, the Island reads over icons, all four ways of changing the wallpaper are followed. **KD-479** (S3, before launch, lane 2): over a window full of words its lines run through the dock's texts. KD-472 and KD-478 as known. Light picked by hand on a dark wallpaper: small texts look below 4.5 to 1, lane 3 measures.
- One restart tonight on the mended head; the PC round is tomorrow morning.

**26 December, 22:45: the look round of 1af4a437 on Windows is through** (run 51994165869, seven sets, 394 pictures, none missing, all seen by me on sheets).
- RIGHT: Clear is clear on the bare desktop in every Scene, after every event; no patch where nothing lies behind; the dock follows a window behind it and comes back; the four glasses look like their names; the Island and the widgets read over icons; the wallpaper is followed in all four ways.
- **KD-484 (S3, before launch by the reading rule, lane 4 mends, lane 3 measures first):** a tone picked by hand against the wallpaper. Small texts on the widgets are at about 2.4 to 4.0 to 1 (asked 4.5): Light in Night and Code, Dark in Chill, Create, Focus. In Light on a dark wallpaper the dock's search, arrow and language marks are nearly gone too. Rough numbers of mine from the pictures.
- Known and still there: KD-472, KD-478, KD-479, and KD-448 (the app menu is light over a dark dock in Auto in Game, Stream, Code and Night; in Stream the calendar too).
- To measure: the Island's "Do not disturb, Waiting for Windows" while it waits, both lines faint.
- NOT SEEN: blur of menus, panels, previews and Settings (no graphics card on the test machines), two screens, 1920 x 1200 (the machines gave 1920 x 1080, at 125 %).
- **KD-480's mend f7161b1c read, right**; the evening branch gets it with the corrected sentence for the Settings check, 73ada6c0. Not yet run on Windows.
- **Lane 3's measuring of the same pictures agrees:** over a window full of words the lines behind the dock's texts stand out up to 2.6 (limit 1.3), contrast alone passes there (KD-479); widgets after a wallpaper change 2.7 to 3.5 to 1; the dock's signs without a tile 2.2 to 2.8 to 1 where 3 is asked (both KD-484).
- **KD-485 (S3, before launch, lane 4):** the Island's "Do not disturb, Waiting for Windows" tile stays see-through while it waits, icon names show through its text. How long a real PC waits is a line for the owner's PC.
- **The restart:** night run 51997978748 on aae92bc8 (1af4a437, KD-480's mend, the Settings check's sentence, the generated types), started 22:35. 51987494719 was stopped with 34 jobs finished, seven of them red: four from the late panels or the old sentence (Smoke, Edit dock, Glitch watcher, Apps), three with numbers (KD-481 to KD-483). The glitch watcher didn't catch KD-439 on the old build this time, so its zero there proves nothing; judged again in the new run.

**26 December, 23:20: start check with panels GREEN on aae92bc8** (run 52002108797, installer 17933620061). Five of five starts, silent 0 times. Seven of seven panels within 200 ms: 52, 64, 72, 63, 52, 60 and Edit dock 187; at their measured size. The same check was red on 1af4a437 (992 to 1006 ms, page=-1). Smoke green with its Settings cases judged. **KD-480 PASSED on test Windows**, line 109 for the owner's PC. Red as expected: Songs (KD-481, the same four), Win+M (KD-482, 49 ms).

**26 December, 23:35: Edit dock (160784364116), red.** 24 cases NOT JUDGED.
- **KD-486** (S4, the check, lane 2): "the panel did not come" 3 times. In the presses whose log is there the menu closes without a choice, so the press most likely missed the row (KD-437's raw place). Not proven: lane 3 opens it three times in a row tonight, on two fresh starts. The check also takes 125 % for 100 %: 900 px is the right 720, not too wide. Hide on Always (4 of 4 in two runs) and the menu key after a restart stay NOT JUDGED.
- **KD-487** (S3, Lead, before launch): as the first panel after a start Edit dock takes 410 to 468 ms, 5 of 5, limit 200. The second time 143 ms.
- Good: with 60 s after Done memory is back (2.4 MB more; the 27.6 MB of the old build are gone); note, to-dos, timer and alarm come back whole after Undo, Done, a restart and End task.

**Red once, each re-run once on the same installer when the rest is through:** Design shots 160784364012 (stopped at the tooltip with windows, most pictures missing), Dock over windows 160784364030 (the glass not found, 2 cases, both right after a start), Wallpaper 160784363683 (a Scene's key sent before the app was ready). Both runs count.

KD-481 is lane 5's ([#487](https://github.com/ZemichaelX/kaleodock-app/pull/487) dc1d81eb), KD-483 [#486](https://github.com/ZemichaelX/kaleodock-app/pull/486); one build with both and [#481](https://github.com/ZemichaelX/kaleodock-app/pull/481) tomorrow. KD-484: the dock's signs lane 2 with KD-479, the widgets' texts lane 4.

**26 December, 23:45: both taskbar jobs green on aae92bc8** (160784363721: 38 cases, 160784363698 beside TranslucentTB: 40 cases, no UI stall). Look round 52002108797 complete, all 420 pictures seen: dark 136, light 135 of 136, over icons 40, beside Windows 18, Auto and the four glasses 64, start check 27.
- Right: Clear is clear, no patch over bare wallpaper, one tone on one desk, three reveals give the same dock, wallpaper heard four ways, panels at their size.
- **KD-473 caught (S2, lane 2):** code-light-02, the dock stayed away for 10 s, pointer still at the edge. Lane 3 counted over all rounds: 3 of 128 first hides after a start, 0 of about 1,490 later. Tomorrow 80 starts, red on aae92bc8 first, then with #478. Line 110.
- Still there, known: KD-479 (window lines through the dock's texts), KD-484 (widgets' small texts, the dock's bare signs), KD-485 now seen in Stream, Code and Night, Light and Dark.
- KD-448 as before (lane 4, [#471](https://github.com/ZemichaelX/kaleodock-app/pull/471)): in Auto the app menu is light over the dark dock in Game, Stream, Code and Night, the calendar in Stream. The four glasses each look like themselves at the start and after coming back.

**26 December, 23:45: Edit dock opens each time.** Run [52004909528](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52004909528) on installer 17933620061, four fresh starts, three openings each: 12 of 12 presses brought the panel, and each time the page had "Edit dock" under the pointer. The three misses in the filmed job were the check's (**KD-486** stays with lane 2, the cases behind it are still NOT JUDGED).
- **KD-487:** 11 openings took 123 to 193 ms; one took 414 ms, a first one after a start. So first openings: 1 of 4 slow here, 5 of 5 in the filmed job. Limit 200.
- NOT SEEN: how the panel reads over a page full of words. The pictures are taken while it fades in and the machine has no blur.
- KD-486's cause, found by lane 3: for about 140 ms UI Automation still gives the menu's row the width of the panel before it (878 px for 298), so the check pressed 131 px beside the menu. The filmed job's log fits (keyboard lost, menu closed, no choice). Moves from lane 2 to lane 3.

**26 December, 23:55: Glitch watcher on aae92bc8 (160784364239): red, this build clean.** 0 frames in all ten groups; panels up 81 to 145 ms after the press, a tall menu after a short one six times without a jump, corners clear.
- **KD-490** (S4, the check, Lead): the red is "did not see KD-439 on 787ee74". That case never runs on 787ee74, its bench doesn't know the switch. Needs an exception there and one red run with the app's mend taken back. Until then KD-439 is NOT JUDGED on Windows (6 of 6 clean here, line on the real PC list stays).
- **KD-488** (S3, before launch, lane 2, with KD-479), found by lane 2 in the pictures of 160784364030: an icon's name is showing, a dark window comes behind the dock: the name stays dark on dark glass and can't be read. Over a light window it reads, with the window's words running through. The look is picked once, just before the name shows.
- **KD-489** (S3 if it is the app, lane 2): the menu key on Start opens no menu, 2 of 2 runs. App or check still open; [#488](https://github.com/ZemichaelX/kaleodock-app/pull/488) keeps the log for it. Until then NOT JUDGED.
- KD-486 back to lane 2, whose [#488](https://github.com/ZemichaelX/kaleodock-app/pull/488) at e2016a47 mends it; read, right, except that the limit must be 200 and not 100.
- KD-482 again: after Win+M the clock flashed at 49 ms (55 the run before).

**27 December, 00:10: Dock behaviour matrix (160784364192) and Island pointer (160784364245) on aae92bc8, both red.**
- **Matrix: 18 scenarios 20 of 20, then two reds, and everything after them NEVER RAN** (always on top, minimised windows, end task, jump lists, show desktop, search, hung app, store app, the drags, the other edges). Asked of lane 3 tonight on the same installer. No crash, no dump, the watchdog put the taskbar back after the kill.
- **KD-493** (lane 3, no grade yet, NOT JUDGED): Kaleo killed with its Alt+Tab open, then Windows' own Alt+Tab: ProbeB stays in front, 1 of 1. App, Windows or check open; a control without Kaleo is asked for. The hung case passed 1 of 1.
- **KD-492** (lane 3, NOT JUDGED): the X on a card in Kaleo's Alt+Tab, 0 of 20 found by UI Automation. The core took the pointing (one view more between seq 173 and 175). Whether the X is on the screen nobody has seen; a picture is asked for. Choosing with the mouse worked 20 of 20.
- **Island pointer:** 288 of 288 beside the Island at 100, 125, 150 and 175 %; steps aside 38 passed, 0 failed, 4 NOT JUDGED (known, real PC list); its look 11 passed, 0 failed, 2 NOT JUDGED (known). The 25 pictures seen, nothing wrong.
- **KD-491** (S4, most likely the check, lane 4): the gap between two capsules at 100 %, 10 of 11 red; 125, 150, 175 % 33 of 33. The Island opened during the first case and stayed open for the rest. S3 if it opened with the pointer already in the gap.
- **KD-489 is the app (S3, before launch, lane 2):** the web view tells the page of the menu key twice, the second closes the menu again. On everything that has a menu, not only Start. Mend draft [#489](https://github.com/ZemichaelX/kaleodock-app/pull/489) at 62f945cc (one edge more than 7100e46e), read, fits; not run on Windows. Red first with [#488](https://github.com/ZemichaelX/kaleodock-app/pull/488) at f3c46037.
- **Correction, KD-439:** the red run without the mend existed already: job 160654423493 (badde0b1, the app from before the mend, the same six films), 6 of 6 red by the app's log, 3 of the 6 also in a frame. On aae92bc8 6 of 6 clean. **"Never flashes up beside Windows' own" PASSED on test Windows.** The speed with 13 windows on the owner's PC stays open, line 91. Of KD-490 only the exception for 787ee74 is left.

**27 December, 00:15, from the orchestrator, and what came of it.**
- **Edit dock (160784364116), "app or check?": two of the three lost presses are the check's, the third is open.** KD-486's cause (UI Automation gives the row the width of the panel before it) needs a panel opened before in the same process. That fits "Open again" and "over another app". After End task the dock was a fresh process and the menu its very first (seq=1), and in lane 3's 12 openings the first after a start was never too wide, 4 of 4. My reading of 23:35, all three the check's, was too quick.
- **KD-494** (new, open: app or check, no grade yet, lane 3): Edit dock chosen from the first menu after End task: the menu closes, no panel, 1 of 1. Asked for tonight, 10 times, half of them pressed at once as in the job, with the row's place, the window under the pointer and who took the keyboard. My word for the morning waits for it. S2 if it is the app.
- The times 468, 455, 417, 410, 440 and 143 ms are KD-487; the limit is 200 ms, the check's 100 is old and goes with [#488](https://github.com/ZemichaelX/kaleodock-app/pull/488).
- **Scenes (160784363740): green,** every case PASS, the last of them the reasons a Scene gives when it came by itself (KD-292).
- **Builds:** from tomorrow the installer gets its own job and uploads first, tests and bench build beside it, goal 15 minutes. Told the Lead with four cautions: the taskbar jobs' bench cases (panic, renderer limit, hung start, processes) need a second half and none may be dropped; the symbols need two artifacts; the installer step without the bench build before it takes longer than 6.8 min; a red test job has to show although the installer is up.
- **#56's long checks run tonight,** right after the app's night runs. The Site Builder waits for my line.

**27 December, 00:30: KD-494 closed, it is the check. KD-487's cause found, it is the app.** Run [52010264370](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52010264370), job 160810757078, installer 17933620061: ten times ended with End task while Edit dock was open, started again, Edit dock chosen from the very first menu. My reading of the log, the script counts 8 of 10.
- **The third lost press came again and is the check's (try 7).** Also the very first menu can be given a row too wide, because its window starts 800 px wide: 778 px for 298. The pointer stood at 728,273, beside the menu, over the terminal. Same log as in the filmed job: keyboard lost, menu closed, no choice. So all three misses there are KD-486, and #488 waits until the row lies in the menu.
- **Try 6, "chosen and no panel came", is not so by the app's log:** chosen at 31.010, panel shown at 31.437, keyboard at 31.456. The script believed one early reading and stopped looking. Lane 3 writes down what that reading was.  Lane 3 read it the same way. Why one look said "open" 0.4 s early is not known: a misreading while the window is made ready, or the window for less than a frame without its clip; no picture shows a flash. [#488](https://github.com/ZemichaelX/kaleodock-app/pull/488) at ab7f34a0 counts the panel only when the app's log has it shown as well.
- So 9 of 9 presses that met the row brought the panel, and every second press did.
- **KD-487, S3, before launch, Lead:** the first Edit dock after a start took 416 to 443 ms by the log, 10 of 10; opened again 116. Cause, from the code: src/edit/Edit.tsx loads its card with React's `lazy` in a `Suspense`, and React holds such a part back for 300 ms although its code is there. That is KD-334, mended for Notifications, File shelf and Language with src/control/later.tsx; Edit dock came later and didn't take it. It also explains the quick first openings: where the look changes once more, the page is told again and React stops waiting (relooked=true in 3 of 3 quick ones, false in all slow ones).

**27 December, 00:32, from the orchestrator: KD-479 decided.** Over a window all of the dock's texts get the backing together, and it goes with the window; over the bare desktop only a text on an icon's name. A soft help at the letters, no plate. Lane 2 builds it with KD-488 after KD-473. On the owner's PC the menu key, Edit dock's 0.4 s and the corners count as known, only what is new gets reported. The round there starts when the Claude app on it is opened in the morning and my word is given.
- **00:50: Do Not Disturb and Warm screen (160784363786) green:** 23 of 23, none judged nothing, no stall. Everything Kaleo switched is put back after Quit, End task, a crash, uninstall and with the watchdog dead too; what was switched by hand stays.
- **01:00: Performance (160784364175) green, read.** Test machine, not a real laptop. Idle CPU 0.08 to 0.10 %, the same as the old build beside it (budget 1 %); with 21 widgets out 0.69 %, 0.23 % under a full-size window. The dock is there after 650 to 870 ms, 1.7 s with a cold web view. First hover after 15 s idle 11 ms in the middle, 16.7 at worst; after 3 minutes 12 and 16.5; never missing. No page hung except the check's own two (350 and 800 ms).
- **For KD-406, Task Manager's figure on the same machine:** 22 MB after the start, 53 to 80 with a menu, search or previews open, **103 to 110 after four Scene changes**, 36 to 38 a minute later. Changed by keys alone, without the pointer on the dock, it is still at 65 after a minute. That fits the 80 to 116 MB seen on the owner's PC: high for a while after Scene changes, no steady climb in three rounds (110, 103, 104). Lane 5's explanation stays wanted, the site gets no figure.
- **The re-runs have begun:** Design shots first (160824403016, attempt 2). The matrix' missing half (52008513827) is still running.

**27 December, 01:05: the matrix' missing half, run [52008513827](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52008513827), job 160805129072, installer 17933620061.** Red only by alt-tab-dead.
- **All 36 scenarios that never ran: 20 of 20 each,** 720 runs: Alt+Tab with windows always on top and minimised, new Explorer windows, a menu while windows change, End task, jump lists, Start, Show desktop, search, attention, a hung app, a Store app, every drag, and clicks and drags on the left and top edge. No stall. With the 18 of the night run the matrix is whole on this build.
- **KD-492 PASSED on test Windows, it was the check.** The picture shows the X on the pointed card, and clicked there it closed the window 20 of 20; with the pointer at rest no X, seen in the picture. UI Automation gives the cards without their X, so a screen reader doesn't hear of it: a suggestion for after launch. Line 91 stays for the owner's PC.
- **KD-493 closed, it is Windows' own.** Kaleo killed with its Alt+Tab open, then Windows' Alt+Tab: missed 9 of 10. On the same machine before Kaleo was ever installed, with the same keys (Alt alone, then Alt+Tab): missed 6 of 10. The keys arrive, Alt is up, and the second Alt+Tab works every time, 15 of 15. With Kaleo hung instead of killed 10 of 10 right. The check has to count the second press.
- **01:05, correction to KD-493: open again, NOT JUDGED (lane 3).** I closed it too early. 9 of 10 missed after a kill against 6 of 10 without Kaleo is too few to say Kaleo adds nothing, and the script sends Tab 1 ms after Alt, faster than any hand. With 100 ms between them: 20 times without Kaleo, 40 with (half killed, half hung), on lane-3/matrix-rest 208e5ced. It takes a kill of Kaleo while Alt is held, and the second press worked every time, so it doesn't stop the morning's build.
- **KD-495** (S4, after launch, lane 3): the X on a card in Kaleo's Alt+Tab has no name for UI Automation, so Narrator and voice control can't find or press it. Seen in 20 of 20. Likely because the button sits inside a list option.
- **KD-491** is one cause, not ten: the Island opened over the gap on the first press and stood there for the other nine. Lane 4 prints the app's own times first.
- KD-493's second look runs since 01:07: [52015654367](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52015654367), 208e5ced. KD-492: "no X at rest" was measured in all 20 runs, the picture was taken once. The check's own mends are [#490](https://github.com/ZemichaelX/kaleodock-app/pull/490), draft: no scenario stops the ones behind it any more.
- **01:14: KD-493 closed, it was the check's speed.** With Tab 100 ms after Alt, as a hand presses, on the same installer: Kaleo hung or killed with its switcher open **40 of 40 right on the first press**, without Kaleo 20 of 20. No crash, no stall. The matrix keeps the hand's 100 ms, and then the first press has to be right.

**01:45, on the orchestrator's word, beside the re-runs instead of after them:**
- **KD-467, site #56:** the long checks run since 01:40 on 353d862, [52019502071](https://github.com/ZemichaelX/kaleodock-site/actions/runs/52019502071), about 90 minutes. No merge.
- **KD-473:** the separate build of 119f4bf7 with its four jobs runs since 01:44, [52020009523](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52020009523). Code checks before it: #478's head green on GitHub; the three commits after it checked here, fmt and clippy for Windows clean, core tests 1443 of 1443.
- **01:49, site #56:** Widget spacing red (52019502205), 6 of 1358, all "overflow": Calendar Today S, the hero clock M and the phone's clock S, light and dark. The wrapper that hides the time until it is read has a full line box and stands 11 to 21 px out of the card; nothing shows it to a visitor. The Site Builder has the mend. One new head tonight after its own checks and pictures, then the 90 minutes again on that head.
- **01:52, KD-473's build replaced.** Lane 3 saw that 119f4bf7 left next before the mend for the Island's hang (1af4a437, KD-475), so 52020009523 would most likely have hung after its start. I had confirmed that ref, my miss. In its place: 200b8d74, which is aae92bc8 plus lane 2's mend and nothing else (compared), same four jobs, [52020865148](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52020865148). Thirteen more open PR heads carry the same old fault; from now on a build for Windows is always the evening head plus the PR.

**02:05: Design shots, the re-run (160824403016) on aae92bc8, RED, read whole and all 498 pictures looked at.** 222 red lines, three real faults and one old rule in the check. None of them stops the morning's installer.
- **KD-496, S3, before launch, lane 4 (Island) and lane 2 (dock).** The closed Island over a window without a taskbar button is hard to read: 2.18 to 2.21 to 1 over white, 1.95 to 2.12 over black, 6 pictures, 16 red lines. It believes it lies on the bare desktop, because `behind::under` counts only windows with a taskbar button. Over normal app windows it is right. A real PC does it over Open and Save dialogs, probably over picture-in-picture (a guess). The dock asks the same function; its half is from the code, no picture.
- **KD-497, S3, before launch, lane 4.** A widget at the top centre runs its text through the Island's second line: "Stopwatch" through "Launched", "No clipping" through "In 15 min, 6:00 PM", 100 and 125 %, Light and Dark. The soft help knows only the desktop icons' names. A real PC very likely does it too, Clear has no blur there.
- **KD-498, S3, before launch, lane 3: KD-398 is back.** On a PC that draws its blur black, Alt+Tab as the first popup after a start no longer notices: not in 3000 ms, before 326 and 337 ms. Dark titles on near black until a menu, tooltip or panel has been open. It came with KD-439's mend (636ec329), which asks for the blur before the window is written down. I had passed KD-439 without a Design run, my miss. A PC with a working blur is not touched.
- **205 red lines are the check's old rule:** the glass alone, without the soft help behind the letters. Measured from the picture 7.21 and 7.05 to 1. Lane 3 lets it measure the picture.
- **NOT SEEN, no blur on test machines:** menus, previews, search, calendar and license window over text (a menu of the top dock over a widget's numbers, "Start" on the Recycle Bin's name, 28 to 31 in the calendar over Windows' own lettering). They go on the orchestrator's list for the owner's PC.
- Both bars at once for up to 105 ms at the start is meant so (round 2j, KD-384). Light panels over a Dark dock and Dark previews over a Light one are KD-448, known.

**KD-496, the orchestrator's own reading of the pictures, checked: agreed.** (Their job number 160846066571 is the same job as 160824403016, carried into attempt 3.)
- **Over ordinary app windows the Island is right on this build,** so nothing holds the installer. Look round 52002108797 on aae92bc8: the closed Island over a light and a dark ordinary window, every Scene, Light, Dark and Auto, 40 of 40 pictures right. Measured in the picture, 52 lines in the 31 with words: 10.26 to 1 at the least, 17.94 at the most.
- **Corrected:** an Open or Save dialog mostly lies over its own app's window, and there the Island reads right. A real PC shows the fault only over a window without a taskbar button that stands alone on the desktop: a small video, a launcher, a floating panel. No picture from a real PC yet.
- **The mend, the orchestrator's:** whether the desktop is bare is asked with every solid window that can be seen and isn't Kaleo's; who the app window is stays. Lane 4 builds it, lane 2 uses it for the dock. The test keeps its window and gets a second one with a button (lane 3).
- **Three limits I added from the code:** click-through overlays (NVIDIA, Discord, recorders) must not count, or on such a PC thick glass comes back over the bare desktop (KD-443); Kaleo's own windows must not count; the watch must hear such a window go. Popups have no such rule and read the screen each time, so they get a guard case only.
- **02:08, who builds it:** lane 2 writes the one question (lane-2/any-window-behind), lane 4 puts the Island's red cases on it, as the two had settled. One difference from "isn't Kaleo's": Settings and the license window count, as today, or the dock over Settings would take the bare desktop's look. Lane 4 saw it, I agreed.
- **02:10, two more rules, lane 4's:** a window that fills a whole screen and draws its own transparency doesn't count, nor do other programs' tooltips and menus. Known price: such a full-size window that is solid is taken for the bare desktop, as today.
- **02:12, KD-498:** lane 3 has the mend, draft [#491](https://github.com/ZemichaelX/kaleodock-app/pull/491) at 89b82792, tonight's build plus one line: the look at the blur is asked for again once the screen has been read. Read, right by the code, **not run on Windows, so not passed**. Tomorrow one build with Design shots and the glitch job; it passes when the blur is found black in Light and Dark and no flash comes back.
- **The design check's old Island rule:** agreed with lane 3. Where the soft help is on, the letters are measured in the picture, 4.5 to 1; a look without a picture is NOT JUDGED, never passed quietly.

**02:12: the dock when a window is in the way, the re-run (160846065429) on aae92bc8, GREEN, read, all pictures seen.** All ten cases 20 of 20. No crash, no UI stall. The glass that wasn't found in the first run was found in every case this time.
- **KD-461 proven on this build:** after Win+D the dock is there, in the wallpaper's tone, with no thick glass, also with a window still open under the desktop and on the dark wallpaper.
- **Still NOT JUDGED,** 15 lines, all known: the ink in the first frames of the slide (KD-404, 12) and texts on an icon's name (KD-443, 3).
- **Known in the pictures:** the open name over a dark window (KD-488), words through the dock's texts (KD-479), a Light name over a Dark dock (KD-448).
- **For KD-479, lane 2:** two icons under Start and search back every tile of the bar, also the clock, where nothing lies behind. That was the older wish. By the decision of 00:32 only a text that lies on a name gets it. On the owner's desk, with icons down to the lowest row, the tiles will show their backing in the morning's build; that is known.
- Wallpaper runs since 02:12 as 160851755293, the last one before my word.
- **02:20, the design check's new rule is built,** lane 3's draft [#492](https://github.com/ZemichaelX/kaleodock-app/pull/492) at dcf8b70c, scripts only, **not run yet**. The letters are measured in the picture, 4.5 to 1, and what stands out behind them may have 1.3 at most: contrast alone would have let KD-497 pass (4.54 and 6.78 to 1). The 205 red lines become 15 kinds, 4 judged from last night's pictures, 11 NOT JUDGED until a run. Tomorrow in one build with #491.
- **Tomorrow's build for KD-498 and the new design check:** lane-3/design-both cd50c4b5, compared: tonight's build, #491's one line, #492's three scripts and one line in ci.yml so that the glitch job runs with it, nothing else, contains 1af4a437. Expected red: KD-496, KD-497. Has to be green: KD-498 in Light and Dark, 0 flashes, the Island over an ordinary window.

**27 December, 02:24: MY WORD. The build aae92bc8 may be installed on the owner's PC: installer [17933620061](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51997978748/artifacts/17933620061), run 51997978748.** It is cleared to be tried on that one PC, not for launch.
- **Wallpaper, the re-run (160851755293): 32 of 33 cases green.** The user's own picture comes back after Quit, End task, a crash, a hang, uninstall and with both processes killed. The one red: in a build without wallpapers the app writes a line in its log about a change that didn't happen. The picture itself stayed right, nobody sees it. That is KD-483, mended in lane 5's [#486](https://github.com/ZemichaelX/kaleodock-app/pull/486), the check stays strict (I first took it for the check's fault and gave it to lane 5; taken back). "Under a full-screen app does not use the question up" was red once and is green now: 1 of 2. Lane 5's reading of the code: a full-screen app has Alt and the numbers for itself, and the check pressed before Kaleo had them back (it looks every 500 ms). Fits the times, not proven, as the log of the red case starts later. #486 at 58de91b0 makes the check wait for that; read, agreed, not run. Red again with the keys back would be a finding.
- **What the word rests on, all on this very installer:** start check five of five with every panel, both taskbar jobs, look round 420 pictures, the matrix whole (54 scenarios), Scenes, Do not disturb, Performance, license path, the dock over windows, Design shots read whole.
- **Known faults in it,** none a lost taskbar, lost data or a crash: KD-448, 473, 479, 481 to 491, 496, 497 and 498. NOT SEEN on test machines: any blur.
- **#486 and #488 both change the same lines for KD-483** and conflict: #486 keeps them, lane 2 takes them out of #488.

**27 December, 03:20: KD-473's build 200b8d74, [52020865148](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52020865148), four jobs read, all 131 pictures seen. NOT PASSED YET, nothing speaks against it.** Not a build for the owner's PC (no start check, no look round).
- **In the way (160861054017): green,** ten cases 20 of 20, 15 NOT JUDGED as known.
- **Island pointer (160861054001): green.** KD-491's gap at 100 % right this time, 11 of 11; it was wrong in the run before. So 1 of 2.
- **Win+D (160861053932): red, KD-482 as known:** this time Memory flashed over a window, 30 ms after Win+M. Third run in a row (55, 49, 30 ms).
- **Full screen (160861053939): red only by the new check for KD-473.** The other red lines are planted faults, the same on aae92bc8.
  - Thrown to the edge: out 84 of 84, slowest 219 ms. The page missed none, so this says nothing for the mend.
  - A window over the strip goes while the pointer lies still: red with the fault put back, out after 167 ms with the mend. One each.
  - NOT JUDGED: "the page misses the pointer", the drag, and what a moving pointer costs. The first and the last by a fault of the check: the dock had hidden already 2 s after the start, and the check waited for it to hide. Lane 2 mends the check.
  - Still wanted before a pass: 5 of 5 with a page that misses it, the drag, the cost, and lane 3's 40 starts, red half first.
- **KD-499, NEW (S3, before launch, lane 2):** on a dark desktop an icon's name runs straight through the dock's search sign. 4 of 4 pictures here, the same in 160846065429 on aae92bc8, where I had overlooked it. The backing goes to tiles only; signs without a tile get none. A real PC does it too, Clear has no blur there. Doesn't hold the morning's installer.

**03:35: site #56, the long checks (52021563889 on 23b05d0c) are not done, contrast (21) and (25) are red. NOT PASSED. KD-500, new (S4, before launch, Site Builder).**
- After launch, at 1536 x 816, "Buy, $6.99" in the top bar falls under 4.5 to 1 while a bright picture passes behind it: 3.98 and 4.29 in CI. Measured here every 30 px over the whole page: two places, the Try it desk in a light Scene (3.87) and the small desk in "Set up in a minute" (3.58).
- **Not from #56:** main (06fa239e), built beside it, has the same two places with 3.86 and 3.69. The live page shows no Buy button before launch.
- 37 jobs green so far. The run goes on to its end, then one push with the mend and one run that counts. No merge.

**03:45: first drawings for KD-479 and KD-499** (lane-2/words-behind-drawings d96f5edb, a browser, not Windows), looked at and passed on to the orchestrator. A soft patch without an edge at the letters in place of today's filled tiles.
- Over a window right in both tones: what lies behind stands out by 1.15 (Light) and 1.26 (Dark) at most, 1.82 and 3.4 today (lane 2's figures).
- Bare desktop: only the texts with a name behind them get it, as decided. Dark right. Light not yet: the clock's patch is a white glow. A second way is asked for, in the colour the bar shows there.
- Search still over the limit, 1.33 and 1.67. Not drawn: arrow, "A", dots, Prism, Frost, Solid, the other edges, coming and going.
- KD-473: the check's mend 77c282a4 read, right, not run. KD-482: lane 2 has cause and mend, head to follow. KD-500: the Site Builder has the mend, one push after the run's end.

**03:55: second drawings for KD-479 and KD-499** (932f4f9a, ten sheets, a browser, not Windows), all looked at. The patch in the colour the bar shows at that place is the right way in both tones, on a flat and a busy wallpaper: no glow, no plate. Shown to the orchestrator; the look is built after the answer.
- Lane 2's figures: what lies behind stands out by 1.14 at most (limit 1.3), search included; texts and signs with a patch 10.7 to 1 or better, the dots without one 4.9 at worst.
- Could look worse: a name longer than the sign over it keeps its two ends ("Rea", "first").
- Still to draw: a sign over an icon's picture (sound at the side edges, 2.7 to 1 in Dark). It gets the patch too, by the word of 26 December, 17:04.
- KD-496: written (3f714558), not pushed. Idle cost NOT JUDGED.

**27 December, KD-479 and KD-499: the orchestrator's yes to the second way (932f4f9a).** The patch in the bar's own colour at that place replaces today's filled tiles. Their four points:
1. A sign over an icon's picture gets the patch too (sound at the sides).
2. A name's line that the patch cuts through the middle of its letters looks torn: the patch reaches down over that line where the bar has room. A name's two ends left and right may stay. If it needs more than an hour, it is built without and they are told.
3. Over a window whose words scroll, the colour follows without flicker, on film; no idle cost while nothing moves.
4. It passes only with pictures from Windows, both tones, flat and busy wallpaper, 4.5 to 1 and at most 1.3 behind.

Passed on to lane 2 (build) and lane 3 (measuring). Site #56: one push with KD-500's mend after the run's end, then the long checks once more. No merge.

**KD-479, a sign or text over an icon's picture (ad4ae3e0, a browser, not Windows), looked at and measured.** The full patch looks like a hole burnt into the picture. Half the strength looks better, but the picture's edge beside "Now" stands out by 1.76 (folder, Dark), 1.92 (black picture, Light) and 2.51 (pale picture, Dark); the limit is 1.3. Asked the orchestrator whether 1.3 holds for a picture's edge too. The sound sign over the pale picture in Dark is 2.8 at its outer edge and needs a little more.
- Start gets no patch: it has its own colours and counts like the apps' icons.
- KD-483: lane 5's #486 doesn't fit on #451, two conflicts (show.rs, glass.rs). Lane 5 gets the new place from lane 2.

**KD-479, the drawings of points 1 and 2 (ade1a450, a browser, not Windows), looked at.** Point 2 is right: the patch reaches down over a name's lower line, no torn letters, no spot, both tones, flat and busy, side dock too; it costs little and goes into the build. Point 1: 60 % over a picture, lane 2 measures 3.5 for the sound sign and 6.7 for the next event at worst. A picture's edge still stands out by 1.69 to 2.16; the orchestrator's answer on that is open. Lane 2 builds names and windows first.

**KD-479, the orchestrator's last word on the look:** a picture's edge may stay visible, 1.3 is only for names and words; 60 % over a picture is right; and there the patch comes only where the text or sign would fall under its limit without it. Point 2 is right. Nothing open on the look. Passed on to lanes 2 and 3. Not built yet, not seen on Windows.

**04:20: lane 2's new heads, all on the evening head** (contain aae92bc8, checked): #451 bb54d8c4, #474 3e59cef3, #463 cbcef603, and KD-496's [#493](https://github.com/ZemichaelX/kaleodock-app/pull/493) 3f714558. None has run on Windows.
- **#493 read, right but for one case:** a see-through window smaller than the screen (a desktop gadget, a recorder's bar) that is clear where the dock lies would count as a window, so the dock would take more than 30 % glass over a bare desktop. From the code, not seen. Lane 2 settles it before the run.
- **KD-479 over scrolling words:** once a second, only after input, lane 2 reads the strip again for the patch's colour. Asked for: no timer over the bare desktop, hidden, in full screen or on Hide on Never; the cost measured at rest and while typing; proof that a text stays readable over something that moves without input.

**04:35: KD-496, the Island's half: [#495](https://github.com/ZemichaelX/kaleodock-app/pull/495) b4dcf521 read, on #493.** The app's side is right. Not run on Windows, old code included. Before its run: its change to design.ps1 comes out (lane 3's #492 has the same second window, the two conflict), and it gets the case of a see-through window smaller than the screen over the bare desktop. The menus and panels read the screen itself, so KD-496 doesn't touch them (from the code).

**04:37: site #56, run 52021563889 on 23b05d0c is through: 50 green, 3 red, all KD-500** (contrast 21 and 25, and the report job that sums them up). Now the Site Builder's one push with the mend, then the long checks once more. No merge.

**04:55: KD-500 PASSED on 507e2c8** (site #56, after launch). Built and measured here in Focus, the brightest one: 1536 wide over the whole page every 30 px, lowest 4.90 to 1; 1440 and 1920 over the first and last third, where both places are, lowest 5.10 and 5.28. It was 3.58 before. The bar is a shade darker only while a bright picture passes under it. The other Scenes are the Site Builder's figures, 4.79 at worst.
- **#56 as a whole: not passed yet.** The long checks run once more, 52038705843 and 52038705885. No merge.
- The bell in the Before and after dock (KD-423) stays in #55 only.

**05:10: lane 4's four mends read, all on the evening head, none run on Windows.** [#495](https://github.com/ZemichaelX/kaleodock-app/pull/495) b3f3d722 (KD-496, the Island), [#496](https://github.com/ZemichaelX/kaleodock-app/pull/496) 96867e5e (KD-491, the check's own fault), [#497](https://github.com/ZemichaelX/kaleodock-app/pull/497) 3f3c2f64 (KD-485), [#498](https://github.com/ZemichaelX/kaleodock-app/pull/498) a1d927d9 (KD-497; conflicts with #492 in design.ps1, #492 goes first).
- **KD-501, new (S3, before launch, lane 4):** Control Center's Do not disturb tile fades its words to 45 % while it waits for Windows, which can take over two minutes. ControlCenter.css:199. Worked out from the colours: about 2.0 to 2.8 to 1 in Light, 2.7 to 4.1 in Dark, 4.5 is wanted.
- **KD-502, new (S3, before launch, lane 4):** after Next the old song stands at half strength until the new one comes (KD-420), in the Island, the widget and the dock's tile. About 2.2 to 3.3 to 1 in Light, 3.0 to 4.7 in Dark. It steps back to the quieter ink instead; the cover may stay at half.
- Both found by lane 4 in the code, not yet seen in a picture.

**05:20: lane 2's night, all read, none run on Windows.**
- **The soft patch (KD-479, KD-499, KD-488, the dock's part of KD-484):** [#499](https://github.com/ZemichaelX/kaleodock-app/pull/499) bfd2f6b7. Every ruling is in. Its check still lacks the cost at rest and while typing, a wallpaper half light half dark under one text, and a changed wallpaper or a moved icon. No run before the cost is in it.
- **KD-496, the see-through gadget:** #493 7a51b75f. Lane 2 confirms it happened. What is read there is now held against the wallpaper, and the desktop counts as bare where they match. Mended on the way: a clear gadget on top hid the windows under it from the dock.
- **KD-482 (widgets flash after Win+Shift+M):** [#494](https://github.com/ZemichaelX/kaleodock-app/pull/494) f57ad5a9. The widgets were put right under a window that was still on its way up, and went up with it.
- **Order to land:** #451, #478, #484 with #477, #493, #494, #499; lane 4's #495 on #493; #465 and #458 last.

**05:40, from the core chat: the Windows runs start now, in shared builds, so that tonight's overnight build has all six mends.** Site #56 keeps ten machines.
- Started or on their way: lane 3's 40 starts (KD-473, both halves); #451 alone (KD-444/445).
- **Build A:** #451, #478 (77c282a4), #484, #477 on aae92bc8. One conflict, #451 against #484 in glass.rs, with lane 2.
- **Build B:** A with #493, #495, #494, #499, once the soft patch's cost is measured.
- One merge commit for each mend, so a red one can come out. The red halves use the finished build of run 51997978748.
- After that, one build for #496, #497, #498, KD-501 and KD-502.
- Lane 3, 02:36 UTC: 52045303279 (aae92bc8, has to be red), 52045305324 (200b8d74, the mend), 40 starts on each of two machines; 52045307281 (#490, three Alt+Tab scenarios).
- The Lead, 02:37 UTC: 52045448326 (#451 bb54d8c4: checks, build, In the way, wallpaper, and the same wallpaper script on the evening build, which has to be red there). The start check follows its build. The installer job of its own is not ready, a later build gets it.

**05:43: KD-473's 40 starts read (52045303279 and 52045305324). NO PROOF EITHER WAY.** The evening build came 80 of 80 times, the build with the mend 80 of 80 as well. The old one had to miss at least once. Its rate over the night was 3 in 128, so 80 quiet ones happen about one time in seven; or the check's empty desk lacks what the look round had. Lane 3 looks at what the three misses had in common and tries again, 200 starts of the evening build on the look round's own desk. The mend goes into build A all the same: with the fault put back on purpose the check catches the old behaviour and the mend is clean. KD-473 stays open until the owner's PC has shown it (lines 106 and 110).
- **The soft patch:** #499 has a new head, 160fcc6d, with the cost check and the missing cases. Read, right, sent to its run. A clock half on light and half on dark, with no name behind it, only has the bar's own glass. The app holds a text's two ends to 3 to 1 there, the launch rule asks 4.5. Measured in that run; under 4.5 it gets a number.
- **05:44, build A:** lane-2/overnight-a 9b6c0d2c, checked: aae92bc8 with #451, 77c282a4, #484 and #477, one merge each; the one conflict was a list of names in glass.rs. Go given to the Lead.

**05:45: why KD-473's 40 starts stayed green.** Lane 3 looked at the three misses again: focus-dark, chill-light and code-light, each time at the step "away and back, 1". The dock hides by itself after the start, comes to the edge once, hides again, and the next throw misses. So it is the hide after the first time it was brought back, on a full desk, and not the first hide of all, which the 40 starts threw at on an empty desk. Lane 3 now plays exactly that, 200 starts of the evening build on five machines (lane-3/first-hide-run 5029bdf2). Red there first, then the same on build A. The mend counts as proven only where the log says that the page didn't see the pointer and the dock came all the same. Line 110 of the real PC's list has the right order now.

**05:49: the three Alt+Tab cases left over from the night, [52045307281](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52045307281), on the morning's installer 17933620061: green, read by me.** With the mouse 20 of 20, with an app that hangs 20 of 20, over a window that stays on top 20 of 20; none judged nothing, no stall over 250 ms. [#490](https://github.com/ZemichaelX/kaleodock-app/pull/490) (the check's own mends) PASSED.
- **KD-473's new round:** 52046460439, the evening build only, two machines with 100 starts each (focus in dark; chill and code in light), each ends at its third miss. The three misses had in common: a Scene with a fixed tone, brought to the edge once, hidden the second time, thrown about half a second later. 52046368588 was started by mistake and cancelled, it counts for nothing.
- 05:50: KD-473's round is now 52046621714, five machines with 40 starts each, on the evening build. 52046460439 was cancelled for it and counts for nothing.

**05:52: site #56's long checks, one red so far: KD-503, new (S4, Site Builder).** Site checks 52038705843, contrast 26: phone width, Light, before launch, focus, 50 ms after a scroll to y=1012. The focus timer in the hero's dock stands in dark ink on a dark brown, 1.87 to 1 for the sign and 2.62 to 2.64 for the digits, in one frame. The same case was green on the head before, and four more runs at the Site Builder's were green (two on 507e2c8, two on main). One re-run of that job agreed for when the run has ended, no push. A green re-run doesn't close it: the Site Builder measures how long the wrong ink stands, also with the browser slowed 4 and 6 times, on this head and on main. A frame or two on both is a passing frame and holds nothing up; more than about 150 ms is mended before the merge.

**05:54: KD-484, why the dock's signs are faint with nothing behind them.** Lane 3 measured 315 pictures of the look round on the evening build: search under 3 to 1 in 163, the arrow in 96, the language in 69. 91 of the arrow's 96 have nothing behind them, always with a tone picked by hand on the opposite wallpaper (focus-dark 2.52, night-light 2.31). On Auto none.
- **Cause, read by me in the log and the code:** for such places the dock already has a soft shade right at its texts and signs (KD-443). As soon as one icon's name lay anywhere under the bar, the whole dock counted as "backed" and the shade was switched off everywhere. Tiles got a fill in its place, signs without a tile got nothing. The picture shows it: the dots under the apps still have their shade, the signs don't.
- **#499 takes that switch away**, so the shade should be back. From the code only; lane 3 measures the signs in its pictures, lane 2 adds a case for it to build B.
- **Decided:** no patch where nothing lies behind, as ruled. Where the shade is too weak for a sign, the shade gets stronger. The language letter is a text, 4.5 to 1.

**05:55: KD-484, the widgets' half, measured by lane 3 and looked at by me.** With a tone picked by hand against the wallpaper, 52 of 52 small texts and song titles in 8 pictures are under 4.5 to 1, from 2.01 (Chill in Dark) to 4.14 (Focus in Dark). Night in Light looks worst, "Set your city" is nearly gone. Where tone and wallpaper agree, 23 of 23 are good, 5.87 and more.
- **Why:** the glass is at its 30 % and the soft shade at the letters is on (25 to 42 in the log), but on the screen it gives far less than the app reckons.
- **Next:** lane 4 draws four ways side by side: as it is, a stronger shade, a soft patch as in the dock, more glass than 30 % only for this case. Only the stronger shade is inside today's rulings, so the drawings go to the core chat before anything is built. Not in tonight's build.
- **KD-484, the dock's language letter at its right limit (4.5):** 140 of 315 pictures are under it, 5 of them on Auto (Code on Auto, 2.72). Lane 3 confirms both causes in code and logs, and expects the dock's signs to get better with #499 but maybe not good enough, since the widgets' shade was on and still fell short.

**From the core chat: KD-484 decided.** More glass is out, Clear stays clear in Light and Dark on any wallpaper. A stronger shade at the letters if every small text gets to 4.5 to 1 without a visible halo, measured from the screen, on Night in Light, Chill in Dark and Focus in Dark. If not, a soft patch right at each text in the picked tone's own glass colour, none where the text reads without it. The one that passes gets built, the core chat looks at the pictures from Windows. First the number the app reckons the shade with, for dock, widgets and Island alike: lane 4, one PR on top of #499. It goes into tonight's build if it's ready and doesn't hold it up. For KD-503 the rule with 150 ms stands.
- **05:58, build B is ready, not started:** lane-2/overnight-b 2e1ec333 on build A, checked: #493 2a4c0f22, #495 b3f3d722, #494 f57ad5a9, #499 2d7d4dce, one merge each. Lane 2's full check is green on A and B. #493 can't come out alone, #495 and #499 are built on it. It waits for the soft patch's cost.

**06:02: the first version of [text-on-background.md](text-on-background.md)** is written, from the evening build's measured pictures: many red cells, most still gaps, none green. Lane 3's check for the three states of KD-484 and their Auto twins is ready (states.py, lane-3/text-measure d1ddb63f) and red on the evening build, as it has to be: Night in Light 9 of 17, Chill in Dark 9 of 19, Focus in Dark 11 of 20. On Auto the widgets' texts all read there; search is the only red one, for the name behind it.

**06:04: KD-484, the stronger shade is out, it gets the soft patch.** Lane 2 drew the real shade in the browser, Dark on the light wallpaper, and measured the arrow 2 to 4 px beside its strokes, as lane 3 does: 2.1 with no shade, 2.1 with today's shade at its strongest, 2.6 with it drawn twice. Right at the strokes it's 2.5 and 4.4, still under what a text needs. So the shade doesn't work where it counts, and by the core chat's rule that means the soft patch right at each text or sign, only where it is under its limit on the bare glass. The ruler stays as it is. Lane 2 does the dock, lane 4 the widgets and the Island, one rule for all three. #499's head is 7f36a6d6 and build B's b98875e3, both only with checks added since; #499's run stays on 2d7d4dce.

**06:05: KD-503 measured, it doesn't hold site #56 up.** The Site Builder replayed the moment frame by frame. When the page jumps and the dock's timer comes onto another part of the wallpaper, its ink needs 4 to 5 frames to follow: under 4.5 for about 67 ms on #56 and 83 ms on the live site, seen in one of 9 and one of 7 trials with the dock on the screen, never near 150 ms. So a passing moment, older than #56. It stays open as S4 for after #56. The long checks: 41 green, one red (this one), 10 to go; then its job runs once more.

**06:10: lane 4's next heads.** #495 is 7a32d173 now: the Island tells a clear gadget from a window as the dock does; red on Windows until build B shows it. Build B gets it with lane 4's solved clash (87dfaaf0). Drawings of KD-485 (#497), KD-501 ([#500](https://github.com/ZemichaelX/kaleodock-app/pull/500), d9ba6c2a) and KD-502 ([#501](https://github.com/ZemichaelX/kaleodock-app/pull/501), a9f484c2) looked at, both tones: right, they go into the build after B with #496 and #498 (87348696). KD-504, open whether it's real: "Waiting for Wind..." is cut off in Control Center in the drawing, whose font isn't ours; lane 4 checks it in Funnel Sans.

**06:14: KD-473 caught on the evening build, [52046621714](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52046621714), read by me.** 200 starts with two throws each, 1 miss in 400: machine 1, start 18, Code in Light, the throw after the very first hide. The pointer lay still on the dock's own window for 10 s, the page never saw it, and one more pixel brought the dock at once. So this is the fault the look rounds had, and it can come at the first or the second throw. That is the red half.
- **The mend's half** runs on build A as soon as its installer is there: five machines with 80 starts each. Proven when the log says once that the page didn't see the pointer and the dock came all the same. Because it is so rare, lane 3 also looks for that line in every other job that has the mend in it.
- Line 110 of the real PC's list has both throws now.

**06:30: build B is ba3610c9** (lane-2/overnight-b): the Island's newest state (7a32d173) is in, the clash solved as lane 4 did, checked by me. It starts when the patch's cost is known: [52049632810](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52049632810), #499 alone, started 06:18.
- The wallpaper change, [52045448326](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52045448326): built, its Windows checks run, start check [52049571822](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52049571822).

**06:32: KD-484, the dock's half is drawn and read ([#502](https://github.com/ZemichaelX/kaleodock-app/pull/502), 1d3e1544).** In drawings, by lane 3's measure:

| | Dark on a light wallpaper, before and after | Light on a dark one, after |
|---|---|---|
| Search | 2.4, 3.3 | signs 3.2 to 3.5 |
| Arrow | 2.3, 3.2 | the same |
| Language | 2.4, 4.8 | 4.8 |
| Clock | 2.6, 5.0 | 5.0 |
| Dock's widgets | 3.3, 5.3 | 5.2 |

Nothing comes on Auto or where a text reads. The code is right. The look isn't settled: at the right end there are six spots of two strengths, and the language and the clock look like pressed buttons. Lane 2 draws one shared soft strip beside it, and the core chat chooses. Without an answer by the time B can start, the first one goes in.

**06:36: KD-484, the root is found by lane 4, measured in the browser.** The app asks for a shade around the letters and counts on all of it, but only part is really there: right beside small letters never more than about a quarter (asked 100, there 23 in Light and 26 in Dark), 3 to 5 px off never over 11. Lane 4's drawing of today's app gives nearly what Windows gave (2.8, 2.2, 3.3 against 2.6, 2.0, 3.0), so it can be trusted. A shade strong enough draws a hard outline round every letter and still gives only 3.9. The soft patch per line gives 4.7 or more.
- The wrong number counts on Auto too, on a busy or a half and half wallpaper. So lane 4 mends it for all tones: a text that reads on the bare glass gets nothing, one that doesn't gets the patch.
- Lane 4 builds the widgets and the Island, lane 2 the dock.

**06:40: site #56, a second red, KD-505 (not explained yet).** Contrast (40) of [52038705843](https://github.com/ZemichaelX/kaleodock-site/actions/runs/52038705843), 390x844, dark: on the way from Desktop to Focus one frame, at 400 ms, has the whole hero's words dark on Focus's dark wallpaper (headline 1.05). The frames before and after are clean, light has 0 red of 4,850. The same job was green on 23b05d0. The Site Builder plays that switch 40 times each on #56 and on the live site and takes a plain picture of that frame, to tell a real flash from a torn measure. The long checks: 48 green, 2 red (KD-503 and this), 2 still running. The one re-run is for both together.

**Site #56:** [52038705843](https://github.com/ZemichaelX/kaleodock-site/actions/runs/52038705843) is through once: 49 green, 3 red. Contrast (26) is KD-503. Contrast (40) is KD-505. Contrast (38) measured no unreadable text; its picture change was over before the first look, so the check refused to pass. The three run once more. No pass without the reason for KD-505, agreed with the core chat.

**KD-484, the dock's right end, decided by the core chat:** one shared shape, no six spots and no blurred strip. Where the help can be seen, it takes the tiles' own look: one pill from the arrow to the clock, and a round one for search. Lane 2 draws it once in both tones; if it's right by my look it goes into build B, if not, the soft strip does. For the widgets and the Island it's one patch per line, and the app's number is mended on Auto too.

**06:45: the wallpaper change on Windows ([#451](https://github.com/ZemichaelX/kaleodock-app/pull/451), run [52045448326](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52045448326), start check [52049571822](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52049571822)), logs and pictures read by me.**
- **KD-444: does what it should.** In 20 of 20 changes Windows gets the copy in the screen's size and the ink comes with the picture, 0 ms late. Red on aae92bc8: there Windows still has the 5120 x 2880 file.
- **How much faster it is: NOT JUDGED here.** The picture is there after 340 to 419 ms, but on the test machine Windows' own call takes 300 ms with any picture, on the old build too. Only the owner's PC can show the gain (there 0.79 to 1.45 s before), line 99.
- **KD-445: the last pick stays,** seen on Windows with the mend. Its case stopped earlier on the old build, so the red half is only the test in the code.
- **Is the copy as sharp as the file: NOT JUDGED.** The check's two pictures are wholly black, so it compared nothing. The wallpapers themselves are right in the start check's pictures of the same build. Lane 2 mends the check; line 99 asks the owner's PC too.
- The other red case is KD-483, known. In the way: 148 passed, 0 failed, 15 NOT JUDGED (all of them known). Start check: 5 of 5 sound, 27 pictures looked at, wallpaper, dock, Island and widgets in one tone in each. Seen again there: words through the dock over a window in full size (KD-479).

**KD-507, S3, before launch, lane 4, new, from my look at those pictures: the dock's tooltip can't be read after a dark window comes.** The pointer rests on File Explorer and its name shows in Light. A dark window comes, the dock turns Dark, the name keeps its dark ink: 1.32 to 1 where 4.5 is needed, in 2 of 2 pictures with a dark window. The way round is to move the pointer off and back. The mend goes with KD-448 ([#471](https://github.com/ZemichaelX/kaleodock-app/pull/471)), which named this limit itself; menus, previews and panels are to be held to it as well.

**KD-506, S3, before launch, lane 4: on Auto a half light, half dark wallpaper leaves texts unreadable.** Lane 2's drawings: with a Dark dock the texts on the light half have clock 2.6, language and signs 2.4, widgets 3.3 to 3.6. It comes from the same wrong number as KD-484.

**Mended before build B: at the dock's sizes S and L the soft patches of #499 lay beside the widgets and the tray.** Lane 2 found it, 4385528d has the mend with a test that is red without it. Build B takes it alone on ba3610c9.

**Running:** build A's Windows jobs and start check ([52046190702](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52046190702)), KD-473 with the mend on it ([52051931848](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52051931848), three machines with 120 starts each), #499's build.

**06:52: build B's head is 4e59f52e** (lane-2/overnight-b): ba3610c9 plus the mend for sizes S and L, nothing of KD-484. Lane 2's full check is green, the code read by me. It starts on my word once #499's cost is known. The pill for KD-484 is drawn, lane 2 still mends an icon's name inside it and size S.

**06:55: build B started on my word** (claude/run-b-1798343483 6da79e3d = 4e59f52e): checks, build, start check, in the way, full screen, widgets on the desktop, Island pointer, wallpaper and both taskbar jobs. It doesn't wait for #499's cost any more: that figure is there before B's own jobs begin, and over the limit B is cancelled. The pill of KD-484 comes with lane 4's half on top of it, as tonight's last build.

**Build A, start check [52052191685](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52052191685), log and 26 pictures read by me: red, by the check.** 0 hangs, 4 of 5 starts sound, 7 of 7 panels within 200 ms.
- Start 3, a window in full size, is NOT JUDGED: the check waited for a new look of the dock after the Scene change, but the dock had the right one from the start. The Scene did change. Lane 3 mended the check (b81ddce4), and the start check runs once more on this build.
- Edit dock took 198 of 200 ms, nothing to spare (187 on aae92bc8). The limit stays; the mend is KD-487, the Lead's.
- The pictures: one tone on each desk, wallpapers right. Known, and #499's to mend in build B: the dock's tiles are filled where icons lie under the bar, and a full-size window's words show between the dock's signs.

**07:08: KD-484, the pill at the dock's right end is drawn (059db106 on lane-2/words-behind-drawings), looked at by me: right.** A dark and a light tone picked against the wallpaper, flat, busy and half and half, hover and pressed, sizes S, M and L, the left dock.
- One pill from the arrow to the clock and a round one for search, with the fill, rim, height and corners of the tiles beside them, all in one strength.
- Lowest text or sign by lane 3's measure: 5.2 for Dark on light, 5.0 for Light on dark, 5.0 on the busy ones, 4.6 at size S. Search had 2.4 before.
- With room in the dock (date and bell there) battery, Wi-Fi and sound are tiles already. So the arrow, the language, the clock and the bell get a tile each and there is no long pill.
- Small: under the pill the last bits of an icon's name of two lines still show. Lane 2 lets the patch reach over them.
- New from lane 2: thin letters measure less with fewer pixels, at size S and on a screen at 100 %. The rule goes by pixels now, for the widgets and the Island too.
- Drawings only, nothing of it seen on Windows. It goes in with lane 4's half on 4e59f52e as tonight's last build.

**07:10: site #56, the long checks are green the second time** ([52038705843](https://github.com/ZemichaelX/kaleodock-site/actions/runs/52038705843), attempt 2, 507e2c85): the three red ones have 0 red, 0 errors. **Still no pass, KD-505 isn't explained.** 40 replays each on #56 and on the live site with a slowed browser show no unreadable frame (headline 7.45 and 7.90 at the lowest). In the red run Focus's picture came late: 0.4 s after the switch its fade had not begun, but the check measured a dark ground behind the headline. The Site Builder now holds that picture back on purpose, 0.3 to 0.8 s, on both.

**07:17: build A on Windows ([52046190702](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52046190702)), all five logs read, the pictures of the red job looked at by me.**

| Job | Result |
|---|---|
| Dock over windows | **RED: 180 passed, 7 failed, 15 NOT JUDGED.** All 7 in the new cases of KD-478 |
| Full screen, with the pointer at the edge | green |
| Taskbar | 1 red: the frozen Explorer case could not be made on that machine, twice, the taskbar was on screen both times. Not judged there. The same case passed in the job beside TranslucentTB, same installer |
| Taskbar beside TranslucentTB | green |
| Wallpaper | 2 red, both known: KD-483, and the sharpness case (NOT JUDGED, black pictures) |

**KD-478, STILL FAILING, lane 2 ([#484](https://github.com/ZemichaelX/kaleodock-app/pull/484)): the dock turns to the wrong tone after a start over an open window, and stays there.** At rest there is a light grey bar over a dark window full of words, and a dark bar over a light one, in 3 of 3 starts. In both starts over the dark window the log shows a right look first and a wrong one about 1.2 s later. Windows that come while the dock shows are right. My guess, not proven: that later look takes the dock's own glass for the window. This was never run on Windows before. If the mend isn't there in time, #484 comes out of tonight's last build. Build B has it too, so I expect the same reds there.

**KD-473, the dock staying away: the mend works on Windows, whether it's all of the fault stays NOT JUDGED.**
- With a page made deaf on purpose, red first: without the mend the dock isn't out after 3 s, with it 5 of 5 times after 146 to 159 ms, and the log says that the page missed the pointer.
- The chance round, [52051931848](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52051931848), lane 3's figures: 360 starts, 720 throws, 0 without the dock. The fault didn't happen once, so it says nothing about the mend.
- The one miss caught on aae92bc8 looks like the deaf page. Lines 106 and 110 on the owner's PC decide. No more machines on chance.

**07:22: build A's start check, the repeat ([52053427851](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52053427851)), green, 27 pictures looked at by me.** 5 of 5 starts sound, 0 hangs. 7 of 7 panels within 200 ms, Edit dock the slowest with 190 (KD-487). Start 3 is judged now: with Light picked by hand over a light window full of words the dock stays right. So KD-478's wrong tone is seen on Auto only so far. The Lead makes the frozen Explorer case NOT JUDGED where a machine can't make it; it still has to be judged once per build in one of the two taskbar jobs.

**07:33: site #56 at 507e2c85: PASSED (KD-467).** 56 of 56 checks green, three of them on the second try, each with its reason known. Before and after pictures taken fresh here at 1440 and 390, looked at. **Not merged, that needs the owner's own yes.** On the merge day the Privacy date is set, as the last commit.
- **KD-505, explained (S4, Site Builder, mend before launch):** on the way from Desktop to Focus the text can turn dark a few frames before the picture does, if Focus's wallpaper reaches the glass late and the plain picture under it ends its fade in that very frame. Forced here on purpose by the Site Builder it is the same on #56 and on main, about 4 frames, near 70 ms on a screen with 60 pictures a second and longer on a slow PC. Not forced: 0 of 320 replays. Read by me in engine.ts and wallInk.ts: the cause holds, and #56 changes nothing in either.
- KD-503 (S4) goes with it into one PR on main after #56, with the forced case as a check, red first. Contrast (38), the check that looked too late, too if it is small.

**07:34: KD-478, the cause is found, and it is older than #484.** Lane 2 and lane 3 found it apart from each other. I read the code: all of Kaleo's windows share one light or dark setting inside Windows' web view. When another window of Kaleo's is made in the desk's tone, about a second after the start, it turns the dock with it. The dock's own reading then takes the turned bar for the window.
- **The start check's new part is red on build A, as it has to be** ([52056126605](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52056126605), eight pictures looked at by me): 2 of 4 right. Over a light window the bar turns dark and stays dark, also after it went away and came back. Over a dark window it was wrong for about 1.3 s and then right.
- **It can also happen on the build cleared for the owner's PC (aae92bc8), from the code, not seen:** on Auto, with a window of the other tone behind the dock, opening Settings or any other window of Kaleo's for the first time may turn the dock. It doesn't happen at the start there. **And the other way round:** when the dock takes such a window's tone, most widgets on the desktop turn with it, so light texts on a light wallpaper, or dark on dark, until the window has gone. The license window too. Settings, the popups and the Island have a tone of their own and don't.
- **Mend:** 2ffcba31, read by me, right. Not run on Windows. It goes into tonight's last build, passes with 4 of 4 in the start check and the seven red cases green. Lane 3 adds a case for the widgets and Settings.
- Not judged in build B: the patches at sizes S and L, as the check left the dock at M (lane 2's own find, mended).
- **KD-508, new (S4, after launch, lane 2):** if the pointer rests on a Windows taskbar button while Kaleo starts, Windows' large preview stays over the dock for more than 4 s. Seen in 2 starts.

**07:42: the soft patch behind the dock's texts (KD-479, [#499](https://github.com/ZemichaelX/kaleodock-app/pull/499) at 2d7d4dce), its first run on Windows, [52049632810](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52049632810). Log and all patch pictures read by me. The job is red mostly by its own faults, and it proves less than it says.**
- **Seen right on test Windows:** the patch over a window full of words, both tones, also with the window behind only half of the dock, and after that window has gone.
- **Corrected after lane 3 measured it:** the first version of this entry also counted an icon's name under the clock. In every one of those cases Windows had put the icon 20 to 25 px too high, so the name stood above the clock's letters and not behind them. **NOT JUDGED**, all of them, for clock, wallpaper change and Scene change. Lane 2 puts the icon lower for the last build.
- **Cost, green:** 0.025 % CPU untouched over ten minutes (0.011 % without), 0 reads at rest, 0.124 % while typing. It wakes 11.6 times a second at rest against 4.5, lane 2 says why.
- **37 reds:** about 30 are the check's (it takes the bell for the clock, reads a turned page too late, waits for a name where a preview comes). The rest: KD-478, KD-506 and KD-509. Lane 2 mends the check before the last build.
- **NOT JUDGED:** a sign over an icon's picture at 60 percent (the icon stood too high), sizes S and L, a name that stands out on a light wallpaper.
- **KD-509, new (S4, lane 2):** an icon moved under the dock's clock had no patch after 8 s, so its name showed through the clock. After a rename it had one. Seen once.
- **Seen in the film:** when a page behind the dock turns from dark to light, the old patches stay as dark spots for four pictures (time not printed, I guess 0.3 to 0.5 s), then all is right in one move.
- **KD-506, now seen on Windows:** a wallpaper half light and half dark with the edge under the clock: 2.0 and 2.65 to 1 there, and with a name on it the patch shows as a grey smudge. Lane 4 and lane 2 settle it together.

**07:47, from the core chat:**
- Site #56: the owner has been asked for the merge, no answer yet, nothing merged. The Site Builder keeps the Privacy date ready as its own commit and pushes it only on the owner's yes.
- The soft patch over a window full of words, seen on test Windows: right in both tones, that is the look.
- **KD-506:** over the edge of a half light, half dark wallpaper the clock and the date may take KD-484's pill, on Auto too, only where a text there falls under its limit. Lanes 2 and 4, one rule. Doesn't hold up tonight's build.
- KD-508 after launch. The morning build may still go on the owner's PC, KD-478 noted as known.
- **The small square under the "A" in the dock, asked about:** no fault, no patch and not the language. It is another program's tray icon that gives no picture; the dock shows its first letter on a small square, in both tones, since 14 December. The language stands beside it as "ENG US". Lane 2 looks that the square isn't a second box inside the pill.

**07:56: KD-484, widgets and Island ([#504](https://github.com/ZemichaelX/kaleodock-app/pull/504) at 97844ed8). Drawings looked at and code read, not run on Windows.**
- **It reads:** a soft patch behind each line, where a tone picked by hand goes against the wallpaper. Lane 4's figures: lowest small text 4.58 to 4.89 (before 2.19 to 2.95), the Island 4.99 and more. On Auto over Night and Code nothing changes. It may go in tonight's last build.
- **How it looks, my view:** fine on the clock and the song, like smudges on the full widgets (calendar, forecast, GPU, quote), 2.6 to 1 between patch and glass. The core chat is asked, with pictures. Lane 4 draws a crisp version meanwhile.
- **KD-510, new (S4, before launch, lane 4):** on Auto over a flat mid grey the label "Focus" measures 4.39 to 4.43 at 100 percent, under 4.5.
- **Asked of lane 4:** no tile on Auto where nothing is added (Code, the clock at one dock width); no patch in the Island for a line that reads; a cost measurement with a clock with seconds and a song playing.
- **What it could make worse:** more to work out each second while a clock or a song changes; visible glow on flat wallpapers.
- **NOT JUDGED until Windows shows it:** all of it.

**Also:** the start check's new tone part is red on build A as it has to be (52058083837, 1 of 4 right, 5 of 5 starts sound). Its widget part judged nothing there, its window wasn't on the screen; mended, runs again on A (52059174273).

**07:57: build B (6da79e3d), start check [52058648521](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52058648521), log and all 45 pictures read by me. B is a test build, not one for the owner.**
- 5 of 5 starts sound, no hang. The dock, the Island, the widgets and six panels look right, Light and Dark.
- **Panels 6 of 7:** Edit dock 206 ms, limit 200 (KD-487, known; build A had 146 to 198 in four openings).
- **KD-478, 3 of 4 wrong as expected, but worse with the soft patches in:** light patches under light ink, so over a light window the clock, the date, search and the arrow can't be seen. Without patches (build A) all of them still read in the wrong tone. The build cleared for the owner's PC has no such patches, and from the code its covers go with the ink. Not seen there.
- Lane 2 is asked that patches are drawn only in the tone the page has, whatever the cause.
- The two "beside" cases judged nothing (the check's own window was hidden).

**08:04: my word for the morning build (aae92bc8, installer 17933620061) is taken back. KD-478 is S2, not a wrong colour only.**
- **What:** tone Auto, dark wallpaper, a light window that only reaches behind the dock. The dock turns light, which is right, and all four widgets on the desktop turn with it: dark letters on the dark desktop, until the window goes.
- **Proof:** lane 3's start check on build A, [52059174273](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52059174273), numbers and pictures looked at by me. Before, with the window, after: song 12.8 / 3.3 / 12.8, Focus 13.7 / 1.0 / 13.7, clock 15.9 / 1.3 / 15.9, Memory 16.5 / 1.0 / 16.5. Seen in one run.
- **On aae92bc8:** by the code the same (the dock's tone is given to its window, and the widgets' page follows it). Not run there. A tone picked by hand avoids it, as the dock then doesn't turn.
- **Mend:** 2ffcba31, read by me, not run on Windows. A small build is asked for: aae92bc8 with only this mend, then start check with tones and widgets, both taskbar jobs, then my word.
- **The other way round** (light wallpaper, dark window): NOT JUDGED, the dock didn't turn there.
- **KD-511, new (lane 2, after tonight, S4 for now):** on Auto the dock stays Light with much glass (72) over a low dark window full of light words instead of turning to Dark. It still reads. Seen once.
- Edit dock 207 ms, limit 200 (KD-487).

**08:04: KD-506, the drawing looked at (lane-4/drawings, kd506-dock.png). In tonight's last build, NOT JUDGED until Windows shows it.**
- Auto, a wallpaper half light and half dark: the clock and the date take the pill only where they need it, date 2.4 to 3.1 before, 5.2 and more after (lane 4's figures). It looks right. Where the whole right end lies on the half that goes against the tone, every tile there gets it; where it lies on the other half, none.
- With an icon's name under it, it reads, but the soft patch sticks out past the pill's rim a little. Asked: cut it to the pill's shape, after tonight.
- **KD-504 (S4):** by lane 4's measuring no fault of the app, the words are 104 px wide and have 108; the picture had a stand-in font. Stays open for one look at a real picture.
- The cost measurement for the patches in widgets runs with the last build.

**08:09, from the core chat, decided for the owner:**
- **aae92bc8 is withdrawn,** it does not go on the owner's PC. The small build with KD-478's mend takes its place, once it has passed.
- **KD-484 in widgets:** crisp panels, one per block of text, every widget and size, in the build of 28 December, as thin as the text limit allows. On Auto nothing changes. The soft patch stays in tonight's build and for good behind an icon's name. If they aren't right in every size by the evening of the 28th, the core chat decides.
- **KD-506:** the pill, and the soft patch cut to its shape after tonight.
- **A patch only in the tone the dock has at that moment:** a must for tonight's build.

**Build B, two jobs read by me:**
- **KD-482: STILL FAILING on Windows** (6da79e3d, job 160966031463, lane 2, before launch). Win+M and back: 1 of 2 and 6 of 8 rounds red. A widget stands over a window for about 2 to 15 ms, 22 to 28 ms after the key, after all were under it. The app places them twice, 14.5 to 19 ms apart. My reading, not proven: the second placing lifts them, as it lays them under a window that is still on its way up. Win+D, the strip and the menu passed. Win+comma NOT JUDGED, Windows shows no desktop there.
- **Wallpaper job (160966030909): 34 of 36,** both reds known. KD-483 is mended in [#486](https://github.com/ZemichaelX/kaleodock-app/pull/486), not in B. The sharpness check looks beside the screen: the machine stayed at 1024 x 768 and the check takes its part at 1100 across. So how sharp the copies are is NOT JUDGED (line 99). Lane 5 mends both today.

**08:10: build B's other jobs, logs read by me, pictures of the open cases looked at. The Island pointer job still runs.**
- **Both taskbar jobs green** (160966030984, and 160966030958 beside TranslucentTB). **Full screen green,** 15 of 15; a second screen NOT JUDGED, known.
- **In the way (160966031428): 316 passed, 54 red, 27 NOT JUDGED.** Most is known: the check's own lines, KD-478, and the picked tones, which have no pill yet in B.
- **KD-512, new (S2 if real, lane 2):** a Scene changes the wallpaper from light to dark on Auto, nothing behind the dock. The dock stayed light for more than 8 s, dark letters on dark blue, the clock 1.59 to 1. On #499 alone the same case was right, so 1 of 2. Has to be explained before tonight's build is offered.
- **KD-511** may be KD-478 itself: two more cases end with the same "Light, 72" over a dark window. The small build will tell.
- Seen once, to watch: the start stood still for 738 ms before the dock's first show, in WebView2's own code.

**08:11:**
- **KD-513, new (S3, Lead, build of 28 December):** if Windows changes the work area right at the start, Kaleo makes the Island's page before the dock has shown. The start stood still for 738 ms and the dock came after 2133 ms (limit 1000). Seen once, build B, job 160966031428; the cause is read from the log by the Lead.
- **KD-509:** after launch. By lane 2's reading only an icon moved by another program while the dock shows is missed, a drag with the mouse is noticed 250 ms after letting go. Open again if the new drag case is red.
- Tonight's last build is held at bc70be47 until patches are drawn only in the dock's current tone. The small build for the owner's PC isn't pushed yet. Lane 3's look round on B runs (52060969231, 52060971271).

**08:24: the small build started, build B's look round read, pictures opened by me.**
- **The small build for the owner's PC:** lane-2/morning-tone at 88b86939 is aae92bc8 plus the KD-478 mend alone. Read, right, my word given, run 52062212518. Lane 3's start check and look round come next, with the first second after a start (does the dock flash in the other tone?) and the widgets over a light and a dark window. Not judged on Windows yet.
- **Look round on B (52060969231, 7 jobs, 408 pictures): no black window, no solid bar in Clear, every Scene in Light, Dark and Auto and after every event.** What is still hard to read are the known cases of a tone picked against the wallpaper (KD-484), whose pill and panels aren't in B, and the half and half wallpaper (KD-506).
- **KD-514, new (S3, lane 2, holds tonight's last build):** after a start the patches can have the wrong colour. Create, Dark by hand: nearly black tiles, about 24, 26, 39, on the pink wallpaper where 108, 86, 89 is right. They stay through three times away and back, and are right once a window has come and gone. 1 of 14 starts, job 160973673878. The small build has no patches.
- **KD-512 closed: the check's own fault.** The case ran with the tone still on Light by hand from the case before. Lane 3 made 32 Scene changes on Auto, 32 right at 1, 4 and 9 s (52061461756). I gave it to the lanes as a fault before I had read the script.
- **KD-487:** Edit dock came 18 of 18 times (52060971271). Two were over 200 ms, 431 and 239, both the first opening over an app window. That fits the 0.4 s on the owner's PC.
- **NOT SEEN here, for a real PC:** blur. In Alt+Tab the window behind shows sharp through the card, because the job has the blur off on purpose: list line 28.

**08:25: both checks of the wallpaper job are mended by lane 5, 8ae40b82, read, right (KD-483, KD-444's sharpness).** It goes into tonight's last build. The sharpness check tries 1920 x 1200, then 1920 x 1080, looks at a part inside the screen, and makes a too small copy in every run that has to be seen. NOT JUDGED on Windows yet. For KD-406: in the first seconds after a start and a Scene change all processes together held 168 and 149 MB, not at rest (160966030909).

**08:25: lane 3's own words on build B's round, checked against the pictures.**
- **KD-515, new (S4, lane 2, after tonight):** on a PC where Kaleo has never run, Edit dock's first opening shows letters instead of most app icons, still 1.2 s after opening. Seen once (160973678836); the first opening after five later starts has all icons.
- **NOT JUDGED, line 115:** Edit dock in Light over a window full of words. Without a blur the two lower rows can't be read; a real PC has one there.
- **No fault:** a dock on the right or at the top covers widgets when it is set to hide. It slides in over the desk, as Windows' taskbar does. With the dock always there the widgets have to make room, one picture of that is asked for.
- **KD-484 on B, measured:** texts in widgets 2.0 to 4.1, clock and date 3.0 to 3.5, the arrow 2.4 to 3.2, search 4.9 to 5.2 only where an icon's name lies behind it (corrected below). The pill comes with tonight's last build, the widgets' panels on the 28th. **On Auto all 48 pictures read,** and the side docks in every size measured do too.
- **KD-506 on B:** every text reads, the grey smudges are seen. The pill replaces them in the last build.
- **KD-473:** seen 0 times in this round.

**08:27: the site's next pull request is ready on the Site Builder's machine, not pushed (KD-505, KD-503).** By the builder's own figures: in the hero the new ink no longer comes before the new picture (main 0 of 4, headline down to 1.00 to 1; now 4 of 4, lowest 7.29), and the Seven moods desk's dock changes once the new wallpaper is half in (main 0 of 4, 1.54 to 2.94; now 4 of 4, lowest 4.91). Contrast 38's late look was the check's own gap. Not read by me and not run. It waits for #56, which waits for the owner's yes.

**08:29: build B's last job, the Island pointer (160966031377), read, picture looked at.** The Island steps aside: 38 of 38. The Island's look: 28 passed, 1 red, 3 NOT JUDGED.
- **KD-516, new (S3, lane 4, before launch, build of 28 December):** when Kaleo's own Settings comes under the Island, the Island keeps the look it had over the desktop. Here it still reads, 15.08 to 1, but by my reading only because an icon's name lay there and brought the patch. Without one it could be light letters on a light page. Cause, a guess from the code: Kaleo doesn't ask Windows for events of its own windows. Seen once, the case is new.
- With this all of build B's jobs are read.

**08:34: two things the core chat found in build B's In the way (160966031428), missing from my notes.**
- **KD-517, new, NOT JUDGED (lane 2, must be seen before tonight's last build is offered):** after a window comes behind the dock and the open name goes (KD-488), does the next icon's name show? Red 4 of 4 on B, and that red is the check's: the pointer went to a fixed place, which is PowerShell, the window the case had just opened, and the pictures show its preview card there in all four. The new check (9fb42e8f) goes to Edge, which has no window. It has not run yet, so nobody has seen the name come. The small build doesn't have KD-488's mend, so it can't have this.
- **KD-484, correction of 08:25:** "search 4.9 to 5.2, done" was wrong. That was lane 3's round on the Scenes' own wallpapers (Night in Light, Chill in Dark, Focus in Dark), where an icon's name lay behind search and brought the patch. On a bare flat wallpaper nothing helps it:

| On B, no name behind | Dark on light #DCE4E6 | Light on dark #1B2338 | Needs |
|---|---|---|---|
| Search | 2.38 | 3.29 | 3 |
| Arrow | 2.20 | 2.98 | 3 |
| Input language | 2.32 | 3.20 | 4.5 |

  On the Scenes' wallpapers: arrow 2.4 to 3.2, clock and date 3.0 to 3.5, the language sign not in the picture. The pill has to mend all of it, none counts as done.
- **The pill's check** measures search, arrow, language and clock on both flat wallpapers, but not the date, which has no room at 1024 wide. Asked for: the same at 1920x1080 with the date, and lane 3's round with a second keyboard.

**08:35: lane 3's comparison of a start with the later states, on build B's pictures.**
- **KD-514 has a check now:** the bar in 01, 02 and 04 against 07; create-dark 436 blocks off in all three, the 02 and 04 of the other five states tried 0 to 4.
- **The very first picture is a little off in six more** (88 to 117 blocks: chill, focus in Dark; code, game, night, stream in Light). Looked at: an icon's name shows slightly more through Start and search, from 02 on it doesn't. By the script the round itself moves the icons after the dock is out, so by my reading this is KD-509. No number unless it stays when the icons are in place before the start; then it holds tonight's last build.
- **The same order came before KD-514's black patches.** Ten starts of Create in Dark run on build B, five with still icons, five in the old order.

**08:40: lane 2's head for tonight's last build, cbc1e271, read: right by the code. Not run on Windows.**
- **Patches only in the tone the dock has (the core chat's must):** each set of patches says its tone, the page draws them only while it is in that one, whichever message comes first. Test red without it.
- **KD-514, a likely cause:** an answer worked out on the old, dark wallpaper came after the new colours and stayed. Messages now count up and the page drops an older one. Test red without it. Fits the colours seen; mended only once Windows has shown it.
- **KD-512:** the Scene cases set Auto themselves and run twice each way.
- **What it could make worse:** a patch whose tone doesn't fit the page's isn't drawn at all, so a name could show through right after a start or a Scene change. Lane 3 looks for that.
- **Next:** the Lead joins it with 8ae40b82 and 3b79f969, and the Windows build starts at once if all is green. KD-517 stays open.
- **KD-482 (lane 2):** one of its two causes found, a returning window comes back at the very bottom first, under the widgets. The second isn't explained. Not in tonight's build.

**08:43: the start check with a film, on build B (160980621068), films opened. Red first, as wanted: B hasn't got KD-478's mend.**
- **The dock: 6 of 6 starts wrong.** Right for the first 1.5 s, then it turns to the desk's tone and stays there, while its patches keep the other: clock, search, arrow and Ethernet black on black or light on light.
- **The widgets, new to us, taken for KD-478 too:** for 0.9 s after a start they stand in the wrong ink when only a window behind the dock has the other tone (937 to 1857 ms, and 909 to 1831 ms on the dark wallpaper, not readable there). A real PC would show it.
- **NOT JUDGED:** over a light window the dock's very first frame is dark, for 50 ms.
- Panels 39 to 195 ms.
- **The same film judges the small build next:** six dock starts and two for the widgets, one red stops it.

**08:45: ten starts of Create in Dark on build B (160982752996), dark wallpaper before, pictures opened.**
- **KD-514: black patches 0 of 10.** So 1 of 24 starts altogether, and ten starts can't prove a mend. On tonight's build: twenty starts, with the log's own numbers for late answers.
- **KD-518, new (S4, lane 2, after tonight):** the soft patches behind Start, search and the two tiles reach 4 pixels lower once a window has come and gone, 10 of 10, also with the icons lying still. Colour, strength and every text are the same, it looks like a slightly longer shadow. I had said that a first picture that stays off holds tonight's build. Having seen it, it doesn't.
- With the icons in place before the start, Desktop in Dark is the same in 01, 02 and 04: 0 blocks off (52064151309).

**08:45: KD-484, lane 3's four signs on build B (52064151309), Desktop in Dark, second keyboard on.** Before the pill, for comparison with tonight's last build.

| | Search (3) | Arrow (3) | Language (4.5) | Time (4.5) | Date (4.5) |
|---|---|---|---|---|---|
| Its own dark wallpaper | 17 | 14 | 16 | 18 | 17 |
| Light wallpaper, names behind | 6.3 | 5.7 | 4.3 | 3.5 | 3.4 |
| Light wallpaper, no icons | 3.0 | 2.6 | 4.3 | 3.4 | 3.3 |

**08:47: lane 2's answer on KD-517, and its checks (922ede1a, scripts only), read. Both right by the code.**
- **KD-517:** the core forgets the name it took away and keeps nothing that could hold the next one back; the page starts a new 0.4 s rest on every arrival. So a buyer shouldn't lose the names. Still NOT JUDGED until Windows has shown it: next icon, back to the first, out and in again, each within 0.9 s and with a picture of the whole name. On the same icon the name comes back only after leaving it, as meant.
- **KD-484:** two more cases at 1920x1080, Dark on light and Light on dark, that measure search, arrow, language, network, weekday, date, time and bell each for itself. The sound sign needs a real PC, the test machines have no sound.
- **Correction:** the date does show at 1024 wide when few apps run. It was missing in B's pictures, not always.

**08:51: KD-517 seen on build B, once in one try (Chill in Dark, 160985330865), log and pictures gone through. Still NOT JUDGED.**
- Start's name was there, a window came and took it away, the pointer jumped to Chrome, and no name came for 4 s.
- **By my reading it isn't the window:** the log shows that the page heard the pointer leave Start and never heard it arrive at Chrome. The test's place for Chrome was from before Start grew, so the pointer landed in the gap beside it (about 206, Chrome then from about 217), and Chrome slid under a pointer that lay still.
- Not proven. Lane 3 runs the same jump on B with and without a window, and with the pointer moved by one pixel after it.
- What may be left: an icon that slides under a still pointer shows no name until the hand moves. It gets a number once it is shown.
- **KD-484 on B in Chill, Dark:** on its own wallpaper time and date 3.6; on a light one time and date 3.3, language 4.3, search 2.9 and arrow 2.4 without a name behind. The pill has to mend these.

**08:57: four jumps on build B (52065254246, 160987274747), pictures opened.**
- **KD-520, new (S3, lane 2, first job now, holds the offer of tonight's last build), found by lane 3 by eye:** over a light window full of words, with the pointer among the left icons, the soft patches behind Start and search take a wrong colour: olive or dark blue spots in a grey bar. 7 of 7 such pictures, none with the pointer elsewhere. Likely the colour of a magnified icon. The code is the same in tonight's head. A real PC would show it, by my reading. The small build has no patches.
- **KD-517, seen on test Windows (Chill in Dark):** after a window came and took the name away, the next icon's name came after 547 and 550 ms, 2 of 2. KD-488 is free of it. The other cases come with tonight's run.
- **KD-519, new (S4, lane 2, not before the 28th):** a pointer that lands in the gap between two icons and lies still gets no name when an icon slides under it, with or without a window, 4 of 4 for 4 s. One pixel on, the name comes after 537 to 546 ms.

**09:05: KD-520, red first on build B (52065928278, 160989432769), pictures opened. It is on Auto too.**
- **With the pointer on Start, the patch behind search is wrong in 6 of 6** (Dark, Light, Auto, over a light and a dark page): light blue, brown or cream, 26 to 66 of 255 off the bar. On a middle app 1 of 6, a wrong one that stayed for 2.5 s after the pointer had left Start. On the last app and the clock 0 of 12.
- **KD-521, new (S4, lane 2, before launch):** while Start is enlarged, search slides about 25 pixels to the right and its patch stays behind, so the sign stands half off it. It has to go along.
- The check for both now runs in every Scene over both windows.

**09:16: KD-520's cause, and KD-521 red first.**
- **KD-520, cause by lane 2:** under a magnified icon the reading copied one line of pixels beside it, sometimes the coloured edge of a letter. The mend takes a whole stretch of free ground. The small build (88b86939) reads the same way but has no patches; in 24 pictures on build B the dock's tone and guard were right, so it isn't held for it.
- **KD-521 is red first on build B** (52067159200, 160993334880): search stands 25 px beside its patch with the pointer on Start, 4 px on the first app, 0 at rest, the same in Dark, Light and Auto. The sign reads there all the same, 8.7 to 13.8 to 1.
- **KD-520 again 6 of 6** in that run, and once more left standing after the pointer had gone on.

**09:23: KD-520's mend (lane-2/patch-colours 3cda9cfb) read, right by the code, not on Windows yet.** The small build is up (52062212518, artifact 17958174294), its Windows jobs run.
- While icons grow or shrink nothing is read; the dock keeps the look it has and never takes the heavy glass for it. So a window that comes while the hand moves over the dock without a stop is read once the hand rests. Agreed; lane 3 films it, limit 1.5 s after the stop.
- **KD-522, new (S4, lane 2):** the reading of the ground holds the app's main thread once a second while somebody scrolls behind the dock. The sum alone, on this server: 1920 at 125 percent 5 ms (3 before), 4K at 250 percent with a large dock 57 ms (31 before). Same result with far less work is possible; asked for as a commit of its own.
- The follow-up head (tonight's d6b20e9b with this mend) is built today as a test build.

**09:25: KD-484, the widgets' crisp panels, a drawing only. All sheets opened (lane-4/drawings df5f9b3e, code [#506](https://github.com/ZemichaelX/kaleodock-app/pull/506) cb22782f).** For the build of the 28th; nothing on Windows yet.
- **The way is right:** 110 widgets, three sizes, both tones, lowest 4.5 to 1 at 100 and 125 percent by lane 4's measuring. Panel 27 to 33 percent in Light, 41 to 43 in Dark, over the 30 percent glass.
- **Not right yet:** names under tiles (Commands, Quick launcher, Game library, My palette) stick to the panel's upper edge and the strips don't line up with the tiles; the same with "Christmas Day" in Holidays M and "Recent" in Convert L. Asked for: 5 px of air above and below, in the check for every size at 100 to 175 percent.
- **Decided:** on Auto the soft patch stays, word for word as ordered. Switched-off buttons count with 3 to 1 (they have 1.9 to 3.3 now).
- **Open to the orchestrator:** whether the Island gets panels too.
- **KD-516** is by the code in the last release branch (a6c0bf9f) and in tonight's head as well; not seen there.

**09:31: THE SMALL BUILD (52062212518, 88b86939) IS STOPPED. Start check 52067957805 / 160995899143 red, pictures opened.**
- **The dock's text can't be read after a start with a window behind it that is the opposite of the wallpaper:** dark ink over a dark window, light ink over a light one, in 8 of 8 starts, from the first frame on, still so after 4 s. Contrast 1.4 to 2.3 (needs 4.5, signs 3). Once the dock was away and back it is right. A real PC does this too, by the code.
- **Why:** this build has only the part of KD-478's mend that stops the tone from changing after the start. The part that reads the window at the start isn't in it; it came to later heads. Seen neither by me nor by the lanes when we read the code.
- **Lane 3's lines "TONES: 4 of 4" and "FIRST INK: 2 of 6" are false:** the check measured the bar and not the ink. It is being mended. No earlier "tone right at the start" from this check counts.
- Right there: the widgets' first ink 2 of 2 starts, five starts sound, no dark first frame over the light window any more.
- Known reds besides: Edit dock 208 ms (KD-487), a low dark window (KD-511). Battery NOT JUDGED.
- The missing part doesn't go onto this build without a conflict. **No third small build:** the work goes into the follow-up of tonight's build, which has that part.

**09:32: the stopped small build, both taskbar jobs green** (160995542156 plain, 160995542172 beside TranslucentTB). The case with Windows' Explorer frozen was made and passed in both; no stall of the app's window. The build stays stopped.

**09:35: KD-520's better mend and KD-521 read (39168800 on lane-2/patch-colours), right by the code, not on Windows yet.**
- The dock is read while icons move too, with a slot's width more left out on both sides of each big icon. So the words of 09:2x above, "nothing is read while icons grow", no longer hold, and neither does the wait until the hand rests.
- Search's patch goes along with its sign by the same movement, no measuring per picture (KD-521).
- **KD-523, new (S4, lane 2, build of the 28th):** on a very short dock (two or three icons, nothing else) the strong glass can stay after the pointer has gone, until something behind the dock changes.
- **The follow-up head is d6b20e9b + 39168800** and is the next build for the owner's PC: start check first, with the ink measured over a dark and a light window.

**09:36: what lane 3's checks really measured. Lane 3 went through all of them after this morning's false green lines.**
- **The full round over a light and a dark window had no number for any letter.** "WRONG 0" of build B's 444 pictures said nothing about texts over a window; that was judged by eye only. Now it measures them in every Scene.
- **The four signs with icons' names behind (search, arrow, language, clock):** a name can pass for the sign there, so those numbers from build B don't count. The ones on a bare wallpaper do.
- The films of the start, the starts in a row and the Scene changes compared one picture with a later one: a dock that is wrong in both passed. Mended before tonight's round.
- **By eye only until the 28th:** panels, docks at the side, a wallpaper of two halves, Edit dock, the Island's states, the ink over the icons.
- From now on a new check has to be red on a picture with the wrong ink before it counts.

**09:36: decided by the core chat for the owner.**
- **A mend counts as right only when a real start over a light and a dark window has shown it, never from reading.** That start is the first check on the next build for the owner's PC (d6b20e9b with KD-520 and KD-521), judged by the text against what lies behind it.
- **No check passes anything before it was red on a build with the fault:** the start check has to be red on 711c44a1 in all 8 starts (run 52069475045). The same for each check that measured the bar and not the text.
- **KD-484, the Island:** crisp panels too, with a tone picked against the wallpaper, fully rounded in the closed pill, on the 28th with the widgets'. Auto stays as it is. Switched-off buttons 3 to 1: agreed.
- **KD-522** only if done and read in time. **KD-520's film:** the pointer moves along the icons without a stop while a light and then a dark window opens behind.

Checks that measured something else than the text, and the greens they put in doubt so far (lane 3 completes it):

| Check | In doubt |
|---|---|
| Start check, "TONES" and "FIRST INK" | 711c44a1: 4 of 4 and 2 of 6. Every earlier "4 of 4" of the tones |
| Full round over a light and a dark window (Test-State) | "WRONG 0" of build B's 444 pictures, for texts over a window |
| Four signs with names behind (Test-FourSigns) | build B's figures with names, not those on a bare wallpaper |
| Starts in a row, first patches, same bar | build B's ten starts: right for black patches, silent on a wrong tone |
| First ink of the widgets | 711c44a1: 2 of 2, but measured a second way at 7.9 to 16.5, so they stand |
| Window behind the dock (Test-WindowBehind) | every "turned" of the dock, judged by the bar alone |
| Tone after a Scene change (Test-SceneTones) | measured the clock only, not the other five signs |

**09:37: the next build for the owner's PC is claude/pc-build-1798353373 4f5a632d** (d6b20e9b + 39168800) with one commit that only sets which jobs run. One run, so that the start check, the taskbar jobs and the look round are all done on that very installer.
- **What lane 2 expects at a start over a window** (Hide on Always or In the way): the window's ink in the first picture, for sure after 4 s. By the code only.
- **KD-524, new, NOT JUDGED yet (S3 if Windows shows it, lane 2, before launch):** with Hide on Never the dock reads nothing behind it. Never is the default for a new user. A window in full size keeps clear of the dock then, but a smaller one dragged with its lower part under the bar would stay behind text in the desktop's ink. It was always so; holds neither tonight's build nor the next one. Lane 3 shows it.
- So this morning's fault, the unreadable start, meets those who set Hide to Always or In the way, not a new user with a window in full size.
- **KD-525, new (S4, lane 2, only if a start shows it):** a wrong first picture where the wallpaper wasn't read yet.

**09:40: KD-516's mend read, [#509](https://github.com/ZemichaelX/kaleodock-app/pull/509) at ade10bc7, for the build of the 28th. Open until Windows shows it.** Two causes: the watch left out all of Kaleo's own windows, and Settings counted as a part of the dock. So the dock had the fault too, not only the Island. One question to lane 4: who tells the watch that a slowly opening Settings has become visible.

**09:45: the corrected start check on the stopped small build (52069475045, 161000734650), pictures opened: red in 7 of 7 starts it judged,** and the two returns after a slide read, 14 to 17 to 1. The 8th start was asked too early and is NOT JUDGED, one arrow was a false red; both mended, it runs once more (52070620791) and judges nothing before it has 8 of 8.
- **KD-526, new (S4 for now, lane 2):** one of three equal starts over the dark window drew nearly solid light tiles behind song, network, time and date, the other two thin ones. Probably the filled tiles that go with #499; to be looked for in tonight's build.
- Edit dock opened after 147 ms this time, 208 before (KD-487): at the limit.

**Greens in doubt, with their runs** (completes the table above):

| Check | Runs that were green | What that doesn't say |
|---|---|---|
| Tones at the start | 52067957805 | false. Earlier runs: only the return after a slide is right by the pictures |
| First ink of the dock | 52067957805 | false |
| Window beside or behind, the dock's half | 52067957805, 52069475045, 52063150347 | that the dock's text reads; only the bar was measured |
| First ink of the widgets | 52067957805, 52069475045 | that it reads; that was seen by eye |
| Same bar, starts in a row | 52060969231, 52060971271, 52063824863, 52064151309, 52064642525 | that the text reads; two pictures were compared with each other |
| Patches' colour and place | 52065928278, 52067159200 | nothing about letters, and it doesn't claim to |
| Full round, "WRONG 0" | build B's round | texts over a window |
| Tone after a Scene change | 52061461756 | search, song, arrow, network and date; the clock was measured |

Each is shown red once before it counts: on a6c0bf9f or 711c44a1 where these have the fault, on a picture with the wrong ink where no build has it.

**09:48: the next build for the owner's PC runs** (52070893997, da623eb6; [#508](https://github.com/ZemichaelX/kaleodock-app/pull/508) is lane 2's draft for its two mends).
- **KD-524, lane 2's plan read and agreed, if Windows shows the fault:** on Never the dock listens to the same Windows events as with the other two settings and reads nothing as long as no window reaches the glass. Asked for: at least 8 pixels before it turns, a readable text also where a window lies under only a part of the bar, not one turn of the ink at a normal start, and the cost at rest before and after. For the build of the 28th.

**09:56: the start check may judge.** On the stopped small build it is red in 8 of 8 starts (52070620791, 161004388100, check 369bfc27): six signs each, none in the window's ink, counted by me in the log. Both returns after a slide read, 6 of 6 signs each.
- **KD-511** (S4): over a low dark window the dock stays Light, and its texts read there all the same, 6.6 to 9.3 to 1. The look only.
- **KD-526:** always the third start over the dark window, in both runs, so not chance.
- **KD-525:** not seen in six starts.

**09:58, decided by the core chat: the build of the 28th is the one meant to be sold.** Passed on to all lanes. What goes in is pushed and read by 28 December, 14:00 local.
1. Anything unreadable, or that leaves the owner without a taskbar.
2. What a buyer sees in the first ten minutes: KD-515, 516, 524, the panels. KD-513 is counted here too, my reading.
3. Small ones only if already done and read: KD-518, 519, 522, 523, 526. Otherwise after launch, without asking.
4. After 14:00 only a mend for a red launch cell, its own check red first and then green.
- **KD-524 is a launch item** once Windows shows the fault, because Never is what a new user gets. Its run comes straight after the start check of the owner's next build.
- **28 December, 12:00:** the text-on-background table goes to the core chat with green, red and not judged. Lane 3's numbers by 10:00, lists of PRs by 09:00, the last panels by 10:00.

**09:58: two PRs for the build of the 28th read, no fault found in the code; both open until Windows shows it.**
- **KD-482, [#494](https://github.com/ZemichaelX/kaleodock-app/pull/494) at 3a188ef6:** the widgets lie under minimised windows as well, so nothing has to move when one comes back. Red first is there (6 of 8 rounds, 160966031463); green is 20 of 20.
- **KD-515, [#507](https://github.com/ZemichaelX/kaleodock-app/pull/507) at 0a37be32:** Edit dock and search show icons as they are ready, no longer all after the last one. The last one comes no sooner. Lane 3 films the very first opening, before and after.
- Tonight's test build is built (52065754195); both taskbar jobs run since 09:56.

**09:58: tonight's test build is ready** (52065754195, 24b2d324, installer artifact 17960468940, 19,973,818 bytes, sha256 c12441b17d25b0aa575e4cd29df9dad983db2239d5f41b73786f040c2d031b34). A test build, not for the owner's PC. Running on it: both taskbar jobs and the corrected start check (52071846807).
- KD-513 is being mended by the Lead (the dock before the Island). KD-487 (the first Edit dock takes 0.4 s) goes to lane 5, its cause is known; after launch only if it is not read by the cut-off. KD-490 after launch.

**10:04: lane 2's three heads for the 28th read. None has run on Windows, so all stay open.**
- **KD-524, [#511](https://github.com/ZemichaelX/kaleodock-app/pull/511) at 1e2a1abc:** no fault found in the code. A window counts from 8 px under the dock on, one in full size never, nothing is read as long as none is there. Waits for lane 3's run that shows the fault. To be measured besides: how long, at a start over a window in full size, the text stands over it before Windows moves it away.
- **KD-522, c805ffb9:** gives the same colours as before, by a test against the old way; on lane 2's server 54 to 4.6 ms at 4K. For the 28th.
- **KD-519, [#510](https://github.com/ZemichaelX/kaleodock-app/pull/510) at cb082a68: not yet.** After a right-click or a click on Start while the icons still move, the name could come up over the menu, by the code. Lane 2 tests it.

**10:05: a first build of the 28th's branch already today, about 18:00.** KD-516 and KD-524 change the same three files, so they are run together, not each alone. In it what is read by then: #494, #496 to #498, #500, #501, #507, #509, #511, KD-522, KD-513. Tomorrow's build adds the panels and mends for what is red. Own case for it: Settings dragged under the dock with Hide on Never.

**10:08: the start over a window holds on tonight's test build** (24b2d324, start check 52071846807, job 161008269583, the check that was red on the stopped build). Pictures and two films opened by me.
- **KD-478: 8 of 8 starts, 48 of 48 signs in the right ink, 13.5 to 17 to 1, from the first frame on.** Stopped build: 0 of 48. PASSED on test Windows for this commit; the owner's next build is judged by itself.
- 5 of 5 starts sound for 60 s. 7 of 7 panels within 200 ms, Edit dock 191 (KD-487).
- **KD-526 closed:** equal starts look alike, three dark and three light.
- **Red: KD-511 only** (a low dark window doesn't turn the dock; its texts read there, 13 to 16.6 to 1). NOT JUDGED: the widgets beside that window, and the battery (none in the machine).
- **KD-527, new (S3, lane 2, before launch if small):** in 1 of 6 starts the dock showed letters in place of its app icons for about half a second. Does a real PC do this at its first start? Probably, and maybe longer.

**10:09: KD-524 seen on test Windows (S3, launch item, red).** Run 52072201979, job 161009399685, tonight's installer, Hide on Never, Clear, Auto; pictures opened by me.
- **A window 120 px under the dock: 12 of 12 red,** and the same 5 s later. Dark window on a light wallpaper 1.0 to 1.2 to 1, light window on a dark one 1.6 to 4.3 to 1. Only the texts over the window are lost, the others read.
- **40 px under it:** the window's edge runs through the upper line of the song, the language and the date; these are hard to read. The check called it green, as it took two lines for one text: NOT JUDGED until lane 3 has split them.
- Windows' own taskbar is solid, all of it reads.
- The mend is [#511](https://github.com/ZemichaelX/kaleodock-app/pull/511), read already. It goes into this evening's first build of the 28th. The owner's next build still has the fault.
- **Taskbar job of tonight's build (161008088631): 38 PASS, nothing failed,** both frozen-Explorer cases judged and passed, the one crash event is the test's own. The job next to TranslucentTB still runs.

**10:12: KD-513's mend read (claude/kd513-1798354674, 92458185).** The Island and the widgets wait until the dock is on the screen, 6 s at most. Right by the code; it was the start's 0.4 s in every start, not only with a changing work area. **One point back to the Lead before it lands:** they are now made just while the taskbar goes. If that holds the dock up, both bars show longer and the look over a window comes later. Asked: wait for the taskbar to have gone, and numbers for both builds.

**10:19: tonight's test build (52065754195), jobs read.**
- **Both taskbar jobs green:** 38 PASS and, next to TranslucentTB (161008088675), 40 PASS. Frozen Explorer judged and passed in both.
- **Widgets job red, 5 cases (161012302229):**
  - Two are KD-482 (Win+M), 6 of 8 rounds; #494 isn't in this build.
  - **KD-528, new (S3, lane 2):** after Explorer has started again, Win+D makes the widgets' window always on top, 2 of 2 cases. Build B passed both. Guess: the widgets are put next to a window of that kind. What a user sees of it is not known yet; the pictures look right.
  - One is the check: Windows took nearly 2 s to answer Win+D, and the check looked in the moment before the widgets were there. The picture 0.2 s later is right.
- **KD-513's rework read (93296d71):** the Island and the widgets wait until the taskbar has gone, one after another. Right by the code. Run 52074058478 measures both builds.

**10:20: lane 5's list for the build of the 28th.**
- **KD-449, [#464](https://github.com/ZemichaelX/kaleodock-app/pull/464), as 92470a5b on the next build's head: read, no fault found.** Settings on Auto takes the wallpaper's tone, as its own page says, no longer the one of the window behind it. In a buyer's first minutes, so it goes into this evening's build. Its cases first run on tonight's build, where they have to be red.
- **KD-481, #487 dc1d81eb:** into the same build, with a Songs run.
- **KD-406, memory at rest: go given.** Three times half an hour untouched: no widgets, 21 widgets, 21 widgets with a paused timer, on tonight's installer (52065754195). Over 150 MB is red. The test machine has no graphics card, so the owner's PC has the last word.

**10:20: correction.** I told lane 4 that I had read KD-481's mend (#487 dc1d81eb, as f90280ef) before I had. Read now, no fault found: after a jump of the position Kaleo reads again at 0.3, 1 and 3 s, the same as after a word, and a new test plays the failed case. The changed case in songs.ps1 gives the Island 2.5 s more only where it was seen saying that an app was launched. Without that line it stays red. NOT JUDGED on Windows until the Songs run.

**10:24: two new reds on tonight's build, only with a tone picked against the wallpaper (lane 3's twenty starts, 161011960999; pictures opened by me). The same code is in the next build for the owner's PC.**
- **KD-529 (S3, unreadable, lane 2, build of the 28th):** a letter without a pill, 2.7 to 1 for Dark on Create, limit 4.5. Lane 3 took it for the input language; it is another program's tray icon without a picture. When the tray's tiles show words, the pill ends at the arrow, and the letter's own square is taken off all the same.
- **KD-530 (S3, look, lane 2, build of the 28th):** Start stands on a soft dark square (light grey in Light) as soon as an icon's name touches its slot, beside the crisp round of search. The code darkens it for a text that isn't there. Nothing of it on Auto.
- **KD-531 (S4, after launch):** leaving Night, Do not disturb goes off 3 s and more later; the moon beside the date goes then, and the signs left of it move 13 px.
- **Correction:** the input language hasn't been measured on tonight's build. "48 of 48 signs" was search, song, arrow, network, time and date. Language and battery are NOT JUDGED until lane 3 has them in.
- Twenty starts, Dark on Create: 19 of 19 measured are right, 4.7 to 6 to 1, no light tile, no black patch.

**10:24: KD-487's mend read ([#512](https://github.com/ZemichaelX/kaleodock-app/pull/512) c4e139ae), no fault found.** The first Edit dock after a start no longer waits for React's 300 ms, the same way as the panels of KD-334. In lane 5's page test 326 ms before and 26 ms after. Into this evening's build; on Windows it has to be under 200 ms in ten starts.

**10:26: tonight's test build, full screen and wallpaper read.**
- **Full screen green (161012302267):** nothing failed on the build itself. The FAIL lines in it come from the bench build with the old fault put back on purpose. The second screen stays NOT JUDGED, as known. No UI stall over 250 ms.
- **Wallpaper red, 2 cases, both the check's own (161012302265).** In 2 of the changes the text's colour seemed to come 48 and 63 ms before the picture. The check reads the picture first and the ink after it in the same look, so a picture that comes between the two looks like that. Lane 5 mends the check. What came after the first red in the two cases was NOT JUDGED.
- **KD-483 PASSED on test Windows:** with no wallpapers in the build, a Scene says nothing of one.
- **KD-444, sharpness PASSED on test Windows** at 1920 x 1080: 33.4 with the file, 36.3 with the copy, 21.6 with a copy too small on purpose; pictures opened. The owner's own screen stays open (line 99).

**10:31: KD-524 is real, seen on Windows (lane 3's run 52073670258, job 161014016504, tonight's build; pictures opened by me).**
- **Hide on Never, a window pulled 120 px under the dock: 12 of 12 red**, 1 to 2.4 to 1 for nearly every text, the same after 5 s. With 40 px 8 of 12 are red, always the weekday, 1.2 and 1.5 to 1. Settings under the dock is red too, 2.1 to 3. On Always the same places are right, 24 of 24. So it is a launch item. Mend [#511](https://github.com/ZemichaelX/kaleodock-app/pull/511), now 177bf90d: read, no fault found. Two windows where one ends in the middle of the dock can't be told apart; the dock then takes the denser glass that reads over anything.
- **KD-532, new (S3, first ten minutes, Lead):** on Never the dock and Windows' own taskbar lie on top of each other for 0.25 to 0.4 s at every start, 6 of 6 films. Up to about 105 ms was accepted before. NOT JUDGED on a real PC, line 118.
- **KD-533, new (S3, just under the limit, lane 2, build of the 28th):** Light picked against the wallpaper: network, day and date have 4.2 to 4.4 to 1 on Stream and Night, limit 4.5 (run 52074269286, job 161015918834, 48 cells). Two more reds in that run are the check's own: search on Chill in Dark and the arrow on Code in Light are plain to see in the pictures.
- **Look, no fault number:** where a window ends in the middle of the dock, the soft patches show as single puffs, one per sign. Everything reads. With KD-524's mend this shows on Never too.

**10:31: the widgets' panels ([#506](https://github.com/ZemichaelX/kaleodock-app/pull/506) fd939203), drawings and code.** All six sheets opened, 110 widgets in S, M and L, light and dark: crisp, one per block of text, even air, nothing cut or crowded, on Auto nothing changes. Lowest text 4.6 to 1 at 100 percent, 4.7 at 125 (lane 4's numbers). Left as they are: the edge of the round play button, one part of Disk space's bar, Claude Code's orange. Widgets full of text are nearly one panel. It goes into this evening's build and counts only once Windows has shown it.

**10:31: read, no fault found, into this evening's build:** KD-529 433ebb35 (the tray letter keeps its square), KD-519 1df8b9a0 (no name comes back over a menu; my "not yet" is taken back), KD-514's test switch 77ff1960, and lane 5's mend of the wallpaper check, [#514](https://github.com/ZemichaelX/kaleodock-app/pull/514) 212b66b7.

**10:31: the very first start of an install, tonight's build (lane 3's run 52075105815, job 161018604484, pictures opened by me).**
- **KD-515, now S3 and proven:** the first Edit dock shows letters in place of 26 of 28 app icons, after 0.3 s and still after 2 s. Settled, all icons are right. At the next start: letters at 0.3 s, all icons at 1 s. The check itself counted one letter only and has to be mended before it may pass [#507](https://github.com/ZemichaelX/kaleodock-app/pull/507).
- **KD-525, seen for the first time, now S3 and a launch item (lane 2):** once the taskbar has gone, time, date, search and network stand in dark ink on the dark wallpaper for 0.3 to 0.6 s. The first read of the wallpaper took 3.45 s. The next start is right. Seen once, with film and log.
- **KD-532:** both bars at once for about 0.85 s at the very first start.
- Does a real PC do this too? Probably: the reads are cold on every new install.

**10:32: read, no fault found, into this evening's build:** lane-2/paper-counts ce39f7cf with KD-522, KD-523 (a short dock is read again once its icons are small again) and KD-518 (the icons' places are asked for again once the taskbar has gone). It conflicts with KD-524's mend in two files; lane 2 makes one merge of the two. KD-527: while an app's icon is late its place will stay empty for up to 1 s, and only then a letter comes; own change, not here yet.

**10:33: KD-516, [#509](https://github.com/ZemichaelX/kaleodock-app/pull/509) now f653b865: read, no fault found, into this evening's build.** My question about a slowly opening Settings had found a real gap: the dock and the Island could keep the old look if Settings drew late and Windows kept the focus elsewhere. Now they are told the moment Settings shows. The checks pick the tone by hand, so they hold with KD-449 too. NOT JUDGED on Windows.

**10:35: the dock on every Scene's own wallpaper, tonight's build (lane 3's run 52074269286; numbers lane 3's, the Never pictures in Light and Dark and five of the Always ones opened by me).** Never and Always, Auto, Light and Dark, Desktop and seven Scenes, 48 cells. Signs: search, song, artist, arrow, network, time, day, date.
- **Auto and a tone that fits the wallpaper: 34 of 34 green,** lowest 5.7 to 1.
- **A tone picked against the wallpaper: 8 of 14 green.** Four are red by a little, KD-533. Two are NOT JUDGED, as the check found no ink where the picture shows it plainly.
- **KD-529 is wider:** the tray letter is under 4.5 in 10 of the 14, 3.2 at the lowest. **KD-530:** 7 of 7 on Always, none on Never or Auto.
- **Which measure counts, decided:** the letters as drawn on the screen, soft edges too. The pure ink colour would give 5.2 to 5.7 and turn KD-533 green, but the launch rule says measured from the screen, and the widgets' panels are built to the same measure.
- Language and battery NOT JUDGED.

**10:41: the next PC build, run 52070893997 (da623eb6): both taskbar jobs green, the start check not passed yet.** Taskbar 161017903237 and, beside TranslucentTB, 161017903287. Start check 161018145226, pictures and films opened by me:
- 5 of 5 starts sound for 60 seconds, 7 of 7 panels within 200 ms (Edit dock 192).
- **Starts over a light or a dark window: 7 of 8 judged, all 7 right,** six signs each, lowest 13.6 to 1. The same check was red 8 of 8 on the stopped build.
- **One start NOT JUDGED:** "the dock has no clock", no picture kept. Either the dock came without its clock or Windows' tree of names was late. Lane 3 mends the line and runs the starts again on this installer. No pass before that.
- KD-511 red as known, look only; the texts read there, 7.8 at the lowest.
- In one of three starts over a light window the dock was dark and grey for about 50 to 100 ms before the taskbar went (KD-525's family).

**10:41: In the way on tonight's test build (161012302329): 873 passed, 31 failed, 23 NOT JUDGED.** Pictures of every kind of red opened.
- **KD-517 PASSED on test Windows:** the next icon's name shows, 12 of 12, 443 to 470 ms.
- **KD-484, the dock on flat wallpapers with a tone picked against them:** S, M, L, 125 % and a wide screen, both tones, all signs over their limits. Lowest: arrow 4.87, language 4.91, weekday 5.1, clock 5.14, date 5.15, search 5.25, network 5.32. The sound sign NOT JUDGED, these machines have none.
- **On a wide screen the dock's right end is a tile each, on a narrow one it is one pill.** The core chat's word was one pill. On a wide screen the network and the bell have tiles of their own on Auto too. Shown to the core chat.
- **KD-534, new (S4, lane 2):** a window over half of the dock and an icon's picture behind the clock beside it: a light grey cloud behind "AM". It reads, 6.6 to 1.
- **KD-535, new (S4, lane 2, after launch):** in Light a white page behind the clock gets a 60 percent patch, by the rule it may need none.
- 9 reds are a name's second line under the clock, at the bar's lower edge: no fault, decided by me. The others are the check's own or KD-509, asked of lane 2.

**10:41: KD-528, [#494](https://github.com/ZemichaelX/kaleodock-app/pull/494) now 2f255c1a: read, no fault found, into this evening's build.** After Win+D the widgets are taken out of the group that is always on top. That Windows puts them there is lane 2's reading. NOT JUDGED on Windows.

**10:43: the 48 cells on the Scenes' wallpapers, last count (lane 3, same pictures, the ink now found where it is weak): 44 green, 4 red.** Search on Chill in Dark 5.3, the arrow on Code in Light 6.5, both right.
- **KD-533** (Light on Stream and Night, Never and Always) is the input language too, 3.7 to 4.1.
- **KD-529** is worse than written at 10:35: the tray letter is under 4.5 in 12 of the 14 cells with a tone against the wallpaper, 2.3 to 3.8. On Auto it reads, 7.6 and more.
- Language and letter are cut out of the pictures by hand, no run has judged them.
- The measure got easier to satisfy, so it has to be red again on the stopped build's pictures and on KD-524's before it may pass anything.

**10:45: the widgets on the next PC build (161022103471): 3 of 13 cases red, all KD-482,** a widget flashes over a window for a moment as windows come back (Win+M 1 of 2 and 1 of 8 rounds, the dock's Show desktop 1 of 2). On the test build it was 6 of 8 rounds. Known, mend in this evening's build. KD-528 was not seen in this run. Win+comma NOT JUDGED, known.

**10:45: lane 2's picked-tone branch (3700e9ef) read.** KD-530, Start's smudge: right by the code. KD-533: right in kind but too little, the input language would still have about 4.1. Sent back.

**10:45: this evening's branch, lane-4/build-28 at ded69b61, looked at.** The merges are the ones I read, except #494 and #511, which have newer heads; the panels (#506), #510, #513, #514 and the test switch are still missing. Asked of lane 4, also a check of the dock and the Island over Settings on Auto, which nothing measures yet.

**10:46: KD-532, both bars at once at the start: cause found by the Lead, mend fb0a2b9d read line by line, no fault found. NOT JUDGED on Windows, run 52076876834.** Windows' taskbar was asked to go only after its auto-hide had been set, so it waited behind Explorer's own work on that. Now it is asked first, and once more after.
- **Every way out:** the journal and the sign-in net are still written before the first change, and the restore is untouched.
- **New by this order:** where Windows refuses auto-hide, the taskbar is away for about a second before it is given back; before, it never went. The dock is there meanwhile. A test of its own is asked for.
- **It goes in only with:** both taskbar jobs green with the frozen Explorer judged, both bars for at most 105 ms in 6 of 6 starts, no picture without any bar, no taskbar coming back for a moment, and windows in full size as before. Otherwise after launch.

**10:47: KD-536, new (S3, lane 2, before launch): coloured patches over black and white.** Found first by lane 3 on the next PC build, run 52076147811, pictures opened by me: over fine black and white stripes the soft patches turn pink behind Pause, yellow behind the weather, lilac behind the song's title, in Dark blue and olive. 9 of 9 stripe pictures, Auto, Light and Dark. The texts read.
- **Cause, from the code:** the patch chooses red, green and blue each for itself. Where what lies behind is about half and half, it mixes a colour that isn't there. New since KD-520's mend, before it was grey.
- **A real PC does this too,** by the code: striped tables, or a place half white and half coloured.
- Over plain light and dark pages the patches are right, 0 to 3 of 255 off the bar, search moved by Start reads.

**10:47: the first start after an install, tonight's test build (52076627268): red in all three, as it has to be.** Both bars 199 ms (KD-532; 916 ms in the run before), six signs unreadable for about 0.15 s (KD-525), letters for icons in 26 of 28 tiles at 0.3 and 1 s, none at 2 s (KD-515). So these checks count now.

**10:48: extra starts on the next PC build (52076150046, job 161021907934): the check broke, NOT JUDGED, 25 of 25.** It couldn't open its own bitmap. The pictures were taken, looked at by me:
- **KD-514 not seen:** 10 of 10 starts of Create in Dark have the right colours, first picture and settled one alike. By eye and a rough count, so it stays open until the check has judged it.
- The last pictures of 15 starts and Scene changes (Light, Dark, Auto; Create, Night, Desktop) are right by eye, apart from KD-530 and KD-529, known.

**10:49: KD-532 has the test I asked for, f8c467cf, read, tests only:** where Windows refuses auto-hide after the taskbar went, the taskbar is shown again and auto-hide stays as it was. In the unit test; on Windows NOT JUDGED.

**10:57: KD-537, new (S3, lane 4, a launch cell): the Time widget's blue date on Auto.** On the default Desktop wallpaper "Sun Dec 27" reads at 4.3 to 1 as drawn, limit 4.5 (5.2 by its own colour). 4 of 4 pictures, Auto and Light, run 52076865051, job 161024188864, next PC build.
- Same run, a tone picked against the wallpaper: widget texts 4.2 to 4.4 behind the soft patches. The panels of the 28th replace those (KD-484); they are judged as drawn too.
- KD-529, 530 and 533 again as known. The dock on Auto: nothing red.
- "Music, Kaleo song 7" at 3.8 is the measure's own by my look: a spoken name, not a drawn text.

**10:57: next PC build, two more jobs.** Full screen (161022103416): green. Wallpaper (161022103393): one red, the ink one film frame (48 ms) before the picture, Chill Light, the check's own step as on tonight's test build; all other cases green.

**10:57: tonight's test build, Island pointer (161012302204): three reds.**
- Over Settings: KD-516, known.
- A double-click at the very top of the screen, 40 ms after the pointer came, didn't reach the window; and the Island went 179 ms after the pointer left where 300 are due. Both green on aae92bc8 and build B. Seen once each, so no number; the same job on the PC build decides. The script prints no app lines there, asked of lane 4.

**10:57: read, all counts only once Windows shows it:** #515 3593fcaa (KD-527) and #513 06298c80 (KD-529), no fault. The language's second line gets the date's weight, decided by me (KD-533).

**10:58: KD-449's red run on tonight's test build (52076285162, job 161022346118), log read, 30 pictures of Settings opened: red as it has to be.** 40 cases passed, 5 failed, 0 NOT JUDGED. All five are the fault itself: on Auto, Settings goes by the window behind it and not by the wallpaper, and doesn't turn when the Scene changes. So the check counts; KD-449 is right once the same cases are green in the evening build.
- **#514 counts too:** in 28 changes the ink came 50 to 127 ms after the picture at most, never before it, and the early ink put there on purpose was seen. So the wallpaper job's red on the PC build and on tonight's test build was the check's own.
- KD-483 and KD-444's sharpness green once more.

**11:03: lane 2's one merge, [#517](https://github.com/ZemichaelX/kaleodock-app/pull/517) e3db9c60, read, no fault, into this evening's build.** It carries KD-524, 522, 523, 518 and the mend of KD-536: a colour is counted whole now, so a patch takes one that is really there. Not on Windows yet. To look at first: over stripes the darker half wins a tie, so in Light a patch could come out dark.
- **"In the way" on tonight's test build, four of the open questions answered by lane 2:** three are the check's own (small dock, the clock had moved twice), mended in 40aecfbf, read. **"comes-*-flat" is NOT explained:** the glass is thicker for a moment as a window comes. The next run prints the times.
- **After launch:** KD-534 (grey cloud behind AM) and KD-535 (patch over a white icon in Light that isn't needed).

**11:04: KD-525's mend, [#518](https://github.com/ZemichaelX/kaleodock-app/pull/518) c7be6d3d, read, no fault; not on Windows yet.** Until the wallpaper is read for the first time, the dock has a glass its texts read on over anything, then its own.
- **What it could make worse:** with Light or Dark picked by hand it does this at every start. A film of ordinary starts decides: the thicker bar may be seen for 150 ms at most, else it stays for Auto only.
- It has to be joined with #517, both change the same file; asked of lane 2.

**11:05: KD-538, new (S3, the Lead): Windows' own label "Start" stays on the dock.** White, over an app's icon. Next PC build, run 52076865051, job 161024188864: all 48 pictures on Hide on Never, through three starts and quits; gone on Always. Found by lane 3, opened by me; I had looked at the same run and missed it. Not in about 850 pictures of 13 other runs.
- **Does a real PC do this too?** Not known. A guess: it comes when the pointer rests on Windows' Start while Kaleo starts, as it does for somebody who starts Kaleo from the Start menu. Lane 3 tries that first.

**11:05: three more runs by lane 3, logs read by me.**
- **KD-514 judged on the PC build: 20 of 20 starts have the right colours** (52077266585, 52077268927). With the ten I looked at, none in 30. What is red there is KD-529 and KD-530.
- **KD-524 with two windows, one edge in the middle of the dock, tonight's test build (52077271063): red on Never in all 8, as it has to be** (1 to 3.6), green on Always in 8 of 8.
- A second number is measured now: what lies behind a text may stand out 1.3 to 1 at most, else it can be lost among a page's words. Not yet red in a run, so it doesn't count yet.
- Known from the eye only: battery, bell, panels, side docks, half and half, Edit dock, Island hovered and open. The runs go on.

**11:05: KD-538, the Lead's reading:** Explorer closes that label on the taskbar's next pointer message, and once the taskbar is hidden none comes. This fits the guess with the pointer on Start; not shown yet. The plan, agreed: close that one label as the taskbar goes, nothing else of Windows, only after lane 3's red case and KD-532's run, and with both taskbar jobs green.

**11:15: KD-513 goes after launch, my decision.** The dock-first job (52074058478, job 161032863610) is red by its own rule: the dock comes 100 ms sooner (906 to 805 ms, middle of six), the Island's window 359 ms later (672 to 1031), 90 ms of it unexplained. The old build has the fault in 6 of 6, the mend in 0 of 6. KD-532 already changes the same start, so not both on the last day. What stays: seen once, the dock came after 2.1 s when Windows changed the work area right at the start. Asked of the Lead whether KD-532 makes that more frequent.

**11:15: next PC build, "In the way" (161022103405): 872 passed, 32 failed, 23 NOT JUDGED.** The same 31 reds as on tonight's test build (161012302329), line by line, all known: KD-509, 534, 535, nine names at the lower edge (no fault), the check's own, and "comes-*-flat", still unexplained. One more: in Light, size L, a name behind the clock "is not covered". The picture shows it covered, 1.11 to 1, the clock 5.18: the check's own, read too early. KD-484's signs on flat wallpapers all over their limits again.

**11:16: KD-532 and KD-513, the Lead's answer from the code:** no more stalls by it. All that KD-532 changes comes after the dock's first show, and the work area isn't changed earlier than now. Fits the diff I read. Its run gives "dock visible" and "Island made" for each start; until then by reading only.

**11:19: two more heads by lane 2 read, no fault found, nothing on Windows yet.**
- **KD-533, [#516](https://github.com/ZemichaelX/kaleodock-app/pull/516) 7e4527d1:** in a picked Light the tiles get a little denser and the language's second line is as heavy as the date. Into this evening's build.
- **KD-515, icons asked for ahead, [#520](https://github.com/ZemichaelX/kaleodock-app/pull/520) 3d64ee93: NOT in this evening's build.** It costs every start something: the app list is read after 6 s and stays in memory. It gets a run of its own only if the first Edit dock still shows letters for more than half a second with #507; else after launch.

**11:23: next PC build, Island pointer (161022103367), its last job: log read, 37 pictures opened.** 288 of 288 beside the Island; "steps aside" 38 of 38; its look 28 passed, 1 red (over Settings, KD-516), 3 NOT JUDGED.
- The two reds of tonight's test build (double-click at the very top, the Island going too soon) are right here. So each was wrong in 1 of 4 runs; watched, no number.
- **The gap between two capsules at 100 % NOT JUDGED:** the calendar server gave no answer (503). 125, 150 and 175 % 33 of 33.
- The picture under a clear overlay shows two texts through each other in 3 of 3 runs. Looked into: the check takes it at 2.5 s, just when the "Launched" note fades into the timer. No fault, the check waits longer from now on.
- **All jobs of run 52070893997 are in.** Red by the app: widgets (KD-482), start check (KD-511, one start not judged), over Settings (KD-516). Still missing for a pass: a second start check, the film with the moving pointer, the look round.

**11:23: this evening's branch.** Lane 2's joined head a4f385cb holds the eight heads I read and nothing else. lane-4/build-28 at 240d6220: six merges, clean. **The Island's panel, #506 937548b3, read, no fault:** closed, one panel as round as the pill where Light or Dark is picked against the wallpaper, on Auto nothing. Nothing of it on Windows yet.

**11:26: the panels' texts on the next PC build (52077551923, job 161026342194), 165 pictures with panels opened.** Search, app menu, previews, Edit dock, Control Center, clock, hidden icons, language, bell, Island hovered and open; Auto, Light, Dark; three wallpapers, a light and a dark window. The job says 39 WRONG; most are spoken names that nobody sees (cover, thumbnail, icon). Left after opening them:
- **KD-539 (S3, launch cell, lane 4):** small words in the dock's panels just under 4.5 as drawn. "Language settings" 3.8 to 4.0 in Light, on Auto over a light wallpaper too; "Recent" 4.0 and 4.1 in Dark over light; the bell's "Do not disturb" 4.3 in Light over a dark window; preview titles in Dark over light about 4.2 to 4.4, my own measure. Same cause as KD-533.
- **KD-448, now red on Windows:** the dock Dark, seven of nine panels Light. In the first ten minutes of every buyer, so [#471](https://github.com/ZemichaelX/kaleodock-app/pull/471) goes second in the order for the 28th.
- **KD-540 (S4, lane 2):** Edit dock's switched-off Undo 1.9 to 2.9, agreed is 3. 15 of 15. In only if done and read in time.
- Everything else measured reads: lowest 4.5. **Not judged:** the two app names in search (2.6 to 4.4, the number mixes in the app's icon; they look right in the pictures), Auto over a bare wallpaper (Notepad was open behind), panels with blur (no graphics card here), a filled bell, battery.
- The check let small words on buttons pass at 3; lane 3 is asked to mend that for tonight.

**11:33: this evening's branches joined.** lane-2/evening-in-28 377c7fc9 is lane 4's 240d6220 plus lane 2's a4f385cb, full check green, only one name list by hand, no name lost. Still to come on top: the Island's panel (937548b3), KD-537, KD-539, KD-532 on my word.

**11:33: KD-532's build (52077023442), first taskbar job (161036662753) green, 38 of 38, log read:** quit, crash, panic, kill, both processes killed, Explorer restarted and Explorer frozen (at the end, at Quit and at uninstall) all judged. The job beside TranslucentTB still runs. Conditions 2 to 4 (both bars at once, the film, the window's end) come from lane 3.

**11:33: what the patches cost, tonight's test build (161025817612, red).**
- Dock over a window: right. 0.046 % CPU untouched over ten minutes, 0.267 % while typing.
- **KD-541, NOT JUDGED, lane 4: nine widgets with a song playing, 1.42 % in Light and 1.33 % on Auto, limit 1.** The patches make 0.09 % of it. But the check wrote half numbers for the widgets' places, so the app piled all nine up in three heaps; nobody's desk looks like that. And this machine draws without a graphics card. Again tonight with the widgets side by side, and once without the song. The app at rest is another matter: 0.10 to 0.17 % in the runs before.

**11:35: KD-532, condition 1 met.** The job beside TranslucentTB (161036662870) is green too, 40 of 40, log read: Explorer frozen, hung and restarted all judged, TranslucentTB really ran, one crash event and it is the test's own. Conditions 2 to 4 wait for lane 3's start check on artifact 17964780244.

**11:37: the crisp panels' strength, [#506](https://github.com/ZemichaelX/kaleodock-app/pull/506) 3830225f, read, no fault, goes in tonight.** Lane 4's 4.6 was the letters' pure colour; as Windows draws them it was 3.97 in Light. Now 4.70 at least by its own figures, at 100 and 125 %, 1,989 texts each. The panel is a little fuller for it, only in a tone picked by hand. Not on Windows yet.
- **Still by the pure colour, passed to lane 4 with KD-537 and KD-539:** words that just reach 4.5 by their colour get no help at all, and a Light line between 5.2 and 5.5 gets no panel. Both come out at 3.7 to 4.5 on the screen.

**11:39: KD-540, [#521](https://github.com/ZemichaelX/kaleodock-app/pull/521) at 35926173, read, no fault:** Edit dock's Undo while switched off has 85 % of its ink, not 55; 3.1 to 1 in the worst case by Windows' own readings. Goes in tonight if lane 4's last checks haven't begun. Not on Windows yet.

**11:41: lane 3's five runs on the next PC build read, 60 more pictures opened** (52081514913 widgets in S, M, L; 52081527552 half light, half dark wallpaper and the other glasses; 52080011416 panels again; 52078843209 side docks; 52080702688 on tonight's test build).
- **KD-542 (S3, before launch, lane 3): a minimised window comes up by itself when a widget's size is picked**, 8 of 8. The menu gives the keyboard back to the window that had it last, also a minimised one. Mend [#519](https://github.com/ZemichaelX/kaleodock-app/pull/519) 93d507ee read, no fault, for tonight. Line 119.
- **KD-543 (S3, lane 4): the Island's moving bars, 1.1 to 1.4 to 1 with a tone picked against the wallpaper,** limit 3. The Island's crisp panel should end it; Windows decides tonight.
- **KD-544 (S3, lane 4): widgets on Auto, words on switched-off buttons 1.9 to 2.4** (limit 3), a few small words 4.2 to 4.4 (limit 4.5).
- **KD-545 (S4, lane 2), seen by me: the ring of the dock's timer tile is gone on Auto over a dark wallpaper,** only a speck beside 25:00.
- **Side and top docks: 21 of 21 green, lowest 7.9.** Solid green in every tone; Prism and Frost green on Auto.
- **Half light, half dark on Auto:** the Island's texts green; the dock's end 4.1 to 4.3 and the tray letter 2.4 (KD-533, KD-529, both mended for tonight); widgets 4.3 to 4.4, lane 4.
- Not judged: the widgets, dock and Island over windows in Prism, Frost and Solid; tooltips, toasts, Settings, license window, setup.

**11:41: this evening's branch, lane-4/build-28 at 7b6a4358, checked:** lane 2's tested merge plus the Island's panel, nothing else. Still to come: 3830225f, #519 (KD-542), #521 (KD-540); KD-532 on my word.

**11:50: two more mends read, no fault, for tonight, not on Windows yet.**
- **KD-539, [#523](https://github.com/ZemichaelX/kaleodock-app/pull/523) ba3b0d89 (lane 2):** a panel, menu or preview gets as much glass as its letters need as they are drawn, never another tone. Mostly 1 to 10 points more, only where it was near the limit.
- **KD-545, [#522](https://github.com/ZemichaelX/kaleodock-app/pull/522) 94d49212 (lane 2):** the ring of the dock's timer tile is drawn from the ink where the texts have help.
- lane-4/build-28 at 3b3c65b2 checked: 3830225f, #519 and #521 are in, nothing else. Lane 2 tests both mends on top.

**11:57: head for the first build of the 28th, 4820fd8cf1b61f047b160358a56566e55271f91b, checked:** 3b3c65b2 plus #522 and #523, only tone.rs by hand and right, lane 2's full check green. I asked the App Builder to start its Windows build now and not at 18:00. A test build, offered to nobody. KD-532, KD-537, KD-544 and KD-448 go in the next one.

**12:00:** its Windows build is running, run [52084858922](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52084858922), 8f734e87 = 4820fd8c + ci.yml only. Installer in about 50 minutes, then the taskbar jobs and the desktop checks.

**12:03: the other glasses over windows, toast, tooltip, Settings and license window on the next PC build read** (run [52083625423](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52083625423), 24 of 132 pictures opened).
- **KD-524 is there in Prism as well, on Auto too:** over a window that ends in the dock search, arrow and date have 1.0, the rest 1.0 to 3.5. Frost and Solid read in all 12 cells. The mend is in run 52084858922, which has to show it in Clear and Prism.
- **KD-546 (S3, new, lane 2): words on switched-off buttons can't be read, anywhere in the app.** License window's "Activate" 1.8 to 2.7 in 12 of 12, widgets' Reset, Lap, Copy result, Empty bin 1.9 to 2.4; limit 3. One cause, the whole button at 40 percent. One shared look for all. KD-544 keeps the small words only.
- **KD-543:** the Island's bars red in 9 of 36 cells, 1.4 to 1.5, by the round's own check too.
- Right on test Windows: toast 12 of 12, Settings' first page 12 of 12, tooltip 12 of 12 (by hand), the Island over windows in every glass.
- Not judged: Settings' other pages and Alt+Tab (running, 52085189398), setup.

**12:05:** one red expected in the Checks job of 52084858922: "island data-help looks alike on and off" in high contrast. The check's, not the app's: how much glass a surface has is no state one has to see, data-guarded is let off there for the same reason. Lane 4 mends the script. The Windows jobs don't wait for it. lane-4/build-28 is 4820fd8c now.

**12:18: Checks job of 52084858922 red, read (161049922430).** Rust and page tests green. 17 faults:
- **KD-547 (S4, new, lane 4), 16 of them:** uneven air on three widgets' crisp panels, at every scale: To-dos S 7.2 px above, 4.7 below; Breathing M 6.6 and 9.0; Word of the day S 7.5 and 9.6. The same 16 stood in 3830225f's own run (161041961499). I had given my word for that head without reading its run. From now on no head without its Checks job.
- One is the high contrast one known since 12:05, the check's.
The Windows jobs go on.

**12:30: KD-546's mend, [#524](https://github.com/ZemichaelX/kaleodock-app/pull/524) 06b3fba1 (lane 2), read and drawn from its built sheets, STILL FAILING in one place.** License window, widgets, Island and shelf: a quiet ground, words that read, clearly off beside a working button. Settings' accent button ("Keep" while busy) keeps its faded accent, 2.65 as drawn in Light: its own rule weighs the same and loads later. Back to lane 2. Its Checks job is still running.
- KD-524: the test of a window that ends in the dock now runs in Prism too, all tones, four edges; right by reading, Windows decides on 52084858922.

**12:35: all ten Settings pages and Kaleo's Alt+Tab on the next PC build read** (run [52086863539](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52086863539), 60 of 60 cells, 21 of 228 pictures opened).
- **KD-548 (S4, red launch cell, new, lane 2): words on the accent in Light come out at 4.3 to 4.4** (limit 4.5): the picked word of a row in Settings, "Free trial", Alt+Tab's picked title, Alarm's days, the calculator's "=". Only the Desktop Scene was measured; worked out, Game, Create, Night and Stream are worse. Lane 3 measures all eight.
- Everything else on the ten pages, Alt+Tab's other titles and the tooltips is green.
- Settings' Wallpapers page shows grey squares in 8 of 8. The check's: it starts the test copy of the app, which has no pictures beside it. The page with its 74 small pictures (they are in the installer) is **NOT JUDGED** on Windows; lane 3 takes it from the installed app.

**12:38: KD-546's mend again, [#524](https://github.com/ZemichaelX/kaleodock-app/pull/524) 62adb77b, read and drawn from its built sheets, no fault:** Settings' accent button goes quiet too, in both tones; the rest as before. A test now weighs every rule for these buttons as a browser does, red before. For the next build once its own Checks job shows no red but the known 17; right once Windows shows it.
- KD-547: To-dos' eight lines come from the test machine's font for Arabic words. The other eight aren't explained yet.

**12:38: the installer of the first build of the 28th is there.** Run [52084858922](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52084858922), commit 8f734e87 (= 4820fd8c + ci.yml), artifact 17967413161, 19,990,093 bytes, sha256 02f8850d80e4c6c85e1ec5f8c5c90b4be84ff77fa9357773fb2ad66570935394, compared with GitHub. **No pass, not offered.** Both taskbar jobs are running (161063783587, 161063783643). Asked of lane 3 first: the look round's pictures and the start check.

**12:41: KD-532 stays out of the build of the 28th, after launch.** Lane 3's start check on both orders (runs [52088720938](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52088720938) new, [52088724147](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52088724147) old), films opened.
- Both bars at once over a full-size window: 256 to 453 ms new, 352 to 604 ms old, limit 105. First start 202 and 201.
- New fault in 6 of 6: as Windows' bar goes, the window grows down behind the dock for 50 to 150 ms, and the time reads 1.3 to 1. Old order: 0 of 6.
- The log's "Windows' bar back" for 50 and 131 ms is that window, not the bar.
- **KD-538 seen red first:** with the pointer on Windows' Start at the start, Windows' "Start" label stays over the dock for 30 s and more, until the pointer moves; 3 of 4 judged starts, both builds. Its mend may still come by the cut-off.
- KD-548: lane 2 darkens two accents in Light, tile and mark, so dots, bars and rings go along; agreed, not read yet.

**12:42: the first build of the 28th, very first start and Edit dock** (run [52089373392](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52089373392), 8f734e87, 14 pictures opened).
- **Right on test Windows:** every dock text reads from the moment Windows' bar is gone, 2 of 2 starts (KD-530, KD-533); before, five of them had 1 to 1 for 0.2 to 0.6 s.
- **KD-515 better, not done:** letters in place of icons 20 of 28 after 0.3 s, 17 after 1 s, none after 2 s (before: 26 after 2 s). Second opening: none. So [#520](https://github.com/ZemichaelX/kaleodock-app/pull/520) 3d64ee93 goes in the next build; code read, no fault, not run on Windows yet.
- Both bars 150 ms and 99 ms at the first two starts (KD-532, after launch). The check's "one letter" at 400 ms isn't in the film; asked.

**12:43: KD-542 on the first build of the 28th** (run [52089311370](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52089311370)): a minimised window stays minimised in all 7 ways to close a panel or menu, right on test Windows. The case it was found in, picking a widget's size, is in the run still going. Whether a letter typed afterwards lands in the right window is **NOT JUDGED** (Notepad didn't answer the check, 3 of 3); lane 3 takes a window of its own.

**12:43: KD-538 after launch as well.** It needs the pointer to rest on Windows' Start while Kaleo starts, didn't come with the Start menu open (0 of 1), and ends when the pointer moves. Its mend would hide a window of Explorer's and needs proofs of its own. The App Builder gave the same word on KD-532.

**12:55: the first build of the 28th (8f734e87), taskbar, start check and texts read.** No pass: KD-549 and red launch cells.
- **Taskbar: 78 of 78** (161063783587: 38, 161063783643 beside TranslucentTB: 40), Explorer frozen judged in both, no stall.
- **Start check** ([52089295975](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52089295975)): 5 of 5 starts sound for 60 s, 7 of 7 panels within 200 ms (Edit dock 167). Every text judged over a window reads, 11.4 at its worst. KD-511 red as known.
- **KD-549, new (S3, lane 2):** Hide on Always, start over a dark window: Dark, then Light for 600 ms, then Dark; 1 of 4 judged starts. The dock reads Windows' own light taskbar as what lies behind it. Not on 24b2d324 or da623eb6. Two dark starts NOT JUDGED.
- **KD-550, new (S3, lane 2):** the app icons' places stay empty 0.65 s and more while the clock is there, 2 of 4 judged starts; on da623eb6 0 of 5.
- **Widgets' crisp panels** ([52089326997](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52089326997)): look right in S, M and L, both tones; sizes change in one step. Texts under the limit: Dark 110 of 539, nearly all 4.2 to 4.4; Light 34 of 540; Auto 14 of 540 (switched-off buttons, accent words, "Plenty free"). Dark needs a little more, lane 4.
- **Panels and menus** ([52089342478](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52089342478)): all texts read but "Language settings" in Light and one preview name, 4.3 to 4.4. KD-448 red as known, its mend isn't in. Control Center NOT JUDGED (the check found no text).
- **Half and half, other glasses** ([52089357506](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52089357506)): Frost with a picked tone 3.8 to 4.2 in widgets, tray letter 4.4; Island's bars 1.4 in one case on Auto.
- **KD-543 and KD-545 right on test Windows.** The ring's empty track counts with 1.3, as 25:00 stands in it.
- Misread by the check: sticky's "Write a note", the analog clock's 9:41.

**12:56: KD-448 counted on 8f734e87:** on Auto 17 of 40 panels have another tone than the dock, 16 of them with Hide on Never over a full-size window, one is Search in Light on Night. All red by the rule of 26 December (the dock's tone, more glass if needed). The mend, #471, is asked for tonight's head. Lane 3 read the other four runs too and came to the same faults.

**12:56: KD-482 PASSED on test Windows for 8f734e87** (job 161068410147, log read): 14 of 15 widget cases, among them Win+M twenty-two times, no widget over a window as they come back; the same job was red on every earlier build. Win+comma NOT JUDGED as known. No stall.

**12:58: KD-548's mend, [#525](https://github.com/ZemichaelX/kaleodock-app/pull/525) c837237d (on #524), read, its before and after picture opened, no fault found.** Accents behind words in Light aim at 6.0, in all eight Scenes; Game stays red, Create pink. A drawing, not Windows. For tonight's build with #520, KD-549 and lane 4's head; the build starts at 18:00 with what is read by then.

**13:04: full screen on 8f734e87 green** (161068410123, log read): 15 of 15 and 4 of 4, every fault put back was caught, no stall; the second screen NOT JUDGED as known. **#524's own Checks (161063867553):** only the 17 known lines are red, all Rust and page tests green. KD-538 is a draft, #526, for after launch.

**13:08: lane 4's [#527](https://github.com/ZemichaelX/kaleodock-app/pull/527) 3083b4c1 (KD-537, KD-544, picked tones as Windows draws them) read, sent back.** Two things: its 17 new inks stand only in the generated tokens.css, and the generator takes them out again (tried on that head); and Dark's panels get 5.18 worked out, no more than 8f734e87 had, where Windows showed 110 of 539 texts under 4.5. Of the lowest 236 readings in Dark the screen leaves 0.85 in the middle and 0.81 at a tenth. Asked for: 5.5 to 5.6 in Dark, 5.8 in Light, for a picked tone only. The rest is right as read.

**13:13: second start check, texts over windows and accents read on 8f734e87** ([52091177128](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52091177128), [52091158734](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52091158734), [52091194963](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52091194963)), films opened.
- 5 of 5 starts sound again. **KD-551, new (S3, cause unknown):** Notifications didn't open on its press in 6 s, 1 of 4 start checks, right after Search was closed; the other six within 198 ms. Lane 3 repeats it with a log.
- **KD-525 STILL FAILING:** for 200 to 350 ms the dock stands unreadable in the wrong tone at a start over a window, 3 of 10 starts (limit 150). The first look sent is the wallpaper's, though what lies behind was read already. Lane 2, with KD-549 (1 of 10).
- **KD-550:** icons 0.65 to 1.0 s after the dock's own time in 5 of 10 starts, some with letters at the end.
- **KD-524 right on test Windows:** the dock over a full-size window reads in all four glasses, 24 of 24 looks, but for the tray letter in Dark over a light window, 4.4 (Clear, Prism).
- **KD-548 red first:** picked words on the accent in Light 3.8 (Game) to 4.4.
- "Memory" in Light 3.8 to 4.0 is real, lane 4. Setup's window NOT JUDGED (the check finds no text; by eye clear).
- **KD-552, new (S4, after launch):** on Auto over a dark window with a light wallpaper, Prism's and Frost's dock stays Light while the Island goes Dark.
- The look round's pictures run: [52092900724](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52092900724).

**13:15: lane 2's [#528](https://github.com/ZemichaelX/kaleodock-app/pull/528) 2b3ac3af read** (KD-549, KD-525's remains, KD-550). The start's mends are right as read: nothing is read through the dock while Windows' own bar lies there, and the first look the page gets is the one read before. **KD-553, new (S3, lane 2), by log and code:** icons handed over between the page's question and its listener are lost; in one start they were there 0.3 s before the dock and came 1 s after it, and a pinned app would keep its letter until the next start. Asked for with the new head. The popups' 5.4 in Light goes to lane 4, who changes the same place.

**13:15: the core chat's answers.** da623eb6 is skipped, the owner gets the 28th's build once it passes. The build of 18:00 needs KD-549, KD-550, KD-448 and #520; one that is late stays out and is named. KD-532 and KD-538 after launch. The dock's right end: single tiles where there is room, one pill on a narrow screen. On Auto the glass stays as clear as today; more only for a tone picked by hand. Passed on to all lanes; lane 3 writes a check that compares Auto's glass with 8f734e87. A list of what still stands between that build and a pass is due at 18:00.
- **Wallpaper on 8f734e87: 45 of 45** (161068410225, log read).
- #527's Checks job (161074504777) went red at "Generated files are current", as found by reading.

**13:25: the look round on the first build of the 28th (8f734e87, run 52092900724), all seven machines, opened by me.** 555 pictures taken, no picture missing.  Looked at by me on sheets: the whole desk at each start, the dock after every event, the Island in each state, menus, previews, calendar, the four glasses, side docks and Kaleo beside Windows. The helper pictures for the measuring were not opened one by one. No start, Scene, wallpaper change, return, Win+D or Island opening looks broken.
- **Red, known:** the tray letter in Dark over a light window, 4.4 to 1, 8 of 8 (lane 4). "stream-dark-01-start: 92 blocks" is the check's own: Do Not Disturb came on in between and its moon moved the tiles by 6 px.
- **KD-554, new (S4, lane 4): the clock's panel is too narrow after a start.** A tone picked by hand against the wallpaper, size M. "Set your city" stands 2 to 5 px from the panel's right edge, after the next minute 12 to 13 px. Seen in Light in Stream, Night and Code (3 of 3), four pictures each; not in Dark. It puts itself right when the minute changes. Likely cause, by the code: the panel is measured before Kaleo's own font has loaded, and nothing measures again when it has (src/glass/Covers.tsx, `Layer`).
- **KD-448 on Auto, counted by eye in the eight Scenes:** the app menu is Light over a Dark dock in 4 of 8 (Game, Stream, Night, Code), the calendar in 2 of 8 (Stream, Code), the previews in none.
- NOT SEEN here: blur, real colours, movement, a second screen. NOT JUDGED: 1, KD-509, after launch.
**KD-525, STILL FAILING, more often than first counted (lane 3, run 52093596744):** the dock is readable in its own tone later than 150 ms in 8 of 10 starts over a window, 151 to 302 ms; three of them are on the line at 151, with a picture only every 50 ms. The late icons (KD-550) showed in 0 of 10 there: they come and go. Both mends are in #528.
**In the way on 8f734e87 (161068410124): 915 passed, 40 failed, 28 NOT JUDGED.** Every line set beside the two runs before. 13 are a name's second line under the clock, no fault. Known: KD-509, 534, 535, small dock and dragged icon (the check's own). New and the check's own: Settings has no room (2), and "unseen-page-drawn-again" (2), which now runs on Hide Never, left so by the case before it, so no window lies behind the bar. On the busy light wallpaper the name shows 1.34 beside the clock where 1.3 is the limit; the picture reads well. "comes-*-flat" still stands: 67 and 72 percent glass for a moment as a window comes, then none. The longest UI stall is 279 ms, once.
**#525 c837237d, its Checks (161071031792): only the 17 known lines are red.** It stays in the build. 18:00 build's head is now ae5e500f, 502159e4 plus the one line for the Island's high-contrast check.

**13:32: [#528](https://github.com/ZemichaelX/kaleodock-app/pull/528), new head 0f2740e4 (KD-549, KD-550, KD-553, and more for KD-525): read, right, not shown on Windows yet.** Merges into ae5e500f without a conflict. Its Checks (161083366034) are still running, my word waits for them.
- **KD-525, the new part:** the dock's page draws nothing until its look is known, for a second at most, and the dock's shadow waits with it. Windows' taskbar goes only after two drawn frames with that look, so nobody is without a bar.
- **KD-553:** the dock, the panels, menus, tooltips, previews and Alt+Tab ask for what they show once they listen. Lane 2 guesses that this was KD-551's cause too; not shown.
- **What it could make worse:** a dock that comes later at a slow start, and panels that ask a moment later. Lane 3 measures both on the 18:00 build.
- The stronger panels for links in a light popup are out again, so Auto's glass stays as it is. The tray letter is lane 2's.

**13:39: more from Windows on 8f734e87 (lane 3's runs; the two pictures in question opened by me).** The 18:00 build's head is now 59584e97, checked: ae5e500f plus #528 and nothing else.
- **KD-551:** 50 of 50 presses opened their panel (52093613805). Seen once in 4 start checks, never again; it stays open and is repeated on the 18:00 build.
- **KD-545, the ring's running arc:** 11.6 in Dark, 4.7 in Light (limit 3). Right on test Windows.
- **KD-555, new (S3, launch, lane 2): the letter of a tray icon without a picture, over a window full of words.** Its patch is hardly larger than the letter, so words run right up to it: up to 2.19 to 1 behind it in Dark and 1.41 in Light, where 1.3 is the limit. This now holds the 4.4 in Dark over a light window as well. Run 52094258497.
- **KD-556, new (S4, lane 2): a faint turquoise smudge beside the date** as a light window comes over a dark one, gone within 5 s. 1 picture of 32.
- **KD-524 again:** every other text on Never reads; 4 cells over Settings NOT JUDGED (Settings stood in the other theme).
- **Auto's glass, today's figures are written down** (52095013519, 34 cells). The check may judge the 18:00 build only once it has been red on a build with thicker glass.

**13:49: first build of the 28th, Island pointer (161068410096), its last job: log read, the 33 pictures of the Island's look opened.** 288 of 288 clicks beside the Island reached the window; "steps aside" 38 of 38, 4 NOT JUDGED; its look 54 passed, 1 red, 3 NOT JUDGED (known, real PC list). No stall over 250 ms.
- **KD-557, new (S3, launch, lane 4): the closed Island over a window with a light title bar and a dark page can be read only in part.** On Auto it goes Dark without more glass; the upper half of the timer stands on the title bar with about 1.5 to 1 (4.5 is the limit). The same in 3 of 3 runs, so it isn't new: I had opened that picture this morning and let it pass, because the check said 12.9. The check can't see it, it takes the whole pill at once. Guess: with the pill in the way only the row under it is read.
- The one red, the license window under the Island, is the check's own: it reads the window's tone before it changes the wallpaper, and the window now follows the wallpaper (KD-449). In the picture both are dark and readable.
- **KD-516, over Settings with a picked tone: right on test Windows** in all steps, 13.5 and 15.2 to 1. Settings on Auto is still to be shown.
- The row "Island, closed" over a mixed window in the text table is red from now on.

**13:50: #528's Checks read (161083366034, 0f2740e4): only the 17 known lines are red.** My word for #528 and for the build's head 59584e97 stands without a condition. Windows has still to show the mends.

**13:50: lane 3's next results, both logs of the Auto glass check read by me.**
- **The check on Auto's glass may judge now:** 34 of 34 cells quiet on 8f734e87 (52096164692), red on build B (52053112392, run 52096184209).
- **It shows that menus and panels got thicker on Auto between build B and 8f734e87, by 5 to 9 points, once from 0 to 21.** Cause found: ba3b0d89 (KD-484). A menu's text read 4.0 to 1 on the screen where 4.5 is due, so it got as little more as does it. Meant, and it stays; the core chat is told. Bar, rim, widgets and Island are as in build B.
- **KD-525, red first (52096055745, 8f734e87):** over a light window the dock's shadow stands 356 to 428 ms without a dock, 5 of 5; texts late in 9 of 10 starts. The 18:00 build is held against this.
- **KD-536:** proven red first, 9 of 9 cells on da623eb6, none of the same 9 on 8f734e87. Right on test Windows.
- **Second start check of da623eb6 (52095570259, skipped build):** 5 of 5 sound, 7 panels 52 to 184 ms, right tone in 6 of 6.
- **Eight Scenes on their own wallpapers (52095591083):** the dock's texts read in 48 of 48. Widgets a hair under 4.5 in the known places (KD-537, KD-544).
- **KD-558, new (S4, lane 2, after launch):** on Never the timer's empty ring is fainter than 1.3 for half its way, in Auto and Light. The running part and the time read.

**13:51: lane 2's [#529](https://github.com/ZemichaelX/kaleodock-app/pull/529) f0a74572 read (KD-555, the tray letter): right as read.** The letter counts as a text now (4.5, not a sign's 3), gets a clear place as wide as the arrow's, and loses its box there. The bar's glass stays as it is. What it could make worse: a piece of a word can show between two patches, as between the other signs today. It goes into the 18:00 build if its Checks (161090461702) show only the known lines. Not shown on Windows.
- **lane-2/window-checks 5f7efdb5 read, scripts only, goes in too:** the page drawn again starts on Hide Always, Settings gets a taller screen, and "comes-*-flat" prints when each look came.
- **KD-556 (turquoise smudge) goes to the list for after launch.**

**14:05: the 18:00 build's head is 289b4cc5** (59584e97 with #529 and lane 2's scripts), compared: those changes and nothing else.

**14:05: lane 3's next results on 8f734e87.**
- **KD-557, proven red line by line (52098368502):** 4 of 6 cells at 1.5 to 1, the other half always 12 or more. On Auto neither tone reads on both halves, so the Island may take more there, only while the edge is behind the text. Decided by me, told to the core chat.
- **KD-542 (typing goes on after a new widget size): right on test Windows in all three sizes** (52098421276), the letter landed in the writing window. "Still minimised and in front" stays NOT JUDGED, Windows didn't make that case in 6 starts.
- **Moving hand (52097223366):** 5 of 6 cases right, the sixth is the tray letter (KD-555, mended in #529).
- **First start (52097242925):** 17 tiles without a picture after 1 s, 0 after 2 s (KD-515; #520 is in the 18:00 build).
- **Widget sizes (52097203776), 240 of 240 looked at by the check:** "Memory" 3.9, "Empty bin" 3.8, "Write a note" 3.7 in Light, to be judged again with #525; in Dark mostly 4.2 to 4.4 (KD-544).
- **KD-554 also in the stopwatch M in Light** (16 px left, 8 right).

**14:18, decided by the core chat:** the Windows build of 289b4cc5 doesn't wait for 18:00; it starts once #529's Checks are read. The second build, with KD-448 and what comes out of this one, starts when both are read, 18:00 or earlier. KD-557: more glass in the Island on Auto only while a window's edge lies behind its text, gone again with it, agreed; with pictures before and after. KD-554 and the three widget texts before the cut-off if ready, else the texts first.
**14:17: #529's Checks read (161090461702): the same 17 known lines as #528's, nothing new.** The Lead's full local checks on 289b4cc5 are green. Go given for its Windows build. It has to show KD-515, 525, 549, 550, 553 and 555.

**14:18: the Windows build of 289b4cc5 runs: [52100548116](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52100548116)** (run branch c20eb337, compared: only the run's own ci.yml change on top). A test build, not offered to anybody.

**14:21: lane 3 on 8f734e87, three pictures opened by me.**
- **KD-557 is worse than I had it (52100122311):** with a song in the Island and a light top over a dark page behind it, or the other way round, the whole title stands at 1.5 to 1 on Auto, not only half of it. 16 of 30 lines red. An ordinary app with light tabs over a dark page does this. It goes second at lane 4, right after KD-448.
- **KD-538, Windows' "Start" label on the dock, came once more, this time with the pointer away from the bar**, about 9 s after a start, gone 20 s later; 1 of 6 starts. Does a real PC do this too? It stays after launch, its mend works on the hiding of the taskbar; the core chat is told.
- **KD-559, new (S4, the Lead): the small engraved "Kaleo Dock" in the installer reads 2.3 to 1.** All other texts of the installer 10 or more, its switched-off buttons 3.1 to 3.2 (52099264379). First time the installer was measured.
- **KD-546:** "Activate" in the license window, switched off, 1.8 in Light and 2.5 in Dark; switched-off buttons in widgets on Auto 1.9 to 2.4 (limit 3). Mend #524 is in 52100548116. "Empty bin" 3.8 counts as such a button and is right.
- **KD-478's rule was seen red (52099059358, da623eb6)** and may judge from now on.

**14:22: [#530](https://github.com/ZemichaelX/kaleodock-app/pull/530) 9e35cafa read (KD-559): one line, right.** The installer's engraved line is blank now, the copyright stays in the file's details. For the second build; its pages are looked at there.

**14:47: the running build's own Checks (161100233282, 289b4cc5) read: only KD-547's 16 air lines are red.** Its installer is still being built.

**14:47: KD-448 ([#471](https://github.com/ZemichaelX/kaleodock-app/pull/471), d0a5efd1) read whole: right as read.** It is the build branch 80950509 (289b4cc5 with #530) plus KD-448 alone, 13 files. Not started on Windows.
- **What it does:** on Auto, what opens from the dock (menus, panels, previews, tooltip, a dragged icon) has the dock's tone, a desktop widget's menu the desk's. Toast and Alt+Tab pick their own, Settings follows the wallpaper. A tone picked by hand stays.
- **More glass only where the dock's tone goes against what lies behind,** at 125 % at most: menu 62 to 70, tooltip 55 to 70, previews 28 to 65, panel 71 to 89. At 100 % up to 93 for a panel. Where the tone was the dock's anyway a new test holds today's figure on every grey.
- **What it could make worse:** a panel over a window of the other tone is nearly solid.
- **Missing, by itself later:** KD-507, the tooltip that is open while a window comes.
- **The log line has a new word,** so lane 3's reader would have taken every menu and panel as clear. Tried, told lane 3 before the run.
- My word for the second build holds once its Checks (161108489178) show only the 16 air lines.

**14:57: the build of 289b4cc5 is there, run [52100548116](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52100548116), TEST BUILD, NOT OFFERED.** Installer artifact 17974680131, 19,993,659 bytes, sha256 5da5568b6698b6eacc4c5c3f6774b9dca4d1c7305413feb4eae411d6c1508ec1. Start check 52104934289 runs since 14:57, then the taskbar jobs.

**14:59: ten starts on the build of 289b4cc5 (52104747099, lane 3): log read, all ten films and end pictures opened by me.** Five over a dark, five over a light window, held against 52096055745 (8f734e87).
- **KD-549: right on test Windows, 10 of 10.** The dock comes in its own tone and keeps it.
- **KD-550: right on test Windows, 10 of 10.** All icons there with the dock's texts, no empty places.
- **KD-525: its fault is gone, 10 of 10.** No text in an ink that can't be read, no shadow without a dock (was 5 of 5), no moment without a bar. The limit of 150 ms until all texts stand is still missed in 4 of 10 (160 to 203 ms), because the dock's right end comes later. That is KD-560.
- **Not slower:** the dock is there after 1268 to 1710 ms, this morning 1239 to 2484.
- **KD-560, new number (S4, lane 2), in 8f734e87 as well:** in 8 of 10 starts the dock stands about 20 px too low for its first 0.1 to 0.2 s, without its right end, then jumps up.
- **KD-532 unchanged:** both bars together for 0.59 to 0.67 s over the dark window while filmed (0.58 to 0.92 this morning). After launch, as decided.
- In all ten end pictures the tray letter has its clear place (KD-555, its own cases still run).

**15:04: the very first start on the build of 289b4cc5 (52104766651): log read, all pictures opened by me.**
- **KD-515: right on test Windows.** In three openings of Edit dock no app is without its picture after 1 s (17 this morning, 52097242925). In the third 16 letters stood at 0.3 s.
- **KD-561, new (S3, launch, lane 2): at the very first start the dock comes light and milky over the dark wallpaper and turns dark and clear about 0.9 s later.** The check didn't see it, the film did. Windows took 2.7 s to give the wallpaper's picture, the dock waits for its look 1 s at most and then draws its default. This morning the same for about 0.3 s. The second start is right in both. All texts read.
- KD-532: both bars together 303 ms at the very first start, 101 ms at the second. Known.
- **The Lead's full local checks on KD-448's head d0a5efd1 are green.**

**15:05: three more runs on the build of 289b4cc5, logs read and pictures opened by me.**
- **KD-555, tray letter: right on test Windows, 6 of 6** (52104785403; 5 of 6 before). The letter reads in Auto, Dark and Light over a light and a dark window.
- **The glass on Auto is no thicker than this morning: 34 of 34 places** (52104842616). In Chill the menu has less glass than in 8f734e87 and reads; picture opened.
- **Bell and language: 50 of 50 presses brought their panel** (52104823703). KD-551 stays open: seen once in 4 start checks, not in 100 presses. KD-553 waits for the start check.
- **KD-562, new (S4, lane 2, after launch):** when a window comes, the soft patches under Start, search, song and timer keep the old place's colour for up to 1.3 s. The words read.
- **KD-560, cause found by lane 2:** the page draws the dock before it knows its place. Mend: it waits for that too, one second at most. May join the second build if read by 16:30.
- **Second build's head d0a5efd1 (KD-448): its own Checks 161108489178 show only KD-547's 16 known lines.**

**15:09: the start check on the build of 289b4cc5 (52104934289): log read, films, starts and panels opened by me.** A desk with 111 icons.
- **Five of five starts answered for 60 s**, with a Scene change and two hovers on the Island. Nothing hangs.
- **KD-550: STILL FAILING, my word of this afternoon is taken back.** In 4 of 6 starts over a window the apps' icons come 736 to 1718 ms after the dock's time, one by one, with empty places. Windows took 2.2 to 3.5 s to give 11 icons on this busy machine, 0.2 to 1.2 s in the ten starts, which ran on an empty desk. They are read in the background until the page asks. With lane 2; the ten starts run on the full desk from now on.
- In the two starts in which the dock waited its whole second everything came at once, and Windows' taskbar stood until then. No fault; lane 2 lets the dock wait for its icons too.
- **KD-525:** tone right in 6 of 6. Texts later than 150 ms in 2 of 6 (162 and 203), that is KD-560.
- **KD-553: right on test Windows.** Nothing lost in 18 starts, 50 presses and 7 panels.
- **Panels: 6 of 7 within 200 ms, Edit dock 242** (167 on 8f734e87), measured once. Lane 3 measures it three more times.
- KD-511 red as known.
- **KD-560's mend, [#531](https://github.com/ZemichaelX/kaleodock-app/pull/531) 100b43a9: read, right as read.** The dock shows itself once it knows its place, after one second at the latest. Its Checks still run.

**15:11: both taskbar jobs on the build of 289b4cc5, logs read by me: 78 of 78.** 161114175525: 38 of 38; 161114175585, beside TranslucentTB: 40 of 40. Frozen Explorer judged and passed in both, nothing NOT JUDGED, no stall. In the way, Full screen, Win+D, Island pointer and wallpaper start now.

**15:12: open question from the start check: does the dock come later?** On the full desk 1421 to 3210 ms after its start, 1016 to 1954 on 8f734e87; in the ten starts it was not slower. That machine was slower in everything. Lane 3 runs the start check again on a fresh one, and two more first starts.

**15:12: decided: #528 stays in the second build.** Without it the wrong tone, the lone shadow and unreadable first texts come back; late icons were there before it too. In all 6 filmed starts one of the two bars is in every picture. The Lead may merge #531 once its Checks are clean.

**15:13: Hide on Never on the build of 289b4cc5 (52104804308): log read, the Settings pictures opened by me.**
- **KD-563, new (S3, before launch, lane 2): light grey smudges under Start and search over Kaleo's own dark Settings window.** They stay (still there after 5 s). The patch takes the colour of the window's light words (#4e4f4f, #515151), the bar there is about #0d1013. In 8f734e87 as well; the check had these four places NOT JUDGED. Does a real PC do this too? Very likely, nothing in it depends on the test machine. Over light Settings nothing shows.
- **KD-524: right on test Windows** in every other place: words behind the signs stood out in 48 on 8f734e87, now in none. All texts read. **KD-555** as well, tray letter 7.2 or more.
- KD-532: both bars together 300 to 667 ms in 6 of 6 starts, no moment without a bar (two before). After launch.

**15:13: correction on KD-550.** The ten starts did not run on an empty desk, as I wrote: both checks set up the same one with about 105 files (lane 3). The difference is another machine, and about nine minutes of other work with a dozen starts of Kaleo before the starts that were slow. So what makes Windows give the icons so late there is open; the start check on a fresh machine tells more. That the icons come late in 4 of 6 starts stands, and so does the mend.

**15:14: KD-563 is much wider than Settings (lane 3, pictures of 52104804308 opened by me).** A light window reaching 40 px under the dock's right end, dark wallpaper: Start, search and the left part of the song, with no window behind them, stand on bright white blotches, 1.9 to 1 against the bar (1.3 allowed). A dark window over a light wallpaper: dark grey ones, 1.6. On Never and on Always, as long as the window is there, in 8f734e87 the same. At 120 px, under the left end or the whole dock nothing shows. The words read all the time, and that was all I had looked at in this morning's pictures. Lane 2's order is now KD-550, KD-563, KD-561. Lane 3's new measure is red on these pictures. The table's two window cells of the dock's signs say KD-563 now; KD-479 and KD-499, which stood there, have their mend in the build and read on test Windows.

**15:20: widget texts in every size and two more first starts on the build of 289b4cc5, logs read, pictures opened by me.**
- **The very first start twice more, on fresh machines (52106601976, 52106941409): dark and clear at once, both times.** So KD-561 showed in 1 of 3 first starts of this build, where Windows gave the wallpaper late. It stays before launch, after KD-563. **KD-515 holds:** no app without its picture after 1 s in all nine openings.
- **Widgets (52106714611):** the crisp panels look right in S, M and L, both picked tones. **Texts under the limit in 52 widgets of all pictures, lane 4 (KD-544, KD-548):** with Dark picked on a light wallpaper nearly all are 4.2 to 4.4, one figure mends most; the lowest a "T" in Date L, 3.1. With Light picked on a dark one 15 texts, "Write a note" 3.7 the lowest. On Auto two: "Plenty free" 4.2, the calculator's bracket 4.4.
- **KD-546: switched-off buttons in widgets read, right on test Windows** ("Copy result" 1.9 before, 3.7 now; "Empty bin" 2.1 before, 4.5 now). "Activate" in the license window still to be seen. KD-554 once more, "12:15".
- **KD-564, new (S3, lane 4, asked): on Auto a widget's text over the dark seams of Kaleo's own Desktop picture.** Disk space M: "GB" 3.2 and "free" 3.4 at their worst letters, 4.5 is the limit. Found by me in the picture; the check averages over the text and says 7.3 and 6.1. Only where somebody puts the widget over the stones, not at its first place. More glass on Auto is not allowed, so what may be done is asked.

**15:21: the start check once more on a fresh machine (52106559036), same installer and desk: log read, films opened by me. The slowness was the machine, not the build.**
- **5 of 5 starts sound, 7 of 7 panels within 200 ms** (Edit dock 172).
- **The dock comes after 692 to 927 ms** (1421 to 3210 on the slow machine, 1016 to 1954 on 8f734e87).
- **KD-550: right here, icons with the time in 6 of 6; red in 4 of 6 on a slow machine.** Windows gives the icons in 0.14 to 0.36 s here, in 2.2 to 3.5 s there. It stays open for a slow PC.
- Texts within 57 to 126 ms in 6 of 6. Only red: KD-511, known, and its widgets' texts NOT JUDGED.
- Lane 2's order: KD-563, which shows on every PC, before KD-550 unless that one is nearly done, then KD-561.
- Widgets, exact count (lane 3): 63 with at least one text under the limit, of 237 judged; 61 with a picked tone, 2 on Auto. I had counted about 50 lines.

**15:22: the core chat's answers of 15:23, passed on to all lanes.**
- **KD-563:** the rule that all of the dock's texts get their patch together over a window is taken back. A sign gets one only where something lies right behind it, in the bar's colour at its own place. If the whole isn't quick and safe, the simple half first: no patch over the bare wallpaper. Order for lane 2: KD-563, KD-550, KD-561.
- **KD-550:** the dock waits for its icons, one second at most, with Windows' taskbar there until then.
- **The next build starts at 16:15 at the latest** with what is read by then: d0a5efd1 (KD-448), #531, KD-563 and KD-557 if ready.
- **KD-564:** no more glass on Auto. After launch, unless a shade at the letters alone does it.
- **Widget texts in a picked Dark:** one figure for all, before the cut-off.
- #528 stays in.

**15:24: KD-565, new (S3): Edit dock's panel opens later than the 200 ms allowed, 5 of 6 on the build of 289b4cc5.** 209, 204, 206 and 230 ms in four more rounds (52107350447, lane 3), 242 on the slow machine, 172 on the fresh one; 167 and 184 on 8f734e87. The other six panels stay under 110 ms. Its page takes most of the time (205 of 230). The same four rounds run on 8f734e87 now (52108086328); they tell whether this build costs it, then it gets an owner.
KD-564: 2.9 at the worst letters by lane 3's measure (mine 3.2 and 3.4). It counts the other widgets now (52108046606).

**15:26: #531's Checks (161118298702) read:** the 16 known lines and the Island's high-contrast line, the same as on its base #529; that last one is mended on the build's branch. The build's head is fbce970f now, with KD-448 and KD-560.

**15:28: a hole in the Checks, closed for this head.** While KD-547's 16 lines are red, the job stops there and skips its last step, the release scripts' tests, on every head of today (lane 4's hint). I ran them on fbce970f: 36 of 36 pass. The Lead's full check takes them in from now on, until KD-547 is in.
**KD-557 (lane 4):** written, tests pass, comes today: the Island gets about 71 % glass in Light and 73 % in Dark while a window's edge lies behind its text.
**KD-507:** lane 2's KD-488 (74c96e59) closes an open tooltip when another window comes behind the dock; it is in the build. Still to be seen on Windows.

**15:31: KD-565 and KD-564, lane 3's control runs.**
- **KD-565 is the build, not the machine, by all we have:** Edit dock's panel 138 to 184 ms in 6 of 6 on 8f734e87 (52108086328), 204 to 242 in 5 of 6 on 289b4cc5. The log says the panel is drawn twice there, in another look than guessed. With lane 2, after KD-563, 550 and 561. Four more rounds run (52108543954).
- **KD-564, the count (52108046606):** on Auto 9 texts in 7 widgets, 2.7 to 3.8 at their worst letters, all over the glass stones of Kaleo's Desktop picture; 18 texts with a picked tone (10 in Dark, the lowest 2.9; 8 in Light, 4.0 to 4.4). On plain parts of the picture nothing is added. After launch, as decided.
- KD-507's film runs (52108787020).

**15:35: KD-563 and KD-561 read, both go into the build of 16:15; three more desktop jobs of 52100548116 read.**
- **KD-563** (lane-2/patch-where cc61ed60): a sign has its patch only where a window, a name or a picture lies right behind it, and its colour comes from the plain ground there. The second half finds the source of the white at Start and search: a window's words were laid in from the dock's left end, wherever the window was. Could make worse: a window the app doesn't count (a menu, one the pointer goes through) beside a counted one has no patch over its words.
- **KD-561** (lane-2/first-look f9fdac06): at the very first start the dock waits up to 4 s for its look while Windows' taskbar is there; the taskbar goes only once the page has drawn a dock that no longer waits (useDrawnOnScreen, dockWaits). Could make worse: up to 4 s of Windows' own taskbar on a very slow first start.
- Both merge cleanly with #531. Right only when Windows has shown it.
- **The widgets with Show desktop:** 14 of 15, Win+comma NOT JUDGED as known. **Full screen:** all passed, a second screen NOT JUDGED as known. **A Scene's wallpaper:** 45 of 45. No UI stall in the first two. Pictures opened (7 and 35): nothing broken.
- **KD-565, corrected:** four rounds with every part (52108543954): 188, 180, 198, 189 ms, all under 200, and not looked at twice. So "drawn twice" was one round and is not the cause. All counted: 5 of 10 over 200 on 289b4cc5 (172 to 242), 0 of 6 on 8f734e87 (138 to 184). It sits right at the limit, the cause is open.
- **KD-507's film:** NOT JUDGED 3 of 3, the check itself fails yet (52108787020); with lane 3.

**15:36: KD-507 is right on test Windows** (run 52109092407 on 52100548116, films opened by me): with Start's or search's name open and a window of the other tone coming, the name is gone with it, 4 of 4, in both tones. PASSED once the check has come out red on 711c44a1, which lacks the mend (52109157226).
**KD-566, new (S3), from the same films, 4 of 4: when a window of the other tone comes behind the dock, the dock's words can't be read for about 0.3 to 0.4 s,** until the dock takes its new tone. The look afterwards is right. No limit was ever written for this case; the launch rule says readable "after each event". Not in one of our mends' films before as a number, not known yet whether older builds do the same. Asked the core chat which limit counts; until then lane 3 prints it.
The pictures of the job "The widgets stay on the desktop" show Solid, as the runner has no graphics card and the job doesn't switch the glass on (KD-071): no word on Clear from them.

**15:36: KD-507 PASSED on test Windows.** The check is red 4 of 4 on 711c44a1, which lacks the mend (52109157226), and green 4 of 4 on 289b4cc5 (52109092407).

**15:38: KD-557 read ([#533](https://github.com/ZemichaelX/kaleodock-app/pull/533), 141aeff9), and my go for the second build of the day.** The closed Island looks right beside itself for a window's edge; only where one runs behind it, it takes as much glass as its own lines need, 71 to 78 %. Without an edge it is as before, with a test for a light and a dark window with words. The glass goes in the same look that finds the edge gone (window moved, sized, minimised, closed), again half a second later. Drawn: 1.0 at the worst line before, 5.2 after. Not on Windows yet.
**KD-567, new (S4, lane 4, after launch):** what a window changes inside itself (a page scrolled, dark mode switched on) raises no notice, so the Island's glass and tone stay until the next one.
**The build:** fbce970f + KD-563 + KD-561 + KD-557, all four clean together. It holds KD-448, 557, 559, 560, 561, 563. KD-550 for a slow PC and KD-565 follow on the 28th.

**15:43: two more runs on 289b4cc5 read, pictures looked through.**
- **KD-568, new (S3, asked of lane 5): on Auto over the dark moon wallpaper Alt+Tab's card comes light, while the dock, the Island and the widgets are dark.** The same in three builds in a row (picture rest-texts-auto-dark-wallpaper-alt-tab); I had it before me twice and missed it, as its words read. It picks its own tone from what lies behind it, and the moon's bright rim tips it. The owner's rule is one desk, one tone.
- **The rest of the texts** (52108066647, 246 pictures, none unjudged): Settings 84 pages, none red, lowest 4.6 (16 red before); license window none red, the switched-off "Activate" 4.2 to 4.6 (KD-546 right there too); Alt+Tab 4.7, tooltips 5.0, toasts 7.7; dock 5.0 and closed Island 6.8 over windows in all four glasses. Red: setup's foot line 2.3 (KD-559, in the next build). The timer's empty ring at 1.3 is at its limit, no fault.
- **In the way** (161118965266): 928 passed, 27 failed, 28 judged nothing; 915, 40 and 28 on 8f734e87. Nine cases better. One line new: a name behind the left half of the clock at 1.31 where 1.3 is allowed (1.27 before), the clock reads at 12.7: no finding. The others known: 14 a name's second line under the clock (no fault), KD-509, KD-534, KD-535, 2 where the check has no room, and comes-dark-flat and comes-light-flat (lane 2): over a flat window the dock first takes 67 to 70 % glass and lets it go 1.2 s later.
- The next build's head: 54b7995f613903eca0dc5ca12c54a11e3ec7c060, quick checks running at the Lead.

**15:45: the core chat's answers of 15:46, passed on to the lanes.**
- **KD-566:** the limit is 500 ms from the moment the window stands still behind the dock until every text reads, one change of tone, no flicker back. 0.3 to 0.4 s passes; faster after launch. The thicker glass that stays 1.2 s over a flat window (comes-flat): after launch.
- **KD-568:** Alt+Tab's card takes the desk's tone on Auto, also over a window, with more glass only where its words need it. For the 28th if small, after KD-448's results.
- **KD-565:** on the 28th only if its cause is found quickly; up to 250 ms doesn't hold the launch.
- **KD-567:** after launch. **The build at 54b7995f:** go.
- The list for 18:00 comes in three groups: holds the launch, after launch if late, only his PC can show.

**15:46: the check for KD-563 is red on the build with the fault, and KD-566 is not new (lane 3).**
- **KD-563, red first on Windows** (52108510853, 289b4cc5): a patch over the bare wallpaper in all 8 cells with a window under one half, in 2 with large words and in all 4 with Settings; and the wrong colour beside Start and search, 1.62 and 1.92 where 1.3 is allowed, on Never and on Always. So the next build's green will mean something.
- **KD-566:** 261 to 373 ms on 289b4cc5 (52109997340), 271 to 367 on 8f734e87 (52110018397), from the window as it stays to the first picture in which search, song, network and time read. Within the 500 ms, 4 of 4 on each.
- KD-557's film runs on the old build first, as the "before" (52110334268).

**15:47: KD-550 read** (lane-2/icons-first fe1ea472, on KD-561): the dock's own icons are read at the ordinary priority, and the dock comes with them, once they can be drawn, a second at most; Windows' taskbar is there until then. Right as read, for the 28th's head once lane 2's full check is green. Could make worse: the dock may come a little later on a slow PC; measured against the starts of today. Lane 2's full check on KD-563 is green.

**15:51: KD-566 judged by its limit: right on test Windows.** On 289b4cc5 (52110817702) every text reads 258 to 328 ms after the window stands still, 4 of 4, limit 500, and none goes back. Red 4 of 4 on a6c0bf9f (52110838644), where the texts never read.
- **KD-557, the "before" on Windows** (52110334268): 16 of 30 lines red over a window's edge, the third time the same.
- **KD-568's check** is red for exactly one picture of eight, Alt+Tab over the dark wallpaper.
- **The In the way check** asks for the new patch rule now (lane 2, d47dce06, read, right).
- **KD-458** (S3, lane 3, [#535](https://github.com/ZemichaelX/kaleodock-app/pull/535) draft): Alt+Tab leaves out dialogs like System Properties. Last in the row for the 28th, else after launch.

**15:52: the second build of the day runs, 52111342609, started 15:52.** Commit a0efd96bba656284bf82013a1b9f54b93b9e2b68 = 54b7995f + the run-only ci.yml; contents compared by me: KD-448, 557, 559, 560, 561, 563 and 1af4a437 are in. The Lead's quick checks are green (1964 Rust tests, 4355 page tests), the rest runs beside it. Not in it: KD-550 for a slow PC, KD-568, KD-565, and d47dce06, a change to a check only.

**15:54: the first build's last job, the Island (161118965395), read, all 50 pictures opened.** Steps aside 38 of 38 (4 judged nothing: real PC list), look 54 of 55 (3 judged nothing), no UI stall. The one red, the license window under the Island, is the check's own: it reads the window as light, puts the dark wallpaper up, and the window rightly turns dark with it; in the picture both are dark and read. The same line will be red in the second build. So all five desktop jobs of 52100548116 are read, with no new finding.
- **KD-550** (fe1ea472) is green in full at lane 2: first onto the 28th's head.
- **KD-516 over Settings on Auto** stays NOT JUDGED on both builds of today: the check had no room on its screen. Its mend, b80c51e5, scripts only, read; it runs with the 28th's build.

**15:55: KD-458 is smaller than written: S4, after launch.** On 52100548116 (52111156249) System Properties opened by hand has its card in Kaleo's Alt+Tab. Left out is only a dialog without a taskbar button whose owner is hidden. [#535](https://github.com/ZemichaelX/kaleodock-app/pull/535) stays a draft.

**15:55: the second build's full check is green** (54b7995f: 1964 Rust tests, 4355 page tests, release scripts 36 of 36). The 28th's head has begun: ea041b7f = 54b7995f + d47dce06; on my word b80c51e5 and KD-550 fe1ea472 come onto it, with a full check.

**15:57: KD-565, Edit dock at 172 to 242 ms: after launch.** Lane 2 compared steps whose code didn't change between the two builds: they were 30 to 80 percent slower in the later runs too, so the machine is the likely cause. Not shown on one and the same machine. It stays under 250 ms and is looked at in each build's start check. Beside it, also after launch: Edit dock asks for the dock's icons twice.

**15:57: the 28th's head is 3afefc3e** (54b7995f + b80c51e5 + KD-550 fe1ea472; contents compared by me), full check running, no Windows run yet. The Island check's mend for the license window (573a1fc1, [#537](https://github.com/ZemichaelX/kaleodock-app/pull/537), scripts only) is read, right, and comes onto it.

**16:02: KD-568 read** (lane 5, c44c3699, [#538](https://github.com/ZemichaelX/kaleodock-app/pull/538)): Alt+Tab always has the desk's tone on Auto, more glass only where its words need it: by reckoning 67 to 79 % where the moon's rim runs, 79 % over a white window on a dark desk. Over a plain wallpaper no more than today, but for one narrow band of mid grey. Right as read, held until KD-448 is shown right on the second build; judged on Windows with the 28th's build.
- **KD-569 (S4, after launch, not seen on Windows):** by reckoning a toast can come in the other tone than the desk too, over a bright spot in a dark wallpaper.

**16:29: the second build's own Checks job read** (161134842911): red with the 16 known air lines of KD-547 and nothing else. Its tests on Windows are green; the bench build runs, the installer comes after it. **KD-568:** its wired test has not run anywhere yet, since the draft's Windows build was skipped. It has to show green in the 28th's build, by name: alt_tab_on_auto_has_the_desks_tone_whatever_is_behind_it.

**16:36: two checks red first, and one check at fault (lane 3).**
- The moving hand (KD-520, KD-555) is red 6 of 6 on an old build with the fault (52113115264), so its green 6 of 6 on 52100548116 counts. Ten starts for the patches are red there too (52113136903); for KD-514, the black patches, the red stays the older run's.
- **The check of the first texts (START TEXTS) could be red for one picture right at the change of bars,** while the text still lay over Windows' fading bar. That touches KD-560 (4 of 10) and KD-561 (1 of 3) on the first build: both are judged again with the mended check before a green on the new build may count.

**16:51: taken back what stands above about KD-560 and KD-561: the check's fault doesn't touch them.** Lane 3 looked: KD-560 (4 of 10) is counted from the dock's own first pixel until its texts read, and in the kept film of one of them song, network and time come 0.2 s after Start, their place empty until then. KD-561 leaves out every picture with Windows' bar in it. Both stand as reported, and 52100548116 is their red. Touched are only the first texts of KD-525 and both bars at once (KD-532).
- **The second build's installer is up since 16:50.** Lane 3's rounds for KD-563 (52118220060) and KD-557 (52118242489) run.

**16:57: KD-557 is right on test Windows** (52118242489 on the second build, 52111342609): 30 of 30 lines read, lowest 5.0, against 16 red on the first build (52110334268, lowest 1.0). Pictures and both films opened by me, before and after side by side. The edge comes, about 0.1 s later the pill has 63 to 73 % glass; one picture after the edge goes it is clear again, its ground the same to the number. Over the bare desktop nothing changed. One line red beside it, Windows' own label on the dock: KD-538, known.
- **KD-570, new number, not a new fault (S4, asked of the core chat):** on Auto over desktop icons the Island has a second, whiter pill inside its own, with a hard edge that cuts through the icons' pictures. It is KD-462's cover for icon names, in every build since 26 December. The texts read; the look is the question.

**17:09: the second build: both taskbar jobs green, the start check red. No pass for this build.**
- **Taskbar:** 38 of 38 and, beside TranslucentTB, 40 of 40 (161157906163, 161157906142); frozen Explorer and uninstalling with it judged and right, no UI stall.
- **Start check** (52118601429, job 161157978692; log, films, pictures opened by me): 5 of 5 starts sound, tones 4 of 4. A slow machine: the dock comes after 2.1 to 3.1 s.
- **KD-560 looks mended:** in 5 of 6 starts over a window every text is there with the dock's first pixel.
- **KD-571, new (S3, launch, lane 4): after a start the Island can stand in the wrong tone and stay so.** One start of six over a light window: white words on light grey, about 1.5 to 1 by eye, in three pictures of that start, though the log says Light twice. No check said it, I found it in the pictures. 0 of 34 pictures from six older runs. Guess from the code: its page is told the look before it listens, and never asks. 
- **KD-572, new (S3, lane 2): on a slow machine the dock can come dark for one picture (71 ms) over a light window,** then right; before it a shadow without a dock for 243 ms. One start of six. Guess: its one second of waiting ran out before its look was read.
- Edit dock 253 ms, limit 250 (KD-565); the other six panels 60 to 172. Icons late in 4 of 6: KD-550, not in this build. KD-511 known. One UI stall of 751 ms at a start.
- The same check runs once more on a fresh machine.

**17:10: ten starts and Hide on Never on the second build read (lane 3), pictures opened by me.**
- **KD-560 is right on test Windows** (52118949853): in 10 of 10 starts every text is there with the dock's first pixel; 4 of 10 were late on the first build. Icons there in 10 of 10, dock after 1.33 to 1.55 s, as on 8f734e87. The Island reads in all ten.
- **KD-563, the main half is right on test Windows** (52118220060): no patch over the bare wallpaper in any cell, 14 cells were red before. **One case is left:** dark Settings under the dock's left end, Start and search on grey spots in the colour of Settings' own words. Everything reads. Lane 2, on the 28th only if it is a few lines.
- **KD-573, new number (S4, after launch):** where a window ends in the middle behind the dock, a patch has the colour of its lower half and shows as a soft grey or white spot in the upper one. Everything reads.
- **KD-572:** lane 3 confirms it from the film: that start had used up its whole second of waiting. The shadow without a dock in the same start was the "Starting Kaleo Dock." card's own, no fault.
- KD-571 not seen in these 16 starts. The second start check runs (52120526040).

**17:11: the very first starts on the second build read (52120164950, job 161162956081), all films opened by me.**
- **KD-561 is right on test Windows:** 6 of 6 very first starts come in their own look, 1 of 3 did not on the first build. Two on a fresh Windows, four with the wallpaper's first read held up by 2.6 s and by 9 s, light and dark. With 9 s the dock comes after 4.2 s with Windows' taskbar until then, in thicker grey glass, and turns clear at about 8.6 s; all 11 texts read in every picture. A read of 9 s is the test's own.
- The job's one red is KD-532, both bars at once for 199 ms (after launch).
- Known, after launch: Edit dock's third opening shows 21 letters in place of pictures at 0.3 s, the pictures are there at 1 s.
- **KD-571, counted by lane 3 on the saved pictures:** 1 of 28 starts, on a slow machine. Its line is red for that start in both pictures (song 1.4 to 1, artist not found) and green for the other 27 (lowest 5.0). It goes into the start check, the ten starts and the very first starts.

**17:12: the core chat's decisions of 17:13, passed on.**
- **KD-570 is before the launch now** (lane 4, by 28 December 14:00): no second shape with a hard edge inside the Island; behind a line only the soft patch, only where an icon's name runs behind that line, not for a picture unless the text misses 4.5. If that isn't safe in time, at least a soft edge; lane 4 says by 11:00 which. Before and after over a full desk of icons, Auto, light and dark wallpaper.
- Lane 4's order: KD-571, KD-570, the widget texts, KD-554, KD-547.
- **KD-571, every other page read by me on 573a1fc1:** only the Island and the toast are told a look and never ask for it. Dock, widgets, Settings, license window, Alt+Tab and the panels listen and then ask. Lane 4 confirms it and mends both.
- **KD-572:** lane 2 confirmed the cause from log and film. The dock waits for its look being read; 4 s are only the end for a look that never comes, with Windows' taskbar there until then. For the 28th.
- KD-565 at 253 ms doesn't hold the launch.
- The first Windows build of the 28th starts tonight: 573a1fc1 + KD-571, with KD-568 once KD-448 is shown right, and KD-572 if ready.

**17:13: the panels' times on a machine of ordinary speed (52120266332, lane 3's reading and the log).**
- **KD-565:** Edit dock 175 to 202 ms in four rounds, the other six panels 42 to 104. The 253 ms came on the slow machine only. It doesn't hold the launch.
- Put right: the 21 letters in Edit dock at 0.3 s come at its first opening right after a start, not at a third opening; the later ones have every picture at 0.3 s. After launch, as before.
- KD-448's panels (52120864063) and the glass on Auto (52120887963) run.

**17:18: the rest of KD-563 goes after launch (S4).** Small bold words at the dock's upper edge can give the signs over them a grey spot; every sign still reads. Lane 2 built the case in a test: in the thin strip the dock reads, bold letters fill more than their ground. A sound mend changes how the dock reads what is behind it, too much a day before the build. Its main half, no patch over the bare wallpaper, stays right on test Windows.

**17:19: KD-572's mend read** (lane 2, b7b34a1b0a98ad18b2e278d3af2f7de7cdfa2276, one commit on 573a1fc1). Right as read, not run on Windows. While Kaleo starts the dock waits until its look and its place are known; the 4 s are only the end for one that never comes, and Windows' taskbar is there until the dock has drawn. Icons keep their one second, and so does a page that loads again later. Its test is red without the mend (lane 2). What it could make worse: on a slow PC the dock can come up to 3 s later than before. For tonight's build once its own Checks (52121725555) are through.

**17:21: site PR 56 has the owner's yes** (core chat, 17:21). The core chat put Privacy's date on it (5fbee94840ddb2dafc4a78bd794b2d283b355551) and merges it once its checks are green. Compared by me with 507e2c85, the head I passed: one commit, one line, the date. The Site Builder holds still until it is live, then brings KD-503/505 up to the new main.

**17:22: the second start check of the second build, on a fresh machine** (52120526040, job 161164110023; log read, films and the Island in all pictures opened by me).
- 5 of 5 starts sound, tones 4 of 4, texts there with the first pixel in 6 of 6 starts, icons 6 of 6, panels 46 to 172 ms with Edit dock at 172. Its one red is KD-511 (known, look only); the widgets' part of that case NOT JUDGED with it.
- KD-571 and KD-572 not seen: the Island reads in every picture. The dock came after 1.1 to 2.0 s, against 2.0 to 3.1 on the slow machine. So both belong to slow machines, and slow PCs exist: both mends stay in tonight's build.
- KD-388: the Do Not Disturb helper's reading took 4.8 and 8.7 s again (watch).

**17:26: KD-448 is right on test Windows** (second build, 52120864063, job 161165190256; the 45 pictures on Auto opened by me).
- Control Center, clock, search, notifications, language, hidden icons, app menu, previews and Edit dock come in the dock's tone in 45 of 45: light, dark and busy wallpaper, and a light and a dark window behind the panel. The tooltip and Alt+Tab run still (52122230319); Alt+Tab is KD-568 and not in this build.
- **KD-539 is not done, a launch cell, two texts just under 4.5:** "Language settings" 4.3 in Light, a preview's title 4.4 in Dark over a light window. Lane 5, by the letters and not by more glass, for the second build of the 28th.
- **Glass on Auto against this morning's 8f734e87** (52120887963): 31 of 34 cells the same. The Island has 73 over a dark window where the light title bar's edge lies behind its text, seen in the picture: KD-557's agreed exception. In Focus a panel has 72 where it had 70 (KD-448's exception, 0.9 over the check's limit), the widgets' glass is the same 30 with 2.4 points more measured cover, nothing to see in the picture. Clear is as clear as this morning.
- **My word for KD-568 is given for tonight's build.** It waits for KD-571 alone.

**17:28:** KD-568 is on tonight's branch (f1e477893d112c0df2e5067c4b21277d53aa722c), read by the Lead too. KD-570's "before" runs with two new lines (a hard edge inside the pill, cover away from the texts), red on a picture of today: 586 pixels of hard edge, 37 % covered. Put right: over the dark window the light title strip ends 4 px above the Island's letters and not behind them; its glass comes a little early there. Decided by me: no finding, it can hardly be seen.

**17:33: the widgets' boxes over desktop icons (core chat, 17:34).** The Island first. If KD-570's mend sits in the code the widgets share and touches no layout, the widgets take it too, as a commit of its own, but only if lane 3's round over icons in S, M and L is green before the cut-off; else it is the first thing of the first update. A picture of three widgets over a full desk of icons is on its way for the core chat.

**17:33: three of the second build's desktop jobs are green, logs read:** widgets and Win+D 14 of 15 (161162822225, Win+comma NOT JUDGED as known), wallpaper 45 of 45 (161162822243), full screen 15 of 15 and the edge 4 of 4, out 84 of 84 times, the slowest after 175 ms (161162822277). In the way and the Island pointer still run.

**The plain list for 18:00.**
1. **Holds the launch.** KD-571 (lane 4, tonight). KD-570 (lane 4, 28 December 14:00). Small words under 4.5, in this group only because of the launch rule: widgets with Dark picked over a light wallpaper mostly 4.2 to 4.4, some with Light picked, the blue date on the Desktop wallpaper 4.3 and the label Focus over flat grey 4.4 on Auto (KD-544, 548, 537, 510, lane 4); two in panels 4.3 and 4.4 (KD-539, lane 5). Mended and still to be shown on Windows: KD-550, KD-572, KD-568, KD-559, KD-516 over Settings on Auto, and KD-485, 496, 497, 501, 502 (lane 3). Then the build of the 28th itself, every job read, and the text table without a red cell or a gap.
2. **After launch if late.** KD-554, KD-547, the widgets' boxes, KD-540 (Undo in Edit dock, in the build, not seen). Settled for later: KD-511, 532, 538, 563's rest, 564, 565, 567, 573, KD-464. Watched: KD-551 (once in 4, not in 100), KD-388.
3. **Only the owner's PC.** Blur behind menus, panels, previews and Alt+Tab; memory (KD-406); CPU with many widgets and a song (KD-541); how smooth the dock and the Island move; locking and unlocking; a second screen in full screen; his own apps' tray icons, songs and calendar. Lines 80 to 122 of docs/tester/real-pc-list.md.

**17:43: the last texts, the installer and the Island's "before" on the second build, pictures opened by me.**
- **KD-448, its last part right:** the tooltip has the dock's tone over both wallpapers and over a light and a dark window (52122230319). Every text of tooltip, toast, Alt+Tab, license window and Settings reads on Auto, Light and Dark. Red is only Alt+Tab's tone, 3 of 4, KD-568, whose mend is on tonight's branch: red first is shown.
- **KD-559 is right:** the installer's pages, Windows in Light and Dark, all texts 10.5 or more, the pale line is gone (52124045640).
- **KD-570, the "before"** (52122848548, job 161171522746): red in 12 of 12 cells. Closed a second shape covers 37 to 46 % of the glass beside the words, hovered 79 %, open only the pill round "Live now". The icons' names were not right behind the lines in this run (the script's fault, runs again as 52124572892).
- The open Island's own tiles are nearly solid on the bare desktop too. That is how they are drawn, not KD-570; put to the core chat.
- Tonight's branch: 3e1b4f959eee404f54db812f2d3b431c42810410 = 573a1fc1 + KD-568 + KD-572. KD-572's Checks red only with KD-547's 16 lines, log read. KD-571 is missing.

**17:51: the last two desktop jobs of the second build, logs read, pictures opened.**
- **In the way** (161162822224): 935 passed, 30 failed, 28 judged nothing; 928, 27 and 28 on the first build. Set side by side: 26 lines are the same known cases, one is gone (patch-half-dark-light). Four are new, "every text has a patch" over half a window, flat and busy, both tones: the check asks the old rule. In the four pictures a sign has a patch where the window's words lie behind it, none over bare wallpaper, the clock one on its icon name, and every text reads. That is KD-563 as ordered.
- One UI stall of 1106 ms there, as Settings was under test, inside WebView2; none in the run before. Watched: seen again on tonight's build in this job, it is a finding.
- **Island pointer** (161162822288): steps aside 38 of 38, look 54 of 55, the one red is the check's own (license window, mended in 573a1fc1). No stall. 50 pictures.
- **KD-570 is wider than thought:** the pill gets its whole inner shape also where NO icon lies behind it. Firefox stands about 10 px beside the pill, its name lower, behind the pill is bare wallpaper; filled in 4 of 4 such pictures, light and dark. An icon near the Island is enough. Likely what the owner saw. To lane 4 (ask per line of text for the real letters or picture) and lane 3 (a cell for it).
- All jobs of 52111342609 are read. No pass, because of KD-571 and KD-570.

**17:59: KD-571 and the widget texts read, both on tonight's build.**
- **KD-571**, [#540](https://github.com/ZemichaelX/kaleodock-app/pull/540) 17cac753: the Island and the toast ask for their look once they listen; a newer one is never replaced by the answer; a test refuses any other look told without a question. Right as read. Windows has to show it: red with the fault put back, green, then six ordinary starts (lane 3, tonight).
- **The widget texts, KD-537, 544 and 547**, [#527](https://github.com/ZemichaelX/kaleodock-app/pull/527) 585ac9ed: one figure for a tone picked by hand, stronger inks for small words, even air in the panels. **On Auto no glass is added, checked by running the old build's own figures:** the test's file is exactly what 8f734e87 has; menus, panels, previews, Alt+Tab, tooltip, Settings and license window, which that test leaves out, have nowhere more glass than before, in many places less. 2,775 page tests pass.
- First try of that comparison was void (the machine reused an old test program), seen by its running time and run again.
- Tonight's branch: 227aeb76db8848244dcc0e9a62faac87d6b5590b (KD-568, 572, 571, compare read, contains 1af4a437), then #527, then the full check, then Windows. With KD-547 gone the checks have no known red any more.
- KD-539: "Language settings" is in #527; the preview's title stays with lane 5.
- **KD-462, red first over a desk full of icons** (52124551690): 160 of 160 widgets have a hard edge inside, 149 cover more than 5 % beside their texts, about 25 % in the middle, 94 at most. The two pictures for the core chat are sent. Two words on a pale green chip in L are under the limit there, "Plenty free" 3.9 and "Online" 4.4; #527's darker green may mend it, to be judged tonight.

**17:59: last night's five mends on Windows (52125467732), pictures opened, red first on a build without them (52125492032).**
- **KD-501 right** in both tones, 5.0 and more (2.1 to 3.5 before). **KD-497 right**, 12.1 and more, the widget's name behind at 1.06. **KD-485 right in Dark**, 7.2; Light and **KD-502** not judged, the check's own two mistakes, runs again (52126326220).
- **KD-496 right:** the closed Island over a dialog and a small floating window reads at 5.5 to 14.6 (1.4 to 1.9 before). A window's words can be seen faintly behind it, up to 2.28. Decided by me: 1.3 is for icons' names and widgets' words; over a window the Island's own 4.5 counts, since more glass on Auto is out.
- **KD-570 once more:** a widget further down the desktop gives the hovered card its whole block over bare wallpaper. To lane 4.
- **KD-574, new (S4, after launch, lane 4):** after Next the cover in the hovered Island doesn't fade to half, as it does elsewhere.
- **KD-539**, [#541](https://github.com/ZemichaelX/kaleodock-app/pull/541) 0f2a2a58 read: right in its idea, but it clashes with #527 in five files. The link is done in #527; the preview's title comes on that base for the second build of the 28th, by 10:00.

**18:00: the core chat's word of 17:57.** The open Island's own tiles stay for the launch unless the owner says otherwise. KD-570 is drawn first, two versions over the pictures of 52122848548, closed and hovered, light and dark: A, the soft patch behind each line that needs it; B, no patch and no inner shape, the whole glass evenly a little denser. The core chat picks from the sheet tonight; lane 4 builds after that. In both nothing where no icon or name lies behind the words.

**18:01: tonight's branch is complete: 8aa8c8709ba8ca77c5171aba79c951b56ebeaafa** = 573a1fc1 + KD-568, 572, 571 and #527. Compared: the last step is #527 and nothing else, contains 1af4a437. #527's own Checks are green without a known red. The Lead's full check runs on it, #540's Checks too, then the Windows build.

**18:20: the five mends are all right on test Windows** (52128035707, 16 of 16 cells, pictures opened): KD-485 in Light too, 6.5; KD-502, the old song after Next, 6.6 or more in Light and 10.3 in Dark; KD-496, 497, 501 as before. Red first shown for all but KD-485 in Light.
- **KD-570 with an icon only beside the pill** (52128012197): red in both tones, 625 and 645 px of edge, the ground covered though nothing lies behind.
- **KD-575, new (S4, lane 4, on the 28th only if it rides along with KD-570, else after launch):** in the open Island's Do not disturb tile the line "Waiting for Windows" ends about 3 px from the tile's right edge, on the left it has 15. Light and Dark, 2 of 2.
- The measure for version B is ready (ISLAND EVEN), switched on if B is picked. KD-571's round goes first on tonight's build.

**18:20: KD-539's last text**, [#542](https://github.com/ZemichaelX/kaleodock-app/pull/542) 382edb1a on 585ac9ed, read, right as read: a preview's title in Dark a touch brighter, the glass the same in 46,656 cases by lane 5's count. For the second build of the 28th, merges into 8aa8c870 without a clash. #540's Checks (161180189740): only KD-547's 16 lines, which #527 takes away.

**18:20: the first build of the 28th is started, TEST BUILD, NOT OFFERED:** run [52129260070](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52129260070), commit 0741a927fe8dec66e241fd81f50c304de67bda10 = 8aa8c870 plus the run's own ci.yml, compared by me. The Lead's full check on 8aa8c870 is green in every step, 1970 Rust and 4363 page tests, no known red. After the installer: start check, taskbar, desktop jobs, lane 3's rounds with KD-571 first.

**18:30: KD-576, new (S3, before the cut-off, lane 4): an icon that only stands beside a widget or the Island makes it solid.** Six widgets in M, one folder to the left of each, nothing behind any of them: 12 of 12 get their boxes, light and dark (52129081194, pictures opened). The Island, closed and hovered, the same (52128012197, 52129104156).
- Cause as read, not run: the widgets and the Island ask for an icon's whole grid square, and neighbours' squares touch. The app knows picture and name apart, and the dock already asks so (glass/names.rs).
- It hangs on neither version of KD-570, so it is a commit of its own, for both, without touching a layout. A name that really runs behind a line must still be found (KD-462, KD-497).
- "Plenty free" 3.9 and "Online" 4.4 in L over icons in Light were red again; judged anew on tonight's build.
- Corrected by lane 3: Build A has KD-570 too, so the measure for version B has no right picture from Windows yet. A hole in the check is closed: a whole Island at 93 % glass over icons passed there.

**18:45: three more rounds on the second build, read, red pictures opened.**
- **A window comes while a hover name shows** (52131507616, KD-507, 566): 4 of 4, all texts read 99 to 364 ms after it stands still, limit 500. In the run before Start's name went by itself once in 8, the pointer still on it: watched.
- **The dock on the left, right and top** (52130346364): S, M and L, all tones, every judged cell reads, lowest 4.6. Two not judged, right in the picture.
- **More texts** (52131528159), 36 cells, 12 red. Widgets with a picked tone 3.7 to 4.4: #527, judged again tonight. Two others:
  - **KD-577, new (S4, but a launch cell, lane 2):** the dock's language sign in Light over dark 4.3 to 4.4, the weekday beside it 5.2. By the letters alone, second build of the 28th.
  - **KD-543's rest (S3, launch cell, lane 4 with KD-570):** the Island's moving bars on Auto over a half light, half dark wallpaper 1.5, limit 3.

**18:48: KD-570, the two versions are drawn** (lane-4/drawings 18ac8ae4, the app's own Island page with the real glass figures, no blur, over the icons of 52122848548 and 52124572892; not run on Windows). Three sheets sent to the core chat, who picks.
- **Light:** both near the bare desktop. A leaves no name behind a line, B 1.32 to 1.36.
- **Dark, A (soft patch per line):** words 5.9 to 13.5, no name left behind a line, glass elsewhere as on the bare desktop. A small smudge on a white document beside the title and along the song's track. Played part of the track 2.86 in one light case, limit 3, to be mended.
- **Dark, B (whole glass denser):** 0 to 61 and 64 % closed, 49 to 61 and 63 % hovered; words 4.65 to 5.8, names behind them still at 3.2 to 3.6 (limit 1.3), the rest of the track nearly gone. For the names it needs 90 %, near the solid look again.
- My advice: A, in all four.
- KD-576 is being built by lane 4: a name is found from the screen's own pixels, not from the icon's square.

**18:52: KD-576, another way than said above:** lane 4 measures each name with Windows' own icon font and counts only the space it fills, for widgets, Island and dock alike; nothing is read from the screen and no name is kept. Agreed. To be shown: a selected icon's long name, file endings, a second screen at another scale.

**18:55: KD-577's mend read, right as read:** [#543](https://github.com/ZemichaelX/kaleodock-app/pull/543) 3e1c3b9e, one commit on 8aa8c870, for the second build of the 28th. "ENG" gets the weight "US" and the weekday already have; glass, tile, ink and size stay. Windows gives the figure. The battery's figure stands on a lens of its own, 5.9 or more drawn, never seen on a real PC.
- In the way's 4 lines with the old rule: the script in tonight's build already asks the new one, so they have to be green.

**18:58: the core chat's pick for KD-570: version A in all four** (closed and hovered, light and dark). Behind the song's track only its own line gets help, no cloud over a document; none at all if the played part has 3 without it; behind the times only as large as the digits. Built with KD-543's bars and KD-576.
- **KD-576 has to be in for the widgets** in the second build of the 28th. Version A for the widgets only if lane 3's round over icons in S, M and L is green before the cut-off, else first thing of the first update.
- Passed on to lane 4 (KD-576 first, then the Island, then the widgets, a commit each) and lane 3 (their cells).

**19:15: the installer of the first build of the 28th is up, TEST BUILD, NOT OFFERED:** run 52129260070, commit 0741a927, artifact 17986412102, 20,003,753 bytes, sha256 2acebd93470853c824ca1e745c77242104d9153b34008ad116af2be1abfb9192. Checks 161192004220 green with nothing red. The build's own tests on Windows still run, the start check begins after them.

**19:21: site [#56](https://github.com/ZemichaelX/kaleodock-site/pull/56) is merged (19:17) and live (KD-467).** Main 5362a653 is file for file the head 5fbee948 I know, 57 of 57 checks green. Read on kaleodock.com: Privacy says "Last updated 27 December 2026", Terms 24 December, home, Privacy, Terms and Docs answer.
- **Not seen as a picture on the live address:** Vercel's protection against bots stops my test browser at the site's style and picture files (403, "challenge"), on the home page and Privacy, at all three sizes. Plain requests get the same files. I didn't work around it. A look with a normal browser is the core chat's.
- Next: the Site Builder's pull request for KD-503 and KD-505 on the new main. It needs its own yes of the owner.

**19:23: KD-576's mend read, right as read, not on Windows yet:** [#544](https://github.com/ZemichaelX/kaleodock-app/pull/544) bf0b4484, one commit on 8aa8c870. Each icon's name is measured with Windows' own icon font; a widget covers only the blocks a name or picture lies behind, the Island asks for the shape that shows. 328 page tests of the glass, the Island and the desk run here, all green.
- For the second build of the 28th once its Desktop icons job shows the measured names on Windows. With a tone picked by hand against the wallpaper a widget still covers all its blocks, meant so for now.
- To watch: the Island measures its lines at each draw while icons lie behind; lane 4 gives a figure.

**The live site as a picture after all:** Vercel lets my browser through now, no file refused. Home at 1440 and 390 and Privacy at 1440 looked at, right, date 27 December 2026. The Site Builder had no refusal either (106 files), so it was my machine's address or many pages in a row. Only Vercel's own firewall page could say whether a visitor ever met it.

**19:25: the core chat saw site #56 live in a normal browser, all right. KD-467 is closed.** Nothing is changed on Vercel's protection.

**19:28: site [#57](https://github.com/ZemichaelX/kaleodock-site/pull/57) 94bcbe9a (KD-503, KD-505) read, right as read,** built and tried here; its checks still run. The owner's own yes is asked for once it is green.
- **KD-578, new (S4, Site Builder, after launch, doesn't hold #57):** in Seven moods, a Scene and straight back within about 0.8 s: the picture left stays whole for 0.6 s while dock, Island and widgets already have the other Scene's colours, so the dock's texts can hardly be read for 0.55 to 0.65 s. 10 of 12 tries at 1440 on #57 (the two at 80 ms only half faded), 4 of 4 on the live site: it was there before. Cause as read: the wallpaper that comes back lies under the one that leaves, and that one starts to fade 0.6 s late.

**19:29: tonight's build (52129260070), the start check, read with its 95 pictures** ([52136285483](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52136285483), job 161214545510): **sound, the only red is KD-511, known, a matter of looks** (a low dark window: the dock stays light; its texts read).
- 5 of 5 starts sound on a desk with over 100 icons, no hang. 6 of 6 starts over a light and a dark window come in the right tone, every dock text reads from the first picture on, apps' icons 0 ms late (KD-515, 525, 549, 550).
- The Island after each of the six starts: song and artist 8.7 or more. KD-571's own round, with the fault put back, runs now.
- Panels 57 to 82 ms, Edit dock 210 (limit 250, KD-565).
- Looked at close: Control Center, language, notifications, hidden icons, clock, Edit dock, both low windows. Nothing new. One picture has a notice of Windows itself in the corner, not ours.
- **Taskbar job, plain: green,** 38 of 38, no stall of the page. The one beside TranslucentTB still runs.
- Lane 3 has KD-576's round ready: 160 widgets with one icon beside each, 149 red on the second build, the other 11 at zero, so zero can be measured. The hovered Island's track has two lines of its own now for KD-570.

**19:30: KD-576, the names' places on real Windows** (Desktop icons job 161216400343 on bf0b4484, picture opened): all 12 names lie inside the place measured for them, a one-letter name takes 17 px and no longer the whole square, asked and measured in 32 ms, at 100 %. My word for the second build of the 28th; the widgets themselves are judged there, by lane 3's 160 cells.
- **KD-570, the smaller help drawn** (lane-4/drawings a60c6660, opened): no cloud under the song's track any more, only its own line; none in Light; the times as small as the digits. Drawn: words 7.2 and more, played part 3.5 and more, no name left behind a line. The 2.86 reported before was the measure's own mistake, lane 4 says. Code not pushed yet.

**19:30: both taskbar jobs of tonight's build are green:** plain 38 of 38, beside TranslucentTB 40 of 40 (161214370761), the frozen Explorer judged in both, no stall of the page. The five desktop jobs run now.

**19:37: KD-571 PASSED on test Windows (the Island stuck in the wrong tone after a start)** ([52138289670](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52138289670), tonight's build, 40 pictures of the ten starts opened by me):
- Fault put back: red in 2 of 2 starts, song and artist 1 to 1.4 and still so after 10 s, over a light and over a dark window. That is what the owner saw.
- Island's page made late, mend in: the first picture is wrong, the next one 1.5 s later is right and stays (8.7 or more over light, 10.6 or more over dark), 2 of 2.
- As installed: 6 of 6 right from the first picture to the last at 10 s.
- The run before it, 52137690021, had four red lines over the dark window. Lane 3 says that was the check's own (bold letters left out). I didn't open that run.
- **Ten starts** ([52137719577](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52137719577)): 10 of 10 in the right tone, dock texts 0 to 44 ms after the first pixel (limit 150), app icons 0 ms late, nothing wrong, nothing not judged. The Island's lowest text 5.1. The ten last pictures opened, dock and Island read in each.
- Still to see on the owner's PC: his own start, as with every mend.

**19:48: KD-570 version A and KD-543 read, [#545](https://github.com/ZemichaelX/kaleodock-app/pull/545) d1722158 on KD-576: right but for one gap, KD-579.** Not started on Windows.
- Pictures before and after opened: the inner shape with its hard edge is gone in all four, the bare desktop shows between the lines. A song's bars over a half light, half dark wallpaper 1.4 before, 3.5 now (lane 4's figure); more glass nowhere.
- A line has a patch only where a name or a picture runs behind it, in the glass's own colour there. A picture is dimmed to 60 % only where a text misses 4.5 on it or a sign 3. 287 page tests and 183 core tests of these parts green here.
- **KD-579 (S3, a launch cell: a name behind the Island's words).** The Island reads off the screen, once before it shows, where a name's letters are. Read before Windows has painted the icons, as can be at sign-in or after Explorer came back, it finds none, and when the icons come the names run bare behind song and artist until the Island hides and shows again. Shown in a test of mine on d1722158 (1 of 1 red: empty reading, icon told later, no patch). Not seen on Windows yet. Asked of lane 4: a name counts by its measured place (KD-576), the screen only says how bright a picture is, and a picture that reads as bare wallpaper counts as not seen. That is also nearer to the core chat's word of 18:58, nothing read from the screen is better.
- 19:48, **found by the Lead, not by me:** in the same head tell() (src-tauri/src/island/look.rs) can give up while it works out a value for the log, after the new look is already marked as sent. With no frame of the Island yet, its page is never told that look: KD-571's fault once more. Checked in the code: right. Lane 4 has it, with a test. I had read that function and missed it.

**19:49: tonight's build, two of the five desktop jobs read.** Win+D 161219532336: 14 of 15, Win+comma NOT JUDGED as always (the runner shows no desktop for it). Full screen 161219532362: green, 15 and 4 cases passed, 10 of 10 red with the fault put back, no stall of the page; a second screen NOT JUDGED as known. In the way, Island pointer and Wallpaper still run.
- **Second build of the 28th** gathered by the Lead: 8aa8c870 with KD-576, KD-539 and KD-577, no clash, each one's own Checks green. Starts after tonight's jobs; waits for KD-570's new head until 22:00 local, then without it.

**20:05: tonight's build, "In the way" (161219532333) read line by line: 982 passed, 27 failed, 28 judged nothing. No new fault of the build in it.** Wallpaper 161219532426: 45 of 45.
- **Settings opened again (2 reds): the check's.** It asks which window lies at the middle of Settings (y 729), where the dock (from 700) lies on top, and waits for ever. Whether Settings comes back behind the dock is NOT JUDGED until lane 2's picture. Under the Island, at the upper edge, it came back right 6 of 6 times in earlier runs.
- **unseen-page-drawn-again (1 red): the check's.** A light flyout of Windows' own Task View button stood open behind the dock, as the case rests the pointer on Windows' taskbar before the start. The same flyout is in this morning's red run (04:50 UTC, guard 72), and in none of the three green pictures I opened. On 8f734e87 it was red for another reason of the check's: Hide Never left on, no window behind. In 5 of 5 runs with the right window alone behind it the dock was right after the redraw.
- **KD-581, new (S4, lane 2 looks):** that flyout can stay open behind the dock when Kaleo starts while the pointer rests on the Task View button. Seen in 2 runs, on test machines. Whether it goes when the pointer moves: not judged, lane 2's next check asks it.
- **Each other red by name:** 13 "name's second line under the clock": the check asks too much, the letters' own line is green in each. 2 comes-dark/light-flat: KD-566, after launch (core chat, 15:46). 2 light picture with a patch of 60: KD-535, after launch. 2 half beside the window 2.45: KD-534, after launch (a light cloud behind "PM" in Dark; the clock reads at 6.6). 3 icon moved: KD-509, after launch (the third, "dragged", to be confirmed by lane 2; dropped with the mouse it is right after 311 ms). 2 search sign: **KD-580, new (S4):** in Dark the rest of a name behind it stands out by 1.32 and 1.37 where 1.3 is allowed; the sign itself has 11 and 9.9 where 3 is needed. The same figures in all five runs since the soft patch. The core chat decides, I propose after launch.
- **Plan agreed by the core chat (20:10):** second build at 22:00, without KD-570 if late; the Island in a build of its own, started by 08:00 on the 28th.

**20:10: lane 2's check mends read, [#546](https://github.com/ZemichaelX/kaleodock-app/pull/546) 4dd3e16639422f335e99c542550bdc89116b421b on 8aa8c870: right as read,** three scripts, no app code, no limit looser, not run on Windows yet. A known red stays red and carries its number, only where it looks like that fault; the last line counts known and unknown apart. The 13 lines of the name's second line are a figure without a verdict. Settings is asked above the dock, has to be in front and where it was, with a picture of the whole screen. KD-581 has its own case. The dragged icon's red is KD-509: a program had moved the icon before the drag.
- **The second build's branch so far:** 4fae106aabf2982a7c0d87b173ddbfc2eddcfbee, put together here again by me from its parts, the same tree. Contains 1af4a437 and aae92bc8, no skip ci.

**20:16: tonight's build 0741a927, its last results read.** All desktop jobs are done.
- **Island pointer (161219532377): green,** look 55 of 55, steps aside 38 of 38, 50 pictures looked at. The NOT JUDGED ones are the known ones.
- **Rest of the texts (52138324302):** 246 pictures, none unjudged, every text reads (lowest: Settings 4.5 and up, the switched-off "Activate" 4.2 to 4.6 against 3). **KD-568 right on test Windows:** Alt+Tab's card has the desk's tone in 4 of 4 on Auto.
- **First start and slow start (52141015506), mended ones (52142646556): right.** Texts read from the moment Windows' bar goes, also with a wallpaper read after 2.6 and 9 s; Edit dock's icons there at 1 s.
- **Widget rounds (52138780000, 52140993127):** red as they should be, KD-576's mend is not in this build. That is their red first.
- **Late icons (52142607798, KD-579):** 4 of 4 judged nothing, two slips in the script; lane 3 mends it.
- **KD-569, the toast in the other tone than the desk, now before the cut-off (S4, lane 5).** On test Windows a light toast stands on the dark moon wallpaper; there the machine's own "Test Mode" text behind it tips it. The app's own rule run by me over Kaleo's 28 real pictures without that text: the toast is Light on a Dark desk on 5 (Stream 01, Code 04, Game 03, Night 03, Night 04). Stream 01 is a Scene's first picture. In the desk's tone it reads on all five with no more glass than today.
- **No finding:** over a window the Island on Auto takes the other tone while Settings or the license window stands where it opens to. It reads that whole place (KD-441), its words read, and it goes back when they close.
- **KD-570 A with KD-543 and KD-579, [#545](https://github.com/ZemichaelX/kaleodock-app/pull/545) b6ec57a6:** right as read, drawings looked at. An icon the screen showed nothing of counts with its whole place. Goes into the second build once its Checks are green. Windows has to show it.

**20:25: second build, its generated table.** The Lead's making of texts.rs differed once on 4fae106a; made twice here on a clean copy it came out as committed. The cause is the clock: the Uptime widget's test text depends on the hour. The committed table stays, nothing in the build changes; lane 4 pins it after the cut-off.
- **KD-579's check (lane 3, late-icons)** is ready and green on tonight's build (52143747356), where the fault can't show. It has not been red yet, so it proves nothing until it ran on d1722158. An installer of that commit is asked for after the second build's start.

**20:27, the core chat's word, passed on at 20:25:** KD-580 after launch (the search sign itself has 9.9 or more, only a trace of a name is left). KD-581 after launch too, unless lane 2's case shows that the flyout stays although the pointer has moved away; that case moves the pointer on and is red if the flyout is still there after 2 s. KD-569 into the 22:00 build only if read and green by then, no build of its own; it rides along if the Island needs the 08:00 build. #545 and #546 in the 22:00 build: agreed.

**20:31: KD-569 read** (lane 5, f00400e0, on the second build's head): right as read. On Auto a toast has the desk's tone, more glass only over a window of the other tone, and turns at once when a new wallpaper changes the desk's. The Design shots' toast check asks for that now, no limit looser. Merges with #546 and #545 without a clash. Into the 22:00 build only if its Checks are green before the start. NOT JUDGED: Windows has shown none of it; a toast that stands while the wallpaper changes has no case yet.
- **#546's Checks are green** (161235593300). #545's still run.

**20:44: lane 3's next rounds on tonight's build 0741a927.**
- **Docks left, right and top** (52144608061): 50 pictures, no red, lowest 4.6. **The Island over a window's edge** (52145631961): right in every half, lowest 5.0, clear again when the edge has gone. **An icon's name when a window comes** (52146344369): 4 of 4, texts read after 252 to 366 ms (limit 500). **"Plenty free" and "Online"** are right now: 4.5 and 5.3 at the lowest.
- **KD-538 once more** (52145631961, picture opened): Windows' "Start" label over an app's icon in the dock, the pointer not on Start. Second time that way. After launch as decided.
- **Mended in the second build, still red here as due:** the language letters 4.3 to 4.4 (KD-577), the Island's bars 1.4 on a half wallpaper (KD-543).
- **KD-582, new (S4, lane 4): small words still just under 4.5 with [#527](https://github.com/ZemichaelX/kaleodock-app/pull/527) in the build** (52144198815). Frost with Light picked on a dark wallpaper: "of 25 min" 4.3, "Memory" 3.7. On Auto over the edge of a half light, half dark wallpaper: the artist in the closed Island 4.4, "No city" 4.3, the date 4.4 and the artist 4.4 in widgets. Clear on a plain wallpaper has none. At the pixels "Memory" has the same ink and ground as "Focus", which passes, so its 3.7 is partly the measure; lane 3 looks.
- **#545's Checks are green** by lane 4's word, #546's too.

**20:45: the second build's head compared: dde7611b** = 55e6c204 (4fae106a + #546 + #545) + the run-only ci.yml. Same tree as my own merge, all seven parts in it. The Lead's full check is green (1978 Rust tests, 4378 page tests). KD-569 goes on top if its Checks end green by 21:05, the head is then checked by its tree; else the build starts without it.
- **Hide on Never over windows** (52144983525, 180 pictures): the dock's texts read in all 88 cells, lowest 6.1. Red: both bars at a start 351 to 614 ms (KD-532, after launch), and grey spots under Start and search over dark Settings (KD-563's rest, after launch; picture opened, the signs read, the spots go with the window).
- **Panels** (52146615536): four starts, 42 to 86 ms, Edit dock 151 to 204.

**20:48, the core chat's word, passed on at 20:46:** the second build starts by 21:15 at the latest, with or without KD-569. KD-582 doesn't hold it: words at 4.3 and 4.4 may stand in the launch table as named exceptions with their figure, S4, first update; a real word under 4.3 stays a red launch cell. So lane 3's answer on "Memory" 3.7 has to be in by 10:00 on the 28th. In that run it is the only word under 4.3 as a line; 4.0 to 4.2 at single letters over a hard wallpaper edge is KD-564.

**20:57: the second build of the 28th runs, with KD-569:** [52148488616](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52148488616), started 20:56, commit 4ca2e367 = b8709b72 + the run-only ci.yml; the tree of b8709b72 is a2d831e5, the one I had compared before. KD-569's Checks ended green at 20:50 (161243840714). The Lead's Rust tests on it: 1980 passed.
- Beside it, never to be offered: [52148550802](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52148550802), commit fa34f02e = d1722158, the Island's mend with KD-579's fault, installer only, so the late-icons case can come out red once.

**21:03: "Memory" at 3.7 is the measure, not the letters (KD-582), shown on test Windows** (52148904238, tonight's build 0741a927).
- The same word in the same Frost at four places a quarter of a pixel apart: 3.68, 4.72, 4.80, 4.39 by lane 3's figure. Measured again by me from the saved picture: the ink of the whole word is the same within 1 % (106.2 to 107.2), the 60 strongest pixels 5.7 to 6.1, the ground 174 at every place. "Focus" beside it: 5.4 to 5.7. The four look the same to the eye. A thin stroke that falls between two pixels counts half in lane 3's figure; many upright strokes in one word pull it down.
- So "Memory" is no red launch cell; it goes with the named exceptions. **The rule from now on:** a word under 4.3 is red until it was drawn at four places, then the middle of the four counts. No limit is changed.
- **Panels' texts** (52146946685): 165 of 165 cells judged, 5 red: the preview's title 4.4 twice (KD-539, mended in the second build) and "Language settings" 4.3 three times, its own colour 5.0 (KD-539 too). **Corrected:** I had counted the second one as done with #527. That brought it from 3.8 to 4.3 only, and nothing in the second build touches it. Lane 5 has it now, by the letters; no build of its own.
- **Every Scene in Alt+Tab** (52147527286): "Default" at 3.0 twice is the check's own fault, it took the light letters over a document for the document. Opened by me: the title reads, about 8 by my measure, about 6 by lane 3's. Mended in the check.
- patch-starts and moving-hand: green by lane 3's word.

**21:06: the widgets over desktop icons without boxes (KD-462, version A), [#548](https://github.com/ZemichaelX/kaleodock-app/pull/548) 0e75ad25: read, right as read. Not run on Windows, so NOT JUDGED.** One commit on the Island's head, so it can stay out. The code is the Island's own; no widget's layout changes.
- **The four drawings opened by me, before and after, Light and Dark:** the boxes are gone, the desktop with its icons shows through as it does beside the widget, every text and button reads to the eye. Lane 4's figures: texts lowest 6.0 in Light and 4.8 in Dark, signs 3.6 and 3.3, a name behind a line at most 1.05.
- **The check that was changed for it:** it asks each line for help over all its letters, stricter than before; it went red with 192 lines on a compass without help. Looser in three places. Words on a solid ground of their own and cut-off words: agreed. **A field you type in is the one gap:** any patch that only touches it is enough. Lane 3 looks at that one on Windows.
- **What it could make worse:** a widget over a full desk looks busier, the month most of all. While a widget is dragged the patches are still those of its old place, so words can run over names until it is dropped and read again. A patch is drawn once a second while a song or a timer runs, up to 21 ms for a big one in the browser.
- **It gets a test installer of its own tonight** (the second build's head + this commit) as soon as its Checks are green, never to be offered. If lane 3's round over icons in S, M and L is green on it, it goes into the build to sell; else it is the first thing of the first update, as decided at 17:34.

**21:10, the core chat's word, passed on at 21:07.**
- "Language settings" at 4.3 is a named exception too, if its mend misses the build. The rule of four places: agreed.
- **The morning build with the widgets over icons (#548): agreed, on three conditions.** The second build 4ca2e367 is read to its end tonight and stays the one to sell if it has no launch red; the morning build replaces it only when every one of its own jobs is read by 14:00. #548 goes in only if lane 3's round is green in S, M and L, the typed field included, and a song or a timer over icons for five minutes stays in the CPU budget. It starts by 08:00; what isn't read and green by then stays out.
- **My reading of the cost:** the page isn't drawn again when the patches are the same, but the whole widget is measured again at every tick, and that is what takes 1 to 21 ms. Asked of lane 4: nothing measured again when a tick changes nothing. The CPU case is asked of lane 3: Now playing and a timer over icons, five minutes, against hidden icons and against the second build.
- **KD-583, new (S4, after launch):** while a widget is dragged, its patches are still those of its old place, so icon names can run behind its words until it is dropped. From the code, not seen on Windows yet.

**21:18: the widgets' tick is mended (#548 eaabf25a), right as read, not run on Windows.** Where only words change and stand in the very same place, only they are looked at and nothing is drawn. Lane 4's figures in the browser over a full desk, for each tick: Timer M 5.1 ms before and 0.5 now, Now playing M 5.0 and 0.7, three timers in L 12.7 and under 0.1; a running stopwatch 28.8 ms a second before and 2.2 now. Its test is red on the commit before. Lane 3's five minutes over icons decide.
- **KD-554 ([#549](https://github.com/ZemichaelX/kaleodock-app/pull/549) 5fdecf2b), right as read:** what lies behind a text is measured again once our own font is there. Four lines and a test. It belongs with #548.
- **The test installer for lane 3** gets both on top of the second build's head, tree 4967d562, and starts when their Checks are green, at 22:40 at the latest.

**21:23: the second build's own Checks are green** (161253660681, 4ca2e367). Its installer is still in the tests on Windows.
- **"Language settings" (KD-539, lane 5, [#550](https://github.com/ZemichaelX/kaleodock-app/pull/550) 3f156602): right as read, not run on Windows.** The link has a darker ink of its own in Light and the glass stays as it is: 51,840 cases before and after, none differs, by lane 5's count. Drawn 4.7 to 4.8, before 4.3 to 4.4. #527 had failed there because the darker ink had thinned the glass with it.
- **Beside it:** "All apps" and "Pinned" in Search read, nothing under 6.9 over a dark window, picture opened by me. "Notification settings" under the bell's list has never been on a picture, as the list was empty; by reckoning 4.3 in Light over a dark window. NOT JUDGED. It gets the same ink, same number, for the morning build.

**21:26: site [#57](https://github.com/ZemichaelX/kaleodock-site/pull/57) (KD-503, KD-505) has my word, head 94bcbe9a.** 57 of 57 checks green, main unchanged at 5362a653. The new check read: 8 of 8, on both widths and both ways, the lowest headline 6.57, the lowest dock text 4.95; on main its cases were red before. It waits for the owner's own yes. After the merge I look at it once on kaleodock.com. The job's limit goes from 20 to 30 minutes with KD-578, as it took 14.5.

**21:28: lane 3's last three rounds on tonight's first build 0741a927.**
- **The toast's tone, red first (KD-569, 52150148892), pictures opened:** a nearly white card over the dark wallpaper and over Stream's Lime discs, while the dock beside it is dark. While the wallpaper turns dark under a standing toast it is grey with dark words until after 1.5 s and right at 3 s; turning light it is right at once. So the second build's green will count.
- **Rest of that round:** 61 of 61 cells green, 72 pages of Settings. Settings reopened: NOT JUDGED, the check minimised it in a way the window refuses. Mended, runs on the second build.
- **Bar change** (52149141607): only known reds, KD-532, KD-538, KD-577.
- **Is Clear as clear on Auto as before?** (52148624415): 34 of 34 judged. One has more glass, the closed Island over a dark window; by the picture a light title bar's edge runs behind it, the exception agreed for KD-557.
- **Ready for #548, red first on the boxes** (52150581759): the song over documents shows 49 and 55 % covered with hard edges. The typed line in a field judged nothing yet, the check measured the whole field; mended, has to judge on the third build. The five minutes for the CPU run now on this build, as the baseline.

**21:31: from the core chat (21:35), out of the log of the owner's PC.**
- **A real sign-out or shutdown is right there** (9c595397, 26 December, 23:27): Kaleo ended in order in about 3 s. Windows ended the watchdog first and it couldn't be started again, as the session was closing; the taskbar, Do Not Disturb and the settings were put back all the same. At the next sign-in, 23:43, the restore entry ran and found the taskbar right. I haven't seen that log myself. The dock's own start with Windows is still open, it was off.
- **KD-584, new (S2, lane 5): after a restart the dock is gone, and nothing says why.** Start with Windows is off by default (crates/core/src/win/autostart.rs), and neither the installer nor the first start mentions it. The owner is asked whether it is on by default. Lane 5 only prepares it; it goes into no build without the yes.
- **Asked for beside the core chat's rules, from the code:** the mark for a first install has to outlast a first start that ends too early; a note of Windows that it is off is never wiped; and once the trial is over, a start by Windows shows the license window one time and then stays quiet, else it would come at every sign-in. The installer's last page says it in one line.
- **The site's lines** are prepared by the Site Builder and go live only with the installer that does it. Site #57 waits for the owner's yes.
- **KD-584, the site's two lines are ready** (kaleodock-site, branch claude/kd-584-start-with-windows, b73e6233): in "Install", first start, and in "Get your taskbar back". Read by me, right. No pull request, nothing live before the owner's yes and the installer that does it. "Updates never turn it back on" has to be shown by lane 5's test first.

**21:33: the owner said yes to both at 21:33 (core chat, 21:36).** Start with Windows is on by default on a first install (KD-584), off stays off; it rides in the 08:00 build if read and green by 07:30, nothing else moves for it. Site #57 is merged by the core chat; I look at it live after that. The site's line for KD-584 goes live for the launch, not before a build with it is the one to sell.

**21:35: site #57 is merged (21:34) and deployed, main dcc1081f,** file for file the head 94bcbe9a I had passed. The home page answers. The forced case for KD-503 and KD-505 runs now from here against kaleodock.com itself; the two close when it has shown it there. The branch for KD-584's two lines stands on the new main (b800e369), nothing live.

**21:36: site #57 on the live page: NOT JUDGED from here.** The forced case came back with 0 of 8, all "error", none a wrong colour: Vercel answers the test browser 403 for part of the page's own files (scripts, a font, icons), so the page never got going. The home page itself answers 200. The same happened on #56 and was the protection against automated browsers; I don't work around it. It needs one look in a normal browser. KD-503 and KD-505 stay open until then; on the same files in CI the case is 8 of 8.

**21:39: the widgets' test installer runs:** [52153799211](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52153799211), started 21:39, commit ab55efb8 = 4ca2e367's code + #548 eaabf25a + #549 5fdecf2b (tree 4967d562, compared). The Checks of both were green at 21:38. Never to be offered; it is for lane 3's round over icons, the typed line and the five minutes of CPU.

**21:40: the core chat's look at site #57 live (21:45), in a tab that stood in the background.**
- **Seven moods, Code to Focus: right.** With 8 of 8 forced cases in CI on the same files, **KD-503 is closed.**
- **KD-505 stays open.** The hero's first pick of 1, then of 2, after a reload: the new ink on the old picture right after the click; the second pick of 1 right. The code writes the ink at once in a hidden tab (src/lib/wallInk.ts, whenWallHalf), which fits what was seen. That a visible page never does it isn't proved.
- **Asked of the Site Builder:** the first pick with the picture's file held back 300, 1000 and 3000 ms, both ways, WebGL and CSS, 1440 and 390, in a visible page; a second pick while the first file is held; the Scene changed in a hidden tab that is shown before and after the file is there; the same with the hero scrolled away. One case with the fault put back has to be red. By the code I expect the tab shown again before the file is there to be wrong. A red one becomes KD-585 with a pull request of its own. None of it holds the app.

**21:51: KD-582, [#551](https://github.com/ZemichaelX/kaleodock-app/pull/551) at 85581e39: right as read, never started on Windows.** Small words in Frost with Light picked get a figure of their own: most widgets go from 66 to 68 % glass to 70 on a dark wallpaper, the words from 4.3 to 4.7 (worked out). Clear, Prism, Dark and Auto are untouched in the code. It merges clean on the second build. Its Checks are running. It may ride in the 08:00 build once green, as the core chat said.
- **What I asked for:** a whole drawing of Next event and Month. They go from 88 to 93 % and are cut off in the drawing. If they look solid beside the rest, they stay at 88.
- **'Memory' 3.7 is settled as the measure,** no change for it. Also closed: none of lane 4's timers has digits of unequal width.
- #548 and #549: Checks and Desktop icons green.

**21:55: the second build's installer is up,** run [52148488616](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52148488616), commit 4ca2e367: artifact 17994985239, 20,020,753 bytes, sha256 60dfdb87c5ef2a1300ca63a74f2cb3dc7e11b863794cc44fe4dd60a05c344376. **Not offered**: nothing of it has been read on Windows yet. Lane 3 runs the Island (closed, hovered) and the icon beside a widget on it first.
- **CPU, first build, 52151357242:** 0.39 and 0.13 % with a song and a timer over icons, 0.69 and 0.38 % without icons, all under 1 %. Lane 3 doesn't trust the figures, the same work came out five times apart (Windows counts in whole clock ticks). It counts the processor's cycles from now on; the baseline comes from the second build. NOT JUDGED until then.
- [#550](https://github.com/ZemichaelX/kaleodock-app/pull/550) at 3f156602 ("Language settings", KD-539): Checks green (161264142703). Lane 5 may still add "Notification settings".

**21:56: KD-585, new (S4, site, from the Site Builder's first trials on dcc1081f; the full 74 cases still run).**
- **Red:** a Scene picked while the hero is scrolled off screen, its picture still loading, the visitor scrolls back first: the headline has the new ink on the old picture, 1.00:1, 0.8 s in the trial, until the file is there. Alt+number does it from anywhere on the page. A pull request of its own, no hurry.
- **A tab hidden meanwhile: right,** lowest 7.37, shown before and after the picture. I had expected this one to be red; a hidden tab draws no frames, so the ink isn't written until the tab is shown.
- **What the core chat saw** most likely came from the screenshot itself, which makes a background tab draw while it still counts as hidden. To be shown by one more case.
- The fault put back came out red in both modes (1.28), so the measure sees it. **KD-505 waits for the 24 cases in a visible page.**

**21:59: #551 at 85581e39 withdrawn by lane 4.** Drawn whole, Next event and Month do look like a solid plate at 93 %. A new head gives the new figure to plain words only; Next event, Month and Clock S stay as in the second build.
- **NOT JUDGED, new line for the table:** the red words of Next event and Month, shown only when a calendar can't be read, in Frost with Light picked: the line 5.1, a button's label 4.2 to 4.6, both worked out. Not made worse by anything. Lane 3 measures it once.
- The second build's start check runs since 21:57, [52155957735](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52155957735); Windows tests 2,104 of 2,104.

**22:10: the second build (52148488616, 4ca2e367), first results. NO PASS YET, a second start check is asked for.**
- **The Island over icons: right by picture** ([52155692651](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52155692651), job 161276728118, 12 of 12 cells, each opened by me beside the icons alone, the closed ones at three times the size). No box inside it, closed or hovered, light or dark; a soft patch at the song's lines only; the played part 4.7 to 9.8 (limit 3), nothing over or under the track. Its red lines are named: the open Island's own tiles (decision of 17:57), a line of 2 to 3 px at the track where a document lies behind it, and a measure that doesn't fit the small closed pill.
- **KD-586, new (S4, after launch, lane 4):** closed, Light, over icon names: the patch at the song's line is up to about 30 of 255 paler than the pill, a faint white cloud. Seen at three times the size.
- **Start check** ([52155957735](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52155957735), job 161277579209, log and pictures): 5 of 5 starts sound, 6 of 6 in their own tone from the first letter. **Two reds the first build didn't have: the app's main thread didn't answer for 3.8 s as the first panel was opened, and that panel, Control Center, took 358 ms** (62 before, limit 200). The stall lies in Windows' WebView by its stack. The machine was slower from there on (dock at 1.5 to 2.8 s, 1.1 to 1.4 before). Whether it is the machine isn't shown.
- **5 NOT JUDGED:** 4 lines on the Clock widget's texts, a window of Windows lay over it, the check's desk; the battery as ever.
- **Both taskbar jobs green, every line PASS** (161277478111, 161277478127), the frozen Explorer case judged in both.
- **Lane 3's mistake, found by itself:** its script moved icons in a way Windows doesn't announce, so Kaleo kept their old places. The red for "an icon beside it" on the Island and the widgets, and the red-first of KD-576, count for nothing until run again. **KD-576: NOT JUDGED.** late-icons came out green on the build with the fault, so **KD-579 is NOT JUDGED** too, until a new case like a sign-in is red there.

**22:12: two mends for the morning build read, both right as read, neither has run on Windows.**
- **KD-584, Start with Windows after a first install, [#552](https://github.com/ZemichaelX/kaleodock-app/pull/552) at 721457f5.** An empty mark is made before the first settings, and only where neither settings nor a license stand; it goes when the dock has drawn, and only then is the entry made, once. A choice in Settings takes the mark away; Windows' own "off" is only read. After the trial a start by Windows shows the license window once, then ends quietly. The installer's last page says it. NOT JUDGED until "License" and "Installer pages" have run on Windows.
- **KD-539, [#550](https://github.com/ZemichaelX/kaleodock-app/pull/550) now at e52f8d35:** "Notification settings" gets the stronger link colour too, and no panel's glass gets thinner by it (0 of 51,840 cases differ).
- **KD-587, new (S4, after launch, lane 5):** with a key that was released or turned off by the site the license window still comes at every sign-in, as today.
- **Asked of the Lead: the morning build as a trial tonight,** second build + #548 + #549 + #550 + #552 + #551's new head, with every job and the two for KD-584. If all of it is green by the morning it is the morning build, already read; what is red comes out before 08:00.
- **KD-584 and the other Windows checks (lane 5, from the code):** none of starting, taskbar-safety, two-accounts and installs expects "no entry" on a fresh install. To look for in the trial's logs: "Kaleo Dock is already running" right after an Explorer restart, which would mean Windows ran the entry again.

**22:14: the 3.8 s in the start check, explained as far as it goes (the Lead, with this build's symbols).** The app's message loop had handed a message to one of WebView2's own windows; no code of ours lies in between. Our helper, a small process of its own that held the thread for only 96 microseconds, didn't come back for the same 3.8 s either, which speaks for a machine that hung as a whole. Same kind as KD-388 (0.5 s, once). Not decided before the second start check, [52157598161](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52157598161), on a fresh machine.
- **KD-588 (S4, after launch, the Lead):** the stall watcher takes its second look on its own clock and notes how long its helper took; the look round gets the build's symbols; at a sign-out the watchdog that Windows ends isn't started again.

**22:16: KD-579 (icons painted late) is no launch cell any more.** The check is green on the second build ([52157133850](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52157133850), 16 of 16) and also on the build with the fault ([52157503031](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52157503031), 24 of 24, with a start before Explorer as at a sign-in). So test Windows never shows the fault, and a green there proves nothing about the mend. What stands for it: a unit test, red on the old code. The look at a real sign-in is line 124 of the real-PC list.
- **The trial of the morning build is being prepared:** 9b5d9d03 = 3c791c25 + #550 + #552, tree d35e2a57, worked out by me too, the same. #551 joins if I have read its new head by 23:15.

**22:21: KD-582, [#551](https://github.com/ZemichaelX/kaleodock-app/pull/551) at fdf0f582: right as read,** never started on Windows, its Checks have just begun. Only plain words in Frost with Light picked ask for more glass (66 to 68 % becomes 70 on a dark wallpaper, words 4.3 to 4.7, worked out). Next event, Month and Clock S stay as in the second build to the last figure, held by a test on 256 greys in eight Scenes; seen whole in lane 4's drawing. It joins the trial of the morning build (tree 6c97ec70 by my own merge) if its Checks are green in time.
- **KD-589, new (S4, NOT JUDGED, lane 4, lane 3 measures):** the red "Remove" in the calendar link form of Next event M and Month, in Frost with Light picked on a dark wallpaper: 4.2 to 4.6, worked out. It shows to anyone with a connected calendar who opens that form, not only when a calendar can't be read, as I had written above.
- **Second build, Win+D (161282369331):** 14 of 15, Win+comma NOT JUDGED as ever.
- **The widgets' test installer is up** (52153799211, artifact 17995880594, 20,018,565 bytes, never offered); lane 3's round over icons begins.

**22:22: the second build's Island a second time ([52157985759](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52157985759), job 161284012078), pictures opened.**
- **An icon beside the Island: right, 4 of 4** (closed and hovered, light and dark), 0 px of edge, nothing covered, the same look as over the bare desk. It was not judged in the first round.
- Over icons as in the first round; 8 of 9 reds are the known ones (the open Island's own tiles, the check's own two on the closed pill, the track's help in Dark).
- **KD-590, new (S4, after launch, lane 4):** after icons were moved while the Island is up, the song's track gets its soft patch over each icon's whole place, so in Light a pale puff sticks out up to about 20 px beside a document. Faint, 6 to 8 of 255; no word is touched. The first round had none in the same cell, as Kaleo wasn't told of the move there.
- **The trial of the morning build:** 6f1cc97c with #551 merged, tree 6c97ec70 as I worked it out; run branch f4cc2c81, its ci.yml the one I read. #552's Checks are green (4,378 page tests).

**22:23: the second build's second start check, on a fresh machine ([52157598161](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52157598161), job 161282784230), pictures opened: no launch red.**
- **The 3.8 s did not come back.** Control Center 76 ms (358 the first time), Clock 73, Search 108, Notifications 78, Language 78, Hidden icons 44. I count that stall as the first machine's, as our own helper process hung there just as long; it stays watched as the second sighting of KD-388.
- 5 of 5 starts answered for 60 s, none hung; 6 of 6 came in their own tone, texts 0 ms later; texts 14.7 to 1 or better over the dark window, 13.7 or better over the light one, right at the start. The widgets' first letters, not judged the first time, are judged now and right.
- Reds, all with a name: Edit dock 252 ms (KD-565, ruled not to hold); a low dark window (KD-511), and with it 1 NOT JUDGED. The battery is NOT JUDGED as ever.
- **New, small: one stall of 255 ms** (reported from 250) in start 4. Kaleo's own code was running, called by WebView; the Lead names it when a machine is free. It doesn't hold the build.

**22:25: the core chat's message of 22:26.** The owner's PC may be used tonight for the second build, on my word only. The trial of the morning build with all jobs: agreed. KD-589: under 4.3 a mend, 4.3 and 4.4 a named exception. The PC round is written: [pc-round-28.md](pc-round-28.md).
- **No word yet.** Still running: Scene wallpaper, In the way, Island pointer.
- **Second build, Full screen (161282369267): right.** 15 of 15 and 4 of 4 cases pass, nothing of Kaleo or of Windows' taskbar over a full-screen window; the old faults put back went red (2, 8 and 2). NOT JUDGED: a second screen, as ever.
- **Second build, toast and Settings (52157271074, job 161281748358, 264 pictures), the ones that matter opened:** the toast takes the desk's tone on Auto, also when the wallpaper turns (KD-569: right on test Windows). Settings closed and opened again, and minimised, is drawn whole, light and dark. The dock's texts over a light and a dark window read in all four glasses and all three tones, lowest 5.0 to 1. NOT JUDGED: 2, one cell of Frost where the script missed the search sign, and the setup's second page. No stall.

**22:27: taken back, the Island over icons is NOT right in the second build.** Lane 3 found it, I had the picture open and missed it.
- **KD-591 (S3, lane 4, by 06:00):** an icon name in two lines is covered in its first line only; the second ("draft 80") runs bare through the song's title when hovered and through the artist when closed, light and dark. Lane 3: 4.5 to 5.5 to 1 in Dark, at most 1.3 is allowed. The song's own words still read. Seen since Kaleo is told where the icons are, on icons lane 3 put 37 px off Windows' own grid. Open: whether it can happen on Windows' own grid (lane 3 checks medium and large icons at 100, 125 and 150 %). The widgets over icons (#548) use the same places, so there it is a launch red until mended.
- **KD-590 is stronger than I wrote above:** not 6 to 8 of 255 but up to 26 by my second measure, 35 by lane 3's, on about 800 pixels. S3 now, mended together with KD-591.
- **KD-592 (S3, lane 4, after launch unless a real PC shows it):** the 255 ms stall was Kaleo working out, on the thread that answers the user, how well words read over the icons' names as the Island came to rest. Named by the Lead from the build's symbols.

**22:28: second build, two more read.**
- **Scene wallpaper (161282369232): right, 45 of 45.** The user's own picture or slideshow is back after Quit, End task, a crash, a hang, both killed, and an uninstall in a Scene. None NOT JUDGED. (Its one WRONG line is the case with the fault on purpose.)
- **Toast and Settings (lane 3's figures):** the toast turns with the wallpaper both ways, the same moment as the picture (0.6 s); on the first build it stayed dark until 1.5 s, so KD-569 was red first and is green now. Settings opened again after minimising reads, lowest 5.1.
- **KD-593, a picture that looks broken (S4 for now, NOT JUDGED, lane 5):** the installer's middle page once stood empty with "Kaleo Dock Setup (Not Responding)" in its title, 1.3 s after the click; the install finished in 10 s. The machine itself hung for nearly 4 s just before. **Does a real PC do this too?** Lane 3 measures it in setup-texts, and step 2 of the PC round looks for it.

**22:33: the widgets over icons (#548) are RED as they stand,** test installer ab55efb8, run [52159251606](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52159251606), job 161288060145, pictures opened. KD-591 on Windows' own icon grid: "41" runs through "Not started", "notes 142" through the calendar's text, "79" under a time. By lane 3's count 39 of 58 widgets in Dark and 5 of 71 in Light have a name standing out over 1.3. Dark S NOT JUDGED. #548 goes into no build before its mend is read and shown on Windows.
- Right there: no box, no plate, the glass as clear as over the bare desk.
- **The Island of the second build on Windows' own grid at 100 %, medium icons:** the names' second line lies at about y 92 to 108, the hovered Island's artist ends at 88 and its track begins at 126, so nothing hits. That is from the pictures; 125 and 150 % and large icons are still lane 3's to check.

**22:40: second build, In the way (161282369250) read, pictures opened. Nothing there can harm a PC.** 989 checks passed, 11 red, 29 NOT JUDGED; the eight hiding cases each 20 of 20; no stall.
- Ten reds have their number: KD-566 (1), KD-535 (2), KD-509 (3), KD-580 (2), KD-534 (2), all after launch.
- **The eleventh, comes-dark-flat, is NOT JUDGED:** the check looked for the dock's glass once, 0.34 s after the case began, and got nothing; 1.2 s later the next case found the dock whole. No picture of that moment. To be judged in the trial's own In the way job.
- After the page is drawn again out of sight (unseen-page-drawn-again) the dock is dark over a dark document; on the first build it stood there pale. That was a launch cell, and it is right on test Windows now.
- **KD-594 (S4, lane 2, after launch):** over a dark document the soft patch left of the bell is tinted dark blue, about 390 pixels, the same on the first build. It seems to take the colour of a letter's coloured edge (a guess); the rule is the bar's own colour.

**22:41: lane 3's widget rounds.**
- **Second build, an icon beside a widget (KD-576), run 52158998335: right in 156 of 160** (14 of 160 before). Four small reds left, 60 to 172 pixels, all Light; lane 3 opens them.
- **Test installer with #548, run 52159251606:** the gap the track's patch cuts into a document is version A as picked, named, not red. **KD-595 (S3, lane 4, part of #548):** the Analog clock's patch is square and cuts the folders beside its round dial, where nothing of the clock stands. Red until it follows the dial.
- **KD-591, the likely cause (a guess until lane 3's next run):** Kaleo measures the names at 100 % on a 125 % screen, because the test machine's scale was changed after sign-in. Then a PC that signed in at its scale would be right. Red for both builds until that is read.

**22:43: causes.**
- **KD-591 is proven on real Windows** (lane 4's draft [#553](https://github.com/ZemichaelX/kaleodock-app/pull/553), job 161293478539): with 125 % set after sign-in the desktop's list still says scale 1 and the screen 1.25, and all 14 names have letters outside Kaleo's box. A PC that signed in at 125 % is not measured yet; lane 3 takes the nearest to it, Explorer begun anew, on 4ca2e367. Two screens with different scales: NOT JUDGED, no test machine has two.
- **KD-590's cause:** the patch under the track grew in steps of 12 pixels past the document. Mend written, not pushed. An icon dragged under the Island while a song plays counts with its whole picture until the Island has hidden once.
- **KD-593 (empty installer page):** lane 5 finds nothing in our installer that runs on its window's thread; the install's own time was as usual. Probably the machine. Stays NOT JUDGED until a second round shows the page whole on this build.
- **KD-596 (S4, lane 5, after launch):** installing over an older Kaleo while another program holds one of its files, the Welcome page stands still for up to 4.5 s after Install before it says which file.

**22:43: the live site, late pictures, the Site Builder's 74 cases in a visible page on dcc1081f: 58 right, 15 red, 1 not run through.**
- One pick with the picture held back (KD-505): 23 of 23, lowest 6.44 to 1. It closes when the one case with a screenshot timeout is green.
- **KD-597 (S3, Site Builder):** two quick picks with the CSS glass, dark to light: the first Scene's picture shows under the Desktop's light ink, 1.22 to 1, 6 of 6. This is what the core chat saw.
- KD-585 (hero scrolled off at the pick): red in 6 of 8, mend green 8 of 8 on its branch.
- **KD-598 (S3, Site Builder):** ink written without its picture: when the file never comes (CSS, after 12 s, 1.00 to 1, and it stays), and in a tab that was given a frame while hidden.
- A tab hidden the normal way while the Scene changes: 16 of 16. The fault put back: red in both modes.

**22:45: the PC round changed to what the core chat may do on the owner's PC:** File Explorer as the only test window, typing and right-clicks in Kaleo's own windows only, no scale change, a song only if one is paused already and can't be heard. So NOT JUDGED there tonight unless there is a light window or a song: the start and the Island over a light window, play and pause. The way back is 9c595397 with its size and digest, not aae92bc8. Site: KD-597 and KD-585 in one PR, KD-598 in it if small, checks green by 08:00 on the 28th if possible.

**22:47: KD-591 is much smaller than feared.** Run 52161334375, pictures opened: with Explorer begun anew at 125 %, as on a PC that signed in at its scale, no icon name runs through a word, in one line or two. It happens only when the scale was changed since sign-in, until the next sign-out. S3; mend at lane 4 for the morning build, else a named exception. So #548 is not red for it any more; it still needs KD-595 (the Analog clock's square patch) and lane 3's round over icons in the right state, S, M and L. The Island and the dock of the second build over names are taken again in the right state first. A docked laptop or a second screen with another scale: NOT JUDGED.

**22:49: site [#58](https://github.com/ZemichaelX/kaleodock-site/pull/58) at a586e680 read (KD-597, KD-585): right as read,** no word yet. It gets a new head: KD-598's small mend goes in, and one thing I read in it: a second pick back to the Desktop while the first file is late seems to leave the ink's wait open for about 12 s, which would keep a canvas that is still warming up hidden. The words stay right there. My word comes after the full table on the new head.

**22:51: every panel's texts on the second build (run 52160465386, 340 pictures, lane 3): no launch red.** Under 4.5, all named: "Language settings" 4.3 (KD-582), "Notification settings" 4.3 and 4.4 (KD-539, so #550 was red first). KD-581 is still NOT JUDGED: the dock stood before Windows opened a preview; lane 2 mends the case for the morning build's run.

**22:53: the word for the owner's PC, for the second build only: YES** (run 52148488616, 4ca2e367, artifact 17994985239, 20,020,753 bytes, sha256 60dfdb87c5ef2a1300ca63a74f2cb3dc7e11b863794cc44fe4dd60a05c344376). Not yet a pass for selling.
- **Island pointer (161282369513): green,** 50 pictures, opened: steps aside 38 of 38, look 55 of 55, lowest text 6.3 to 1. NOT JUDGED 8, all with a number and a place: an administrator's window, KD-461, KD-419 (3), KD-496, KD-441 (2). Its 5-second stalls are the frozen-app case's own.
- Why yes: both start checks sound, the 3.8 s stall not repeated; both taskbar jobs green; Win+D, full screen, wallpaper, In the way and Island pointer read; no red that could cost a taskbar, a wallpaper or a setting.
- Still open on it for selling: the Island and the dock over icon names at the right scale (KD-591), KD-581, comes-dark-flat, the Island's KD-590, and what the owner's PC shows tonight.

**22:53: the trial goes with [#555](https://github.com/ZemichaelX/kaleodock-app/pull/555)** (e4e93f32, read, right: one check script) on top of 6f1cc97c, if it hasn't started yet. The app is the same. It answers KD-581 and comes-dark-flat tonight. KD-594's cause is confirmed by lane 2 from the pixels: the patch takes the blue of Windows' coloured letter edges; after launch, with KD-563's rest.

**22:54: KD-576, an icon beside a widget, second build: 160 of 160 right on test Windows.** The four reds left were the check's: a minute or a line had moved between its two pictures. In the round with #548 the low words in Dark were opened too: all the check's own but one. **KD-599 (part of #548):** "Temp" in the Unit converter M over a document, 4.0 to 1; drawn at four places in the next run, a mend if the middle is under 4.3.

**22:55: [#553](https://github.com/ZemichaelX/kaleodock-app/pull/553) at 74b05aa7 (KD-591, KD-590, KD-595) read: right as read, not final,** one small commit follows. KD-591 was red on the old code on real Windows (14 of 14 names at 125 %) and is green with the mend (19 of 19 at 100 % and at 125 %, job 161296748543). KD-590 and KD-595: NOT JUDGED on Windows. Not in tonight's trial, meant for the morning build.

**22:55: the trial of the morning build runs: [52162978320](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52162978320), head e21269a6** (6f1cc97c + #555 + ci.yml only, checked by me). A test, not offered. In it beyond the second build: #548, #549, #550, #551, #552. The Lead's full check of its code: all green, 1993 Rust and 4382 page tests.

**23:01: [#553](https://github.com/ZemichaelX/kaleodock-app/pull/553) final at a0375d1d, right as read** (KD-591, 590, 595; after a change of a screen it asks for the icons twice, 1 s apart, and nothing at rest). For the morning build once its Checks are green. KD-590, KD-595, the second ask and two screens: NOT JUDGED on Windows.

**23:03: the Island over icon names on the second build, at the screen's scale: right** (run 52162663989, 96 pictures, opened). No name runs through a word, closed 1.01 at most, hovered 1.02, light and dark; an icon beside it changes nothing. Of three red lines two are the check's own, one is 15 pixels of a document's rim (12 allowed), version A. The dock and Windows' own grid with medium and large icons run now.
- **KD-590 is a red cell of the second build:** hovered in Light over documents, pale puffs stand beside the track where nothing lies behind, plainly seen in the picture, 429 pixels. By the launch rule (a patch where nothing lies behind) it is red until the core chat names it an exception. Mended in #553, meant for the morning build. In Dark it isn't seen.
- A stall of 432 ms in one slow start (3.0 s, right after Explorer was begun anew), before the dock was shown: in Windows' own registering for drags. Not KD-592. Noted, seen once.

**23:11: what #548's patches cost: nothing** (lane 3, run 52161906704, song and timer in M, four times five minutes, in turns): 5487 ms of processor time a minute over icons, 5475 without. So they aren't drawn again while a song plays. All four are 2.2 to 2.4 % of the processor by its own cycles, nearly all of it the web view drawing on a machine without a graphics card; Kaleo's own program takes 0.02 s a minute. NOT JUDGED against the 1 % on a real PC with a song playing; lane 3 measures the second build the same way next. The dock on Windows' own grid: NOT JUDGED yet, the check stopped on a missing tray icon and runs again.

**23:20: a candidate for the morning build starts now,** head 16436b08 (the trial's app + #553; the Lead's full check clean, 1994 Rust and 4384 page tests; my own merge gives the same tree). A test, not offered. Early, because KD-590, KD-595 and KD-599 can only be judged on an installer with #553. If it is right it is the build of the 28th; if not, another can still start by 08:00. #553's own Checks still run.

**23:21: the candidate runs: [52166089175](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52166089175), head cc2954e2** (16436b08 + ci.yml only, checked). If more than ten Windows machines would run at once, the trial 52162978320 is cancelled after its In the way, License and Installer pages; the candidate's own jobs judge the rest.

**23:23: KD-600, open, severity not known yet: all 32 small widgets on a dark wallpaper don't stay on screen,** twice of twice on #548's test installer ab55efb8. In run 52159251606 their window was there and gone about 7 s later; in run 52164669979 it didn't come within 30 s. Light S, Dark M and Dark L are fine in both. App or test machine: not known, Kaleo's log of that moment isn't in either run. Lane 3 now runs Dark S alone three times on the second build and three times on ab55efb8, with the whole log. Until then #548 stays out of any build to sell, and the second build has no clean word for selling.
- The rest of that round (Explorer at the screen's scale): no icon's name runs through a widget's word any more (KD-591, by picture). KD-595, the Analog clock's square patch: 11.4 % covered in Light, 24.8 % in Dark, to compare with #553. KD-599, 'Temp': 4.0 again, four places to come.

**23:24: the PC round of the second build 4ca2e367, clicked by the core chat on the owner's PC from 23:01 to 23:22.** No stop reason. Pictures and log lines stay out of the repo.
- **Right on a real PC:** the install over the old build in under 10 s, its middle page whole (KD-593 didn't come), settings and Start with Windows as they were, no license window. Five starts of 774 to 1045 ms, three over a dark window and two on the desktop, the tone right from the first picture. After each Quit the taskbar visible again in 10 to 42 ms by the log, seen whole once. The Island over a full-size dark window, also after 8 minutes of rest. Clear on the desktop: dock, Island and two widgets really clear. Panels 37 to 101 ms, Edit dock 88 to 121 ms eight times (KD-565, 253 ms, is the test machine's only). Menus and previews blurred, apart from KD-601. Quick Alt+Tab right. CPU 0.0 to 0.4 %, average 0.2, with two widgets, a timer and the Island. No UI stall.
- **Panels over 200 ms:** Control Center 208 ms at its very first opening, then 61; some 169 to 238 ms while another panel was still closing, 120 to 159 of it waiting. Noted, no number: a single first opening 8 ms over the limit.
- **NOT JUDGED there:** a start over a light window, a song, the click on an Alt+Tab card, and the taskbar coming up at the pointer after Quit (the tool's own overlay counted as a full-screen app; with a key it came at once). No word yet on icon names behind the Island and widgets (step 6) or on the comparison at the end (step 12).

| Number | Severity | What | Who | Where it stands |
| --- | --- | --- | --- | --- |
| KD-601 | S2 if a buyer's first menu can look so | The very first dock menu after the install: the text of the window behind stood sharp through the menu's right third, in 5 of 11 pictures within 39 s, blurred in between. 0 of 7 in later starts | Lane 4 | **Red, open launch cell of the second build** until its cause is known. By the code, the app's own look at a menu's blur can answer only real, black or can't tell; a part that is sharp isn't one of the answers, so "the blur is real" in the log is no proof against it |
| KD-602 | S3 | One click on the dock's small speaker mutes the PC, while the signs beside it open their panel | Lane 2 | Cause seen in the code (src/tray/Tray.tsx, SoundTile): at the small size and on the left and right edge the slider is gone and the mute button fills the tile. Ruling: there the click opens Control Center, mute stays inside it and on the middle button. Into the morning build only if read and green in time, else first update |
| KD-603 | S3 | Memory 100 MB after the start, up to 155 within 4 minutes and flat for 4 more, with two widgets, a timer and the Island; the budget is 150 | Lane 5 | Read again at 00:05 without widgets. No leak seen in 8 minutes |
| KD-604 | S3 | No arrow for hidden icons, although Windows keeps some in its own overflow | Lead | By design on Windows 11: only icons that Windows shows beside its clock can be read. The guide says it already (docs, Hidden icons, "If an icon is missing"). The app itself says it nowhere: the owner's sentence for Settings in docs/tray-research.md was never built. First update |
| KD-605 | S4 | Over a folder with big icons the dock's app icons stand on the pictures behind and look messy; all signs read | Lane 2, with a drawing | After launch |
| KD-606 | S4 | Windows' label "Show hidden icons" stayed over the new dock until the pointer moved | Lead, with #526 | KD-538's kind, after launch. Seen on a real PC now |

- **KD-590 is a named exception for the second build** if the morning build isn't read by 14:00 (core chat, 23:28).

**23:25: the fallback for the morning build, if #548 (widgets over icons) has to come out:** #553 comes out with it, because its mends for KD-590 and KD-595 are built on it (tried by the Lead commit by commit). The head is then the second build + #549, #550, #551, #552, #555. KD-590 would stay in it, and the exception of 23:28 names the second build only, so the core chat would have to extend it.

**23:26: the fallback is ready as a branch,** claude/build-28o-1798403141, head 30b70e32 (the second build app + #549, #550, #551, #552, #555; #548 and #553 not in it, checked). Not run; no run without my word.

**23:27: the second build over Windows' own grid of icons, medium and large, light and dark: Island and widgets right** (run 52165754078, 48 pictures, opened by me; Explorer at the screen's scale). No name runs through a word: Island at most 1.03, widgets at most 1.07 (limit 1.3). Every title, artist and time reads over names, documents and folders, closed and hovered. The widgets have their nearly solid panels there, known (KD-462). With large icons Windows lays icons over each other because the desk is too full; that isn't ours.
- **The dock: NOT JUDGED.** On this screen no icon lies behind any of its texts. Lane 3 lays a row right behind them next. The owner's screen is 1920 x 1200, where one can.

**23:27: KD-601, lane 4 has read the code: cause not found, no mend.** Nothing in Kaleo can blur one part of an open menu and leave another sharp: menu, clip and blur have one shape, set once, and nothing touches it while the menu is open. So the first page after an update is ruled out by reading. Left: Windows' own composing (a cold graphics cache, a notification) and the picture tool itself, whose overlay lay over the screen. It stays S2 and open. The app's own look calls a menu with no blur at all "real" too, so the log says nothing against it. What decides: where exactly the sharp part begins in the five pictures, the log around it, and the same menu once more by eye.

**23:28: site [#58](https://github.com/ZemichaelX/kaleodock-site/pull/58) at 5d5dfd4c, right as read, not passed yet.** My question was a real fault: 1, then back to the Desktop while 1's picture is held, and the canvas never showed itself in 8 s on 4b7c52a (light). On the new head it shows after 0.27 s, the words right in every frame. The full table comes by 06:00, the checks run. ink-order failed twice on 4b7c52a (one the check's own setup, one "dock dark to dark"), not explained yet; the new head runs it again.

**23:30: KD-603, lane 5's reading: a growing leak isn't shown, a cause neither.** Kaleo asks its pages once to give memory back, 10 s after the last use; a page that draws each second (a running timer) fills up again to what it works with. That fits 100, then 155, then flat, but it's an inference. Nothing new in Kaleo's own process since 9c595397 explains 40 MB; the suspect, not proven, is the graphics part with the soft patches behind texts. The figures of the 26th name no widgets, so it isn't known whether it grew at all. A like-for-like run of both builds is being prepared.

**23:36: KD-602, [#556](https://github.com/ZemichaelX/kaleodock-app/pull/556) at e2ed1aa0, right as read,** 13 page tests red on the old code first. At the small size and on the left and right edge a click, Enter or Space on the speaker opens Control Center, the middle button mutes, the wheel stays. With the slider nothing changes. Checks run. NOT JUDGED on Windows and with real sound. It doesn't stop the candidate: if that is sound, the morning build is the candidate plus this, started before 08:00, and the candidate stays the reserve.

**23:37: KD-607 (S4, our build only): Checks goes red on every branch since 23:19.** A library on Linux, field-offset 0.3.6, was withdrawn by its author; our rule refuses withdrawn ones. It isn't in the Windows app. Mend: 0.3.8 in Cargo.lock, one entry, on a branch of its own; I read that library's change from the published file, clean. The rule stays. The candidate runs on with this named red; the Lead's full check covers the steps behind it. The trial's Checks (161300020779) were through before and are green. #553's Checks and Desktop icons are green.
- **KD-600, lane 4: not found.** The real page with 32 small widgets, 246 patches, in a browser: no loop, no error, drawn after 1.4 s, 6.7 s at a tenth of the speed. In the first run Kaleo may have quit by itself, in the second it was alive for 30 s and never showed the window. Lane 3's whole log decides.

**23:39: KD-608 (S2 until shown otherwise, open): in Dark the widgets' page stopped drawing.** Run 52166707448, ab55efb8, seen once, two pictures the same pixel for pixel: words typed into a note and a to-do never appear, no caret, no help behind the words, so "Trip plan 37" runs through "buy a new lamp". Just before, the check itself had hidden the window for half a second. In Light the same steps are right. Not known: whether the check's hiding is the reason, whether a real PC does it, whether 4ca2e367 does it. It may be KD-600's second run too (a guess). Lane 3 runs it with and without the hiding on both builds.
- **KD-609 (S3): in Dark the calendar sign of a date field is black, 1.4 to 1 (limit 3).** Cause in the code: the field is set to light unless its widget has another tone than the desk. To-dos, Sticky notes, Time until, Trip countdown. The same lines are in 4ca2e367. Lane 4 mends it by 06:00.
- **KD-610 (S4): 3 s after Sort by, the help behind the Island's words covers more than after a fresh start.** Everything reads. After launch.
- The hard edge at the end of the song's track in the same run is version A's own, named.
- **KD-607's commit baeb7c8e read:** Cargo.lock only, right; merges cleanly into both heads. The two heads 8869bf2e (morning) and 316a0529 (fallback) checked: both have #556, the fallback has neither #548 nor #553.

**23:40: the two heads with KD-607 and #556 are right as built:** morning 394bfeb8, fallback 91fb6f3a, the fallback without #548 and #553. Both still get #556's Windows case a5e9947c (the sign clicked, its panel opened; read, right; the mute itself is line 126 on a real PC) and KD-609. Into the fallback only as copies of the commits: a merge would bring #548 and #553 with it. The candidate's Checks (161310015583) are red at the withdrawn library alone, 15 Rust test groups green before it; that red is named. #553's Checks are green on GitHub (161302400041).

**23:40: the heads now, with a5e9947c in:** morning af9fa21f8cf9f79d8c9fb9fa80f8c3f86003f491, fallback 2cc3bd10c856f50ce528569e11f221511a4c1254, both trees the same as my own merges. Only KD-609 is still to come.

**23:43: site [#58](https://github.com/ZemichaelX/kaleodock-site/pull/58) at 5d5dfd4c, checks so far (the Site Builder's word):** 14 green, the rest running, ink-order 7 of 8. The eighth, 390 light Desktop to Game, wasn't set up on the slow machine, so it is NOT JUDGED, not red by measure. The moods case that failed on 4b7c52ae passed. One re-run. If the setup fails again, the check itself (no site file) gets three tries, still red after them, shown red first. The proof run has 18 cases done, none red.

**23:45: KD-608, lane 4's reading, cause not proven.** Not Dark alone and not the hiding alone: the song's widget was hidden the same way and its digits went on. In the typed case the widgets had the keyboard when the check hid them. Nothing in Kaleo hides them like that, so as staged a buyer shouldn't meet it. A buyer can come near it: type in a note, a full-size window over the widgets, back. Lane 3 films that first, on 4ca2e367.
- **KD-600, a gap in the code:** the widgets' window is shown only after the page has drawn two frames, and there is no way round it if none come; the Island has one. That fits the second run, it isn't proven. Lane 4 prepares the way round, red test first; it goes into the morning build only if lane 3's log shows it.

**23:46: CPU, second build 4ca2e367 against #548 on test Windows** (run 52166098848, song and timer, 5 minutes each): 5,540 to 6,434 ms a minute, over icons 5,925 and without 6,078, 2.3 to 2.7 % of the machine; with #548 5,487 and 5,475. So #548 costs nothing, that half of its condition is green. Over the 1 % on a machine without a graphics card. The same runs read 0.06 to 0.32 % by Windows' own clock ticks, which miss short work. The owner's PC gave 0.2 %, and it isn't known by which of the two, so that figure is no proof yet that the budget holds there.
- **The dock over icon names:** on Hide Never nothing can lie behind it, Windows ends the icons' area at the dock's edge and cuts them there (lane 3, run 52167712388). Only a dock that hides can have a name behind it. Lane 3 films that on Always, both tones; NOT JUDGED until then.
- KD-608: lane 3's new mode is next on 4ca2e367. KD-600 runs on 4ca2e367 (52168826736).

**23:49: KD-609, [#558](https://github.com/ZemichaelX/kaleodock-app/pull/558) at 31e45dd6, right as read.** The field's own rule is gone, so it takes its widget's or the desk's tone; the sign goes from 1.5 to 13.6 in Dark (lane 4's measure in a browser), test red first. It goes into both heads, into the fallback as a copy. NOT JUDGED on Windows, the open calendar in Dark included.
- **#556 at a5e9947c:** what the withdrawn library stops on GitHub was run by lane 2 on that commit: 4,401 page tests, types, lint and the readable check clean.

**23:53: KD-600 did not come on the second build** (run 52168826736, 4ca2e367, pictures opened): 3 of 3 starts, all 32 small widgets in Dark over icons, there for all 40 s, shown about a second after their window was made. ab55efb8 with the same case comes after KD-608.
- **KD-538 in the same three pictures:** Windows' "Start" label lies on the dock over an app's icon, 42 s after the start, the pointer far away. Its mend (#526) hides a window of Explorer's right when the taskbar hides, so I don't want it in tonight. S3, after launch as decided; the core chat is told.
- **A hole in the Lead's own full check, found by the Lead:** two copies of the code shared one build folder, so its local Rust results of tonight (30b70e32, perhaps 16436b08) prove nothing. GitHub builds from scratch, so the second build, the trial and the candidate are not touched: the candidate's Rust there is 1,995 passed, 0 failed. Both heads are being checked again in one copy, and both get GitHub's Checks through a draft: [#559](https://github.com/ZemichaelX/kaleodock-app/pull/559) for the morning head, a second one for the fallback.
- **The heads now, all in, read by me:** morning c6edc1b13ff066f06b3a253ccddda69bf563dda1, fallback 56523ccdc2101fa8a1b7238ab5e95678625b54ea.
- **The trial's installer is built, Checks green:** artifact 17998524618, 20,026,113 bytes, sha256 7644df0b606aa12642b886314fe502183ebb457e5a04193feb59408d672422d2. A test build. Its start check is queued (52169712059).

**23:55: KD-603, the two builds side by side (run 52167473733): NOT JUDGED for what we asked.** The test machines drew solid surfaces, so no glass and no help behind words, and the case over icon names didn't start. What was read, two widgets and a timer over an empty desk: 9c595397 70 MB at most, 44 at the end; 4ca2e367 73 and 42. No step between the builds without glass. Lane 5 has mended the script; the second run waits for room.
- **KD-611 (S3, checks only, lane 5):** very likely the Performance job measures memory with solid surfaces too, so its memory figures say nothing about the glass a buyer has. After launch in the checks; until then the owner's PC is the only place where memory with glass is known (100, then 155 MB).
- The fallback's checks-only draft: [#560](https://github.com/ZemichaelX/kaleodock-app/pull/560).

**23:57: KD-608 (S2) is real, comes with #548 only, and its cause is found. The second build does not have it.** Page-draws, six cases each, both logs read: 4ca2e367 stood still in 0 of 6 (52169131615), ab55efb8 in 3 of 3 with an icon behind a widget in Dark (52169280952), also when the check never hid the window. The fields didn't even take the letters.
- **Cause (lane 3):** a widget can have two layers of help since #548. Each measures the words of a text field by setting them again in its own layer, and each took the other's measuring for news, without end. The page of all widgets stands still.
- **Mend: [#561](https://github.com/ZemichaelX/kaleodock-app/pull/561), 7b28a541, one line. Right as read;** I ran its test: 2 red with the old line, green with the new one. NOT JUDGED on Windows yet. The Island has two layers too but no text field, so it can't happen there.
- **The trial and the candidate both have the fault and can't be sold.** The candidate is cancelled. The morning head gets the mend and its full run starts tonight instead of at 08:00. The trial goes on for what it can still show (KD-584, KD-581, memory).
- My words of earlier tonight that a buyer shouldn't meet KD-608 were wrong for #548: typing in a note over an icon in Dark was enough.
- KD-600 has very likely the same cause; not proven until lane 3's run on ab55efb8 is read. Lane 4's way round is parked for the first update.

**23:59: KD-600 is #548's as well, the second build is free of it.** ab55efb8 with 32 small widgets in Dark (run 52169698432): the widgets' window was made and never shown, 3 of 3, Kaleo ran on. 4ca2e367: right 3 of 3 (52168826736). Very likely KD-608's loop; the proof is the same case on the morning build with #561.
- **KD-612, new (S3, after launch):** Kaleo doesn't notice when the page of its widgets stands still, nothing in the log for 40 s.
- KD-611's mend is a draft, [#562](https://github.com/ZemichaelX/kaleodock-app/pull/562), for after launch; its memory baseline was set on solid surfaces.
- The morning head is 676fd83360d203bf95c00a77e8c3315ecf23c918 (c6edc1b1 and #561), looked at, right; its run starts when the page checks are green.

**00:00: KD-608, checked a second time by lane 4 in a browser with the real page:** without the mend no answer in 4 of 4 cases, Light M among them, so it isn't Dark alone; with #561 all five cases run, nothing drawn again afterwards. Lane 4 reads the mend as right too. Windows still has to show it; lane 3 adds Light S and M there.

**00:01: a correction to 23:27, lane 3's own finding.** In run 52165754078 the cells called "Always" were on Never as well: the helper that puts out the widgets sets the dock back. So the grid was judged on Hide Never only, eight cases twice. Island and widgets stay right there. **The dock on Hide Always over icon names is NOT JUDGED** on any build at the right scale; the dock run of tonight (52169850122) had the same fault and says nothing. Mended, and the check stops now if the dock isn't on what it should be; it runs next, both tones. I had opened the 48 pictures and didn't see that the two halves were the same.
- KD-538 on 4ca2e367: 3 of 3, the pointer didn't move for 42 s. The next run moves it and says when the label goes.
- KD-607's own Checks are green, deny included (#557). #556's are green up to the withdrawn library. Lane 4 finds no other way for KD-608's loop to close.

**00:06, 28 December: the trial's start check is sound** (e21269a6, run 52169712059, 95 pictures, 24 opened by me): 5 of 5 starts answered for 60 s with a Scene change and two hovers. Panels 46 to 77 ms, Edit dock 224 (up to 250 is fine). Right tone over a light and a dark window 4 of 4, lowest text 13.7. No stall.
- One red, named: KD-511, the dock stays light over a low dark window with 70 % glass; every text reads, 7.5 or more. After launch. The second build's check couldn't judge that case, the code is the same, so it stands on its list too.
- This doesn't make the trial one to sell: it has KD-608, which this check can't show. From the next version on the start check types into a widget over icons.

**00:08: the core chat's ruling of 00:12. #548 and #553 come out of the build to sell, also with #561:** a mend that could stop every widget was found four hours after it was written, and nobody has lived with it for a day. Widgets over icons, with #553 and #561, is the first thing of the first update, after a full round of its own.
- **The morning build is the fallback, 56523ccdc2101fa8a1b7238ab5e95678625b54ea:** the second build and #549, #550, #551, #552, #555, #556, #557, #558. Checked by me: all eight are in it, #548, #553 and #561 are not. Its full run is ordered now, before everything else on the Windows machines; the trial gives way when its jobs come. Every job read by 10:00, so there is time for one more.
- Named exceptions for it: KD-590, and KD-591 (only after a change of scale).
- If one piece is red, that piece comes out. If it isn't read by 14:00, the second build 4ca2e367 is sold, without Start with Windows by default.
- KD-601: no second try tonight. The first menu after the morning build's install on the owner's PC is looked at in eight pictures. No launch cell as long as nobody can show it again. KD-603 is read there in the morning too.
- From the PC round, late: step 12 right, settings and widgets as before but for one counter. Step 6: no icon stands behind the widgets there; the hovered Island over one document in Light reads, the document's name showed beside the words. CPU was read by eye in Task Manager, 17 times.

**00:15: the morning run has started, 52172500922, at 00:14:37,** head 16dba13bfe569d807820a7f9175ad833225e4c19 = 56523ccd and the run-only ci.yml. Checked by me: nothing else differs, #548, #553 and #561 are not in it, no tag. All jobs. A run on 676fd833 (52172324326) had been started a minute before by an order of mine that the ruling had overtaken; cancelled before any machine built it.

**00:16: what the 0.2 % CPU of the owner's PC counts** (lane 3's answer; the part about Task Manager is from press reports, not from Microsoft's own page): on an up to date Windows 11 the Processes page shows Windows' own accounting of processor time, not cycles. So it compares with our 0.06 to 0.32 % on the second build (run 52166098848), not with the 2.3 to 2.7 % by cycles of the same run. Both are under 1 %.
- Windows' accounting misses much of the work done in very short bursts, and the test machine draws with its processor as it has no graphics card, so the real cost lies in between. No figure by cycles from a PC with a graphics card exists: open.
- A better reading on the owner's PC than by eye: Task Manager, Details, column "CPU time" for the six Kaleo Dock lines, noted once and again five minutes later with a song and the timer on.

**00:17: KD-609's own checks (#558) are green to the end.** Lane 4's list of what is in the build to sell agrees with mine. KD-595 (the Analog clock's hands) can't show in it, as it needs #548. Still NOT JUDGED on Windows from lane 4's work: KD-609 with the open calendar, KD-582's words; both are in lane 3's round on the new installer.

**00:18: setup's pages with "Kaleo Dock starts with Windows" are right on test Windows** (trial e21269a6, job 161327235615, green; pictures at 100, 175 and 200 % opened by me). The Finish page says it and where to turn it off, whole at every size from 100 to 200 %. 250 and 300 % NOT JUDGED, the machine has no such mode. The morning build has the same pages and runs the same job again. Whether it really starts with Windows, and stays off when turned off, is the License job's to say; it runs.

**00:18: every widget in S, M and L on the second build, Clear, with Dark, Light and Auto: the words read** (run 52170544961, 1685 texts, each drawn at four places a quarter of a pixel apart, 124 pictures, 15 opened by me).
- No word's middle is under 4.3. One at 4.45: the 23 in the small Month widget on Dark, a named exception (KD-582). 62 more fall under 4.5 at one or two places only.
- The panels for a tone picked by hand look right in every size, one per block of text. On Auto the glass is clear and has no panels. Words over the wallpaper's petals on Auto are the weakest to the eye, known (KD-564, after launch).
- NOT JUDGED by four places: nine short ones, five day numbers of Month and Date, three commas, a dash. Their neighbours in the same colour and size read. 'Empty' at 1.1 at one place is the check's own.
- NOT JUDGED: Frost, it runs now. The same round runs again on the morning build.
- The start check now types into widgets over icons. It counts only once it has come out red on the build with KD-608.

**00:23: two things under 4.3 on the second build** (lane 3's round 52170575250 on 4ca2e367, 166 pictures, four opened by me and measured again).
- **KD-510 is wider than we had it, S3 now, lane 4, a red launch cell:** on Auto in Clear, what a new user gets, over a flat middle grey wallpaper (#808080) the widgets' small words are faint: 3.0 to 3.7 to 1 as drawn at one place, 4.2 to 4.3 by their own colour, limit 4.5. 77 of 142 texts in S, 80 of 199 in M, 82 of 198 in L. To the eye they read, weakly. With Light picked by hand the same words on the same glass have a stronger ink and read, so the ink is the cause and no more glass is needed. The big figures, the closed Island and Auto over a dark ground are right. Which wallpapers fall in that band is asked. The first note of 27 December had only "Focus", at 4.39 to 4.43.
- **KD-582 on the second build:** Frost with Light picked, six cells under 4.3 in four words (4.05 to 4.25, the middle of four places). #551 mends them and is in the morning build; there they are judged. The second build would need an exception.
- **KD-589, the red "Remove":** 5.1 to 1, right on the second build, no exception needed.

**00:24: KD-584, Start with Windows from a first install, is right on test Windows** (trial e21269a6, License job 161327235472, read by me: green, nothing NOT JUDGED).
- A first install starts with Windows once its dock has been there. A first start that ended before that makes no entry and leaves it to the next.
- Turned off as our Settings do it, and turned off as Windows does it: off after a restart, an update and a reinstall that kept the settings. An uninstall leaves no entry. An update from an older version's settings makes none.
- Trial over, started with Windows: the license window comes once, with the taskbar there. The next time Kaleo ends by itself after 5.2 s, no window, the taskbar as Windows has it. By hand or with a saved key the window comes as ever.
- Limits: another build than the one to sell, whose own License job still has to say it. The restarts are the app started again as Windows would, not a real sign-in; that is for the owner's PC. The cases have never come out red yet; lane 5 is asked for a cheap way.
- KD-510, lane 4: the band is a flat or nearly flat wallpaper of about grey 123 to 133, and a little beside it. A photo has it only in parts. The app counts the ink as a colour and not that small letters come out paler. The morning build has the same.

**00:26: the dock over icon names on Hide Always is right on the second build** (run 52173357036, both tones, medium icons, 12 pictures, six opened by me at full size). This time it really was on Always: "hide always" is in the log, and the script stops otherwise.
- Every one of the seven texts at the right end has a name or a document behind it. Behind the letters nothing of them is left, 14 of 14. Lowest contrast 8.3 in Light, 13.2 in Dark. The help is soft and only at the texts; between them pieces of the names stay, as decided.
- With that the correction of 00:01 is settled for medium icons. On Never Windows itself keeps the icons above the dock. NOT JUDGED: large icons right behind the hiding dock.

**00:33: typing in widgets over icons works on the second build, everywhere it was tried** (run 52173816984, 31 pictures, six opened by me). KD-608 and KD-600 are not in it, as read from the code.
- Six cases with a note and a to-do: every new word is in the field and in the picture, 6 of 6. The same six stopped three times on the build with #548.
- As a buyer does it: a full-size window over the widgets for five seconds, away again, then typed on. Right in Light and in Dark.
- Eight small widgets over icons: Dark right. Light NOT JUDGED for the picture, as the same number stood there already; the check types another one from now on.
- KD-609: the open calendar of the date field in Dark reads, light on dark, and its sign has 12.5. But Windows was in light mode there. With Windows in dark mode, where the sign was black, it is still NOT JUDGED; that comes on the morning installer, which has the mend.
- KD-510 is measured next, at four places over three greys.

**00:39: KD-510 reaches further than one grey** (lane 4's count with the code of the build to sell, nothing of it seen on Windows).
- The band where a small word on Auto in Clear is under 4.5 by its own colour is about grey 99 to 141, widest around 106 and up. The first word, 123 to 133, was too narrow. The app stops adding glass when the ink's colour has 4.5, and small letters come out a little paler.
- Kaleo's own pictures have it in parts: at the top left of Night 13 of 110 widgets in M, 2 in L; one on Chill; none there on Focus, Create and Code, but elsewhere on them up to a fifth of the places. Not counted: Game, Stream, Desktop and Windows' own pictures. Lane 3 measures the worst ones on the morning build.
- The mend is ready on lane-4/kd-510-ink, not in any build: the full ink instead of the fainter one, no more glass. 2216 cases red without it, none with it. It changes how a widget's labels look beside another's. Not started on Windows. Lane 4's advice is the first update, mine too, unless a middle of four places comes out under 4.3 on one of Kaleo's own pictures.
- The Lead's local full check of 56523ccd is green, 15 steps. The run's own Checks count, they run.

**00:40: the core chat's ruling of 00:43 on KD-510.** A named exception on one condition: the app's own tone rule is run over all wallpapers Kaleo ships, those of Windows 10 and 11, and Windows' row of solid colours. None in the band, or only colours nobody gets without picking them: exception, S3, first update. A Kaleo wallpaper or a Windows default in the band: launch cell, mended by the ink alone, no more glass. The mend is prepared either way; it rides only if the morning build has to be made again for another reason and is read by then, and starts no build by itself. The list of exceptions goes to the owner in the morning in plain words, this one too.
- Lane 4 counts, lane 3 draws the worst ones on the morning build. "In the band" is taken as: the middle of four places under 4.3, as 4.3 and 4.4 are named exceptions already; the count at 4.5 stands beside it. By lane 4's first count, at 4.5, Night and Chill are in it.

**00:40: the morning run's own Checks are green** (52172500922, on the commit with the build to sell): fmt, clippy, all tests, deny, TypeScript. The installer is still being built.

**The typing check may count now, it has come out red** (run 52174567323 on the widgets test build ab55efb8, log read by me). In Dark with icons behind the fields the page stood still in 3 of 3 cases: the fields kept the old words and nothing new was drawn (KD-608). Without icons and in Light it drew on. In two more Dark cases the widgets weren't there 8 s after the start (KD-600). On the second build all of them were right. From the morning installer on, the start check types a note and a to-do over icons in Dark.

**00:50: the trial is through, nothing new in it** (52162978320, e21269a6, with #548; not for sale, for the update). Ten jobs green: Checks, build, both taskbar jobs, License, Installer pages, Scene wallpaper, Full screen, Island pointer, Win+D. "In the way" (161327235529, log read by me): 1000 passed, 11 red, each with a known number for after launch (KD-566 twice, KD-535 twice, KD-509 three times, KD-580 twice, KD-534 twice), 28 judged nothing (KD-404 12 times, KD-479 9 times, KD-484 3 times, KD-496 1 times, KD-514 3 times).
- **KD-581, Task View's flyout behind the dock, answered:** it was open before the start and was gone by itself once the dock was there, before the pointer moved (lane 2, from the pictures); it was gone after the move too. The dock was light for the first 0.36 s, then dark and right. So it stays after launch, as ruled.
- comes-dark-flat, NOT JUDGED on the second build, is judged here: every text reads, the tone is right; only the thicker glass for 1.2 s, KD-566, known.

**00:51: KD-510 confirmed at four places on Windows** (run 52175547177 on the second build, Auto, Clear, S and M; the morning build has the same code).
- Dark grey side #707070: 118 of 345 texts under 4.3, lowest 3.7. #808080: 144 of 347, lowest 3.0, half of them at 3.7. #909090: 139 of 344, lowest 3.4. It's the small words: heads, second lines, day letters. Big words, numbers, dock and Island read. The edges of the band aren't found, all three greys lie in it.
- A word comes out at 0.86 of what its colour has (one in ten under 0.83). So one that the app reckons at 4.5 is 3.9 on the screen; it needs 5.3 to 5.5. Lane 4 counts Kaleo's and Windows' pictures with that.
- **The mend, lane-4/kd-510-ink at 434babc35, read by me, right as read:** a widget on Auto whose small words would come out under 4.5 as drawn gets them in the full ink; no glass, no patch is touched, picked tones, Solid, dock and Island are left out, a red or amber word keeps its colour. NOT JUDGED on Windows. In no build.

**00:57: a Kaleo default is in KD-510's band, Focus's own wallpaper** (lane 4's count with the code of the build to sell and the owner's nine real files; reckoned, not drawn yet). By the ruling of 00:43 that makes it a launch cell.
- What a buyer gets without choosing anything is right: no word a Scene's own widgets normally show is under the limit, the lowest about 5.6 on Focus. One exception: Next event in Focus, its red words while a calendar is being linked, 4.48 at 100 %, 3.35 at 150 %, reckoned.
- Widgets a buyer adds: on Focus 115 of 309 (kind and size) have at least one word that would be under 4.3, at 125 % 188, at 150 % 224. With the ink 24, 14 and 20. On the other Scenes 2 to 22, at 150 % up to 71 on Code; the Desktop's own picture 1. The count runs high, it takes every word a widget can ever show at its worst spot; the drawn figures come next, and lane 3 draws seven cells on Windows.
- **KD-613, new (S3, lane 4):** in a widget that has help on Auto a state's word, green or red, gets no patch: the core reckons it in the full ink, the page keeps its colour. Drawn 3.0 in Currency converter L on Focus at 150 %, 3.9 at 100 %, Exchange rates L 4.0 to 4.1. In the build to sell. Its mend is prepared apart from the ink.
- The ink mend, 434babc3, is green in full on lane 4's machine: lints, 4407 page tests, 1995 Rust tests. Not started on Windows.

**00:59: KD-510 on Kaleo's nine default pictures, drawn** (lane 4 in Chromium with the sell build's page, patches and ink, times Windows' 0.86; these replace lane 4's first count). Of 309 widgets a buyer can add, those with a word under 4.3 at 100 / 125 / 150 %, and what the ink mend leaves:
- Focus 36 / 41 / 176, left 11 / 8 / 19. Chill 8 / 10 / 10, left 5 / 7 / 6. Game 0 / 2 / 15, left 0 / 0 / 1. Night 0 / 3 / 0, left 0 / 2 / 0. Stream, Code, Create at most 1. Both Desktop pictures none.
- The Scenes' own widgets, what a buyer gets without choosing: none red on all seven at all three scales, lowest about 4.85 on the screen. Only Next event's red words while a calendar is being linked.
- **The ink alone doesn't bring Focus to zero.** Left are green and red words (KD-613) and small words that have the full ink already and still come out at 3.6 to 3.9, as "Mail" or ":3000". Only more help at the letters would lift those.
- The library's 65 other pictures, picked by hand: reckoned only and too high, 7 have none, 24 more than 60. Windows' solid colours, picked by hand: on ten of 24 nearly every widget has a faint word; the 24 values are from memory, NOT JUDGED until read off a Windows PC. Windows' own pictures: NOT JUDGED, prepared.
- NOT JUDGED: all of it on Windows. Lane 3 draws seven cells.

**01:12: the morning installer is there.** Run 52172500922, head 16dba13b (56523ccd plus the run's own ci.yml), artifact 18003093087, 20,025,559 bytes, sha256 676cc7acdab2a309c372e0bdec8a443f4fb4cc228f6a32bab9bdb88c1d6ff600. Build and Checks green. Both taskbar jobs and lane 3's start check are running. No pass yet.
- **KD-613's mend read, lane-4/kd-613 at 52e42722:** a green or red word takes the ink in a widget that has help on Auto, as it already does on the panels of a picked tone. It isn't a patch, as I had asked: one strong enough would be seen. It takes the colour out of changes in price, build status and the like, so it's the core chat's to decide; my advice is the first update.
- What is left under 4.3 with both mends, drawn in Chromium: Focus 6 / 3 / 13 of 309 at 100 / 125 / 150 % (Screen time M "Mail", Port monitor M ":3000", Weather L "18°" the lowest, 3.6 to 3.7 on the screen), Chill 3 / 1 / 1, Game 0 / 0 / 5, Night 0 / 2 / 0, Stream, Code, Create one each at one scale. The list by widget and word is with me.
- More-texts on the second build, 36 of 36 cells: "of 25 min" 4.0 on the edge of a half light, half dark wallpaper on Auto, at one place only; four places on the morning installer.

**01:12: KD-510 is there on Windows too, on Focus's and Chill's own wallpapers, one word a widget** (run 52178309779, second build, 1920 x 1080 at 125 %, seven of lane 4's worst cells, each at the app's own first free place and at four places; pictures opened by me).
- Red, three: Contrast checker M on Focus ":1" 3.7; Screen time L on Chill "7:00 PM" 3.45; Focus timer L on Chill "of 25 min" 3.75. Each is the one word that crosses the dark edge of a stone; every other word of those widgets reads, and by eye these do too, only weaker. All three are in the faint ink, so the ink mend is for them.
- Right, three: Exchange rates L (lowest 5.6), RSS feed S (5.2), On this day M (5.4) on Focus. There the browser's count was too dark a picture.
- NOT JUDGED: UV index M, the word lane 4 meant wasn't in it; what it showed has 4.5 or more.
- A small word comes out at 0.77 to 0.88 of its colour here, a little less than over flat grey.

**01:13: correction to the entry above.** Exchange rates L on Focus is not simply right: Windows is told of a row as a whole, so its percentages weren't judged by themselves. Lane 3 measured them by hand in the same pictures, at four places, up to 0.4 off: "-0.3%" about 3.8, "+0.1%", "-0.5%", "+0.2%" 4.1 to 4.2, "-0.1%" 4.4 (KD-613, green and red words). UV index M: "11 AM" about 3.9, "3 AM" and "7 AM" 7 or more. On this day M: the years 4.6 to 5.2, right. All NOT JUDGED by the check, estimates only. So lane 4's count was nearer than I wrote.

**01:17: KD-584's check has come out red where it has to** (run 52179002081, lane-5/first-install-red a173a396): "Every case was red where it has to be, and no other", 14 cases, 7 of them against the second build without KD-584 and 7 with the fault put in. The job itself shows red, the script's own end code, no finding. Never shown red: "the uninstall leaves no entry" and "the taskbar is as Windows has it". Still to come: License and Installer pages of the morning run, and a real sign-in (line 123).

**01:19: what a second run with the ink mend alone would still leave** (lane 4, 434babc3, the nine default pictures, drawn in Chromium, times Windows' 0.86): widgets of 309 with a word under 4.3 at 100 / 125 / 150 %: Focus 7 / 4 / 15 (without it 36 / 41 / 176), Chill 3 / 1 / 1, Game 0 / 0 / 6, Night 0 / 2 / 0, Stream 0 / 0 / 1, Code 1 / 0 / 0, Create 0 / 0 / 1, both Desktops none. Against the list with both mends only Currency converter L and Exchange rates L come back, their green and red percentages (KD-613). The three words red on Windows are out of the red with the ink in the drawing; not seen on Windows. KD-613's own branch is green in full.

**01:21: the morning build's start check is sound** (run 52178838917 on installer 18003093087; log and pictures read by me). 5 of 5 starts answered for a minute with a Scene change and two hovers, none hung, each gave Windows' taskbar back. Panels 50 to 77 ms, Edit dock 168 (limits 200 and 250). Tone over a light and a dark window right 4 of 4, no late change of tone in 6 of 6. Lowest text 8.7. Typing in a note over icons in Dark is drawn, also after a full window lay over it.
- One red, KD-511 (low dark window), known, after launch. NOT JUDGED: battery; typing in the small widgets in Dark, Windows told of no field there, page-draws judges it next.
- 32 small widgets in Dark over icons (52179359353): there from the first second in 3 of 3 and never gone, KD-600's fault isn't in this build.
- KD-538, Windows' "Start" label: stays while the pointer rests (40 s), goes once it moves or clicks.

**01:21: the morning build, both taskbar jobs green, logs read** (161351073222 and 161351073232): 38 and 40 cases, every one passed, none red, none NOT JUDGED. Quit, End task, a panic, both processes killed, Explorer frozen or restarted, the trial's end, uninstall: Windows' taskbar came back each time. No stall over 250 ms, no crash but the one the test makes itself.

**01:24: typing in widgets is right on the morning build in every case** (page-draws, run 52179871835, nothing red, nothing NOT JUDGED; log and pictures read by me). Drawn on in 6 of 6, Dark and Light, with and without icons; after a full window in both tones; eight small widgets take a new number and show it in both. So the start check's open case is judged. KD-609 right on Windows with Windows itself in dark mode: the date field's sign is light and its calendar reads. The nearly solid boxes behind widget words over icons are there, KD-462, named for the first update.

**01:27: the morning build, Win+D red once, KD-614, new (S4, lane 2, after launch)** (161356138827, log read by me; 13 of 15 cases passed, Win+comma NOT JUDGED as always). "Show desktop" in the dock's menu, clicked a second time so that the windows come back, 1 of 2: for one picture, about 6 ms, all five widgets stood over a window that had just come back, then under it again. The app took Windows' half finished order for the desktop coming up and put it right 45 ms later. Nothing stays wrong, no taskbar in it. Not from one of tonight's pieces: the code is the same in the second build and the trial, where the same case was green, two ways back each. So once in six. Win+M's twenty extra times: none.
- **Installer pages green** (161356139104, log read by me): 220 lines right, none red, none NOT JUDGED, with the last page's line on Start with Windows (KD-584).

**01:29: site #58, the proof table is complete** (head 5d5dfd4c, the Site Builder's local build, one frame at a time, every frame read; not read by me frame by frame). 112 of 114 right, the two red are the old fault put back on purpose; lowest 6.44. Extras 12 of 12, two more quick clicks 4 of 4. The live site (dcc1081f) has 8 of 20 new cases red, 1.0 to 1.7 for up to about a second after quick clicks through the Scenes: KD-585, KD-597, KD-598, all right with #58. **KD-505 closes:** its one case that had timed out is right on the live site's code, 7.45. Still open: the pull request's own checks, one job ended in its setup error (KD-578's kind), one waits; one re-run when it's done.

**01:30: a gap in the morning run, found by lane 2: it has no Design shots job.** It was started for the build and the desktop jobs only, as the second build's was. So the design pictures and KD-602's own case (a click on the sound's sign alone opens its panel) have not run on this code. The Lead starts them now as a run of their own on the same commit, 16dba13b, on my word; about an hour. Its installer is never offered.

**01:31: the gap is bigger, my miss: the morning run is not a full run.** It was started like the second build's, for the build and the desktop jobs plus License and Installer pages. Besides Design shots it leaves out Smoke, First start, Performance, Scenes, Songs, Do Not Disturb, Clipboard history, Edit dock, Apps in the dock, the Windows taskbar tile, Page process recycle, Starting card, License path, Dock behaviour matrix, Drag magnify, both Glitch watchers, Memory beside recycle. Earlier I had named six kinds as not run, that was wrong. The whole set last ran on aae92bc8, 26 December (51997978748); there Songs, Edit dock, Glitch watcher, Dock matrix and Design shots were red. The order is a full run, so the Lead starts the missing jobs now on the same commit, at most ten machines, to be read by 10:00.

**01:33: a second gap, found while looking what the last whole set had shown: mends marked "before launch" on 26 December that are in no build, not on the after-launch list and that I hadn't told the core chat of.** Checked by commit against 56523ccd: out.
- **KD-463 (S2 until Windows shows otherwise, lane 2, #463):** an app or a browser video fills the screen, Win+D, the desktop comes and the dock stays away, so there is no taskbar. By reading only, never run. Lane 2 runs its cases against the finished morning installer now, one machine, before anything else.
- KD-489 (S3, #489): the menu key opens no menu, on Start and all that has one; the mouse does. Seen on test Windows and known on the owner's PC.
- KD-476 (S3, #483): a file dragged off the File shelf whose network drive has gone can hold the dock up to about 21 s, by reading. KD-477 (S4) with it.
- KD-469 (S3, #474): with an overlay up, a hidden dock can't be brought out over a window as big as the screen that isn't maximised.
- KD-474 (S3, #481): a song that starts under a message loses its four seconds in the Island. KD-450 (S3, #468): Focus' timer can't be ended.
- S4: KD-454 (#473), KD-243 (#475), KD-458 (#535). A wish: KD-464, the bar's corners (#465).

**01:33: License green on the morning build** (161356138763, log read by me): 85 cases, none red, none NOT JUDGED. So KD-584, Start with Windows, is right on test Windows in the build to sell; a real sign-in stays open (line 123).

**01:34: the missing jobs run now:** 52181846179, head 1983f149, the code of the build to sell plus a run-only ci.yml (checked: nothing else differs, no tag). Design shots, Scenes, Do Not Disturb and with Windows stalling, Smoke, Edit dock, First start, Starting card, Clipboard, Performance, Apps in the dock, taskbar tile, Songs, Dock behaviour matrix, Memory beside recycle, both Glitch watchers, Drag magnify, Page process recycle, License path. The eight kinds read in 52172500922 are left out; the memory soaks, the Update job and what the dock over a window costs are not in it. Last job expected about 04:45. Its installer is for tests only.

**01:35: Full screen green on the morning build** (161356138728, log read by me), none red, its FAIL lines are the faults put back on purpose, 12 of 12 caught; its one "a second screen" NOT JUDGED is the known one. It has no case with Win+D over a full-screen app, so it says nothing on KD-463.

**01:40: widgets' texts and panels are right in every size on the morning build** (word-places, run 52180693157; S, M and L in Clear with Dark, Light and Auto, 1,671 texts at four places; log and eight pictures read by me). None under 4.3. One named exception, Month S in Dark, '23' 4.45 (KD-582). Seven short ones NOT JUDGED at four places: three commas, one dash, three day numbers. The panels of a picked tone are crisp, nothing is cut off and nothing hangs outside its widget, so the core chat's date for them, the evening of the 28th, is kept in Clear. The other three glasses and KD-510's wallpapers aren't in this round.

**01:42: In the way read on the morning build** (161356138776, log read by me): 999 right, 12 red, 28 judged nothing, no stall. Eleven are the known ones (KD-566 twice, KD-535 twice, KD-509 three times, KD-580 twice, KD-534 twice). The twelfth is a hair: Dark picked, the edge of a half dark, half light wallpaper under the clock, an icon's name behind it, 1.31 where 1.3 is the most; the clock itself has 12.72. The trial had 1.29. I put it to KD-580, after launch; in the picture the clock reads and no name can be made out.
- **Scene wallpaper green** (45 of 45, log read by me). Of run 52172500922 only Island pointer is left.

**01:45: KD-463 is real, on the finished morning installer** (run 52182344160, lane 2's Win+D cases, sha256 of the file checked; log and pictures read by me). A borderless window over the whole screen that Windows doesn't minimise, Win+D: the desktop is up and there is **no dock and no taskbar, 7 of 7**, still none after 20 s.
- It ends with Win+D again, the Windows key, the dock's own keys, or when the window ends (dock back in 1 to 19 ms). It doesn't end with the pointer at the edge, a click on the desktop or on a widget.
- A video in full screen in Edge is right, 7 of 7: Windows minimises it. A window that is always on top: NOT JUDGED, Windows leaves it over the desktop. No real game tried. Not new in this build by the code; the second build (4ca2e367) not run.
- **S2, a launch cell in my eyes: "Never leave the user without a taskbar".** For the core chat. Meanwhile a candidate is prepared: 56523ccd + KD-510's ink (434babc3) + #463, a test build until the core chat decides; #463 has never run on Windows.

**01:47: the candidate's plan.** Lane 2 pushes 434babc3 + #463; the Lead checks that nothing else is in it, builds, and runs Full screen with the Win+D cases, the start check, both taskbar jobs and Win+D first, the rest behind them; a red without a known name stops it. By the Lead's reckoning everything is read by about 06:30, at the latest push 05:30 for 10:00. The Lead read #463 with fresh eyes: no stop. Two cases go in before I call it right (Explorer restarted while the desktop is shown; hide on Always and In the way), and one question to answer first: whether a live wallpaper's window could keep the new guard awake all day.

**01:52: site pull request 58 has a real red, no word for it yet.** Its re-run of the ink-order job set every case up; one is red: 1440 wide, Light, Seven moods, Focus to Game: the dock wears light text for three frames while Game's dark wallpaper comes in, and had read dark on Focus before the press. The text stays at 5.37 or more, so it's the order that is wrong, not the reading. Seen in 2 of 3 runs with this pull request's changes, in none before (the Site Builder's count). The other 56 checks are green. The Site Builder looks for the cause; nothing is pushed or merged until I've read it.
- KD-510: the check on the morning build at 125 percent (52183716269) and the count over Windows' own wallpapers and colours (52183718680) run, stopped at 03:15 at the latest.

**01:56: every panel, menu, the previews and the Island read on the morning build** (panel-texts, run 52182614830: 11 surfaces over five backgrounds in Auto, Dark and Light, Clear, 340 pictures; log and a sheet of 44 pictures read by me, menu, language panel, previews and notifications at full size). None red, none NOT JUDGED.
- Lowest: menu 4.6, language 4.7, previews 4.7, notifications 4.7, search 4.8, Island open 4.9 and hovered 5.1, clock 5.3, hidden icons 5.4, Control Center 6.7. Edit dock's switched-off Undo 3.3 (limit 3).
- **KD-539 is right on test Windows** ('Language settings' and 'Notification settings' 4.7 and more, 4.3 before): neither needs an exception on this build.
- By eye only: previews' titles over a window's words. Not shown here: the battery, the other three glasses.

**01:57: the candidate's head is 0b28eb1d** (lane-2/kd463-on-ink): 434babc3 + #463 + the wider Win+D check. Read by me: its app code is line for line the ink plus #463 and nothing else, two files' conflicts were import lines and a comment. Green at lane 2: formatting, lints, 1,987 Rust tests, 4,407 page tests. Never on Windows. The Lead builds it now; it's a test build until the core chat decides.
- The wider check (a window with a minimise box, the way back five times with a limit of 100 ms, the window ending meanwhile, all three hide settings) goes once over the morning build first, to be red.
- Two screens can't be shown on the machines: real PC list.

**01:58: 0b28eb1d is held back, before its build.** Lane 2's own reading, asked for by the Lead and me: a window that fills the screen and is kept under the desktop on purpose, a rare kind, would keep the new guard on without a game and would also silence Windows' own word on a real game, so the dock could lie over it. I had read the code as fine; I missed this. Red test and mend are being written, new head by about 02:40; the check gets the case with Explorer restarted too. 10:00 still holds.

**02:07: put right: "In the way" was not wholly read.** I had read its first step and its summary line; its second step, "Windows over the dock, off it, maximised and minimised", stopped at once with "the dock's glass was not found", so its ten cases of 20 tries each never ran on the morning build. Lane 5 found it. In the trial all ten were 20 of 20. By the script the check asks once, too early (**KD-615**, the check's own, lane 2). The job is run again on the same code; until then those ten are NOT JUDGED.
- **Island pointer green** (161356138800, log read by me, every step): 38 and 55 right, none red, no stall, 7 NOT JUDGED that belong to a real PC. So 52172500922 has ended, with two red jobs, both named: In the way, and Win+D (KD-614).
- From now on I check the result of every step of a job, not only its summary lines. Lane 5 goes through this run's steps against the two builds before it.

**02:08: the morning run compared case by case with the trial and the second build** (lane 5): beside KD-615 one small hole: Win+D's red case, "Show desktop" in the dock's menu (KD-614), stopped at its first way back, so its second round judged nothing. The candidate's Win+D job judges it anew. Everything else printed the same cases as before. Lane 5 does the same for 52181846179 and for the candidate.

**02:10: the site's red has a cause, and by the Site Builder's proof it isn't pull request 58's** (**KD-616**): after a jump down the page the Seven moods desk can still stand on Game when the check presses Game, so the check measures a change that never happens. Seen on the live build too, once in 8 runs on a slowed browser; the pull request doesn't touch that code. Open: does a visitor ever see the desk stuck there, or does only the check's stopped clock do it; a batch of runs with the clock running tells. The check's mend (set up again when the desk isn't there yet, said openly in the log) goes up after that, by 06:30, once it has shown that it still catches the old fault.

**02:12: the candidate's new head is 1b5a19dc** (lane-2/kd463-on-ink), read by me, go for its build. New since the one held back: a window counts as "under the desktop" only if the dock had seen it have the screen before; red first in tests, both ways. Never on Windows.
- **The wider check over the morning build** (52184681805): 24 red, 23 of them the app's, one the check's own (mended). It settles which windows do it: a full-screen window **without a minimise box**, every time, with Never and In the way alike, and with Always the pointer at the edge brings nothing. The same window with a minimise box, and a browser's video, are right.
- Not judged: a window always on top; the CPU at rest with a window kept under the desktop on purpose (first update, lane 2); one rare corner stays by reading: a second game started over the first one's shown desktop.
- KD-615: in-the-way.ps1 waits for the glass now, on the same head.

**02:18: Frost with Light picked over a dark and a grey desk reads on the morning build** (run 52184466040, on 52172500922's installer: 1,107 texts at four places; log and two pictures read by me). None under 4.3 by its middle; four were under it on the second build. The step is red because it takes 4.5 without exception: seven named exceptions of KD-582 stay between 4.3 and 4.45 (Date M and L 'W', Time zones M 'Here' 4.3 the lowest, Next event S 'Paste your secret iCal link', Calculator L 'Percent'). Two commas NOT JUDGED at four places.
- KD-589's red 'Remove' 5.1: right on test Windows. Closed Island in Frost and Clear over both: 5.1 at least.
- To the eye: Next event, Month without a calendar and the Recycle Bin are clearly brighter than their neighbours in this one look (223 against 181). Readable, uneven, S4, goes with KD-582's rest after launch.
- On Auto over the grey, KD-510 as before.

**02:18: KD-616 is a visitor's too, small: S4, after launch.** On a slow computer, a visitor who changes the Scene right after the page loads and jumps down to Seven moods sees that desk on Game for 1 to 4 s before it fades to the right Scene (16 of 16 runs on a slowed browser; at normal speed right within 1 s, 6 of 6). It rights itself, the words stay readable, and the live site does it too, so it isn't pull request 58's. The Site Builder's figures. The check with its mend has the old fault red again (1.84 and 1.54) and will load the desk first; new head to come.

**02:20: setup reads and answers on the morning build** (setup-texts, run 52186902919, green, ten pictures; log and six of them read by me). In Windows' light and dark mode every live text 10.5 or more; switched-off buttons 3.1 to 3.2 (limit 3). **KD-593:** while installing, the window answered all 212 times it was asked, the longest wait 45 ms, done in 17 s: right on test Windows. The last page in these pictures is a reinstall's, so it has the short text; the first install's, with "Kaleo Dock starts with Windows", is green in Installer pages. Closed Island in Frost with Light: 8.5 over a light window, 6.9 over a dark one.

**02:21: KD-510 is a launch cell by the core chat's own rule: Windows' default wallpapers are in the band.** Lane 4's count with the app's own rule (run 52183718680, log read by me; reckoned from colours, one of 309 widgets and sizes at a time where a new one lands; "too faint" is a little strict).
- Windows 11's light default picture, 100/125/150 percent: a word too faint in 95/60/78 of 309 without the ink, 17/20/26 with it. Its dark one 19/42/78, then 9/32/48. Windows 10's: 58/39/64, then 16/20/18. Another pair of default files, from the Windows 11 machine: 26/25/35, then 17/17/15, and none at all for the dark one.
- Kaleo's pictures: 66 of 74 have at least one such widget, 63 with the ink, but far fewer widgets each. Seven of the nine first pictures stay with at least one.
- Solid colours: 23 of the 24 we know. The row itself still has to be read off a Windows PC.
- **Measured on the morning build** (52183716269, 125 percent, middle of four places): ten words under 4.3, in Focus Contrast checker M ':1' 3.7, Month S 3.9 and 4.05, Week number M 3.85, Break reminder L 4.2, Date M 4.25; in Chill Screen time L and Focus timer L 3.75; in Game CPU M 3.9 and 4.0. Two more red lines are the check's own (Water '0', Eye rest '20'). 17 lines NOT JUDGED, the check had no calendar; mended.
- The Scenes' own widgets aren't among them; it needs a widget the buyer adds. The mend, the ink alone (434babc3), is in the candidate; what stays goes to the owner's list with names.

**02:24: what stays of KD-510 with the ink, by lane 4's reckoning, for the owner's list.** On the nine first pictures at 100, 125 and 150 percent: 332 places without the ink, 54 with it, in 41 widgets and sizes; most on Focus (29), then Chill (8) and Game (7). The Scenes' own widgets have none (lowest about 4.7).
- Most often: Recycle Bin M 'Delete for good' 4.1 (only after a press on Empty bin), Currency converter L and Exchange rates L, the day's change in green or red, 2.5 to 4.0, the lowest of all; Week number L 3.8; Date M 4.2. The others once each, 3.6 to 4.3.
- KD-613 would end the money words on Focus and Game (54 places to 49) and take their green and red away there. Not in the candidate; the core chat decides.
- Cause of the rest: the app stops helping at 4.5 by colour and Windows draws it at about 0.84 of that. After launch: aim at about 5.4, ink first, then the soft patch, no more glass.
- For Windows' own pictures only the counts are known, no names. Reckoned, not measured.

**02:26: the rest of the texts in all four glasses, as on the second build** (more-texts, run 52187217957 on the morning installer, 36 of 36 cells, each at one place). The dock's lowest 4.5 in all four. Open: Focus S 'of 25 min' 4.0 on Auto where a half and half wallpaper's edge runs through the widget, as on the second build; it's drawn at four places right after rest-texts. Named: the closed Island's artist 4.4 there, 'No city' 4.3, 'Sun Dec 27' 4.4.

**02:27: the site's pull request 58 has a new head, 00c2c348**, only its ink-order check changed (diff read by me: a case that isn't set up is set up again, three tries, each said in the log, after three red; what it measures is as before; the old fault still red at 1.84). Its checks run, about 80 minutes.

**02:29: the candidate builds: run 52188259592**, head baf9e48da77f3f2356682cff87648c0e1a2f46ed = lane 2's 1b5a19dc plus a run-only ci.yml (checked, no tag). Order: both taskbar jobs and Full screen, then Win+D, the start check beside them, then the rest. The Lead's full checks on 1b5a19dc are green. A test build until the core chat decides.

**02:39: "In the way" is read in full on the morning build now** (161373637261, the same code run again, every step looked at): the ten cases that hadn't run are green, 20 of 20 each (the dock starts to leave after 161 ms in the middle, comes back after 838). The other step is as before: the same twelve reds, all named (the 1.31 again, so KD-580 it is, not chance), 28 NOT JUDGED. So every job of 52172500922 is read; red by name: KD-614 in Win+D and those twelve.

**02:42: the Dock behaviour matrix on the morning code ended early** (161375776032): 18 scenarios 20 of 20, then alt-tab-mouse and alt-tab-dead red as in every whole set (**KD-492**, **KD-493**: the test machine loses the keys, also without Kaleo), and there the script stops, so 36 scenarios after them (drag and the rest) didn't run. Lane 3's own run of the rest was 36 of 36 on the code of 26 December; it's run again on the morning installer now and on the candidate's later. NOT JUDGED until then.

**02:43: my miss, bigger than the others tonight: no build of the 28th has run on Windows 10's kind of shell.** Its last whole round was on 24 December (51535071778 and the runs around it), about 770 commits ago. We sell for Windows 10. The run is started by hand only, so no "full run" ever holds it, and I didn't notice. Asked of the Lead now, on the morning installer: smoke, the taskbar safety cases and the first start first, then apps, tray, Do Not Disturb, corners, Island and design; also a PC without WebView2 (last green 25 and 26 December). The candidate gets the first three itself. Everything on Windows 10 is NOT JUDGED until these are read. It stays a shell like Windows 10's (Windows Server 2022), not a real Windows 10 PC: that is line 6 of the real PC list.

**02:44: correction to the entry above, the run number was wrong.** 51535071778 is a build only. The one whole round on Windows 10's kind of shell is 51508815439, 24 December, 04:24 UTC; its logs read now:
- First start, Apps, corners, Island pointer green; the tray green in later runs of that day.
- Taskbar safety: all 35 cases passed in ten minutes, then the step never ended and the job was cut at 60 minutes, with a watchdog of ours left running. To see again: the script's end, or a watchdog that stays.
- Red: smoke ("Widgets under a maximised window rest"), Do Not Disturb (three cases, the clock doesn't see Windows' own switch), Design shots. Sorted by lane 4 on that day or not, I don't know; the new round shows it.

**02:49: Windows 10 again, the hang of 24 December has its cause: the check, not the app** (lane 5). The step stood inside a case of its own, "Uninstall with Explorer frozen for 15 s": the script started the uninstaller through the frozen Explorer. Mended the same day (9b23909d, in the morning build's scripts). So my "all 35 cases passed" was 35 printed, not all of them: that case and "Uninstall with 'Also remove my settings'" were never judged on Windows 10's kind of shell. In the run that goes on now (52189952099: smoke, safety, first start, on the morning installer) they're counted by their own lines.

**02:49: and one more thing I read over in that log:** a case was red on 24 December, "Explorer frozen for 10 s when the dock ends". By its own words the case couldn't happen there: the taskbar was already on screen while Explorer was frozen, twice. So that night on Windows 10's kind of shell: 35 passed, one red (not judged in truth), two never judged. All three are read by their own lines in 52189952099.

**02:50: site pull request 58: its ink-order job never ran on 00c2c348**, it hung for 20 minutes while GitHub fetched the code. No result, so no pass. The Site Builder pushes the sturdier set-up now (baa0e72, script only; 8 of 8 on the fix, the old fault red at 1.84 and 2.00), and all checks run anew, about 80 minutes.

**02:52: a second red on 00c2c348, the site's speed check** (161381028381): the home page on a laptop answers a click after 392 ms (limit 300), 14.3 frames a second. The same site code had 224 ms and 23.4 an hour before (5d5dfd4c), and 224 to 280 in the green runs of the last day, so a slow machine is the likely reason, not shown. The next head's own run decides; red again on that line is a finding.

**02:52: KD-617 (S4, found by lane 3, pictures seen by me): in some starts the closed Island's letters are a little soft, for that whole start.** They stand half a pixel sideways, so each stroke is spread over two. rest-texts 52187949477 on the morning installer: 2 of 12 starts; over all pictures lane 3 holds 13 of 163 starts, the first build and the second build included, so not new. It still reads. The figure misses only with Light picked by hand over a dark window: the artist's name 4.2 (Prism) and 4.4 (Clear), where a sharp start has 6.7 to 6.9; on Auto far above.
- Suspected and not shown: the pill's content is centred by half its own width, which can end between two pixels (Island.css, `translate: -50% 0`). Does a real PC do it too: not known. Line 127 of the real PC list.
- 4.2 is under 4.3, so by the rule it's red until the core chat calls it an exception. Asked. No mend tonight: the cause isn't shown.

**The same run, the rest of it:** 266 pictures. Alt+Tab 4.7, Settings 4.6, the dock over windows 5.0 or more in all four glasses, toast 6.8, tooltip 5.0. Two red lines: a toast that stands while the wallpaper changes still had the old ink after 0.6 s and was right at 1.0 s (4.1 at the lowest in between). A moment on a slow machine; named under KD-569, after launch.

**'of 25 min' is right:** at four places on the half and half edge its middle is 13.6; 4.0 was one unlucky place (edge-words 52189871398, 56 texts, none faint, two named exceptions).

**02:56: docks on the left and the right side read on the morning build** (side-texts 52190296269, green, 50 pictures): lowest 7.4, the clock on the right side in Light and on Auto; the half and half edge 4.6. The same as on the second build. Lane 3's next rounds go on the candidate once its first results are read.

**02:56: the first start on Windows 10's kind of shell is right on the morning installer** (161388965288, log read): seven starts, fresh, cold and warm, about 100 looks each after the taskbar went; never a moment without the dock or the taskbar, no stall. The taskbar goes 0.8 to 1.6 s after the start, as on 24 December and as on Windows 11's shell. Smoke and the taskbar safety cases still run.

**03:00: smoke on Windows 10's kind of shell, on the morning installer** (161388965270, log read): install, start, Quit, End task and uninstall right, the taskbar back each time; Settings from the dock's menu right, ten of ten. Red in one script, covered.ps1, as on 24 December. By my reading it's the check: it noted the work area while the taskbar still had its room at the start, and later waited for that figure. The work area at the end is the dock's (698 of 768). Lane 4 confirms or refutes. Until then three cases are NOT JUDGED there: the dock hides itself and gives its room back, it stays and takes it again, Explorer restarts with widgets on the desktop.

**03:04: taskbar safety on Windows 10's kind of shell is green for the first time, on the morning installer** (161388965272, log read by me, every step): 38 cases, every one passed, none NOT JUDGED, ended by itself after 11 minutes. In it, by their own lines, the three that had never been judged there: the app ends while Explorer is frozen, an uninstall while Explorer is frozen, an uninstall that removes the settings too. Quit, End task, a crash, both processes killed, Explorer restarted, auto-hide kept, the trial's end: the taskbar came back each time. Still to come there: beside TranslucentTB, apps, tray, Do Not Disturb, corners, Island, design, and covered.ps1's rest.

**03:04: on the red in covered.ps1:** lane 5 and the Lead read it as I do, from the same log. One correction to my entry: it's the same script as on 24 December, not the same place. Then it stopped at the first F6; that and all the keyboard cases pass now. Lane 4 mends the script; the three cases behind it get a run of their own.

**03:13: KD-617 has a likely cause and is S3 now, not S4** (lane 4). The Island's words are centred by half their own width and so stand on a part of a pixel. In Chromium at 100 percent every change of song left the letters soft, as long as that song played (over 90 changes); at 125, 150 and 175 percent never. So a buyer at 100 percent may see it with every second song or more. Not shown on Windows yet: lane 4 writes the check (one change of song, 100 and 125 percent), red on the candidate's installer first.
- The mend is one line in the Island's style, c8a36580 on lane-4/soft-letters, read by me, no more glass; its picture before and after seen. It moves nothing tonight; it rides only if a build has to be made again anyway, else first update.

**03:14: Design shots on the morning code are red, one group of it open** (161375776116, 2,429 right, 27 red; read by lane 5 and by me, pictures of the red ones opened).
- **KD-618, new, open (S2 if a buyer can see it, not known yet): the Island on Auto in Light picked its look with too little help seven times,** 3.99 and 4.01 with 30 % glass, 4.42 with none, by the app's own reckoning, just after the dock went to the top edge over the test's busy light wallpaper. Everywhere else in the run it helps its letters when the glass isn't enough. Not measured on the screen. Lane 4 looks first: why, whether it's ever on the screen, whether only with the dock at the top.
- The check's own: five looks where the hard edge of the test wallpaper's own shapes counts as "stands out" (1.3 is for names and words), and Alt+Tab's black blur, red in every whole set.
- No fault: two Islands over the Stopwatch widget; the widget's word is covered, its sign shows, the Island's letters read at 6.1 (version A).
- NOT JUDGED: seven Island looks never read (KD-443); the Next event widget and the Island's next event, as GitHub's file server answered 503 to the test's calendar.
- **The message's tone right for the first time in this job** (KD-569, 36 of 36).

**KD-617, taken back in part:** I called lane 4's mend right too early. It rounds to a page pixel, which at 125 percent is 1.25 on the screen, so it can still land between two (lane 3). And lane 3's 13 soft starts were at 125 percent with no change of song, lane 4's at 100 percent after one. Two ways to the same fault, or two faults. No mend is ready; first update.

**03:15: Design shots, the count set right** (lane 5, and the list agrees): eight Island looks were never read, not seven, and nine lines are the check's own. So 27 = 7 open (KD-618) + 8 NOT JUDGED (KD-443) + 9 the check's + 2 over the Stopwatch + the switcher. Also NOT JUDGED, KD-539's last piece: the link "Notification settings" under a list of notifications; it only stands there once Windows has given access. Line 128 of the real PC list.

**03:17: site pull request 58 on baa0e722:** the speed check is green again, 216 ms on the home page (392 on the run before with the same site code), so that red was the machine. Ink-order is red once more and measured nothing wrong: 7 of 8 cases right, all four of the Seven moods; the eighth gave up before its first press, as the slow machine hadn't drawn the hero's picture after 9.5 s. The Site Builder's set-up now waits longer (52c18c6, script only, old fault still red at 1.00). The last push for it tonight.

**03:19: I called one red the check's own and it's the app's: KD-498** (lane 3 put it right). On a PC that draws its blur black, Alt+Tab as the very first thing of Kaleo's shows dark titles on near black. I had found it myself on 26 December, and it is in the build to sell. How a buyer gets there, read in the code of 56523ccd:
- Kaleo's Alt+Tab is off at first, and its only switch is in Settings. Settings looks at its own blur 0.9 s after it opens and once more 0.9 s later; black, it writes that down and Alt+Tab is solid from then on. That half is green in this same job (Settings found it black twice, the first menu after it solid). An update doesn't bring it back: Alt+Tab begins solid until another popup has shown a real blur.
- What is left: somebody switches it on and closes or covers Settings within about two seconds, or the graphics driver or Windows turns the blur black later. Then it is unreadable until a menu, panel or tooltip has been open for about two seconds.
- S3. The mend is #491, four lines, not run on Windows, one small conflict. My advice: a named exception, first update. The core chat decides, as it is text nobody can read. Dark was never tried: NOT JUDGED.

**03:20: KD-498, my reason put right by lane 3, the advice stays.** Two lines of mine were wrong. The switch is also in the dock's own right-click menu, not only in Settings. And Settings often can't tell that the blur is black: over a dark or a middle grey wallpaper or window it never does, however long it is open. Better than I wrote: one look at a menu, panel or tooltip that has stood for 0.9 s is enough, and it is remembered. What is left, all only on a PC with a black blur, by the code: Alt+Tab with a Light card (a Dark one has light titles and reads) before any menu, panel or tooltip ever stood for 0.9 s, or on a start after the blur has turned black. Lane 3 adds the Dark case to the check. Nothing of it into the candidate.

**03:21: KD-618 is the check's own, no fault of the app.** Lane 4 drew the test's wallpaper again and the app's rule gives the three figures to the last digit: 3.99, 4.01 and 4.42 belong to accent signs the Island doesn't have (a sign needs 3, and the line counts it times 1.5). The log line names the faintest of all texts and signs of the whole app. What the closed Island does have on such grounds: words 7.7 or more, signs 3.0 or more, reckoned over 26,000 grounds. My limit and lane 4's: that Island was not measured on the screen in this run; every Island that was, reads at 4.93 or more. The mended check has to read it from the screen, first update.
- **Put right:** for two of the five "stands out" looks (cases 3 and 14) the saved picture is green; the red look itself was not saved. I had written that I had opened the pictures of all of them. That it is the wallpaper's own edge there too is likely, not shown.
- **KD-619, new, S4, after launch:** with a widget at the top middle, right behind the closed Island, the widget's sign and rim run through the Island's words. They read, 5.7 or more.

**Windows 10, smoke, on the morning build's own installer: green, all four scripts** (161396383904 in 52192456758, with the mended check). The dock's room is given back when it hides and taken again when it stays, nothing moves when Explorer starts again, the widgets rest under a full-size window and are back in 0.05 to 0.11 s, F6 and Tab go round as meant, no stall. With last hour's safety (38 of 38) and first starts, the three first parts of Windows 10 are done on it. Still to run: apps, tray, quiet, TranslucentTB, corners, Island pointer, design.

**03:22: KD-498's mend (#491) is ready to be tried, at cc1c27f9:** the morning build plus four lines in the switcher and the check. Read, right by the code, **not run on Windows, so not passed**. The check now tries Dark also when Light is red; before, a red in Light ended it without a word. Order for later: the new check on the build to sell first, red, then on #491. In no build.

**03:25: Glitch watcher on the morning code (161393337360): red, no fault of the app found.** Panels are up 81 to 145 ms after the press, the tall menu comes without a jump six times, no frame, caption or empty tile.
- The red of the proof step is KD-490, known: the old build doesn't know the switch for the Alt+Tab case.
- One frame of "panel pop": the battery panel closing, 0.97 to 0.12 shown, 0.85 where the limit is 0.85. The same panel's first closing shows 0.97, 0.62 and 0.12, so I take it for one picture missing from a film of 19 a second; the job keeps no time per picture that would prove it. A real pop goes from 1.00 to 0.00 (the old build, 82 frames). 1 of 13 closings.
- Kaleo's Alt+Tab never on the screen in 6 of 6 is what that case asks for: it is held up on purpose and Windows has the keys by then.

**03:25: Memory beside the recycle, morning code (161385591411): read, no fault.** A report only, no limit in it. Memory of the app's own, all seven processes: 72 MB ten seconds after the start, 29 after 15 minutes of use and at rest, 23 hidden, 41 a minute after it is shown again, 30 after the page was started afresh. That took 399 ms, with the screen dark, and nothing of it was seen. Measured with solid surfaces, not glass (KD-611), so the owner's PC still has to say it (KD-603).

**03:27: KD-617, a new mend (lane-4/soft-letters e7d02703) and a check (75d831cb), neither run on Windows, not read by me yet.** The step is a pixel of the screen now. Lane 4 measured it in Chromium at 100, 125, 150 and 175 percent: whole in 24 of 24, before in none; the mend before this one only at 100. For the starts without a change of song a page font that comes late does the same in Chromium at 100; that it is the cause at 125 on Windows is a guess. The check runs red on an unmended build first, last in line. First update.

**03:36: the test build's installer is out** (run 52188259592, baf9e48d, the app of 1b5a19dc = the morning build with KD-463's and KD-510's mends): artifact 18010746129, 20,026,517 bytes, sha256 86cb0685d0bc2bcc9cf63953645985f7c1d6acbcdc6e45a52b065dc458b3fbff. First on it, started 03:35: both taskbar safety jobs, Full screen with KD-463's cases, and the start check (52196023589).

**03:37: the dock behaviour matrix is read to its end on the build to sell** (161387023360 in 52189935522, artifact 18003093087): the 36 scenarios that never ran in the full set, 20 of 20 each, 720 runs, no stall, the dock never gone. The job is red by one line of its own: after the 20 right runs of drag-unpinned-between-pins-top the clean-up read settings.json while Kaleo was putting a new one in its place. Lane 3 has mended the check (#490), not run on Windows. With the 18 of the full set that makes 54 right; named and left: KD-492 and KD-493.

**03:49: small words over three middle greys on the build to sell: as before, KD-510** (grey-words, 52196213608, read by lane 3; S and M, Auto, Clear). 399 places under 4.5, 401 on the second build. Lowest real words 3.3 and 3.4: Time zones M 'Here', Date S ', week', Next event S 'Paste your secret iCal link'. A launch cell by the core chat's rule, mended by the ink in the test build and not in this one. L over these greys NOT JUDGED, two groups of Month S's days too. Two that aren't faint: Timer S's number touches its ring, as drawn in Figma (proposal, after launch), and a switched-off button.

**03:50: the test build's first Windows checks, three of four read** (52188259592, artifact 18010746129).
- **Taskbar safety: green, 38 of 38** (161406422764), **and beside TranslucentTB, 40 of 40** (161406422708). No stall, no crash.
- **Start check (161406568404 in 52196023589): five of five starts sound,** 60 s each with a Scene change and two hovers, longest answer 6 ms. Panels 43 to 71 ms, Edit dock 194 (limits 200 and 250). Red by one line, known by name: KD-511, a low dark window beside the dock, texts 7.5 or more.
- **The 101 pictures looked at by me, on sheets, the widgets enlarged:** nothing new against yesterday's build. On these wallpapers the widgets' words have the same colours as before. No battery and no blur on this machine, NOT JUDGED.
- Full screen, with KD-463's cases, still runs.

**Morning code, wider set:** Do Not Disturb and Warm screen green, 23 of 23 (161375776098); Do Not Disturb while Windows stalls, start, green (161409416772); Drag magnify, 200 runs, green, no stall (161401453722).

**03:50: the [text table](text-on-background.md) is written anew for the morning build,** from lane 3's figures. Red: the widgets over middle greys (KD-510) and no dock after some full-screen windows (KD-463), both mended in the test build only. Four gaps: the dock over icon names on Always, a window half light half dark, all eight Scenes, and the dock coming up again on Always; they were read on the build before and are on the test build's list. KD-511 on the test build is the same as on earlier builds.

**03:51: a new gap, found as lane 3 read my table: menus, panels, search, previews, Alt+Tab, Edit dock, tooltips, messages, the open and hovered Island and the side docks have only ever been measured in Clear,** on every build. I had written that they were read in all four glasses; that was wrong, from a line I misread. Prism, Frost and Solid are NOT JUDGED there. It matters: the widgets' worst case was Frost with a tone picked. Lane 3 writes the round now. Four smaller things in the table put right too.

**03:53: the round for Frost, Prism and Solid is written** (lane-3/look-round 280c8198), three machines, on the morning build's installer. Each text at one place first, a suspect then at four before anything is called red. The dock's own menu was never measured by itself either, set to gap in the table.

**03:59: KD-463 is right on test Windows in the test build** (Full screen, 161406422759, green, every step success, log and 79 pictures read by me). On the morning build the same window left no dock and no taskbar, every time.
- **The case:** a borderless full-screen window without a minimise box, then Win+D. Windows leaves it under the desktop.
- **Hide on Never:** the dock is there 1 to 11 ms after the desktop, in eight ways of going on. **In the way:** after about 0.85 s. **Always:** no dock unasked, 161 ms after the pointer reaches the edge, 31 ms with the dock's own keys.
- **The way back, five times each:** the window is back and the dock under it within 0 to 5 ms, nothing of Kaleo's over it.
- **After Explorer was restarted:** the dock there 0 to 2 ms after the desktop, Windows' taskbar back after a quit.
- Beside it: steps aside for every full-screen window that could be made, keeps its place on top 15 of 15, comes out at the edge 84 of 84, slowest 171 ms. No stall. Each check red first with its fault put back.
- **NOT JUDGED:** a second screen, a window that always lies under the desktop, an always-on-top window under the desktop (Windows would not leave them there). No real game tried.
- In two pictures a faint box beside the Island: the browser's own "To exit full screen, press Esc", fading out. No fault of ours.

**04:00: four more jobs of the morning code read** (52181846179).
- **Performance (161375776069): green.** The dock is drawn 540 to 604 ms after its start, Windows' taskbar goes only 14 to 18 ms after that. At rest 20 to 21 MB and 0.12 to 0.14 % by Windows' own count, with 21 widgets on the desktop 53 MB and 0.13 %. Every memory reading while it is used is under the 150 MB. The first hover after 15 s of rest shows after 9 ms. The two stalls of 350 and 800 ms are the check's own.
- **Smoke (161409318744): green.** Install, quit, Settings, a file that can't be saved, four time zones. No stall.
- **First start (161414859518): green.** Windows' taskbar was never down without the dock in its place, 7 of 7 starts; the check caught the old gap 3 of 3.
- **Edit dock (161412319604): red by the check, KD-486,** the same lines as on 26 December: it presses beside the menu, wants 100 ms where 200 is agreed (this time 169 to 209), and runs on a screen so narrow that the widgets are behind "+2". Its five pictures look right. **But 25 cases are NOT JUDGED on the build to sell:** adding, dragging in, moving, the minus, Undo, Done, by keyboard, Hide on Always, unpinning. Judged and right: what a widget keeps when it is taken out, put back, after a restart and after End task; Windows' taskbar back when the dock is ended with the panel open.
- Lane 2's mended check has never run on Windows. It makes a run of it now, against the installer to sell.

**04:02: KD-617's mend (lane-4/soft-letters e7d02703) read, no fault found, not run on Windows.** Only the Island's style, one line in its page and a test. The words' sideways step is rounded to a pixel of the screen, and the place it starts from, half the Island's window, is a whole pixel at 100, 125, 150 and 175 percent. What it could make worse: the words can stand up to half a pixel beside the middle, which nobody sees. It is set again when the scale changes. It is in no build. First its check has to come out red on the build to sell, then green on this.

**Running:** the test build's Windows 10 round (52198882908), KD-510's drawing check on it (52198928587, three scales, about 75 minutes), its Win+D job for the widgets, lane 3's three glasses on the morning build. Next in line: lane 2's mended Edit dock check, then the rest of Windows 10 on the morning build. GitHub's 503 in the calendar cases of Design is mended in the check (lane-2/calendar-busy 8735c08c) and runs with that rest.

**04:06: seven more Windows jobs read.**
- **Test build, the widgets after Win+D (161414806159): green, 14 of 15,** with Win+M twenty times, the strip at the dock's end, "Show desktop" in its menu, Explorer started again, an app opened over them, a word typed in a note. Win+comma NOT JUDGED as ever. Seven pictures opened: right. No stall.
- **Morning code (52181846179), green:** Scenes (161396758499), Do Not Disturb while Windows stalls, quit (161409416703, 3 of 3), Apps in the dock (161412333115, 315 lines right, 3 NOT JUDGED as before), Starting card (161415550026), Clipboard history (161416627806, no copied text on the disk).
- **The Windows taskbar tile (161416533327): green by its colour, but four cases judged nothing where one did before. KD-620, NOT JUDGED:** Enter on the tile, a quit while Enter holds the taskbar up, Enter with the mouse on the tile, Esc in a menu. After Win+T the dock didn't get the keyboard; it stood in a "Search box", four times of four, as if Start or search had opened. On 26 December the same check got there four of four, on the same kind of machine. On the same code Win+T works in Smoke (three times) and in the behaviour matrix, so it isn't broken as such. The rest of the tile, by mouse and by tap, 7 of 7.
- The tile is shown on Windows 10 only. So the answer that counts is the Windows 10 round on this build (its part "tray"), next in line; the test build's own tile job is the second look. If Win+T misses there too, it is the app's.

**04:09: Frost is read on the morning build and clean** (52198227104, 208 pictures, 90 of 90 cells and 14 side docks, 16 pictures opened by me). A tone picked against wallpaper and window, and Auto: app menu 4.6, dock menu 5.1, Control Center 6.7, clock 5.3, notifications 4.9, search 4.8, languages 4.7, hidden icons 5.4, previews 4.7, Alt+Tab 4.7, tooltip 5.0, message 6.9, Island hovered 6.0 and open 5.5, Edit dock 5.5, side docks 8.9. Over such hard grounds a menu or panel takes one protective fill in Clear, Prism and Frost alike, so the figures equal Clear's. Over mild greys it keeps its own; that is worked out only and gets a short run after Solid. **KD-621 (S4, after launch):** the closed Island nearly solid in Frost with a picked tone.

**The test build on Windows 10's kind of shell:** first-start green by lane 4's reading, not opened by me yet. **KD-620:** the tile check now names the window in front (f1cb1d90, read by me before it runs).

**04:16: KD-622 (S3, after launch), found in a picture of a green job.** In the widget library on the Windows 10 machines World clock S shows "Sydney" and "Here, Mon 1:08 AM" on top of each other (161396383904 on the morning build, 161416766833 on the test build, 2 of 2). On the newer machines it is right (161409318744). Cause, by drawing: the big numbers are trimmed with the CSS rule `text-box`; an engine that does not know it makes a row 26 px high and not 20. With the rule taken out all 3,670 drawn faces were gone through: World clock S and Dropped frames L (its line touches the number) are the only two whose texts meet. That WebView2 is older than 133 there is a guess until the log says its version, asked of the Lead. **Does a real PC do this too?** Only one whose WebView2 no longer updates itself; line 6 of the real PC list.

**Read:** the test build on Windows 10's kind of shell: first-start 161416766934 green (never without a bar in 7 starts), smoke 161416766833 green (44 cases, taskbar back after Quit, End task and uninstall; Settings on screen in 620 to 639 ms), safety running. The full set on the morning code: Do Not Disturb stalls away 161409416736 4 of 4 and switch 161409416761, Window inventory 161417546208 green. **Songs 161419351707: 87 passed, 0 failed, red by the check's own count** (it expects 69, six cases were added).

**04:17: the test build's taskbar safety on Windows 10's kind of shell is green, 38 of 38** (161416766806, installer 18010746129), no stall, the one crash is the test's own. With first-start and smoke that is round 52198882908 complete. The morning build has the same three.

**KD-481 is closed:** on test Windows, morning code (161419351707), the song given 2 s after its word is right on all three surfaces, so is the replaced session, and a player closed and opened again in 18 of 18. Lane 5 mends the check's own count once the sale runs are over.

**04:17: page process recycle on lock, morning code, green** (161421270361): 10 in a row, the dock drawn in every picture after the unlock, menu, settings and app order as before, no stall. The Windows 10 waves of the morning build go on f2ef664d: f1cb1d90 and one step that prints WebView2's version (KD-622), read by me, nothing else touched.

**04:25: KD-623 (S3), found by lane 2's mended Edit dock check and shown here.** Job 161418856568 on the morning installer: 174 ok, 13 red, 7 NOT JUDGED (lane 5's count). "File Explorer goes behind the next two" did nothing. Drawn again with the real dock of 56523ccd in a browser: with Edit dock closed the same drag moves the app, with it open a press in the middle of the icon lands on the minus. Its 24 px to hit reach inward to the icon's centre: 31 % of the icon at M, 56 % at S, 21 % at L, 36 % on a left dock. From the lower left the drag works at M and L. A click in the exact centre takes the app out at S and M. Four more reds are carried on from it.
- **The panel opens:** 14 openings, 147 to 192 ms and once 220 after a restart (agreed limit 250). KD-486: "Open again" and "Open over another app" came, so those reds were the check's.
- **Watch:** memory a minute after Done 22 MB over before, one reading.
- The rest of the reds and the NOT JUDGED (menu key KD-489, 'Take Memory out', two picture cases) are lane 2's to read first.

**KD-510 on the test build at 100 %** (161415970352, 176 pictures, 22 words' widgets, 8 opened by me). Every text reads to the eye. By figure 45 are under the limit: 24 numbers of Week number L are the check's own (it takes the tile for the letter). **Real words still under 4.3 with the new ink, 12:** Water L 'Goal' 3.85, Timer L '+1 min' 4.05, Calendar today M '44 more' 4.2 and 'MON' 4.05, Date L '16' 4.2, '29' 4.0 twice, '30' 3.9 and 3.8, 'Wk' 3.85, Month L '16' 3.85, Month M '30' 4.2, all on Focus' and Chill's first picture. Nine single letters 3.15 to 4.2, most of them the measure of a thin stroke. With lane 4: is there any more in the ink. 125 and 150 % follow.

**Page recycle, morning code:** behind a cover green, 10 in a row (161421270419); a real lock NOT JUDGED as always (161421270392, the runner gives no session back).

**04:26: KD-510 at 100 %, the count settled with lane 4: 14 real words under 4.3, not 12** ('4' 4.2 and 'M' 3.9 in Date L count too); 7 single '1' and 'F' are the measure of a stroke of one pixel, 24 the check's own. Six more stand at 4.3 to 4.5, named. By lane 4's reckoning the full ink would bring 13 of the 14 to 4.3 to 7 without more glass, 'MON' only without its blue. It is prepared on a branch of its own, in no build; before launch or after is the core chat's.

**04:27: Prism is read on the morning build and clean** (52199811553, 238 pictures, 90 of 90 cells and 14 side docks, 16 pictures opened by me). Lowest: the hovered Island's right time 4.6 (Dark over the light wallpaper), Alt+Tab 4.7, tooltip 4.8, search's footer 6.3, message 6.9, side docks 9.0; menus, previews, Control Center, clock, notifications and Edit dock as in Frost. Its glow at the lower right costs light letters up to 1.0. Seen in the Desktop Scene only; Stream and Night have brighter glows and come with the mild greys. **The dock's own menu in Clear:** 15 of 15, lowest 5.1, no gap any more. Solid is running (52202150084).

**04:27: KD-510, corrected with lane 4: the ink alone is not enough.** Of the 14 real words at 100 % the 7 on Focus ('+1 min', 'Goal', Month L '16', Date L '16' '29' '30' '1') are in the darkest ink already. The 7 on Chill ('Wk', 'M', '29', '30', '44 more', 'MON', Month M '30') have room left, but the mend works per widget, and raising its limit would put 1,062 of 1,104 places in full ink instead of 682. So nothing more for this build; word by word for the first update. What I wrote before, 13 of 14 by ink, was wrong. The split is now 14 real with 'M' 3.9 and '1' 3.15, 7 the measure with '4'.
- **DND while Windows stalls, uninstall** (161409416754, morning code): green in every step. Left of 52181846179: the license installer and what waits for it.
- Lane 5's memory check for a second and third round of editing is written (8c8d41d4), not run, for after launch.

**04:32: the behaviour matrix on the test build (161416719609): 18 scenarios 20 of 20, then the known stop.** The table is the same, line for line, as on the morning code (161375776032): alt-tab-mouse 0 of 20 and alt-tab-dead red (**KD-492**, **KD-493**, the machine loses the keys, also without Kaleo), then "no dock window to right-click" and the script ends. No crash event, no dump. **The 36 scenarios behind it are NOT JUDGED on the test build** until lane 3's run of the rest (`matrix-rest`) has gone over this installer; on the morning installer they were 36 of 36. No re-run of this job, it would stop at the same place.

**04:33: Solid is read on the morning build and clean** (52202150084, 88 pictures, 10 opened by me): 24 of 24 panels, 6 of 6 of tooltip, message and Alt+Tab, 14 side docks, over a light and a dark window with the opposite tone picked. Lowest: 'Undo' switched off 4.5 (limit 3), the picked name in Alt+Tab 4.7, search's picked app 4.8, both on the accent; everything else 5.5 and up. Not over wallpapers and not on Auto, as nothing shows through Solid. **With that all four glasses are read on all that opens, over hard grounds.**

**"In the way" on the test build** (161416719517): 11 red, all with a name (KD-566 twice, 535 twice, 509 three times, 580 twice, 534 twice), one fewer than on the morning build, nothing new. The second step ran this time: ten cases, 20 of 20 each; the dock starts to leave after 163 ms in the middle and comes back after 838.

**04:38: KD-623's mend (#564, 100ab586), read and run in a real browser, right there, not yet on Windows, in no build.** With it all five places of the icon move the app at S, M and L at the bottom and M on the left; a still click and a slip of 2 px take it out, 8 px drags; widgets the same. A press on the dock leaves Edit dock open.
- **KD-624 (S4), new, found beside it:** after a drag the first Enter on a minus does nothing, the second works. For apps on every build so far (control without a drag: right at once); the mend brings it to widgets, so the cure goes into the same pull request.
- **KD-625, watch:** memory after Edit dock, 47.4 to 69.7 MB, 17.4 of it in the app's own process; not explained.
- Lane 2 on the rest of that job: 'Take Memory out', 'nothing lost' and the two picture reds are the check's own, mended (94e8636f); 220 ms is within the agreed 250.
- **NOT SEEN yet:** Edit dock on the top and right edge, at S and L, in Solid, and all of light. Asked of the Lead on the test build's installer.

**04:39: lane 5's list over the full set 52181846179 against 26 December's** (27 of 30 jobs): two holes, both known here. The page that is not a calendar (8735c08c mends the check), and **KD-620, narrowed:** "Search box" stands nowhere in our code, it is Windows' own Start or search, open from the first of the four cases on, and no case closes it. So it is one event and not four. The machine's image is the same as on 26 December, when two of two tile jobs were right, and Win+T opened Start 0 of 80 times in each matrix. Not cleared: who opened it, and whether Win+T gets the dock the keyboard while Start is open. Line 129 of the real PC list is new for that. NOT JUDGED until the test build's tile job and Windows 10's tray part.

**04:40: KD-510, the cost put right by lane 4.** Counted over nine of Kaleo's wallpapers at 100 % the stronger ink changes 257 of 2,781 widgets and sizes (163 of them on Chill), and none of the 15 the Scenes bring. "Nearly every widget", as I wrote at first, was wrong, it came from a selection of low ones. It helps 6 of the 14 words (Chill without 'MON'); 8 stay. Its price in the look: a calendar's days of the next month are as dark as this month's. Prepared on lane-4/kd-510-quiet-words 50cf1bdc, by drawing only, in no build. My advice stays: first update.

**04:43: KD-510 on the test build at 125 %: no real word under 4.3** (161415970743, 24 of 24 widgets at four places, 12 pictures opened, 6 up close). The job is red by one line, the check's own: 'Design review' 1.0 is the last row of a scrolling list, cut by the widget's edge. One word stays between: '20' in Month S on Game's first picture, 4.45, a named exception. Before the ink the same widgets had 15 under 4.5 and 10 under 4.3 (lane 4's count). **Not measured at 125 %:** Date L and Timer L, with 9 of the 14 words of 100 %; ordered from lane 4 as a short leg, with Month L and Today M. 150 % is running.

**04:44: KD-624's mend (e3cbf9bf in #564, head 0cac7003) right in a browser:** the same steps as before, for apps and widgets; the first Enter after a drag counts, a still click, a slip and all drags of KD-623 are as they were. Lane 2 found it outside Edit dock too: Enter on an icon after a drag was lost once. Both mends wait for Windows and are in no build.

**04:52: the mild greys are read on the morning build** (52203037175, 268 pictures, 134 of 134 cells, 14 opened by me). Frost 4.5, Clear 4.6, Prism 4.5 at the lowest, each time 'Recent' in an app's menu on the grey nearest to the band; previews 5.4, panels 4.8, Alt+Tab 4.7, messages 6.7. Two red lines, 'Search' 3.4 in Prism in Stream and Night, are the check's own: its box took the glow for part of the letters; read at the word it is 5.2 (lane 3).
- **KD-626 (S3), new, by drawing only:** the second line of a two-line tooltip in Prism, light letters over light ground, 4.0 to 4.2 in all eight Scenes, in Clear 4.7. No two-line tooltip was ever measured on Windows. Lane 3 measures it and prepares the mend, half the glow in the tooltip.
- **Not answered:** the small hovered Island in Prism in Stream and Night. The pictures show the open one, as Do not disturb stands beside the song there. In the same short run.
- The tooltip's corners looked rough at first; up close it is the edge's smoothing and the picture's own compression. No finding.

**04:56: the full set on the morning code, 52181846179, has ended and is read, all 30 jobs.** The last three are green: License path (161430360286), popup corners (161433936637, 72 cases), the license installer. Red by name only: Design shots (the page that is no calendar, KD-618, the design set's known lines), the matrix (KD-492, 493), the glitch watcher (Alt+Tab on the old build, one frame of 'panel content'), Edit dock (KD-486, now read anew with the mended check: KD-623) and Songs (87 of 87, the check's count). Still NOT JUDGED: the tile's four (KD-620) and a real lock.

**04:58: KD-626's mend (#565, 9cb4a2ef) read, no fault found:** one style rule, Prism's glow half as deep in the tooltip and nowhere else, no glass added; its test was red without it. By drawing 4.0 to 4.7. Waits, in no build. The measuring on Windows is ordered (glass-tips on the morning installer). A tooltip always stands on a whole pixel, so four different second lines take the place of four places, and the middle of the four counts; my decision.

**05:04: KD-510 on the test build at 150 %: no real word under 4.5** (161415970793, 27 of 27 widgets at four places, 8 pictures opened by me, 15 by lane 4). The job is red for 11 words, all the check's own: it took a bright edge of the wallpaper for the letters (the big '28' "1.2", in the picture near black). Lane 4 measured them again at the letters: 6.0 to 12.8. Lowest that read: 'Not started' 4.55. Date L on Focus and Today M on Chill, red at 100 %, are right here. To say openly: with that fault the check could also call a pale word good; none seen in the pictures.
- Three of the five widgets are still to come at 125 and 150 % (short run, queued). So far the pale words are at 100 % only.
- **KD-627 (S4), new:** the Month widget keeps only the first 500 events around the month (`ical.rs:136`), so the latest fall off and it says "Nothing else this month" on a day that has some. It takes about six events a day over that whole time (78 days); the widgets of the day and week read apart and are right.

**05:05: for the first update, a calendar's days told apart by weight** (lane 4's drawing on lane-4/drawings 6a98b157): this month's at 700, last and next month's at 500, all in the full ink. By drawing the days under 4.5 go from 4 to 0 in Date L and Month M on Chill and from 4 to 1 in Date L on Focus. Looks right to me, but it is a change of look, so the core chat picks after launch; a variant with the two weights always, so a calendar doesn't turn bold with the wallpaper, is being drawn beside it. Parked.
- **Memory beside the recycle, test build** (161427753215): a report, no limit in it. 64 MB ten seconds after the start, 26 after 15 minutes of use and at rest, 21 hidden, 40 a minute after it shows again, 33 after a fresh page; as on the morning code. No stall.
- **Windows 10, wave 1 of the morning installer runs since 05:03** (52206574830); then wave 2, Edit dock, the five widgets, the tooltips.

**05:07: Design shots on the test build (161416719541) read, nothing new in the app.** Red as on the morning code, line for line, but for two things:
- **The four calendar cases that fell over on the morning code are judged now and right** (Next event in Light and Dark at 100 and 125 %, the page that is no calendar refused, the event in the Island). That closes the hole in the morning run too: the two builds share that code.
- **One red line more, the check's own:** the Island "in Light" over the dark wallpaper, "its letters at 1.01". Its picture shows a solid dark Island with light letters that read clearly ("Mail, Launched"); the check looked for dark letters, as the log's last look said Light. On the morning code the same kind read 6.5. Asked of lane 4, which owns the check (KD-443): which step it is, and whether the app's log may lag behind the screen there.
- All 525 pictures laid over the 523 of the morning code: 262 differ, and the nine kinds that differ most were opened side by side. What differs is the order of the test's windows and apps, the time, and Windows' own bar at a start; no tone, glass or text of Kaleo's.
- **Machines:** wave 1's four parts, the candidate's five and Edit dock are ten in use, the cap itself; the Lead cancelled the five-widgets run a minute after it began, it starts later.

**05:08: KD-620's new check (#566, 3678a325, a script only) read, no fault found.** Each keyboard case of the tile says which window is in front as it begins, closes Start or search if one is open, and after a missed Win+T prints what stood in front before and after and whether the dock heard the press. Not run on Windows. It is used only if the candidate's own tile job, which has the old script, judges nothing again. Lanes 2 and 5 and the Lead read the "1.01" of Design shots as I did.

**05:09: Windows 10, wave 1, first part: TranslucentTB beside Kaleo is NOT JUDGED there** (161441437772, morning installer). The job is red after 0.3 minutes, before any dock had started: PowerShell 7 can't load Windows' package commands on windows-2022. The check's own; the plain safety part on the same installer was right 38 of 38, and beside TranslucentTB on Windows 11's kind 40 of 40. The mend (6419e43e, one script) read, no fault found, not run; asked for in wave 2, before a build is sold.
- **KD-622's cause holds so far:** that machine has WebView2 131.0.2903.86, and what those two widgets need came with 133. A normal PC keeps WebView2 up to date by itself, so it takes a PC that doesn't.

**05:12: Windows 10, wave 1 of the morning installer read** (52206574830, Windows Server 2022 with Windows 10's shell; every step looked at, 30 pictures opened).
- **Tray, 161441437846: right.** 50 checks of the icons and 11 of the taskbar tile passed, none judged nothing. **KD-620's four keyboard cases were judged here and pass:** Win+T gives the dock the keyboard, Enter on the tile brings the taskbar, a quit in between gives it back, Esc closes its menu first. So the skipped cases on the other machine are that machine's; the candidate's own tile job has to show it for Windows 11's kind, line 129 stays for a real PC.
- **Apps, 161441437786: right,** all 105. **Quiet, 161441437804: right,** 23 of 23, Do not disturb and Warm screen are put back after Quit, End task, a crash and the uninstall.
- **TranslucentTB beside it: not judged,** runs again now in wave 2 (52207566551, with corners and Island pointer); design follows alone.
- Known and no finding: all is solid there, as the machine has no graphics card for the blur; the empty picture of the Control Center is KD-427; two "Access is denied" lines stand in the second in which the test restarts Explorer.

**05:14: two red jobs on the test build read.**
- **Glitch watcher, 161435539535: nothing new in the app.** Four frames against one on the morning code, three of them "panel late" at 160 to 163 ms. Over all 15 openings the two builds are the same: 128 and 129 ms on the screen at the middle, 61 and 62 ms by the app's own log. The camera takes 19 pictures a second, so one missed picture is 50 ms. The fourth is a closing panel with one picture less. On the build with the old faults it misses one kind, as on the morning code.
- **Edit dock, 161440829530, red.** All reds on the order of apps are KD-623: a drag from an icon's middle does nothing, from its lower left it works. One "ok" there says nothing, as the order was already that before the drag (the check's).
- **KD-628 (S3), new, seen once:** taking the last widget out in Edit dock closed the panel by itself (02:11:05, "another app came forward"). The same step went well before it and in the two older runs, about a dozen times in all. Which window came forward isn't in the log. Lane 2 looks for the cause.
- **NOT JUDGED again:** Edit dock on the top and right edge, at S and L, in Solid and in Light, as the script ended there. Lane 2 lets each part stand alone, then one more run, to be read by 10:00.
- Openings: 163 to 278 ms, two over 250 (the first after a start 278, one after a restart 253); on the morning code 147 to 220. The limit for the launch was 250, with 253 on a slow machine let through on 27 December; 278 is said openly to the core chat.
- Memory a minute after Edit dock: 5.2 MB over, limit 10. So KD-625's 22 MB didn't come again.
- Right: undo, Ctrl+Z, find and move by keyboard, a Scene change with the panel open, Hide on Always, the taskbar back after the dock was ended with the panel open, the four widgets keep what was in them.

**05:15: my miss: two faults stood in Windows 10's pictures that I had opened and called right.** Lane 4 found both; I looked again, enlarged.
- **KD-629 (S4), new:** menus, previews and small panels have corners in steps on Windows 10; the window is cut there in whole pixels (`popup.rs`, round_region). The dock's own corners are smooth. Lane 4 also says whether Windows 11 can show it: I had put a stepped tooltip there down to smoothing at 04:51, that is open again.
- **KD-630 (S3), new, seen once:** Windows' own small tip, "Kaleo test icon renamed", over the dock's clock while a tray icon was dragged (161441437846, m-hidden-drag-in). Windows 10 only by the code, cause likely but not proven.
- Both for the first update; neither hides a thing for good or touches the taskbar. Lines 130 and 131 for a real PC. The empty picture of the Control Center stays NOT JUDGED for its look there (KD-427), mended script 217d340e.

**05:16: the "1.01" of Design shots (161416719541) is the check's own, answered by lane 4.** Step "Transparency effects off and on again, over a dark wallpaper": as they go off, the Island turns from Light glass to solid Dark, and the watch hears only the glass's line in the log, so it kept looking for dark letters. Measured as light letters in the same picture: 14.2 and 11.8. By reading the steps and the code, as the job doesn't print the Island's lines. Script mend with KD-618 after launch. No red line of that job is without a name now.

**05:18: TranslucentTB beside Kaleo on Windows 10's shell: not judged a second time** (161444554052, morning installer). Its packages install now, but the portable TranslucentTB says itself "Portable mode only works on Windows 11." and the script stopped; no dock had started. The next try installs TranslucentTB's own package (e530ea79, read, no fault found), and is the last one: a third red leaves it NOT JUDGED, for a real Windows 10 PC and an open word to the core chat.

**05:18: KD-629 is on Windows 11 too.** Lane 4 enlarged a solid dark and a Clear light menu of the test build (161416719541): the corners step there as well, in every glass by the code. So "no finding" at 04:51 was wrong, the tooltip's corners are this. S4, one pixel, on every card since the first build. Not seen with a real blur: line 130 for a real PC.

**05:20: four things read.**
- **Site [#58](https://github.com/ZemichaelX/kaleodock-site/pull/58), 52c18c66: PASSED by me, not merged.** Every check of run 52193873841 is green (54 jobs, contrast 40 of 40 with its report). Colours against the late picture: 8 of 8 by measure, lowest 4.95; one case was set up a second time and says so. Since 5d5dfd4c, which I read, only that check script changed. KD-585, 597 and 598 close once it is live and looked at there. Merge only with the owner's yes.
- **Island pointer on the test build, 161428367930: green, every step** (installer 86cb0685). Steps aside 38 passed, look 55 passed, 0 failed; 7 judged nothing, all with a line on the real-PC list or known from this machine. The other half is no stall of the app: the 5 s ones are the frozen-app case's own. 50 pictures opened: every word reads.
- **KD-631 (S4), new, from those pictures:** the open Island over Firefox's icon: the timer's sign lies on the white shortcut arrow, 1.9 on its lower inside (limit 3), 8 on its outside. Same code in both builds. First update.
- **Corners on Windows 10's shell, 161444554144, morning installer: green,** 72 of 72 popups without a square corner. It doesn't look for steps in the curve (KD-629).
- TranslucentTB's third try runs lane 4's 916dda4c, not e530ea79: read, no fault found.

**05:21: corrected: Windows 10's corners (161444554144) are right for solid cards only.** The machine draws no blur, so the rounds named Light and Dark were solid too. Whether the blur of a real Windows 10 PC stands out square at the corners is NOT JUDGED, red until seen: lane 4 looks for it in the design part (52207797510), then line 130 on a real PC. One stall of 637 ms before the dock's first show, in WebView2's own start, 1 of 12 starts; none after. TranslucentTB's last try is e530ea79 after all; both versions are read, neither has a fault.

**05:27: the core chat's answers of 05:27, passed on to all lanes.**
- **One last build:** 1b5a19dc plus #564 (0cac7003: KD-623, KD-624) plus #565 (7e08879d: KD-626). I merged the three here: clean; four product files, all in the page (`editing.tsx`, `useDrag.ts`, `useWidgetDrag.ts`, `Flyout.css`), no Rust, no Cargo.lock; 383 page tests pass. So everything else may carry over from 1b5a19dc.
- **To read on it:** Edit dock in parts, start check, both taskbar safety jobs, on Windows 10's shell those two with first start and smoke, Full screen (KD-463), Win+D, the whole behaviour matrix with the 36, two-line tooltips in all four glasses.
- **If it isn't clean by 22:00, 1b5a19dc is sold** (run 52188259592, installer 18010746129, sha256 86cb0685…), so that run is read to its end. The morning build 56523ccd is no longer for sale. A red without a known number stops either build.
- KD-617 doesn't ride: its green half needs an installer with the mend, which can't exist before the start. KD-628 only if cause and mend are shown before the start.
- **Said openly:** #564 mends the drag, not the plain click. A still click in the exact middle of an icon takes the app out at S and M, as before (24 px to hit); one Undo brings it back. Lane 2 drafts the smaller hit area, in no build.
- Edit dock's opening: limit 250 ms, 278 for the very first after a start on the slow machine let through. TranslucentTB and square blur on Windows 10 may stay NOT JUDGED, they don't hold the launch.
- The list for after launch has the sorting at its head. Site #58: the core chat asks the owner and merges it.

**05:28: Windows 10's design part has ended red (161445476536, morning code), a first look, lane 4 reads it to the end.**
- **Corners with the blur's layer on:** it comes out black on this machine, so its edge can be seen, and it ends at the round shape on menus, previews, tooltips, clock and Control Center. Nothing square stands out. It is no real blur, so line 130 on a real PC stays.
- **Unreadable there:** the first card after a start in Light has dark letters on near black (150-light-c-previews, 100-light-tray-h-note-battery); the ones after it are grey and read. KD-498's kind, but in previews and a tooltip too. The test build asks for glass there although no adapter draws it; as sold the app goes solid on the same machine (apps part, all read). Whether a buyer's PC can get there is asked of lane 4: a number and word to the core chat if it can.
- Lane 2's KD-628 so far: the close came 323 ms after the last widget went, just as the script began to ask the panel; the code also takes "no window in front" for another app. The next run tells the two apart. KD-627's mend is a draft, #567, after launch.

**05:29: lane 5's comparison of 1b5a19dc (52188259592), 14 jobs against the morning code and its run: no new hole, no step ended early.** Win+D is green there, on the morning code it was red. The glitch watcher's four frames get a number of their own, **KD-632, the check's**: 19 pictures a second, one missed is 50 ms; the app's log has 61 to 64 ms for the same three. A reading, not proof, so its film gets faster. So no red line of the 14 jobs is without a number. KD-463: an ordinary full-screen window is judged right; a video and a window that stays on top couldn't be judged there and stand in line 102 for a real PC.

**05:30: THE LAST BUILD has started: run [52209877371](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52209877371), 02:29:45 UTC,** branch claude/run-last-1798424955, head 4ba63ece, code ea25279d = 1b5a19dc + #564 (0cac7003) + #565 (7e08879d). KD-617 and KD-628 aren't in it. By itself it runs Checks, the build, both taskbar safety jobs, the behaviour matrix, Full screen and Win+D; start check, Edit dock, Windows 10's parts, glass-tips and the 36 get runs of their own on its installer. The Lead expects the installer 06:15 to 06:30, everything read by 10:00 "tight but possible".

**05:33: KD-510 at 125 %, the five widgets that had been missing (161449733592, 1b5a19dc's installer): no word under its limit.** Date L, Timer L and Month L in Focus, Date L and Today M in Chill, five pictures opened. Lowest middle of four 4.55 ('Timers'). Two words not judged by the measure: a '12' found at two of four places (5.1, 4.2; 6.0 by its colour, reads in the picture) and a comma. 'Reset' 3.4 is switched off, limit 3. With the earlier 24 widgets the pale words are at 100 % only so far; the same five at 150 % run now.

**05:37: KD-623's other half: draft [#568](https://github.com/ZemichaelX/kaleodock-app/pull/568), a1bd9a20, on top of #564, in no build.** One style rule: the minus's 24 px to hit reach outward on an app, not over the icon. Read, no fault found, and run by me in a real browser with the real dock at S, M, L and on a left dock: a still click in the icon's middle does nothing (before: takes the app out at S and M), all five places drag, the minus itself takes it out, still 24 px to hit. Not run on Windows. Worse with it, by lane 2: at S the top 3 px of the area lie above the glass. Whether the last build is started anew for it is the core chat's.
- KD-628's mend is pushed (lane-2/edit-stays, cc574da4), the cause still open, not for the last build.
- Edit dock's check is at 191f6e0e now: 278 ms for the first opening after a start, else 250. Read. The matrix's 36 (05bc0341) wait for the installer.

**05:38: two new findings on Windows 10, both by lane 4 from the design part (161445476536), looked at again by me. They stand in both builds.**
- **KD-633 (S2 until shown otherwise): a window that fills the screen ends 30 px under the dock.** The dock's room had fallen from 70 px back to the taskbar's 40. Seen in all six popup pictures and both Alt+Tab ones; on Windows 11 the same pictures end at the dock's edge. In the toast part of the same run the room was right (1010). The likely cause is a change of wallpaper while the dock runs, which every Scene does; not proven. A short check runs first in the queue, on Windows 10's shell and once on Windows 11's; a mend is drafted, in no build. The safety part's "Maximised windows end at the dock top" is green there, but no wallpaper changes in it.
- **KD-634 (S2 if real, NOT JUDGED on a real Windows 10 PC): menus, previews and tooltips could be black glass**, unreadable in Light. The app asks for Windows 11's glass first; test Windows 10 (Server 2022) accepts it and paints it black. A real Windows 10 (19045) should refuse it and get the older blur, by Microsoft's own page; nobody has seen it. As sold, a machine without a graphics card goes solid and reads. Drafted: that glass only from Windows 11 on. Line 133.
- **Correction:** I had written at 05:28 that nothing square stands out at the corners. That was Windows 11's glass, so it says nothing of the older blur's corners: still NOT JUDGED, line 130.
- **Green on Windows 10's shell, morning installer, read:** TranslucentTB beside Kaleo (161448146698), it ran and styled the taskbar, the taskbar never came on screen beside the dock and was back after every way out; Island pointer (161444554086), 288, 44 and 42 checks, the administrator's window NOT JUDGED as before.

**05:40: KD-510 at 150 %, the last three widgets (161449734001, 1b5a19dc): green, read.** 24 pictures, no word under 5.5, one picture of each widget opened. So the pale words are at 100 % only. One word stays NOT JUDGED at 125 %: the '12' of Date L on Focus (two places, 5.1 and 4.2; I read it in the picture); it goes with KD-510's exception and is drawn again with the ink mend.
- KD-633: the code can lose the dock's room for good (win/appbar.rs doesn't send an unchanged band again, dock.rs passes the new area on only); whether a change of wallpaper is what takes it is for the check to show. Lane 4 is writing it.
- #568's build stands ready, not started: c93934c7, against ea25279d only editing.css and its test. The core chat decides when.

**05:44: Performance on 1b5a19dc (161416719589): red in one line, KD-635, the check's own.** "Installed, 21 widgets on the desktop: 1.003 % idle CPU, over 1 %". Lane 2's reading, and mine from eleven older jobs:
- Same processor (EPYC 7763), same row: 1,452.5 million cycles on 24 December (159410314012), 1,480.6 on the 25th (160133229620), 1,510.0 now. Ticks for the same three: 0.482, 0.456, 1.003.
- The old comparison build e74b22b took 208 to 212 on the 25th and 276 to 285 now, so this machine was dearer by about a third.
- 1,510 million cycles are about 0.5 % of the machine at the processor's nominal rate; the rate isn't printed in the job, so that is reckoned and not measured.
- The other verdicts of that step were never given, as it stops at the first red; by hand from its tables: memory in use 80.4 MB, 21 widgets 53.4 MB, under a maximised window 0.286 %, kept at Normal 94.8 MB (allowed 96.2), first hover after idle 17.1 ms at most, start 850 to 1,081 ms. Two UI stalls of 350 and 800 ms are the check's own.
- Lane 2 mends the check (cycles, a known load red first, every verdict given); one run on the last build before 22:00.

**05:45: the core chat's word of 05:47.**
- KD-635 accepted as the check's own; the mended check runs once on the last build before 22:00, more than 10 % over 1,480 million cycles on the same processor goes to the core chat.
- One new build, after KD-633's result: ea25279d + #568 + KD-633's mend if its check is red without it + KD-634's mend if it is a few lines and touches nothing on Windows 11. By 08:00 at the latest. KD-633 shown and not mended is a launch cell.
- 52209877371 goes on and is read; clean, it is the one to sell before 1b5a19dc.
- Run again on the new build: start check, Edit dock, both taskbar safety jobs on both shells, first start and smoke on Windows 10's shell, Full screen, Win+D, the matrix, Windows 10's design part; added by me because the mends reach them: Windows 11's Design shots, Island pointer, the two-line tooltips, KD-633's check on both shells, Performance.
- KD-633's check gets more: the room after a restart of Explorer, after Quit and End task, Hide on Never as a condition. The run of 7a8fe227 goes to its end first.
- Site #58 is merged: main 31b3dd45, the same files as the 52c18c66 I passed, Vercel success. The Site Builder looks at the live page; KD-585, 597 and 598 stay open until I have read that.

**05:45: two-line tooltips on 1b5a19dc (161454137146), the red half for KD-626: red for the right reason, read, eight pictures opened.** A Dark dock over a light window or wallpaper, 124 pictures, 32 lines under 4.5:
- Prism over a light window: middle of the four second lines 4.0 on the desktop, 3.9 in Stream. Red, KD-626; #565 has to lift it.
- Prism's names there: 'File Explorer' 4.2, 'Notepad' 4.4. To be looked at on the last build.
- Clear and Frost: middle 4.3, named exception (KD-582). Solid 9.4 and more.
- The small hovered Island in Stream and Night: the time left 4.4 and 4.3, named exception. That gap in the table is closed.

**05:47: Edit dock on 1b5a19dc (161453374362, script 191f6e0e): every part ran and is read, 24 pictures opened (bottom, top, left and right edge, S, M and L, Solid, Light and Dark).** Nothing wrong in the pictures. Reds, all with a number:
- KD-623, two lines: the app grabbed by its middle doesn't move. The red half; the last build has the mend.
- KD-565: one opening of 25 took 253 ms at a limit of 250, others 129 to 246, first ones after a start 178 to 278.
- KD-489: the menu on Start by keyboard is gone after 25 ms.
- KD-625: memory 47.0 MB before, 57.3 a minute after Done, 10.3 more at a limit of 10. Third reading: 22, 5.2, 10.3.
- KD-628: **cause shown.** 0.3 s after opening, Kaleo's own page window (Chrome Legacy Window) was in front for 2 ms and the app closed the panel for "another app". It comes to the front in all six rounds in which the test asks through UI Automation and in none of the six left alone. So a buyer with Narrator can meet it; with a mouse alone it hasn't been seen. Twelve rounds of taking the last widget out: the panel stayed twelve times. The draft cc574da4 doesn't mend this. First update.
- NOT JUDGED: an app takes the whole screen, 6 blank frames, the camera's (line 90).

**05:47: KD-635's mended check read: [#569](https://github.com/ZemichaelX/kaleodock-app/pull/569), 0a1a3a79, scripts only, no fault found.** Idle CPU by exact cycles, the machine's rate measured in the job, a known load of 1.5 and 0.5 % read first (else NOT JUDGED and red), every verdict given before the step ends, one line per widget row with the old build's cycles beside it. Not run on Windows yet. One run on the new build's installer, last on its list, by 20:00. I take its proof as good only if the two known loads read within about a tenth.

**05:51: KD-633's first check (52211596730, 7a8fe227, 1b5a19dc's installer): Windows 11's shell green, Windows 10's NOT JUDGED.**
- Windows 11's kind (161457611787): 9 of 9, the room is 70 px through every change of wallpaper, colour and Scene, a window maximised before and one after end at the dock's edge. 14 pictures looked at.
- Windows 10's kind (161457611748): 8 of 9 cases judged nothing, so no wallpaper was changed while the dock ran. The check asks for the dock's glass 6 s after the start and gets nothing there, though the dock was on screen after 0.7 s; the check's own. The one judged case, a new picture right before the start, is right: 70 px, both windows at the dock's edge.
- So the guess is neither shown nor refuted. The next run waits for the glass, goes the design part's own way too (scale set right before the start, blur off), and changes the scale while the dock runs.

**Also read on 1b5a19dc, green, every step:** Do Not Disturb and Warm screen 23 of 23 (161416719561), Do Not Disturb while Windows stalls (start) 161449698952, Installer pages with a second account and without WebView2 (161449672861), Drag magnify 161443053777, License 161445127628.

**05:53: correction to Edit dock's pictures (161453374362).** I had written that nothing is wrong in the 24 pictures of Solid, Light and Dark, all edges and sizes. All of them show Solid, also those meant to be Clear, because the test machine draws no blur and the check didn't ask for the glass without it. Lane 2 saw it, I had not. **Edit dock in Clear: NOT SEEN on this build.** The new check (lane-2/edit-dock-run-4, 2bd450e0, read, no fault found) takes them in glass and says NOT JUDGED if the dock isn't; it runs on the running build and on the new one. It also presses the panel forty times as a screen reader does: red there is KD-628's, named, as its mend is for the first update.

**05:55: lane 4's two mends read, neither started on Windows yet.**
- KD-634, lane-4/kd-634 7ce7d6ba: below Windows build 22000 the newer glass isn't asked for and Windows' older blur is used; on Windows 11 nothing changes but one read of the build number. No fault found. It rides in the new build. A real Windows 10 PC should refuse the newer glass anyway, so nothing changes there either way; the test machine will show whether the black is gone.
- KD-633, lane-4/kd-633 b8e0e063: when the work area no longer leaves the dock's room, the same band is asked for again, first none and then the band; at most three times in a row and ten in a minute. No fault found. It rides only if the check comes out red without it.
- The check runs again, 52212788283 (516b0bfc): it waits for the dock's glass, and has a restart of Explorer, the room after Quit and after End task. Still missing: the design part's own way (scale set right before the start) and a change of scale while the dock runs; asked for.

**05:56: 1b5a19dc's own Edit dock job (161458346365) is red with 24 checks and 19 NOT JUDGED; it is the old script, and I count the newer run instead.** Compared with the same old script on the morning code (161412319604), which was red in the same kinds: limit 100 ms instead of 250; the panel not coming over another app (KD-628); the menu by keyboard (KD-489); the hidden dock not coming out, because that script's window takes the whole screen; widgets counted right after a start. Its error with "-512" and an empty app name are its own mistakes. In the newer run (161453374362) all these parts ran and are green or have a number.
- New against the morning code: the panel went away once while a widget was moved in the dock. In the newer run it stayed. Counted to KD-628 as a guess, not shown; the next check on the running build looks at it again.

**05:57: KD-636, NOT JUDGED, holds every build until it is judged: does a widget taken out of the dock still have what was written in it after a restart and after End task?** Found by lane 5. On 1b5a19dc's installer all three Edit dock runs stopped before this half, because the panel went (KD-628) or did not come. Judged and right there: taken out, Undo, put in again at once, after Done, and the saved file after a restart. Not judged: put in again after a restart, the dock ended with the panel open, put in again after that; 18 lines. No sign of a loss; on the morning code the same half was right (161412319604). S1 if it were wrong, as it is what a buyer wrote. Lane 2 makes the check go on when the panel goes; it runs on the running build, on the new one, and alone on the fallback.

**KD-620 right on test Windows with Windows 11's shell too** (tile job 161458952464 on 1b5a19dc): 10 of 10 judged cases, Enter, Tab and Win+T with the keyboard among them; the Esc case with a taskbar menu stays NOT JUDGED (real-PC list, line 34). Windows 10's shell was right before.

**05:58: new ruling from the core chat (their 06:00).**
- KD-628's mend rides in the new build if it is a few lines and read before the start; the build waits for it no longer than 08:00. Reason: many buyers run a program that uses UI Automation without knowing it. The other panels, menus, search and the open Island have to be covered too if they close by the same rule, and a click into another app must still close them.
- KD-636 is judged first of all on 52209877371's installer. No build is sold before it is judged.

**KD-628's mend read (#571, 3a96a2dc): no fault found, not run on Windows.** Edit dock now looks at the top-level window that the front window lies in, and stays if that is the panel or the dock. Another app, Settings or a widget in front still closes it. It merges without conflict with KD-633's, KD-634's and #568.
- From the code: the other panels and the menus don't ask which window is in front; they close whenever Windows tells the popups' window that it is no longer active. Whether a screen reader's focus causes that, only Windows can say. Lane 2 is asked for forty rounds each in Edit dock, Control Center and an app's menu, on the fallback's installer, before 07:20.

**06:00: FREEZE from the core chat (06:03), passed on to the Lead and all lanes.** Usage goes only into the build to sell. The new build is the last before the launch, nothing is added after its start. Only these still go to the core chat: no taskbar, lost text or settings, a crash or a hang, text nobody can read, a window hidden under the dock, buying or activating broken; all else is one line on the after-launch list. No new checks, drafts or mends. Each job is read once, by me; the Lead only starts them. Lanes 3 and 5 stop now, the Site Builder after the live site, lane 2 after KD-628 and KD-636, lane 4 after KD-633 and KD-634. Lane 3's list on 1b5a19dc isn't run, so the text table's four gaps (dock over icon names on Hide Always, a window half light half dark behind it, a change of Scene in all eight, a hidden dock coming up) stay NOT JUDGED.
A (379eb760: ea25279d, #568, KD-634) and B (f3ee8df3: A and KD-633) checked: right, no tag, not started.

**06:04:** lane 5: the Update test (an older build to this one with its settings, and back) was last green on 26 December (160579125120, 45e270eb); the settings file, the installer and Start with Windows changed since. NOT JUDGED on every build to sell; put on the new build's list, one run. The hour-long memory runs are from 25 December: NOT JUDGED on the new build, named in the end. #570's check head 625a0462 read, no fault, runs on the fallback and on 52209877371 (KD-636, KD-628).

**06:04: KD-633, second run 52212788283 on 1b5a19dc: 11 of 11 green on Windows 10's shell and on Windows 11's.** Room 70 px through every change of wallpaper, colour and Scene, after a restart of Explorer; the taskbar's own 40 and 48 px back within 22 ms after Quit and End task, a full-size window with it. So a wallpaper or a Scene does not cause it. Still unexplained: the eight pictures of the design part. One last run goes its own way (scale set right before the start, its own window) and changes the scale while the dock runs. Red there: the mend rides; green: it stays out.

**06:05: KD-628's mend for the new build is lane-2/stays-open cd75b4d7 (one commit on ea25279d, in place of #571). Read, no fault found, not run on Windows.** Edit dock, all other panels and every menu now look at which window is in front, by its top-level window, before they close: they stay for their own page, Edit dock also for the dock; another app, Settings or a widget that takes the keyboard closes them as before. The unit test is red without it and red when every window of Kaleo's counts. Not covered: a hidden Island brought by F6 may go again when a screen reader focuses in it (after launch). Windows judges it by forty rounds each in Edit dock, Control Center and an app's menu, first without the mend (52213994224, running).

**06:10: 52213994224 on 1b5a19dc's installer read (161464230797).**
- **KD-636: judged and right there.** All 23 steps: a note, to-dos, a timer and an alarm keep what was in them after a restart, after End task with the panel open, and put in again after each; the panel didn't go once. Still to be judged on the running and the new build.
- **KD-628: red, and wider than thought, S2.** When a program focuses something by UI Automation, Control Center closed 40 of 40 times and an app's menu 40 of 40; Edit dock 2 of 40. A click into another app closed each of them, as it should. A buyer with Narrator can't use a menu or a panel at all. The mend cd75b4d7 covers all three and is in A and B; it has to come out green on the new build. 1b5a19dc and 52209877371 don't have it.

**Site, live page (31b3dd45): KD-585, KD-597 and KD-598 closed.** Hero, two quick picks with the pictures held back: 32 of 32 right, lowest 6.93, 1440 and 390 wide, light and dark. **New: KD-637 (S3, after launch):** the Seven moods do for about 0.3 s what the hero did, 1.8 to 1 on the dock's words, only when a pick comes before the pictures are fetched; right on a slowed network (4.91).

**06:16: KD-633 shown on Windows 10's shell, on 1b5a19dc (52214821075, 161467954055).** The dock is started right after the scale was changed: Explorer grants the dock 70 px and gives the room away again within half a second; it stays at 40 px, and a full-size window ends 30 px under the dock (1040 for 1010), until something makes Explorer look again. Green: a new start with no pause, after End task too, the switcher part's way, and all wallpapers and Scenes. By the core chat's rule the mend rides.
- **The new build is B, 2a0f534a (claude/run-newB4-1798427749), word to start given.** ea25279d + #568 + KD-634 + KD-628 (cd75b4d7) + KD-633 (7c5dd29f: the same band again, first one pixel deeper). Read, no fault found, no tag. The last before the launch.
- Open, **KD-638, NOT JUDGED:** with the scale changed to 125 and back while the dock runs, room and window are right, but the page says its glass begins 97 and 71 px too high. Either an old answer of the page or a dock that floats; no picture was taken. Judged on the new build with pictures.

**06:23: 52209877371 (ea25279d), first results.**
- **KD-636: right here too** (52215066220, 161467654530), 23 of 23 steps, the panel went 0 times. KD-628 red as on 1b5a19dc: Control Center and an app's menu closed 40 of 40, Edit dock 0 of 40 this time; the mend is only in the new build.
- **Taskbar safety on Windows 11's shell: green** (161467026321), no red and no NOT JUDGED.
- **First start on Windows 10's shell: red in the check, KD-384 in the picture** (161470269280). In 2 of 7 starts, both cold, Windows' own taskbar lies over the dock for one look, 32 ms, about 0.1 s after it had gone, then it is gone for good. A bar is there all the time; the check counts it as "no bar" because Windows says its taskbar is hidden while it still paints it. Within the 105 ms accepted for KD-384, S4. 1b5a19dc had 0 of 7; nothing between the two builds touches the start.
- **The last build runs:** 52215694187 (2a0f534a), Update test 52215829713. KD-633's check for it, 41e896a1, read: 21 cases on each shell, the failing way six times, pictures for KD-638.

**06:26: KD-633 without its mend: red 6 of 6** (lane 4's count, 52215893060, Windows 10's shell, 1b5a19dc). So no race: Quit, a change of scale and a new start at once lose the room each time, for 11 to 15 s; without the change of scale it's green. On the new build the six tries count only if each prints "asked for its room again 1 time(s)" and the room is back at 70; a green without that line proves nothing, more than one ask per loss is a finding. Site, part 2: hero right on a slowed network too, Seven moods red only with the pictures held back (KD-637, 8 of 8, 1.51 at worst).

**06:57: 52209877371 (ea25279d) read to its end, no new fault.** Green: both taskbar safety jobs (Windows 11's shell alone and beside TranslucentTB), Win+D (14 of 15, Win+comma NOT JUDGED as ever), Full screen (its known NOT JUDGED kinds), KD-636.
- Red with a name: the matrix, KD-492 and KD-493, then the known stop, the 36 behind it not run here; start check (161468456842), five starts sound, KD-511 with its one NOT JUDGED, Edit dock 201 ms; first start on Windows 10, KD-384; KD-628.
- Windows 10's smoke (161470269361): red in covered.ps1, the check's own fault of 28 December 03:00: this run's branch had the script without ff42dbb2. **NOT JUDGED on this installer:** the dock hides itself and gives its room back, it stays and takes it again, Explorer restarts with widgets. The mended script goes with the new build's run (the Lead).
- The start check's 102 pictures weren't opened: this build can't be sold without KD-633's mend, the look is taken on the new one.

**The last build, 2a0f534a: Update test green** (52215829713, 161470092839), 53 of 53: settings kept, a held file, no room on the disk, a copy that breaks off and a version that doesn't start each end with one dock running and the taskbar back after Quit.

**07:04: the fallback's run 52188259592 (1b5a19dc) has ended.** Its last open jobs read by lane 2, the list of results checked by me: six red, all with a name (In the way, Design shots, matrix KD-492/493, Performance KD-635, Glitch watcher KD-632, Edit dock with the old script), the rest green, the licence, Scenes and the three recycle jobs among them. It lacks the mends of KD-633 and KD-628.

**07:42: the last build, 2a0f534a (run 52215694187): installer artifact 18019818577, 20,026,947 bytes, sha256 ce72f2f3d5cdbbe208a19856794245274c140d331545b4f5a17ff81d18482c3e.** Read so far:
- **Green:** Checks; taskbar safety on Windows 11's shell (161494207336, 38 of 38) and beside TranslucentTB (161494207349); on Windows 10's shell first start, smoke and safety (52224075779; safety 38 of 38, the three cases left open on the build before are judged now); Update test (53 of 53).
- **KD-628 mended on Windows** (52223843040, 161495775957): focused as a screen reader does, Edit dock, Control Center and an app's menu closed 0 of 40 times each; without the mend 40 of 40 for the last two. A click into another app still closes each.
- **KD-636 judged and right:** 23 of 23 steps, the panel went 0 times.
- **Edit dock in Clear, seen now:** dark and light, all edges, S and L (a drag in Clear and dark not seen, that picture is Solid), every name reads even with a terminal full of words behind and no blur. With real blur NOT JUDGED on a test machine.
- **Edit dock's reds:** the menu by keyboard on Start is gone after 28 ms (**KD-489**, first update); first opening after a start once 297 ms, over the 278 let through (**KD-565**), the 27 others 151 to 264; memory a minute after Done 11.2 MB over, limit 10 (**KD-625**, watch: 22, 5.2, 10.3, 11.2). Three blank frames, the camera's.
- **Win+D (161499246057): red, KD-482 is back once.** "Show desktop" in the dock's menu, the second way back: the widgets lie over the windows for 8 ms. 13 of 15 right, Win+comma NOT JUDGED as ever. No line of the widgets' code changed since the build before, where the same job was green.
- **Start check (161495029415): sound,** five of five, panels 44 to 113 ms, Edit dock 210. Red only by KD-511 and its NOT JUDGED. The 15 pictures of the starts opened: nothing new.

**07:44: the last build on Windows 10's shell, and its tooltips.**
- **Taskbar safety beside TranslucentTB: green, 40 of 40** (161498408171). It had been allowed to stay NOT JUDGED; it's judged on test Windows now.
- **Design (161498408216), KD-634's mend is right there:** 12 pictures opened by me, 26 by lane 4. Menus, previews, Control Center, the clock and Alt+Tab show the blurred desktop in place of black, and every text I looked at reads; lane 4's lowest figure is 6.2. Eight red lines, down from 28: six "is drawn, not black" in Dark, whose limit the dark glass can't meet (23 to 29 percent for 30), by the pictures not black, the check's own; two of the crossing check, which doesn't find four icons on that machine.
- **New in the pictures, S4, KD-634's rest:** the blur fills the whole box, so outside each round corner of a menu lies a small square a shade lighter, about 8 px, seen only when looked for. Does a real Windows 10 PC do it too: NOT JUDGED, real-PC line 130; by the ruling of 05:27 it doesn't hold the launch. NOT JUDGED too, as before: a tray that grows after the start, KD-357's first start, KD-602's two sound cases.
- **Two-line tooltips (161500707702), four glasses:** KD-626's Prism is up from 3.9 and 4.0 to 4.4 and 4.5. Solid 9.4 and more. Over a light window with Dark: Clear and Frost 4.2 to 4.4, own colour 5.1. The two at 4.2, "Online" and "2 hr 10 min left", read 4.2, 4.2, 4.4 and 4.5 at their four places, so the middle is 4.3: **KD-582, named exception.** The small Island's time in Night 4.3, the same. In Stream NOT JUDGED this time (no time in the picture); on 1b5a19dc 4.4.

**07:48: the matrix on the last build (161494207780): 18 scenarios 20 of 20,** then alt-tab-mouse and alt-tab-dead red and the script's stop, line for line as on the builds before (**KD-492**, **KD-493**, the test machine loses the keys). No crash, no dump. The 36 behind the stop run on their own (52225629674). Every job of the list runs or is read; the last end by about 10:00, told to the core chat with 11:30 as the latest.

**07:56: KD-633's check on the last build (52226113409): two real reds on Windows 10's shell (161503982419, log and pictures read).**
- **KD-638 (S2): the dock floats after a change of scale while it runs.** At 125 percent it is drawn from 877 in place of 992, back at 100 percent from 939 in place of 1010; the window's own rect says the same. It lies over the lowest part of the window in front, its shadow stays at the right place, and over a light window its clock and date are nearly gone. Still so at the end of the case, about 9 s; how long, not known. Not new: 1b5a19dc gave the same kind of figures (895, 939). Windows 11's shell: right. Does a real Windows 10 PC do it too? Not known.
- **KD-633: the mend doesn't help there, 6 of 6 red.** The app sees that its room is gone, asks three times in 1.1 s and gives up; Windows gives it back only when a window closes, 15 s after the start. Without a change of scale right before the start all is right.
- Windows 11's shell (161503982390): 20 of 21, all six tries keep the room; the one red is the check's own, a console window lies in the picture.
- By the word of 05:47 KD-633 shown and not mended is a launch cell, and a window hidden under the dock is one of the freeze's exceptions: both go to the core chat with the question of one more build. Lane 4 looks for the causes, no run, no build.

**08:02: lane 4 on the two Windows 10 reds, from the log and the code.**
- **KD-638** stays until something gives the dock another place: its size, edge or hiding, another scale or resolution, or Quit and start. A hover or a new window doesn't end it (from the code; seen for about 9 s). The app compares with the place it remembers. A second screen coming or going takes the same way through the app, not seen. Mend: lane-4/kd-638 on 2a0f534a, about 40 lines, below Windows 11 only, not pushed yet and not read by me.
- **KD-633 is narrower than the ruling's words.** On the last build every wallpaper and Scene case keeps its room on Windows 10's shell, 11 of 11. Red is one way only: a dock that starts within about a second of a change of scale. There Explorer works out no room at all, not even for its own taskbar; cause not known, no second mend by guess. One short probe on Windows 10's shell allowed by me.
- My advice to the core chat: one more build with KD-638's mend alone; KD-633's rest a named exception, first update.

**08:11: the core chat's word of 08:14.** One more build, the last whatever is found: 2a0f534a plus KD-638's mend alone, every changed line only below Windows build 22000, shown by the diff and a unit test, read by me before the start; not so by 10:00, then no build and 2a0f534a is sold with KD-638 as a named exception. Red on the new build means the same.
- KD-633's rest: named exception, first update; 52229044467 is its last run. KD-482 (8 ms once) and Edit dock's 297 ms once are let through, KD-625 stays a watch.
- On the new build only: both taskbar safety jobs, one start check and Full screen on Windows 11's shell; first start, smoke, safety and the room check with pictures on Windows 10's. All else carries over from 2a0f534a and is read to its end there.

**08:16: lane 4's probe on Windows 10's shell (52229044467), as read by lane 4.**
- **KD-638** measured: right 40 ms after the change of scale, about 60 ms later 67 px too high, and there for the whole 60 s. A new window or closing it doesn't end it, Quit and start does. Put back once from outside, Windows leaves it (10 of 10 over 10 s). With the mend the dock will stand wrong for about half a second.
- **KD-633's rest:** 10 of 10 failing starts lost the room; it came back by itself after 10.5 s once, once it was still gone after 14 s. Of the ways tried only setting the work area directly helped, and that would have to be put back at every exit. For the first update; no more runs.
- The new build's room check: head 43ed3245, windows10_parts=room, with a change of resolution. A second screen: NOT JUDGED, the scripts have no means. The six tries of KD-633 are expected red.
- Island pointer on 2a0f534a (161494207748): read, green, 0 failed; its NOT JUDGED cases stand on the real-PC list.

**08:29: KD-638's mend read, my go for the last build given to the Lead.** lane-4/kd-638 e21cab562699329c68fc1ec425ab76183e4e8ab5, one commit on 2a0f534a, three Rust files, no page.
- In the look at the room that is there already, half a second after Windows settles, it reads where the dock's window stands and puts it back, three times in a row and ten a minute at most.
- Below build 22000 only: the reading, the move, the count and the log all stand behind the gate; from 22000 on one kept answer is asked and it returns. Its unit test covers 22000 to 26200 and 19041 to 21999. A build number that can't be read counts as Windows 11.
- It leaves a dock alone that is on its way to a new gap, keeps its place among the windows in full screen, and gives the window its clip again. What it could make worse, Windows 10 only: a program that keeps moving the dock is answered three times, then left.
- Right by reading only; Windows shows it in the room check (43ed3245).
- **The matrix's 36 behind the stop on 2a0f534a (52225629674): all 20 of 20,** alt-tab-bare 10 of 10, no crash, no dump.

**08:30: the last build's head read and let go:** 463830832f6fde7fb85c7aaf9798cb10010a3477 on claude/run-lastC-1798435821 = e21cab56 + three lines of ci.yml (matrix, Win+D and Island pointer off for this run). No tag. The Lead has read KD-638's mend too, no fault.

**08:59: the core chat's word of 09:00.** 2a0f534a is right on the owner's Windows 11 PC (08:33 to 08:51); **KD-603 closed**; KD-601 open, the owner looks. The last build runs since 08:30 (52232130322).
- **KD-639, found by the owner first, launch cell: the dock's "+2" list.** The row Claude Code usage has a black sign on the dark card, and a click on a row does nothing. Cause read in the code on 463830832: Glyph.tsx colours the sign by `var(--kd-brand-claude)`, and iconOf (MoreWidgets.tsx) hands the drawing to the list's image, where that variable doesn't exist; NetworkTile, ClaudeTile and every other kind without onPress are no buttons, so the row's press reaches nothing.
- GitHub's and Vercel's marks are in ink (currentColor) and drawn as a mask there, so they aren't hit by it; the mend must not turn them into a fixed colour.
- For the core chat: Kaleo has no Wi-Fi list of its own, the Wi-Fi tile opens Windows' list of networks; Network speed gets the same. And a row can't know that it opens nothing without one yes or no passed through Rust.
- Lane 2 has it, draft only. One closing build on the core chat's word. Not caught by the tester: no script opens this list, and I find no round in these reports that judged it.

**09:02: the core chat's word of 09:07; processor load on 2a0f534a green.**
- **KD-639:** one yes or no may pass through Rust; Network speed opens Windows' list of networks; every widget with nothing to open loses the button look in the list.
- **KD-640, found by the owner first (video of 2a0f534a), for the closing build: the bell's panel blinks as it opens.** Quiet rows for about 0.3 s, then about 170 ms with nothing, then the list fades in. Read in the code: the quiet rows go in the step in which the groups come, and those start at opacity 0. Lane 4 has it, two commits: the crossfade, and the list of the last time from the page's memory.
- Open with the core chat: the second one goes against docs/notifications.md line 22 ("Closing the list drops it ... nothing of Windows' outlives the list").
- The closing build not before the core chat's word, about 18:00.
- **Performance, by cycles (52226349186, 161503758808): green, KD-635 closed.** Idle 0.391 percent with 21 widgets on the desktop, 0.163 under a full-size window; 5.89 times the old build's cycles, limit 7.0. The check's proof: a load of 1.5 percent read as 1.498, 0.5 as 0.498. Another processor than on 25 December (EPYC 9V45), so the 1,480 million can't be compared. Memory with 21 widgets in use 80.5 MB.

**09:09: KD-639's mend read, no fault found:** lane-2/list-rows ca7c27d2978665396d24eb5341e1368dc8312d03, four commits on 463830832, for the closing build.
- The sign's fill and stroke are written into the copy; what is in the ink stays currentColor, so GitHub's and Vercel's marks follow the tone as before. Claude Code's is its orange on both cards (seen by lane 2 in Chromium, not on Windows, not in high contrast).
- A tile that is no button makes a row without hover, press or click; the arrows, right-click and the menu key still reach it, the list stays open. One bool through Rust, data only.
- Network speed opens Windows' list of networks; on a PC without Wi-Fi it has no press.
- What it could make worse: Network speed in the dock takes a click now, also one by mistake, and asks for the radios as the Wi-Fi tile does.
- The pictures on Windows: about 15 lines in edit-dock.ps1, being written; red first on 2a0f534a's installer. Opening Windows' list of networks will be NOT JUDGED on a machine without Wi-Fi: the owner's PC.

**09:16: KD-639's check is written** (lane-2/list-check 10bc0ca0161d45c3b2b92719854e2b3902d3acfb, run only, never on Windows yet); one run on 2a0f534a's installer asked of the Lead, red first: expected red in both tones are the sign's colour, Uptime's light, and the click on Uptime. If the sign or the light is green there, the check is wrong.

**09:20: the core chat's word of 09:23.** KD-640: the crossfade only, on every opening; no remembered list, the rule in docs/notifications.md stands. KD-639's check runs red first on 2a0f534a (52238038007). A wish of the owner for the first update is on the list (Island, Step aside); no work on it now.

**09:40: the last build's installer is out, and KD-639's check is red where it has to be.**
- 463830832, run 52232130322: Checks green; installer artifact 18028255833, 20,031,663 bytes, sha256 c382b6505ebba9cfc586f6af2b0b293dc7c774a7eb984756966ad1e7d1fcab5f. Running: both taskbar safety jobs, then Full screen; start check 52240430577; Windows 10's shell 52240692417; room check 52240952684.
- KD-639 on 2a0f534a (52238038007, pictures opened): red in Dark and in Light in all three points, the sign black (0 percent of its own colour), Uptime lit under the pointer, the list closed by a click on it. Its own menu by right-click comes. Network speed's click NOT JUDGED, the machine has no Wi-Fi. The check holds for the closing build.

**09:44: first start on Windows 10's shell on the last build (161550532295): red in the check, KD-384 in the picture.** In 1 of 7 starts, the first after the install, Windows' own taskbar, empty, lies over the lower half of the dock in one look of 95 (62 ms between two looks), then it is gone for good. The dock is whole under it, a bar is there all the time. The same picture as on ea25279d (161470269280, 2 of 7), which has no KD-638 mend; 0 of 7 on 1b5a19dc and 2a0f534a. Within the 105 ms accepted for KD-384, S4. A red with a known name.

**09:51: the last build (463830832), four more jobs read; the start check runs a second time.**
- Green: taskbar safety on Windows 11's shell (161547743029, 38 of 38, no stall), Windows 10's smoke (161550532316) and safety (161550532397, 38 of 38, no stall).
- **Start check (161548421253) red, five of five starts sound, pictures of the starts opened, nothing new to see.** A machine about a quarter slower than the one for 2a0f534a (dock after 1.5 s and more, there 1.2). Four lines:
  - **KD-642 (first written as KD-641), new, seen once: as the Island opened in start 4 the app's main thread didn't answer for 266 ms, limit 250.** The Island came to rest 0.24 s later, the picture is right. No such stall in 2a0f534a's run.
  - Edit dock 316 ms, limit 250 (KD-565); the other six 51 to 130. 210 on 2a0f534a.
  - The typing case judged nothing: the check asked for the note's field before Windows told of it, got none and clicked the screen's corner (all desktop icons are selected in its pictures). The check's own. Right after it 42 was typed into five fields and stands in all five. Typing after a full-size window: NOT JUDGED in this run.
  - KD-511 with its NOT JUDGED, as ever.
- The build changes three Rust files that run below Windows build 22000 only, so none of this can come from KD-638's mend. Asked of the Lead: the same check once more on a fresh machine.
- **Windows 11's Design shots on 2a0f534a (161525695269): only the known red lines,** the same as on 1b5a19dc's round: black-blur-switcher (KD-498), the Island over the Stopwatch twice, five looks of the check's own wallpaper, the 1.01 of the check's own, KD-618's five, and nine looks NOT JUDGED (KD-443). With that 2a0f534a is read to its end.

**09:51: KD-640's mend read, no fault found:** 2a1a4e035dd69e388d1ad09b3c3ea93b3dbd349d (lane-4/kd-640-mend, one commit on 463830832, page only, three files). The quiet rows stay until the list has been painted, then both change in one step of 200 ms; reduced motion is a plain swap. Not run on Windows. The film needs one judgement more in glitches.ps1; lane 4 writes it, red first on 2a0f534a.
- The same gap elsewhere, lane 4 by reading: nowhere. Near it: Hidden icons shows an empty grid of the last height until its icons are read. No mend.

**09:52: KD-638 PASSED on test Windows 10 (463830832, room check 161551358302, log and pictures read).** 16 right, 6 red, none unjudged.
- **The scale changed to 125 and back while the dock runs: right both times.** Drawn from 992 and from 1010, as it should be, about six seconds after each change, a full-size window ends right at it. On 1b5a19dc and 2a0f534a the same case was wrong 4 of 4 times. Pictures the same.
- **New, the resolution changed to 1600 by 900 and back: right both times,** drawn from 830 and 1010.
- Not read: the app's own line that it put its window back. A case that passes doesn't print its log, and the log file lies on a host I can't reach. So the half second in which it may stand wrong is lane 4's measurement, not mine.
- **The six red are KD-633's rest, the named exception:** a second dock right after a change of scale gets 40 of 70 px, 6 of 6.
- A second screen: NOT JUDGED, no means.
- Windows 10's shell is read to its end on this build: first start (KD-384), smoke, safety, room.
- `text-on-background.md` is brought up to this build. No red without a name; four gaps stay.

**10:23: the taskbar job beside TranslucentTB is red on 463830832 (161547742993), 22 right, 18 red. One thing by the log, KD-643, new. It runs once more on a fresh machine.**
- Until 06:37 all right, crash, kill and Explorer's restart among them. At "Auto-hide on is kept: menu Quit" the dock put the taskbar back and wrote "stopped; a new copy can start" at 06:38:08, but its process didn't end fully: the exit code was there, the watchdog was never told of an end, 15 s later the process was still listed, and the script's kill didn't take it away.
- The other 17 are what follows: the script asks the process left over to quit, nobody takes that signal, and each new dock finds it and ends itself within half a second (read in the code: a starting dock clears Show, not Quit). They judged nothing, the two cases beside TranslucentTB among them.
- **The taskbar was seen after every case, 40 of 40.** No crash but the one made on purpose, no stall.
- Not known: what held the process, and whether a real PC does it. From the code a buyer's next start would work, as nothing has asked it to quit.
- Not from KD-638's mend, that runs below Windows build 22000 only. The plain job on this installer is 38 of 38, and the four earlier runs of this job last night were green.

**10:23: the second start check is right (161556185886): only KD-511, red as ever.** Five of five starts sound, no stall, panels 53 to 78 ms, Edit dock 205, and the words typed after a full-size window are there. So the first one's three lines were its slow machine and the check itself. The 266 ms are **KD-642** now (written as KD-641 before; the core chat gave that number to the Claude Code tile).

**10:23: KD-640's film is red where it has to be** (161559887561, 2a0f534a): in 2 of 3 openings one frame about 0.56 s after the panel came has nothing on the card (0.0 of 255; quiet rows 11, list 21). Opening 1 had none in 20 frames a second. The check counts now; the green half comes with the closing build.

**10:23: KD-641, from the core chat for the closing build:** the Claude Code tile says a bare 0 when no five hours are going on; "No recent use" in its place, 0 as the short form, one file and its test, else first update. Given to lane 2, on top of ca7c27d2.

**10:36: Full screen on 463830832 is green (161560235136):** 15 and 4 cases right, the faults put back went red as they should, no stall. NOT JUDGED as ever: a topmost window under the shown desktop, a window that always lies under the desktop.

**10:36: KD-641's mend read, no fault found, it rides:** f027204fcdf87121a3e6e83d61bdd76c8c0b9d61 (lane-2/no-recent-use), one line in tiles.tsx on ca7c27d2, tests red first; texts.rs stays. Not run on Windows.
- Bottom and top dock and the +2 list say "No recent use" in every size; a side dock still says 0, by the core chat's word, with the meaning in the tooltip.
- It moves the dock by 13 px to each side when a block ends in M (before 37 px, the other way). A dock that is just full can give its last widget to the +2 list then.
- Until the first reading after a start it says 0 for a moment, as before.

**10:37: the second taskbar job beside TranslucentTB is green, 40 of 40** (161570587284, run 52247404228, a fresh machine, the same installer 18028255833). "menu Quit, twice" ended both times, no process left over, no stall, no crash but the one made on purpose. So KD-643 came once in two runs of this job on this installer, and not in the four of last night's builds.

**10:37: verdict on 463830832: every job of 08:14 is read, and nothing that stays red is without a name, if the core chat lets KD-643 through.** Then it is the base of the closing build: 463830832 + ca7c27d2 (KD-639) + f027204f (KD-641) + 2a1a4e03 (KD-640). The three go together without a conflict (tried by git only).
- Installer 18028255833, 20,031,663 bytes, sha256 c382b6505ebba9cfc586f6af2b0b293dc7c774a7eb984756966ad1e7d1fcab5f.
- Green: Checks; taskbar safety on Windows 11 (38) and beside TranslucentTB (40, second run); Full screen; Windows 10's smoke, safety (38), change of scale and of resolution.
- Red with a name: KD-384, KD-633's rest, KD-511, KD-643 (once).
- NOT JUDGED: a second screen, a battery, the two odd windows of Full screen.

**11:24: the core chat's word.** KD-643 is let through, first update, with the cause; if a process stays over again in the closing build's safety jobs, it goes to the core chat. **463830832 is the base of the closing build and, until that one is read, the one to sell** (installer 18028255833, sha256 c382b650...); 2a0f534a is no longer needed. KD-642 first update. KD-641 right as read. The closing build: 463830832 + ca7c27d2 + f027204f + 2a1a4e03 + what the owner still finds, on the core chat's word at about 18:00. Nothing to do until then.

**17:56: the closing build has its go (the core chat, 17:52),** passed to the Lead: 463830832 + ca7c27d2 + f027204f + 2a1a4e03, nothing else. My own merge of the four gives the tree a82cab98fb1f65774dbca74b4e8b3ac8b631066e; the head's app code has to be the same.
- To read: Checks, both taskbar safety jobs on Windows 11's shell, one start check, the +2 list in Light and Dark, KD-640's film.
- Reach of the merged lines, by the diff: the menu's page (only the rows of the +2 list), the bell's list, and two tiles in the dock itself: Claude Code's words, and Network speed, which can now be pressed on a PC with Wi-Fi. That press can't be judged on the test machines.
- The Lead prepares the pull request for 1.0.0 meanwhile, a draft, no tag, no merge. The live site gives the live key; looked at by me at 17:55, the same one the core chat named.

**18:03: the closing build runs: [52320506764](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52320506764), head 2dfe9daea3212db1c3feca3b7c54d9cfad295d61.** The same tree as my own merge of the four, no tag.
- The draft for 1.0.0 stands: [pull request 572](https://github.com/ZemichaelX/kaleodock-app/pull/572), head 328cce8d4a412a93479ebf50412f9b01c189c246 on main. Compared by me with the closing build's head: the version in four files, and the lines of ci.yml that the test runs had switched off. No tag, no conflict with main.

**18:58: the closing build, first readings.** Installer artifact 18064841509, 20,031,729 bytes, sha256 e73522ec60077c6ed864e480f699e1343e2e1ffed8af6db40c5cce47f0ad416a.
- GREEN: Checks 161813779714. KD-640's film 161847983400: three openings, 116 frames, none empty, the lowest 8.4 of 255 (empty is under 4); red on 2a0f534a before (2 of 3).
- The +2 list 161846837950: KD-639 right in Light and Dark, by the figures and by the pictures. Claude Code's sign in its own orange, Uptime's row stays unlit, a click on it leaves the list open, a right-click opens its menu. The job is red for the two NOT JUDGED lines alone: Network speed's click, no Wi-Fi there.
- KD-641's words "No recent use" can't show there: nobody uses Claude Code on that machine, so its row says "Not used yet". Right in the unit test, NOT JUDGED on Windows.
- Behind the list a terminal's words stand sharp, as the test machines draw no blur. Not new, nothing in this build touches it.

**19:17: the closing build's safety jobs and start check read.**
- GREEN: taskbar safety on Windows 11's shell 161844538150 (38 of 38) and beside TranslucentTB 161844538174 (40 of 40). No process stayed over after Quit, so KD-643 didn't come again.
- Start check 161845692608: five of five starts sound, six panels in 47 to 87 ms, Edit dock 191, the note's field takes its words. Red: KD-511 as ever, and two lines the check files under KD-478. By the films neither is a wrong ink: "Nothing playing" stood for 188 ms before the song came (limit 150), and Memory stood without its number for 348 ms. A stall of 308 ms after the first show, KD-642's kind, now seen on two builds.
- That machine was very slow: the widgets' page took 1,246 ms to build, 77 in this morning's right run; the dock's 1,044 against 323. The diff doesn't touch the song, Memory or the start. The same check runs once more, as this morning.
- Pictures looked at, nine of 102: the bell's panel, Edit dock, Control Center, starts 1, 3 and 4, the low dark window (KD-511), the widgets over a light window, the note's field. No fault but KD-511.

**19:42: the closing build is read to its end. PASSED: 2dfe9daea3212db1c3feca3b7c54d9cfad295d61,** run [52320506764](https://github.com/ZemichaelX/kaleodock-app/actions/runs/52320506764), installer artifact 18064841509, 20,031,729 bytes, sha256 e73522ec60077c6ed864e480f699e1343e2e1ffed8af6db40c5cce47f0ad416a.
- Second start check 161863599683: five of five sound, six panels 45 to 66 ms, Edit dock 153, no stall over the limit, song and Memory at once. So the late lines of the first were its slow machine.
- Its red: KD-511, and the typing case, the check's own once more: the picture before the window came already shows the note empty and every desktop icon selected, so it had clicked the screen's corner and typed nothing into the note. The same case was right in the first start check ("call the printer today"), and 42 stands in all five small fields here.
- NOT JUDGED on this build: Network speed's click (Wi-Fi) and "No recent use" (KD-641), both for the owner's PC; the battery tile; the widgets beside a low dark window, as the dock doesn't turn there (KD-511).
- KD-642: 266 ms on 463830832, 308 ms here, both on slow machines. First update.
