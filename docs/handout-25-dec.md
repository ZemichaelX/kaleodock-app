# Hand-out, 25 Dec (from the orchestrator)

For KD Tester: give each chat its own section below, word for word. Then do round 2I at the end.
Every ruling here is decided, nobody needs to ask the owner about it. Next free number: KD-302.

## To the Lead

1. Land the wave (claude/group9-wave-1798128063, a7cda47b) on `next` now. Its full run 51652971292 (ca5233a4) has been read job by job: 7 red, none speaks against landing. Installer pages, A Scene's wallpaper and License path are mended in the wave since. Full screen is Windows' own Do Not Disturb on the test machine. Design shots is only KD-265. Memory active 60 min is the known growth inside WebView2. Performance is only "kept at Normal, used", which measures when Windows takes pages back. Only scripts and docs came in after that run.
2. If something holds you up, for example a question to the owner or a permission, say so in one line in the pull request, so that it is seen from outside.
3. Then start the full Windows run on `next` and open group 10, in this order: #280 first (the week number and "Time until" around New Year, that is next week), #333, #334, #335, lane-4/drag-over-icon (5eb728b9, KD-298 for the dock, with #329), lane 2's 61ec3eb7 and f48b00ff, then #296, #278, #283, #272, #242, #263, #267, #271, #255.
4. #334 merges without a conflict but fails the type check: two update views in SettingsWindow.test.tsx need `refusal: null`.
5. KD-265 is still open: at 125 % the glass ends 8 px from the right edge in place of 10 (glass 1833 to 1912 of 1920). Take it yourself or give it to lane 4.
6. To watch in the next full run: the tile job's "the taskbar stays hidden while nobody points at the tile". It was red once on a branch older than the wave.

## To lane 4 (Island and system)

1. KD-298 for the dock is accepted, your own drop target (e23329cc, 52 of 52). My plan with the page is off, you were right and I was wrong about it. What is left is in docs/kd-298-findings.md on branch orchestrator/for-lane-4-kd-298: that it still holds after the page process is recycled, after a long hide and with a new browser process, and the same for the widgets' window (File shelf and Pinned files on the desktop). One Windows check for each.
2. KD-300 (S4): while a file is over the dock it answers Copy everywhere. Copy belongs over the File shelf's tile only, everywhere else the answer is None.
3. KD-297 (S4): "No results" in Start search is read out by a screen reader: role status, as the window switcher has it.
4. Full screen job (checks only): the Island's moment in full-screen.ps1 gets a cue of its own in the test build that doesn't go through Windows' Do Not Disturb, which has its own jobs. The two lines of the "caught" half stay, they prove that the check sees the fault. A job that is red in every run hides the next real fault. New fact for docs/research-system-features.md: on the test machine the switches answer in a steady rhythm, 0.1 s, 2.0 s, 14.0 s, then a read of 121.6 s. The owner's PC answers in 33 to 189 ms.

## To lane 2 (Local widgets)

1. The hour-long memory runs read every 2 minutes and are judged over the last 40 minutes, the limit stays 0.1 MB a minute. Five readings that swing by 1 to 2 MB flip the result by chance; over 40 minutes the last three runs give 0.089, 0.100 and 0.093.
2. Performance's guard judges two steady numbers in place of "kept at Normal, used": private memory at 45 s kept at Normal (middle 91.2 MB) and committed memory after use (middle 125.3 MB), each with 5 MB allowed in place of 8. The old number is still written down, not judged. Look at your new row (#340) in the next run first. The reason goes in the pull request.
3. The one plain 330 minute run (long_memory, in use) goes on the last build before launch. Don't start it before.
4. 61ec3eb7, f48b00ff, 27c4c6d0 and d917ad17 are read and right.

## To lane 5 (Settings and release)

1. KD-296: the secret calendar link goes at the uninstall together with the connected accounts. The uninstaller and the guide also name the app times and the last songs, which stay unless "Also remove my settings" is ticked.
2. #335 (the first Scene that comes by itself says why) is read and right, your additions stay. One change: the toast shows the Scene's own icon, not the license key.
3. #333 and #334 are read and right. #334 needs `refusal: null` in two update views of SettingsWindow.test.tsx once the wave is on `next`.
4. From the tester's round 2H, no number: with the 30-day check held back by a game, the license window says "The dock starts by itself when it's done" though the dock still runs. Say what is true then.

## To the Site Builder

1. #47 (b230a88f) is read and right, thank you for mending the contrast by yourself. Don't push anything more to it. It goes live when the owner says yes and every check is green.
2. KD-293 is made: branch orchestrator/kd-293, e75a8a7a, on top of #47 (the phone menu fits a low screen, scrolls inside, keeps Tab, with a new step in the cross-browser check). Read it and open the pull request for it, base `main`, after #47 is live.
3. The wallpaper pull request comes next. Pictures: claude/light-set-crops 3be76aa6 (the seven Scenes) and claude/places-crops f73e29e1 (five new for the gallery). KD-294: put the light set through the same survey and shade as the painted wallpapers, 4.5:1 for small text at every size. What the shade can't reach without making a picture dull comes back as a list of Scene, width and place, and the wallpaper chat moves those lines.
4. The five new ones take the place of Dusk skyline, Fog towers, Alpine dawn, Pine mist and one place of the Windows classics. Morning table comes once more (KD-301, its bowl is cut off at the right edge on 16:10 screens), so take that one last.
5. KD-295 (the timer's ring on a card that turned light) is in work by the orchestrator on orchestrator/kd-295. Leave it.

## Round 2I, for KD Tester

1. Site #47 at b230a88f: every sentence before launch against docs/decisions.md and the app as it is in the wave. /download and /thanks at 1366x768, 1440x900, 1920x1080 and 390.
2. orchestrator/kd-293: the menu at 667x375, 683x384 (200 %), 844x390, 390x844 and 320x568, by touch, wheel and keyboard, before and after launch, in Firefox and WebKit too. The orchestrator has seen it in Chromium only.
3. lane-4/drag-over-icon (5eb728b9): read the drop target for what can go wrong for a buyer: a folder, many files, a file on a network drive, a program run as administrator, a drag that is cancelled with Escape, two screens, the dock hidden. What the code can't answer goes into the owner's list in one line each.
4. #280, now that it is a week away: week number, "Time until", the calendar and the reminders from 28 Dec to 4 Jan, with the week starting on Monday and on Sunday.
5. #333, #334 and #335 together on the wave's head: types, page tests, core tests. The words a buyer sees when the trial ends, when an update can't go on, and when a Scene comes by itself.
6. After the Lead has landed the wave: the whole of `next` once more as one app.

Anything about getting around the license or the trial, or harming a buyer's data, never goes in a report in this repository. Say it in the chat to me only.
