# The real PC list

Everything that no real Windows PC with a graphics card has shown yet. Made on 25 December 2026 from rounds 2A to 2J, the last full run ([51793807572](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51793807572), `next` 935af6e0, still running at 14:50 UTC) and the last finished design run ([51778400579](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51778400579)).

**How it works**

- Every line is **open, which means red**. It closes only when a real PC has shown it. A green CI job closes nothing here.
- The launch waits until this list is empty. Line 58 may stay open, and lines 2 and 6 only if the owner says so.
- **Runs it:** the orchestrator, on the owner's PC, unless "Place" says otherwise. **Mends it** says who gets it if it's wrong.
- **Look with your eyes.** Black, grey, cut, crowded or hard to read is a finding, whatever it was meant to be. Take a picture.

**Builds**

| Name | What it is |
| --- | --- |
| **A** | The CI installer of `next` at a6c0bf9f (the orchestrator, 26 December 08:40), with the mends of End task and Alt+Tab in it. Run [51903778429](https://github.com/ZemichaelX/kaleodock-app/actions/runs/51903778429). It takes the place of 33dcbd6a |
| **B** | A release build with the license, GitHub and Netlify keys in it |
| **C** | B, plus a newer version of it to update to |

A CI installer takes no license key and shows no update row, so A can't show those lines.

**Do twice, where time allows:** lines marked **LD** once with Windows in Light and once in Dark, each over a white window, a black window and the wallpaper.

## THE WALK, 26 December: one sitting of 45 minutes

Build A, a6c0bf9f. Launch blockers first. Nothing in it needs a restart of the PC, sleep, lock, a license key or an administrator. The number in bold is the line in the tables below.

**Before you start**

- Save the owner's own work. Steps 5 and 8 close every open folder window.
- Write down what is set now: Light or Dark, wallpaper, the dock's position, Kaleo's Alt+Tab, Windows' End task switch. Step 15 puts it back.
- Pictures of this PC can show private things. They don't go into the repository or into a pull request.
- Open and keep open: Paint at full size (its white canvas is the white window), Command Prompt at full size (the black window), and a web page full of text.
- A step that looks wrong: take a picture, write the step's number and go on.

| Step | Line | Minutes | Click | Right is |
| --- | --- | --- | --- | --- |
| 1 | **3, 4, 7** | 3 | Quit the old Kaleo from the dock's menu. Start the installer, leave "Run Kaleo Dock" ticked | No question about an administrator. About 30 seconds. The taskbar goes only once the dock is there. Pins, widgets and settings are as before |
| 2 | **15** Dark | 2 | Windows Settings, Personalisation, Colours: Dark. Paint in front. Right-click the dock's empty glass and leave the menu open for two seconds. Then choose "Enter license key" (it says "License" if this PC has a key). Type nothing. Close it. Once more with Command Prompt in front | Every word easy to read, the grey ones too. No black card, no black menu |
| 3 | **28** Dark | 4 | Dock's menu: tick "Use Kaleo Dock's Alt+Tab". Press Win+E until 13 folder windows are open. Hold Alt and press Tab all the way round, then with Shift back. Rest the mouse on a card. Open 7 more, so 20, and do it again. Paint in front, then the web page | Kaleo's switcher opens each time, also with 20 windows, never Windows' own. Each window has its picture. The chosen one is whole and in sight, and only that one is lit. Titles and the help line easy to read. What is behind is blurred, not black and not sharp |
| 4 | **77** Dark | 2 | The web page in front. Dock's menu, "Enter license key", so the window lies over the text. Close it. Then the dock's menu alone, then the Control Center (click Wi-Fi or the volume in the dock) | No letter of the page can be read through the window, the menu or the panel |
| 5 | **15, 28, 77** Light | 5 | Colours: Light. Steps 2, 3 and 4 again, Alt+Tab with 20 windows only. Then right-click File Explorer in the dock, "Close all windows" (the row has the number in it) | The same. A white window has an edge on the light card |
| 6 | **73** | 3 | Stay in Light, with a light wallpaper that is dark near the bottom right. Quit Kaleo, start it from Start, look at the dock at once. Start and quit an app with a tray icon three times. Press Alt+1, Alt+5, Alt+0. | The dock is light from the first moment and never turns dark. With each Scene its text changes at once, and Alt+0 brings the old wallpaper back. The late text colour of KD-357 can't be judged here: it comes with the first start after the PC came up, see the owner's part below |
| 7 | **79** | 2 | Windows Settings, System, For developers (on some versions Advanced): End task on. Open Character Map (in Windows Tools), pin it to the dock, close it. Open it from its pin, right-click it, End task. Then open it from Start and do the same. Not Calculator or Notepad: they come from the Store and start another way, so they'd prove nothing here | Both times it is gone at once |
| 8 | **80**, and Explorer's part of **10** | 4 | A phone on slow motion, at the bottom edge of the screen. Film Kaleo's start. Then film Task Manager, Windows Explorer, Restart. A screen recorder is too slow for this: it can show the fault, it can't rule it out | Windows' taskbar goes once and doesn't flash up under the dock. After Explorer is back: one bar only, the dock's. A bar that flickers is **KD-389**, a bar that stays is **KD-399**. The usual log says nothing of either |
| 9 | **35** | 2 | An app in the tray with a white icon, on a light wallpaper. Then end a harmless tray app in Task Manager, and look for 5 seconds. | The white icon is easy to see on a backing of its own. The ended one goes within about a second; if it stays, note the app and whether a click on it makes it go. On Windows 11 a tray icon's picture doesn't change (muted, unread, syncing): that is right, the site's Hidden icons guide says so |
| 10 | **60** Light | 3 | Dock's menu, Settings. All ten pages: General, Dock, Scenes, Glass, Widgets, Wallpapers, Smart moments, Keyboard, License, About. Scroll each to its end | The page is off-white, not grey. Switches, wells and links easy to see. Nothing cut |
| 11 | **75** | 4 | Settings over the web page. Click the web page, right-click the dock's empty glass, Widgets. Ten times. Then with Settings in front: open the dock's menu, Esc. Open the Control Center, Esc. Press Tab | Settings comes to the front at Widgets every time and stays. After Esc it is still in front and Tab moves inside it |
| 12 | **76** | 2 | Settings, Dock, Position: Top, then Bottom, ten times. Watch the edge the dock leaves | It slides off and comes in at the other edge. No piece of dark glass stays behind for a moment |
| 13 | **10** | 3 | Dock's menu, "Quit Kaleo Dock". Start it again. Then Task Manager, Kaleo Dock, End task | Windows' taskbar is back both times, in its old place and with its old hide setting |
| 14 | **22 to 27** Light | 4 | Start Kaleo. **Before any menu, tooltip or Settings: the web page in front, hold Alt and press Tab (KD-398): titles easy to read, no near-black card.** Then Paint in front, then the web page: right-click an app and a tray icon. Rest on an app with one window and with three. Rest on an icon for its name. Search from the dock, type three letters, then nonsense. The clock, the hidden icons. The Control Center: turn the volume and Do not disturb once and back | Soft blur, never sharp text behind text, never black. Every row easy to read. Do not disturb says On or Off. Pictures of the windows are live |
| 15 | | 2 | Put back what you wrote down at the start. Unpin Character Map | |

**If time runs out,** steps 1 to 12 are the launch blockers. Step 13 is short and about the taskbar, so do it before you stop.

**If there is time left, or a second sitting,** in this order, the words stand in the tables below: 22 to 27 and 60 in Dark (6 minutes), 45 (5), 9 (5), 61 (3), 74 (2), 78 (3), 39 (3), 40 and 41 (15, a real game), 44, 42, 29, 30, 31, 34, 46, 49, 50, 13, 62, 12, 16, 47, 51, 55 without the sound service, 56, 59, 37, 36, 32, 43, 53, 38. Line 14 runs along: look at Task Manager after ten quiet minutes and after an hour. Lines 68 and 69 last, they uninstall Kaleo.

**Not in the walk**

| Who | Lines | Why |
| --- | --- | --- |
| **The owner's own hands, on his PC** | 81, 11 | Lock, sleep |
| | 8, 63, and 73 straight after signing in | Restart |
| | 17, 18, 19, 20, 21 | His trial or his license |
| | 33, and the sound service in 55 | Administrator |
| | 57, 64, 72 | His accounts, his mail, his purchase |
| **Another build** (B or C, with keys or an update) | 1, 48, 65, 66, 67 | A has neither keys nor updates |
| **Another PC or a phone** | 2, 6, 52, the desktop half of 54, 70, 71 | A fresh Windows 11, Windows 10, AMD and Intel, a desktop PC, a second PC, a phone |
| **After launch** | 58 | Decided |
| **Closed** | 5 | Passed on the test machine |

81, 11, 8 and 73 fit in one go of about eight minutes for the owner: lock and unlock three times, close and open the lid once, restart once.

**Before that restart (KD-357):** Windows in Light, a dark photo as the wallpaper, "Start with Windows" on. Film the dock as it comes up after signing in. Right is: its text and icons are light from the first moment. In a6c0bf9f they may be dark for up to about a second, that is known and has a mend (#418). With #418 in the build, restart twice: the first start learns the colour, the second must be right at once. In the log the second start says "tone: the dock starts in the ink it picked last time" and never "kept ink corrected". It stays late once, by design, after an update, after the wallpaper or the screen changed, and with a slideshow or Windows Spotlight.

## 1. Install

| No. | Open | Must be seen | Build | Place | Mends it |
| --- | --- | --- | --- | --- | --- |
| 1 | Download the installer in Edge, then in Chrome. Start it | The browser's and Windows' boxes say what our install page says. Every step on that page is right | B | Owner's PC | Lane 5, Site Builder |
| 2 | Start it on a new Windows 11 PC with Smart App Control on | Write down exactly what Windows says | B | Somebody's fresh Windows 11 | Lane 5 |
| 3 | Install, with a clock running | Done in about 30 seconds. No admin question | A | Owner's PC | Lane 5 |
| 4 | Install over the version that is there | Pins, widgets, Scenes and settings are as before | A | Owner's PC | Lane 5 |
| 5 | Install while another Windows account is signed in too | It installs for this account and leaves the other alone. **PASSED on the test machine, 26 December** (33dcbd6a, Installer pages 160302004782, a real second account signed in; install and uninstall) | A | Test machine, with a real second account (as in #369) | Lane 5 |
| 6 | Install on Windows 10 | It installs, the dock comes, the taskbar comes back after Quit | A | Somebody's Windows 10 PC | Lead |

## 2. First start and the dock

| No. | Open | Must be seen | Build | Place | Mends it |
| --- | --- | --- | --- | --- | --- |
| 7 | Finish the installer with "Run Kaleo Dock" ticked | The taskbar goes only once the dock is there. No empty screen, no black block | A | Owner's PC | Lead |
| 8 | Restart the PC with "Start with Windows" on | The same, straight after sign-in. The dock comes by itself. **Half seen, 26 December, 9c595397, from the log:** a sign-out or shutdown put everything back in about 3 s, and at the next sign-in Windows' taskbar was right. The start with Windows was off, so the dock's own start is still open | A | Owner's PC | Lead |
| 9 | The dock, at all four edges, S, M and L. **LD** | Clear glass with a real blur. No black, no square corners, no pale strip. All icons easy to see, a dark icon on a dark dock too | A | Owner's PC | Lead |
| 10 | Quit. Then End task in Task Manager. Then restart Explorer | Windows' taskbar is back each time, in its old place and with its old hide setting | A | Owner's PC | Lead |
| 11 | Lock and unlock. Sleep and wake. Close and open a laptop's lid | The dock is drawn at once, never empty. Win+1 to Win+0 still work | A | Owner's PC, it is a laptop | Lead |
| 12 | Change the display scale with the dock on. Unplug and plug a screen | The dock moves and stays sharp. Open menus close | A | Owner's PC | Lead |
| 13 | Move along the icons, for a minute | Smooth. No jumps, no icon that shakes | A | Owner's PC | Lead |
| 14 | Leave it alone for 10 minutes with a few widgets out, then use it for an hour | **NOT PASSED on the owner's PC, 26 December: 195 to 201 MB two minutes after the start, 241 MB after eight (KD-406).** **9c595397 on the same PC, 26 December: 89 MB a minute after heavy use, 116 MB with a Focus timer in the Island, 80 MB a minute after pausing it, 100 MB after six quiet minutes: under the limit.** Open: whether it goes on rising at rest (30 quiet minutes), and an hour of use. Task Manager: under 1% CPU, under 150 MB at both times | A | Owner's PC | Lead |

## 3. License window

| No. | Open | Must be seen | Build | Place | Mends it |
| --- | --- | --- | --- | --- | --- |
| 15 | Dock menu, "Enter license key". **LD** | **PASSED on the owner's PC, 26 December** (a6c0bf9f, seen by the orchestrator, Light and Dark). Every word easy to read, also the grey ones. No black card (**KD-343**). Leave the dock's own menu open for two seconds too, with the Island on: if Windows draws the blur black there, the menu turns solid (**KD-368**). In Dark over a white window too: by calculation that was 1.2 to 1 before the mend | A | Owner's PC | Lead |
| 16 | The same at text size 200%, in a low window | It scrolls. The bar is Kaleo's thin one, not a white Windows one (**KD-347**) | A | Owner's PC | Lead |
| 17 | The window at the end of the trial. **LD** | "Your 7 days are up" is easy to read, both buttons too. The taskbar is back. Then press Buy with the browser full size: this window has a taskbar button and is in Alt+Tab, starting Kaleo again brings it to the front, and the cursor is in the key field (**KD-350**) | A | Owner's PC | Lead |
| 18 | Buy, get the mail, type the key | The owner's own purchase. The key comes, the window thanks, the dock stays | B | Owner's PC, by the owner | Lead, Site Builder |
| 19 | Type a wrong key. Type a key with the network off | A clear sentence that says what to do | B | Owner's PC | Lead |
| 20 | The trial ends while a game is on | Nothing happens until the game is closed (KD-282) | A | Owner's PC | Lead |
| 21 | The trial's reminder | The toast shows once, is easy to read and says the right day | A | Owner's PC | Lane 5 |

## 4. Menus and panels

All of these stood over a blur that the test machines can't draw. No check has judged how one of them looks.

| No. | Open | Must be seen | Build | Place | Mends it |
| --- | --- | --- | --- | --- | --- |
| 22 | Right-click an app, the dock and a tray icon. **LD** | A soft blur behind, never sharp text through text (**KD-348**), never black | A | Owner's PC | Lead |
| 23 | Rest on an app with one window, with three and with nine. **LD** | Live pictures of the windows, titles easy to read. Click one, close one | A | Owner's PC | Lead |
| 24 | Rest on an icon for its name. **LD** | The name is easy to read at once | A | Owner's PC | Lead |
| 25 | Search from the dock, type, find nothing. **LD** | Same glass, every row easy to read | A | Owner's PC | Lead |
| 26 | Clock, hidden icons and the "More" menu of a full dock. **LD** | Same glass. Days of the other months still easy to read | A | Owner's PC | Lead |
| 27 | Control Center. **LD** | Wi-Fi, Bluetooth, volume and brightness are right and work. Do not disturb says On or Off, not a grey "Waiting for Windows" (**KD-349**) | A | Owner's PC | Lead |
| 28 | Turn on Kaleo's Alt+Tab, hold Alt, press Tab. **LD** | Titles and the help line easy to read over a white window (**KD-344**). A picture of each window (**KD-345**). What is behind the switcher is blurred, not black and not sharp. A white window has an edge on the light card. With the mouse resting on a card, only the chosen one is lit. With 13 windows and with 20, forwards, with Shift, round the end and while typing: the chosen one is whole and in sight, and the help line is there (**KD-358**). With 20 windows it is Kaleo's switcher that opens, not Windows' own (mended in #414, seen with 18 on the test machine). As the very first thing after a start, over a white page, before any menu: titles easy to read, no near-black card (**KD-398**) | A | Owner's PC | Lane 3 |
| 29 | The bell, with Windows notifications in it | The apps' names and pictures. Clear all empties it | A | Owner's PC | Lane 4 |
| 30 | A timer that runs out, over a white and a black window | The toast is easy to read. Snooze and Stop work | A | Owner's PC | Lane 4 |
| 31 | The Island: rest on it, open it, click beside it | It grows smoothly. A click beside it reaches the window behind | A | Owner's PC | Lane 4 |
| 32 | Drag a file onto an app, a preview, the shelf and a hidden dock. Then the four steps in [round 2J, part 4](round-2j.md) | The icon under the file reacts, its window comes, the file lands (KD-285, 300, 302, 305) | A | Owner's PC, second screen, network drive | Lane 4 |
| 33 | Start a program as administrator, click it in the dock. Then put that window behind the Island, open the Island and click, double-click and drag in the window right beside it | Its window comes to the front (KD-337). Beside the Island the window gets every click (**KD-430**: no test machine can judge this one) | A build with [#383](https://github.com/ZemichaelX/kaleodock-app/pull/383) | Owner's PC | Lane 4 |
| 34 | Win+T, Win+B, arrows, Esc with a menu of Windows' own taskbar open | The ring shows where you are. Esc closes the menu first | A | Owner's PC | Lead |
| 35 | Tray icons: a white icon, an app you end in Task Manager; on Windows 10 also an app that changes its picture | The white icon is easy to see, the dead one goes; on Windows 10 the new picture shows. On Windows 11 the first picture stays, which is right and stands in the site's guide | A | Owner's PC | Lead |
| 36 | Right-click an app whose recent file is on a network drive that is off | The menu opens at once, the dock doesn't freeze (KD-281) | A | Owner's PC, network drive | Lead |
| 37 | Narrator over the dock, a menu, Search, the license window. Then Magnifier | Each thing has a name. The end of the trial is read out. Memory stays under 150 MB (KD-321) | A | Owner's PC | Lead, lane 2 |
| 38 | TranslucentTB or ExplorerPatcher next to Kaleo, then freeze Explorer | One bar only. The taskbar is back after Quit | A | Owner's PC | Lead |

## 5. Scenes and full screen

| No. | Open | Must be seen | Build | Place | Mends it |
| --- | --- | --- | --- | --- | --- |
| 39 | Alt+1 to Alt+7, then Alt+0 | Apps, widgets, colour and wallpaper change together. Alt+0 brings your own back. The dock and all text are easy to read on each wallpaper | A | Owner's PC | Lane 5 |
| 73 | Windows in Light at 125%, a light wallpaper with something dark near the bottom right. Sign in with Kaleo starting by itself and look at the dock at once. Then start and quit an app with a tray icon a few times. Then press Alt+1 and Alt+5 | The dock is light from the first moment and never turns dark (**KD-359**). With Alt+1 and Alt+5 its text and icons change with the wallpaper at once (**KD-357**: once on the test machine the first look at the wallpaper took over 10 s) | A, with #394 | Owner's PC | Lane 4 (KD-357), lane 5 (KD-359) |
| 74 | Put a Stopwatch widget under the Island, then start an app | The Island's two lines are easy to read, and nothing of the widget reads through them (**KD-360**) | A | Owner's PC | Lane 4 |
| 75 | Open a browser, then Settings from the dock's menu so it lies over the browser. Click the browser, right-click the dock's empty glass and choose Widgets, ten times. Then with Settings in front, open the dock's menu and press Esc, and open the Control Center and close it with Esc | **PASSED on the owner's PC, 26 December** (a6c0bf9f, seen by the orchestrator, 6 of 6, Esc and Tab). Settings comes to the front at its page every time and stays there (**KD-362**). After Esc it is still in front, and Tab moves inside it (**KD-367**) | A, with #396 and #397 | Owner's PC | Lane 5 |
| 76 | Settings, Dock: change Position from Bottom to Top and back, ten times, and watch the edge the dock leaves | **PASSED on the owner's PC, 26 December** (a6c0bf9f, seen by the orchestrator, 5 moves, no strip). The dock slides off and comes in on the other edge. No piece of its dark glass stays on the old edge for a moment (**KD-366**). Another open window may shift by itself: that is Windows | A | Owner's PC | Lane 2 |
| 77 | Open a web page full of text. Dock menu, "Enter license key", so the window lies over the text. Then the dock's menu and the Control Center over the same page. **LD** | **PASSED on the owner's PC, 26 December** (a6c0bf9f, seen by the orchestrator, Light and Dark: the blur is real in the menu, license window, Control Center, clock, hidden icons, search and Settings). What is behind is blurred. No letter of the page can be read through the license window, a menu or a panel (**KD-369**) | A | Owner's PC | Lane 5 |
| 78 | Make a copy of a picture your wallpaper, then delete that file. With no Scene used yet, press Alt+4. In the toast press Go back, then press Alt+6 | The toast is there at once with its words and buttons. Go back brings the Desktop back. At Alt+6 it asks about the wallpaper once more, without Go back (**KD-373**) | A | Owner's PC, and the next run's A Scene's wallpaper | Lane 5 |
| 79 | Windows Settings, System, For developers: End task on. Open Character Map from its pin on the dock, right-click it, End task. Then the same with it opened from Start | NOT JUDGED on the owner's PC on 26 December, green on the test machine (160483554776). Both times it is gone at once (**KD-386**, mended in #416). | A | Owner's PC | Lead |
| 80 | Film the bottom edge of the screen in slow motion while Kaleo starts, then again as Explorer starts anew (Task Manager, Windows Explorer, Restart) | Once Windows' taskbar has gone it doesn't flash up again under the dock (**KD-389**: Windows shows it up to five times in 30 ms and the dock hides it each time; no picture shows it), and it doesn't stay up either (**KD-399**). For the exact times, start Kaleo with KALEO_LOG=debug for this one start | A | Owner's PC | Lead |
| 81 | Windows+L with Kaleo running, wait two minutes, unlock and right-click an empty place on the dock at once. Then click the desktop. Three times | The dock's menu opens at the first right-click and closes at the click (**KD-390**: Kaleo restarts its page while the screen is locked, and in a test one menu near such a restart was missed) | A | Owner's PC | Lane 2 |
| 82 | The same installer on a PC without WebView2, and an update from an older build to this one, then back from one that doesn't start | **Without WebView2: PASSED on the test machine, 26 December** (1.0.0 built from a6c0bf9f, 160514579100). **The update: NOT JUDGED on this build** (KD-413: the check clicked a widget instead of empty glass; mended in #426); 1.0.0 finds and downloads 1.0.1 by itself, taking it and going back last ran green on 33dcbd6a | A | A new run of the rehearsal's buyer step with #426 in it (test machine), then the owner's PC | Lane 5 |
| 83 | Windows in Light, a window that is black above and white below, nothing else on the screen. Right-click the dock's glass left of the hidden icons arrow, then the glass between the tray's tiles | The menu's rows can be read both times (**KD-403**: opened from the tray half it had no grey card, 9 of 11 times, with a small window of another program over that corner) | A | Owner's PC, the next look | None yet |
| 84 | Hide the dock on Always, a light wallpaper, a dark window in full size. Bring the dock in at the edge. Then a light window. Then the same with In the way | **Confirmed by the owner on 26 December, picture and video.** With the mend: clock, tray icons and the Island can be read over both, from the first moment (**KD-404**, **PASSED on the owner's PC over dark windows, 26 December**; over a light one still open); neither the words of the window behind nor the names of desktop icons to be read through the glass (**KD-411**; 26 December: the words still show between the tiles; he is content with it, **KD-442** is withdrawn) | The Spotify build of 26 December (installer 17909303860): the first line of what he tries | Owner's PC first, then the test machine with the mended check | Lane 4 |
| 85 | Hide the dock on Always, an app in full size (Claude, Paint). Pointer to the edge, ten times. Then with Snipping Tool: pick an area, record 30 s, stop, and to the edge each time. Then click the bare desktop and to the edge. Then F11 in the browser and a film in full screen, there and in Windows' Media Player | **Real, and only half mended by #430: the owner's log of 26 December, 11:45 to 11:50.** With the whole mend: the dock is in front every time and takes the click, and the Island is there, also while Snipping Tool picks or records and over the bare desktop (**KD-405**). Over F11 and both films it stays away. **Partly shown on 26 December by the log:** in front seven of seven times with a clear window over the screen, 16 times brought by the edge; F11 and the films are open | The Spotify build of 26 December (installer 17909303860). Known there: with another program that keeps pushing itself in front the dock may not come for a while (**KD-425**, mended for tonight) | Test machine, then the owner's PC | Lane 2 |
| 86 | The same dock: move the pointer off it. Then from the dock into a preview, a menu and the Control Center | It begins to leave after 0.3 s, no longer 0.8 s (**KD-414**), and doesn't leave while you go into something it opened | The build with the mend | Owner's PC | Lane 2 |
| 87 | Kaleo's Alt+Tab on, one always-on-top window open. Use app A, then app B, then press Alt+Tab quickly, four times | It goes back and forth between A and B, never to the always-on-top window and never nowhere (**KD-407**, not judged on the test machine yet: KD-436). Minimise the browser you have just used: it is the second card, as in Windows' own, and minimised windows have a picture where Windows shows one (**KD-440**, wrong in the build of 26 December) | The build with #429 | Test machine, then the owner's PC | Lane 3 |
| 88 | One File Explorer window open. Middle click its icon, then Shift and a click, then New window in its menu, then a plain click. The same with Windows Tools | A new window in front each time, a plain click opens none (**KD-408**). New window in the menu opens Home, not one of the pinned folders above it (**KD-437**) | The build with #432 | Test machine, then the owner's PC | Lane 3 |
| 89 | At least ten notifications waiting in Windows. Click the bell, five times. Then once with none. Then Control Center's Wi-Fi list, the hidden icons and the clock | The panel is there at once, once, at one size, and the notes fade in where they stand. No small card first, no jump, no empty shadow. Where the list is longer or shorter than last time, the card glides to its size without stutter (**KD-416**, **PASSED on the owner's PC, 26 December, for the notifications: one size, grey rows, then the list**; test machine, 26 December: one size in 14 of 15 openings, the first one's glide not judged). It is there within 0.1 s of the click (**KD-428**, there 88 to 112 ms; the owner's PC without the mend: 68 to 184, the first opening of each kind is the slow one) | The Spotify build of 26 December (installer 17909303860) | Test machine (frames filmed), then the owner's PC | Lane 3 |
| 90 | Right-click empty dock glass, first row Edit dock. Add an app, take one out, add a widget, drag one in from the panel, reorder both, press a minus, Undo three times, Done, then quit and start Kaleo. Again with Hide on Always over a maximised window, with the dock on another edge, and once with End task while the panel is open. Add Quick note there, write in it, take it out with the minus, press Undo; take it out again, press Done, add it again. Open it once more and lock the PC; try it with Narrator, with a contrast theme and with text at 200 % | The panel is there at once, at one size, and never jumps. Pressing an icon opens nothing while it is open. The dock is as you left it after the start. After End task the taskbar is back and nothing you changed is lost. The note shows only in the dock, not on the desktop, and its text is there after Undo and after adding it again. Locking closes the panel. Narrator says each tile's name, whether it is in the dock, and each change; nothing is cut or unreadable (**KD-417**) | The build after this one | Test machine (filmed), then the owner's PC | Lane 2 |
| 91 | Kaleo's Alt+Tab on. With 2, 9 and about 19 windows open, one tall, one very wide, one minimised: hold Alt and press Tab. Press a card with the mouse while Alt is held. Close one window with its X: point at a card, the X has to show, and only that window closes (**KD-492**: right on the test machine, 20 of 20). Then a quick Alt+Tab | It is there at once, also with 19. Pictures keep their window's shape and nothing is cut. The pressed window comes forward and no menu opens when Alt is let go. A quick press shows nothing and goes to the last window (**KD-418**). With 13 windows it is never late, and it never flashes up beside Windows' own (**KD-439**: 178 to 385 ms on 26 December, three times too late) | The build after this one | Test machine (250 ms at 100, 125 and 150 %), then the owner's PC | Lane 3 |
| 92 | Spotify open, music on the Island, in the dock and on the desktop. Twenty songs: five by Next on the Island, five in Spotify's window, five by the keyboard, five that end by themselves | Island, tile and widget show the song you hear within a second, never go back to an older one, and show its own cover, not Spotify's logo (**KD-420**, seen by the owner on 26 December; not in the log of 27 songs that afternoon, cause not known). If one is wrong, note the time: the log says why | The Spotify build of 26 December (installer 17909303860) | Test machine (a small player of our own), then the owner's PC | Lane 5 |
| 93 | Settings, Dock, Island on Automatic, a window in full size, music on. Skip a song, wait, click the middle of the title bar. Rest the pointer at the middle of the top edge, then only cross it. Push the pointer to the top edge over a browser tab in the middle and press at once. Close the window. Then Always, then Off, then restart Kaleo. Once with the dock at the top. Then F6 with a window over it, Windows on Light and on Dark, at 125%, and with animations off in Windows. A timer of two minutes with the PC asleep for three | The Island comes for 4 seconds with the new song, then goes and the click reaches the window. Resting brings it back, crossing doesn't, and the quick press reaches the tab. With a second screen: only windows on the Island's own screen count. Without a window under it, it stays. Always and Off do what they say, also after the restart. No flicker (**KD-419**). With animations off it only fades. The timer's end is said when it is due, not a minute late | The build after this one | Test machine (filmed), then the owner's PC | Lane 4 |
| 94 | Hide the dock on Never. Settings, Wallpapers: pick a dark one that is already on the PC, then a light one, then the dark one again. Then Alt+1 and Alt+5. Film it | The dock's text and icons follow within 0.3 seconds of the picture (**KD-422**). In a6c0bf9f they came 1.7 and 2.3 seconds after the click, the picture after 0.60 and 0.43; by the code 45e270eb is no quicker. With the mend the text must not change before the picture is there either | A | Owner's PC | Lead |
| 95 | A calendar link set, an event in the next half hour, no calendar widget anywhere. Settings, General: switch Next event on the Island off, then on. Then Dock, Island on Off. Then General, Remove calendar | Both rows are there, one under the other, and nothing is cut. Off, the event leaves the Island at once; on, it is back. With the switch or the Island on Off the calendar isn't read. After Remove calendar the row says there is none, also after a restart (**KD-432**, **KD-433**) | The build after this one | Owner's PC | Lanes 5 and 4 |
| 96 | Right-click a tile with a short menu (Control Panel, or an app without recent files), close it, then at once right-click File Explorer. Five times, filmed in slow motion | The tall menu is there in one piece, at its full height, every row where it stays. No squeezed list, no jump (**KD-438**) | A | Test machine (filmed), then the owner's PC | Lane 3 |
| 97 | A dark Scene, icons on the desktop under the Island, no window there. Rest the pointer on the Island until it is fully open, ten times. Then change Scenes ten times by Alt and a number, touching nothing else | It opens in the tone it keeps, dark on a dark picture, and never turns into a white card. After each change it has the new Scene's look once the picture is up (**KD-441**) | A | Test machine, then the owner's PC | Lane 4 |
| 98 | Clear glass, icons on the desktop down to the dock, no window there. In Light, in Dark and in Auto: one light and one dark wallpaper each. Hide the dock and bring it in three times after each change. Look at the dock, the Island and every widget. Then the same with a live wallpaper, if there is one | The picture shows through every one of them each time, and it looks clearly different from Solid. Every word can be read, also Dark on a light picture and Light on a dark one (**KD-443**, blocker). **Seen right on the owner's PC, 26 December, 9c595397:** Auto in all seven Scenes and on the desktop, also after changes a second apart; Dark on the light wallpaper, Light in Game. Still open: a live wallpaper, Island and widgets one by one | The try build of 26 December, evening, for the glass; the words with the build after it | Owner's PC tonight, then the test machine | Lane 4 |
| 99 | Ten Scene changes by Alt and a number, ten wallpapers picked in Settings | The picture is there within 0.3 s, and dock, Island and widgets have its look at the same moment, and it is as sharp as before (**KD-444**) | A | Test machine, then the owner's PC with his log | Lane 2 |
| 100 | KD-446: with music playing, put the pointer on the Island over a light window with text at the top | The words of the window don't run through the song's title, and the card's edge can be seen | A | The Windows round, then the owner's PC | Lane 4 |
| 101 | One light maximised window, a dark wallpaper, Clear, Auto. Win+D, look at the Island and the widgets, then a click on a widget and a word in the note. Win+D again. Then the same with the dock on Hide: In the way | On the desktop all widgets are there, Island and dock are as clear as with no window open and in the wallpaper's tone; the dock comes in, as nothing is in its way. A click on a widget leaves the desktop up. Back: every window over the widgets, no flash (**KD-447**, **KD-461**) | A | Test machine, then the owner's PC | Lane 2 |
| 102 | A video in the browser in full screen, then Win+D, then Win+D again. The same with a borderless game | On the desktop the dock comes at once; with the second Win+D it is gone before the video is back, never over it (**KD-463**) | A | Test machine, then the owner's PC | Lane 2 |
| 103 | A song in Spotify, a video in the browser playing beside it, the dock's song tile shows Spotify. Press Next in Kaleo three times, a few seconds apart, then once in Spotify itself | The tile, the Island and the widget stay with Spotify and show the next song each time, they never go over to the video (**KD-466**, a guess from the code so far) | A | The owner himself on his PC, with the try build (Spotify is closed to the orchestrator there) | Lane 5 |
| 104 | Auto, Hide on Always. Bring the dock out over the bare desktop, open a dark window in full size while it shows, then a light one, then minimise both. On a light and on a dark wallpaper | The dock takes the look of what is behind it each time, once, without blinking; no white bar over a dark window, no black one over a light one (**KD-470**) | The build with its mend | Test machine, then owner's PC | Lane 2 |
| 105 | An overlay on (Snipping Tool, a recorder). An ordinary window with a title bar, pulled as big as the screen, not maximised: bring the dock out. Then a Store app in real full screen (a film in Media Player), then a game | The dock comes over the ordinary window, and stays away from the film and the game (**KD-469**) | The build with its mend | Owner's PC | Lane 2 |
| 106 | Hide on Always. Let the dock go, throw the pointer to the middle of the bottom edge at once and hold it still. Ten times, also at the moment the dock is on its way out | The dock comes each time without another move (**KD-473**, seen missing twice on test machines) | The second try build, 26 December | The orchestrator on the owner's PC, ten times, with the log. **First round 26 December, 22:22, build 9c595397, over full-size Chrome: came 10 of 10, each within 1.5 s**, thrown 0.5 to 2 s after leaving, at six places. So rare there, not gone; the throw while it slides out is still to do, with [#478](https://github.com/ZemichaelX/kaleodock-app/pull/478)'s build | Lane 2 |
| 107 | A widget in the lower right corner (Create: the Colour picker), open the calendar over it. Then the right-click menu of an app over a row of desktop icons, on Desktop, Code and Game | What lies behind is soft, and every word of the calendar and the menu reads at once. The test machine has no blur, there it runs through | The next build | Owner's PC | Lane 4 |
| 108 | Change to Night by Alt+5 or in the Island, open the Island at once and watch the Do not disturb tile | "Waiting for Windows" is gone within a moment and the tile says On. Note the seconds it took and whether icon names show through its text (**KD-485**) | A | The next try build | The orchestrator on the owner's PC | Lane 4 |
| 109 | Open each panel twice: Control Center, clock, search, notifications, language, hidden icons, and Edit dock from the dock's menu. Then read the log's `panels: shown` lines | Each at most 200 ms with a page time above 0 (**KD-480**). Edit dock had 187 ms on the test machine, the closest | A | The next try build, aae92bc8 | The orchestrator on the owner's PC, with the log | Lane 3 |
| 110 | Hide on Always. Quit Kaleo Dock and start it again. Let the dock go for the first time, throw the pointer to the bottom edge and hold it still. Let it go again and throw once more. Five starts, with windows open and music on | The dock comes each time without another move (**KD-473**: on test machines it stayed away 4 times in all, 3 in 128 and 1 in 200 starts, always at one of the first two throws after a start, never in about 1,490 later ones) | A | The next try build, aae92bc8 | The orchestrator on the owner's PC, with the log | Lane 2 |
| 111 | Keyboard only: Ctrl+Win+Alt+D (or Win+Alt+D, the one Settings names), Tab to Start, then the menu key or Shift+F10. The same on an app and on a widget | The menu opens each time with its first row marked, Enter on Edit dock opens the panel (**KD-489**: no menu on Start, 2 of 2 on test machines; on aae92bc8 it is expected to fail, holding the key down longer may show it) | A | The build with #489 | The orchestrator on the owner's PC | Lane 2 |
| 112 | The build cleared in the morning. Right-click the dock's empty glass and choose Edit dock, ten times: five over the desktop, five over a window; close it each time. Then twice: end Kaleo Dock with End task while Edit dock is open, start it again, and choose Edit dock as the very first thing | The panel comes each time at the first press, and quickly: the log says how long (**KD-487**: at most 200 ms; on aae92bc8 the first after a start takes about 420, that is known. The lost press after End task, KD-494, was the test's) | A | aae92bc8 | Test machine tonight, then the owner's PC | Lane 3, Lead |
| 113 | Music playing, Island on Always, no other window under it. Put a video in picture-in-picture under the Island, then a launcher or a floating panel; close each again | Both lines of the Island read easily (**KD-496**: 2 to 1 on test machines, not mended yet) | A | the build with the mend | Test machine first, then the owner's PC | Lane 4, lane 2 for the dock |
| 114 | A Stopwatch or Focus widget, size L, at the top centre under the Island, then start a song and a timer | Nothing of the widget runs through the Island's text (**KD-497**, not mended yet) | A | the build with the mend | Test machine first, then the owner's PC | Lane 4 |
| 115 | With several windows open: right-click an app in a dock at the top over a widget, the previews, search, the calendar, Edit dock (in Light) and the license window over a page full of text | Every line reads, what lies behind is soft (test machines draw no blur, so this is **NOT SEEN**) | A | aae92bc8 | The owner's PC | Lane 3 |
| 116 | Dark wallpaper, Clear, icons on the desktop down to the lowest row, one of them right under the dock's search sign and one under the bell | Search, arrow, network and bell can be told at a glance, no name runs through them (**KD-499**, not mended yet) | A | the build with the mend | Test machine first, then the owner's PC | Lane 2 |
| 117 | Dock on the left, then on the right, desktop full of icons, no window open, Light and Dark: look at the sound sign where an icon's picture lies behind it, best a yellow folder and a dark picture | The sign reads each time; a soft spot in the bar's colour comes only where it wouldn't (KD-479, KD-499). The test machines have no sound device, so they show no sound sign | A | the build with the mend (B) | Owner's PC | Lane 2 |
| 118 | Hide on Never (as a new user has it): quit Kaleo Dock, open a window in full size, start Kaleo again and watch the bottom edge, three times, best filmed with a phone | One bar takes over from the other. Two rows of icons and two clocks on top of each other are gone in a blink, about a tenth of a second (**KD-532**: 0.25 to 0.4 s on test Windows) | A | da623eb6 | The owner's PC | Lead |
| 119 | Two or three programs open, minimise them all, right-click a widget and pick another size, three times | Only the widget changes, every program stays minimised (**KD-542**: 8 of 8 wrong on test Windows, mend #519) | A | the build with the mend | The owner's PC | Lane 3 |
| 120 | Six or more widgets, a song playing, nothing touched for five minutes, Task Manager open | All of Kaleo Dock together under 1 % CPU (**KD-541**: 1.3 to 1.4 % on a test machine without a graphics card, the widgets piled up there) | A | the first build of the 28th | The owner's PC | Lane 4 |
| 121 | Settings, Wallpapers: look at the Library, then at two other Scenes' tabs | Every wallpaper has its small picture at once, no grey square (never seen on Windows by a check) | A | the first build of the 28th | The owner's PC | Lane 3 |
| 122 | Quit Kaleo Dock and start it again five times, the mouse left in the middle of the screen, then once with the mouse resting on Windows' Start button; look at the dock for 20 seconds each time | No small white label "Start" lies on the dock (**KD-538**: 1 of 6 on a test machine with the mouse away, 3 of 4 with it on Start) | A | the first build the owner gets | The owner's PC | The App Builder |
| 123 | Only if Start with Windows becomes the default (**KD-584**): on a PC or Windows account that never had Kaleo Dock, install it, let the dock come, then restart. Then turn it off in Settings, General, restart, install the next version over it, restart | After the first restart the dock comes by itself. Once turned off it stays off, also after the update. The installer's last page has said that it starts with Windows | A | the build that has it | Another PC or a fresh account; the owner's own keeps its settings, so it stays off there | Lane 5 |
| 124 | A desk full of icons, a song playing. Sign out and in with Start with Windows on, and look at the Island as soon as it is there, before touching anything; then hover over it | No icon's name runs behind the song's title or artist. If one does, it goes once the Island is hovered and left (**KD-579**: found by reading, a test machine never showed it, even on a build with the fault). The Island and the widgets have their right tone within about 3 s, no widget keeps a solid panel | A | the first build with Start with Windows on | The owner's PC | Lane 4 |
| 40 | A real game, borderless and then exclusive | Nothing of Kaleo over it, also after Alt+Tab out and back. The dock is back when it closes | A | Owner's PC | Lane 4 |
| 41 | The same with NVIDIA's overlay, Discord's overlay or a recorder on: once before Kaleo starts, once after. Each time two games, one after the other | The same (**KD-346**: on the test machine dock and Island stay over the game). With the overlay on and nothing done for five minutes, Task Manager shows Kaleo under 1% | A | Owner's PC | Lane 4 |
| 42 | A game with a launcher, and one that takes a minute to fill the screen | The dock goes when the game fills the screen, not before | A | Owner's PC | Lane 4 |
| 43 | A film in full screen on the second screen, then on the main one | The dock leaves only the screen the film is on (KD-211, KD-274) | A | Owner's PC, second screen | Lane 4 |
| 44 | Close the first game | One toast about the Game Scene, after the game and not over it. "Go back" and "Not for games" work (KD-292) | A | Owner's PC | Lane 5 |
| 45 | Do not disturb: turn it on in Windows, go into Stream and out, quit in Stream. Then press 30 min in the Do not disturb widget and end Kaleo Dock in Task Manager, three times | Yours stays on. The one Kaleo turned on goes off again, each time (**KD-380**: once on the test machine it stayed stuck) | A | Owner's PC | Lane 5 |
| 46 | Warm screen, in Night and by hand, then Quit | The screen gets warmer and goes back. A game's colours stay | A | Owner's PC | Lead |
| 47 | Start music, then a call in Teams, Zoom or Discord | The music stops and comes back | A | Owner's PC | Lane 4 |
| 48 | Wallpapers: get one, use your own folder, quit in a Scene | It loads and fits both screens. Your own is back after Quit | B | Owner's PC | Lane 3 |

## 6. Widgets

| No. | Open | Must be seen | Build | Place | Mends it |
| --- | --- | --- | --- | --- | --- |
| 49 | Put 12 widgets on the desktop, S, M and L. Then drag one over two desktop icons. **LD** | They land beside each other and not over desktop icons. Over the icons the widget's text can still be read, the icons behind are blurred (the test machine shows them sharp, it can't blur). Every line easy to read, nothing cut | A | Owner's PC | Lane 2 |
| 50 | The four styles: Clear, Prism, Frost, Solid. **LD** | Each looks different and none is black. Text easy to read on a busy picture | A | Owner's PC | Lane 2 |
| 51 | Battery and Energy saver on a laptop | Right number. With Energy saver on, still easy to read (KD-214) | A | Owner's PC | Lane 2 |
| 52 | GPU temperature, beside Task Manager | The same number, within 2 degrees, or a sentence that there is none | A | Owner's PC, then somebody's AMD and Intel | Lane 2 |
| 53 | Bluetooth headphones, an Xbox and a PlayStation controller | A charge, or a sentence that it isn't shared | A | Owner's PC with the devices | Lane 2 |
| 54 | Brightness: a laptop, and a monitor on a desktop PC | It dims, or says that it can't | A | Owner's PC, then somebody's desktop PC | Lane 2 |
| 55 | Mic and Audio mixer: speak, unplug the headset, restart the sound service | The level moves, then the right device is there (KD-215 to 220, 224) | A | Owner's PC | Lane 2 |
| 56 | Colour picker over another app and on the second screen | It copies the colour under the mouse | A | Owner's PC, second screen | Lane 2 |
| 57 | Weather, Next event, GitHub and Netlify with a real account | They connect and show the right thing. Signed out, they say how to connect | B | Owner's PC, by the owner | Lane 3 |
| 58 | A mobile network, on a laptop with a SIM. Then a VPN over Wi-Fi and over a cable | The Control Center and the Network widget name the same network. The mobile one is "Cellular", never Ethernet or a cable. With a VPN on they name the Wi-Fi or the cable under it (**KD-352**) | A, with #392 | After launch | Lane 2 |
| 59 | A film of numbers that change: Stopwatch, CPU, Now playing | The text beside them doesn't jump | A | Owner's PC | Lane 2 |

## 7. Settings

| No. | Open | Must be seen | Build | Place | Mends it |
| --- | --- | --- | --- | --- | --- |
| 60 | All ten pages. **LD** | **PASSED on the owner's PC, 26 December** (a6c0bf9f, seen by the orchestrator, Light, all ten pages); Dark is still open. No grey page in Light: in all 7 Light pictures of the design run it is #A6A5A3 (**KD-343**), and #D9D8D6 since its mend, still grey (**KD-371**, mended in #402: off-white on the test machine in the third wave). It should be off-white, #F8F6F1. Only General has a Light picture, so the other nine pages are new to everyone. Switches, wells and links easy to see (KD-232, 324, 332) | A | Owner's PC | Lead, lane 5 |
| 61 | Transparency off in Windows, then on again. Then Energy saver | The dock follows Light or Dark each time (the design run went red here). With #402: Settings, open all the while, turns solid with it, and nothing shows through (**KD-372**, green on the test machine in the third wave) | A | Owner's PC | Lead |
| 62 | Text size 150% and 200% | Nothing cut in the dock, menus, toasts and Settings | A | Owner's PC | Lead |
| 63 | "Start with Windows" off, restart, on, restart | It does what it says, and Windows' own Startup page agrees | A | Owner's PC | Lane 5 |
| 64 | Send feedback, About | A mail opens with both versions in it | A | Owner's PC | Lane 5 |

## 8. Update

| No. | Open | Must be seen | Build | Place | Mends it |
| --- | --- | --- | --- | --- | --- |
| 65 | About, with a newer version out. **LD** | The window is easy to read. After the update everything is as before | C | Owner's PC | Lane 5 |
| 66 | The same with a full disk, then with a file held open | It says how much room is missing, or which file. The old version still runs (KD-283, KD-284) | C | Owner's PC | Lane 5 |
| 67 | An update that won't start | The old one comes back by itself. The taskbar was never gone | C, with a broken newer version | Owner's PC | Lane 5 |

## 9. Uninstall

| No. | Open | Must be seen | Build | Place | Mends it |
| --- | --- | --- | --- | --- | --- |
| 68 | Uninstall from Windows' Apps page, in a Scene | Your taskbar, wallpaper, Do not disturb and screen colour are back | A | Owner's PC | Lane 5 |
| 69 | Install again without "Also remove my settings", then with it | First time everything is there, second time it's new | A | Owner's PC | Lane 5 |
| 70 | Uninstall with a license, then use the key on another PC | The place is free | B | License job with two device ids, then the owner's first purchase | Lead |

## 10. The site

| No. | Open | Must be seen | Build | Place | Mends it |
| --- | --- | --- | --- | --- | --- |
| 71 | The home page on an iPhone and an Android phone, in Firefox and at 2560x1440 | Nothing cut. Edit, the chips and the form work with a finger | Live site | The owner's phone and any second phone, the owner's PC | Site Builder |
| 72 | The page after launch: download, buy, the mail, the refund page | Each step leads to the next one | Launch settings | Owner's PC, by the owner | Site Builder |

## Where the other lines are judged (decided 25 December)

| Lines | Where |
| --- | --- |
| 11, 51 and the laptop half of 54 | The owner's PC, it is a laptop |
| 5 | The test machine with a real second account, by lane 5 |
| 70 | The License job with two device ids on the stand-in site, then the owner's first purchase |
| 71 | The owner's own phone and any second phone |
| 2, 6, 52 and the desktop half of 54 | Two or three people with other PCs, the owner is asked. If nobody has a Windows 10 PC or a fresh Windows 11, the owner decides |
| 58 | After launch, it doesn't block it. The widget must say so when it knows nothing |

A real year of use, and what happens on the days a year apart, can't be seen before launch at all.
