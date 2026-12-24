Round 2A | app `next` at 10389aec plus the 17 PRs of group 9, merged by me; rechecks at the PR heads named below; site #43 still at d21e742c | 13 new bugs: S2 3, S3 8, S4 2. 8 small ones held back in one list.

Short version:
- **Surest and most visible:** a laptop that is taken off a larger main screen moves the desktop widgets, and they stay moved when the screen is back (KD-213).
- **Most worth one try on a real laptop:** energy saver may turn the glass behind menus and panels black (KD-214).
- **KD-211's question is asked in four other places,** which a fix in `dock.rs` alone leaves as they are (KD-215).
- **KD-205 and KD-206 pass.** KD-192 is right in the stand-in but not judged on Windows yet. KD-177 is still not judged. KD-211 has no fix to test yet, and the Site Builder has no follow-up PR.
- **Proof:** KD-213 ran in the app's own code. KD-218, 221 and 223 ran in part. The rest I read in the code and didn't see happen. Nothing here ran on real Windows.

## Bugs

**KD-213 | S2 | app | Unplug the larger screen once, and the widgets never go back to their places**
- **Steps:** Laptop at a dock, 2560 x 1440 at 100 % as the main screen, widgets out. Pull the dock out (own screen 1920 x 1080 at 150 %). Plug it back in.
- **Expected (source: `docs/decisions.md`, "Widget placement": automatic placement is for a smaller work area; `docs/wallpapers.md` gives a screen that is back its own picture):** The widgets are where the user put them.
- **Actual (the app's own `arrange`, every run):**
  - 6 widgets: 3 moved and stayed moved. 9 widgets: 3 moved for good, 3 waited and came back right.
  - Three widgets as Kaleo itself puts them (top right), 1920 x 1080 to 1280 x 720 and back: all 3 end up 640 px from the edge, near the middle.
  - The same should follow any change to a smaller screen for a while, such as an older game that changes the resolution.
- **Cause, known:** `fit` in `crates/core/src/widgets.rs:908` writes the pushed-in place over the user's, and `area_changed` saves it. Only a widget that has to wait keeps its old place.
- **A test that would have caught it:** arrange for the large area, the small one and the large one again; every widget the user didn't touch meanwhile is where it was.

**KD-214 | S2 if confirmed | app | Energy saver may turn the glass behind menus and panels black**
- **Steps:** A Windows 11 laptop on battery, glass Clear, light look. Turn energy saver on, or let the battery run down until Windows does. Open the Control Center and a dock menu.
- **Expected (source: `src-tauri/src/solid.rs`, KD-071: where the blur comes out black, the surfaces are solid):** Text can be read.
- **Actual (guess, not seen):**
  - Microsoft says [battery saver turns acrylic off](https://learn.microsoft.com/en-us/windows/apps/develop/ui/materials). One project reports [a solid black rectangle](https://github.com/anomalyco/rune/pull/2326) from the same brush we use, and says itself that it isn't confirmed on hardware. Another reports [black in one case, no blur in another](https://github.com/Sarashinaa/NotDynamicIsland/releases/tag/v3.0).
  - Worked out: our dark text on Clear glass over black is 1.02:1.
- **Cause, known if it happens:** `solid::wanted()` asks only about "Transparency effects", the glass style and the graphics card. The app already hears energy saver turn on (`power.rs:128`), but only for a tile.
- **A test:** `wanted()` is true while energy saver is on. On a real laptop: one picture of an open menu with energy saver on.

**KD-217 | S2, how often is unknown | app | One music app that doesn't answer stops everything about music until a restart**
- **Steps:** A player that hangs while Windows asks it for the song.
- **Expected (source: the site repo's `docs/decisions.md`, now playing in the Island at launch):** That one song is missing, and the next player works.
- **Actual (code):** Every question to Windows about music waits without a limit on one thread (`win/media.rs:70, 161, 227, 233, 245, 261, 267, 273`). If one hangs, the Now playing widget, its dock tile, the Island, the sleep timer and "Pause music when a call starts" are dead until Kaleo restarts.
- **Also:** if the first question at start fails, it isn't asked again.
- **How likely:** two projects report such a hang: [autotape](https://github.com/Chelyocarpus/autotape-3000/issues/83), [music-intel](https://github.com/Osasuwu/music-intel-mcp/issues/311).
- **A test:** a stand-in player whose answer never comes; after it, a second one is shown within a few seconds.

**KD-215 | S3 | app | The call that caused KD-211 is believed in four more places**
- **Where, and what the buyer sees when it answers wrongly:**
  - `license.rs:778`: the trial's reminder comes over a full-screen film. If it says "busy" for ever, the reminder never comes.
  - `not_read.rs:140`: the message about settings that can't be read, the same.
  - `win/starting.rs:225`: the card for a slow start, the same.
  - `scenes/auto.rs` `play()`: a game that isn't in a list counts only if this call names it, so the Game Scene doesn't start by itself.
- **Expected (source: `license.rs`, "Not over a full-screen app"):** All follow the same answer as the dock.
- **Proof that the call is wrong:** group 8's run (job 159357311540): seven notices from Windows, the call counted none.
- **Cause, known:** Each asks for itself instead of the dock's own state.
- **A test:** the notice says "open" and the call says "nothing"; none of the four shows anything.

**KD-216 | S3 | app | Whether an app is full screen is never asked again after an Explorer restart, a start or a refusal**
- **Three ways in, all by code:**
  - Explorer restarts while a full-screen app is open, and that app closes meanwhile. The dock registers again but keeps "full screen" (`dock.rs:944-952`, only line 933 changes it). The dock stays behind windows, and the Island, toasts and Scene keys stay off until the next full-screen app opens and closes.
  - Kaleo starts or restarts (an update, a crash) under a full-screen app: it takes "no" for granted and may come up over it.
  - Windows refuses the dock's registration, as [another project saw at sign-in](https://github.com/ramensoftware/windhawk-mods/pull/6231): it is only logged. Then no full-screen notice comes and no room is kept free for the whole session.
- **Expected (source: `docs/dock-behaviour.md` and `full-screen.ps1`, a full-screen app gets the whole screen):** The state is right again by itself.
- **Unknown:** whether Explorer tells a newly registered bar that an app is already full screen.
- **A test:** `taskkill` Explorer under a full-screen window, close the window, start Explorer: the dock is on top, and a toast shows. Then the same with a dock start under a full-screen window.

**KD-218 | S3 | app | A laptop online by its SIM card or a second Wi-Fi stick shows "Not connected"**
- **Steps:** Online by mobile broadband with Wi-Fi off, or by a USB Wi-Fi stick while the built-in one is off.
- **Expected (source: `tray.rs`, "What the network tile shows. Like Windows"):** Connected.
- **Actual (the app's own `network()`, 3 of 3):** "Disconnected", "Off", and with a Wi-Fi service that wasn't ready at start "wired, no link". The Control Center says the same.
- **Cause, known:** Only cable counts beside Wi-Fi (`win/network.rs:66`), and only the first Wi-Fi adapter is read (`win/wifi.rs:97`).
- **A test:** `network()` with an internet connection of another type never says "not connected".

**KD-219 | S3 | app | Sound and Wi-Fi are set up once; a service that is late or restarts stays lost**
- **Steps:** Sign in while the Windows audio service is still starting, or restart it. For Wi-Fi: plug a Wi-Fi stick into a PC that had none.
- **Expected (source: the tray tiles in `docs/app-kickoff.md`, step 4):** The tile comes when the service does.
- **Actual (code):** `Audio::new` and `WifiWatch::new` are tried once at start. After a failure there is no sound tile, or a wrong network tile, until Kaleo restarts.
- **Also:** both run on the thread that keeps the battery, the clock and Do not disturb, so [a sound call that never returns](https://learn.microsoft.com/en-us/answers/questions/5601688/some-iaudioendpointvolume-apis-never-return) would stop those too.
- **A test:** on Windows, stop `Audiosrv`, start the dock, start the service: the tile is there within a minute.

**KD-220 | S3 | app | A menu or panel that is open while the scale changes is probably cut off**
- **Steps:** Open the Control Center at 100 %. Pull the dock out, so the dock moves to a screen at 150 %.
- **Expected (source: `scripts/ci/design.ps1`, `Test-LiveScale`: "every window must end the size it is after a fresh start at that scale"):** It closes or is placed again.
- **Actual (code):** Nothing closes or places it (`dock.rs`, `DisplayChanged`). Windows' framework grows the window by half, but its clip keeps the old pixels, so about a third of the width and height would be missing, away from its tile. It is right again once closed. Changing the scale in Settings is safe: a click there closes it first.
- **Cause, known:** the panel is placed again only if its size in page units changes, and that stays the same. `change_edge` already closes both.
- **A test:** `Test-LiveScale` with a panel open during the change; today it opens the menu only afterwards.

**KD-221 | S3 | app | A wallpaper folder that is away at sign-in is looked at again only a day later**
- **Steps:** A Scene uses a folder on a NAS or USB drive that connects a minute after sign-in.
- **Expected (source: `wallpapers/desk.rs`, "One that can't be read keeps its place for when it is back"):** The user's pictures come once the drive is there.
- **Actual (the app's own `Desk`, 3 settings):** Next look after 1,440 minutes with the default "every day", 60 with "every hour", never with "never". Until then the Scene shows Kaleo's own picture. Waking the PC or opening the Wallpapers page also looks.
- **A test:** a folder that is gone is asked for again within minutes, whatever the turn is.

**KD-222 | S3 | app | On a wide screen plugged in later, Scenes show the picture cut for the laptop**
- **Steps:** Start on the laptop, plug in a 21:9 main screen, start a Scene. Or the other way round.
- **Expected (source: `wallpapers/desk.rs`, "The main screen's" shape):** The cut made for that screen.
- **Actual (code):** The shape is read at start and when a library picture is picked (`src-tauri/src/wallpapers/win.rs:88, 252`), not when screens change.
- **A test:** a change from 16:9 to 21:9 changes the file `up()` answers with.

**KD-223 | S3 | app | "Pause music when a call starts" presses play or pause without looking**
- **Steps:** Turn it on. Case 1: the music stops by itself in the moment the call starts. Case 2: during the call a video in the browser plays and stops.
- **Expected (source: `docs/smart-moments.md`):** Music is paused for the call and goes on afterwards.
- **Actual (the app's own rules, one run each):** Case 1: the "pause" still goes out, and because it is a toggle it starts the music in the call. Case 2: the video counts as "played again by hand", so the music stays off after the call.
- **Cause, known:** `moments.rs:543` and `547` send a toggle to whatever player Windows names at that moment. Windows has separate pause and play calls.
- **A test:** the pause goes to the player that was playing, and does nothing if it has stopped.

**KD-224 | S4, a guess | app | Waking from sleep hangs on one message that newer laptops may not send**
- **What depends on it:** the end of Keep awake, the next Smart moment and the folder's next picture come late after a night.
- **Why a guess:** the app hears only `PBT_APMRESUMEAUTOMATIC` and doesn't sign up for it. On laptops with Modern Standby [others miss it](https://github.com/xbmc/xbmc/pull/31097), and [Microsoft's page](https://learn.microsoft.com/en-us/windows/win32/w8cookbook/desktop-activity-moderator) says apps should sign up. Alarms, quiet hours and the evening are safe: they look at the clock every minute.
- **A test:** on a real laptop, Keep awake for 15 minutes, lid shut for 30, open. The log should name the wake, and Keep awake is off. The screen turning on is a signal the app already hears.

**KD-225 | S4 | app, #282 | Alt+0 loses the wallpaper question that "Go back" keeps**
- **Steps:** First Scene by its key, with Windows Spotlight on. The toast says Alt+0 goes back. Press Alt+0 instead of the button, then start another Scene.
- **Expected (source: your ruling on KD-205, and `docs/notifications.md` in this PR: a question whose buttons nobody pressed is asked again at the next Scene):** The question comes again.
- **Actual (code at c7cb1016):** Only the two buttons call `went_back()`. After Alt+0, or when the toast's time runs out, the question stays "asked" and is only on the Wallpapers page. The PR's own doc says otherwise.

**Held back, all small, all by code:** the energy saver state counts as off when Windows doesn't answer; theme values fall back to defaults; graphics cards are listed once at start; no retry when Windows names no main screen; the "Start with Windows" switch is stale while Settings is open and Task Manager changes it; the watch that hides the dock when a window is in the way isn't retried after a refusal; the watch on Windows' Do not disturb isn't restarted when it ends; the call watch ends for good after one failure.

## (a) Windows says nothing, late or wrong

| Area | Says nothing | Says it late | Says it wrong |
| --- | --- | --- | --- |
| Full screen | KD-216 | KD-216 | KD-211, KD-215 |
| Do not disturb | Tries again, saved name | Waits for the last answer | Garbled name handled in #281 |
| Power, energy saver | Tile leaves, or "off" | Next message puts it right | KD-214 |
| Sleep and wake | KD-224 | Alarms are told as missed | Clock changes are handled |
| Screens, scale | Place stays, no retry | KD-220 | KD-213, KD-222 |
| Theme, transparency | Defaults | Follows the change | KD-214 |
| Wallpaper | KD-221 | KD-221 | Asks the user first |
| Network | KD-219 | KD-219 | KD-218 |
| Sound | KD-219 | KD-219 | Not found |
| Tray icons | "Windows taskbar" tile | Tried for 31 seconds | Rebinds after Explorer |
| Media | KD-217 | KD-217 | KD-223 |
| Start with Windows | Switch goes back | Not found | Stale while Settings is open |

## (b) A laptop's day

| Moment | Result |
| --- | --- |
| Lid closed and opened | By code: the taskbar is hidden again, the dock placed, Keep awake, wallpaper and moments look again. All hang on KD-224's message, except the taskbar, which has a second net |
| Battery to 5 % and back | By code: the tile turns to low at 22 % and critical at 8 %, and back. No warning of our own; Windows' own is untouched. See KD-214 |
| Dock pulled out and put back | KD-213, KD-222. Wallpapers per screen: covered by #278, not run again |
| Scale 100 to 150 with popups open | KD-220 |
| Asleep from 22:00 to 08:00 | 321 cards each in two runs (Christmas Eve, New Year's Eve): day, week and year right on waking. 40 and 41 cards differ from a fresh page, as far as I looked only through the sample data itself |
| Offline for a day | By code: online widgets show the old reading with its age and ask at once when Windows says the network is back. The license keeps the key and asks again later |
| Offline with Wi-Fi still on | If Windows never notices the outage, a widget waits up to 59 minutes after it ends, 29 on average. As documented |
| Update check while offline | A failed look counts as the day's look; next one 24 hours later. As documented |

## Rechecks

| Bug | Commit | Verdict | Proof |
| --- | --- | --- | --- |
| KD-205 | [#282](https://github.com/ZemichaelX/kaleodock-app/pull/282) c7cb1016 | **PASSED** for both buttons | "Go back" and "Turn these keys off" clear "asked", and it survives a restart (test). 148 page tests and 50 core tests pass. The two new Windows cases haven't run. Next to it: KD-225 |
| KD-206 | [#284](https://github.com/ZemichaelX/kaleodock-app/pull/284) 2ff1df22 | **PASSED** | I made 330 tests fail with 40,000-letter errors behind a slow pipe: 153,999 bytes arrived, all 330 names, and the last line. Before, it stopped at 65,536 |
| KD-192 | [#274](https://github.com/ZemichaelX/kaleodock-app/pull/274) 0ccbc932 | **NOT YET**, only Windows is missing | Hidden icons in the stand-in: a white icon 17.79:1 on light (was 1.21), a black one 18.62:1 on dark (was 1.63), icons in several colours unchanged. Its Windows run 51566787573 was queued |
| KD-177 | [#273](https://github.com/ZemichaelX/kaleodock-app/pull/273) 2043ab35 | **NOT YET** | In the last finished run (job 159355212544) both Enter cases say NOT JUDGED and still print PASS. The new head counts them apart and reaches the tile by Win+T and Tab. Its 14 rule tests and 88 tray tests pass; Windows run 51566483135 was in progress |
| KD-211 | none | No fix yet | `lane-4/kd-203` 348c685f changes only the check: it now looks at the toast and the Island over all four kinds of window. That is the right check |
| Site follow-up | none | No PR | #43 is still at d21e742c. KD-188 to 191, 193 to 201, 203, 204, 207 to 209 and 212 are open |

KD-192 has one limit by choice: in a Windows contrast theme no backing is drawn, so a white icon on a light theme is 1.35:1 in the stand-in.

## Suggestions

1. One place in the app that knows "is something full screen", fed by Windows' notice and asked again after an Explorer restart, a wake and a screen change. That closes KD-211, 215 and 216 together.
2. A time limit on every question to Windows that can hang, starting with music and sound.
3. Treat "the screen turned on" as a wake too. The app hears it already.
4. A short laptop list for the owner's own test: energy saver with a menu open, dock out and in, a night with the lid shut.

## Questions for the orchestrator

1. Does the owner have a Windows laptop for KD-214, KD-220 and KD-224? I assumed one real try is needed before anybody builds on them.
2. For KD-213, should each screen size remember its own widget places, or only the last one the user made by hand? I assumed the second is enough.
3. The Lead's branch calls the full-screen check KD-203, and my KD-203 is the license mail in Loops. Which one changes? I left mine.

## What I could not test and why

- **Everything on real Windows:** no machine, and no run started. Lid, battery, docking, sleep and hung services are judged from code, the app's own rules and stand-ins.
- **KD-214:** the runners have no graphics card or battery, so no run there can show it.
- **What Explorer says to a bar that registers under a full-screen app:** not in Microsoft's pages that I found.
- **A second screen that isn't the main one:** the dock and widgets live on the main screen, so only the main one was judged.
- **KD-211:** nothing to recheck.

REPORT READY - ROUND 2A
