# The look round

The tester's first job, before reading code, for every build before anyone offers it to the owner. From the orchestrator, 26 December, 16:22, after Clear glass had been nearly solid on the owner's PC for a whole build and he was the one who saw it.

If something looks wrong, the build stops, and the report says so in its first line.

## The rule

1. **A desk like a real one:** 1920 x 1200 at 125 %, icons with names down to the lowest row, a dozen windows with most of them minimised, music playing, real wallpapers.
2. **Every Scene in Light and Dark, and after each event,** not only at the start: wallpaper changed, dock away and back three times, Scene changed, window opened, closed and minimised, Island hovered and closed.
3. **Each picture is judged against what the setting says in plain words** (Clear is clear, Solid is solid, the newest window comes first) and against how Windows does it, seen side by side. Readable numbers alone are no pass.
4. **For every mend:** before and after pictures of everything it touches, and one sentence on what it could make worse.
5. **What can't be shown is listed as NOT SEEN,** and the orchestrator tells the owner openly.
6. **The score** is in every report: found by the tester first, found by the owner first. The owner's number has to go to zero.

## How it is done

| Part | What it shows | What it can't show |
|---|---|---|
| **The drawn round** (about 3 minutes, any commit) | Our own dock, widgets and Island on real Scene wallpapers. What is behind them is read from the picture, the app's own rule picks the look after each event, and the picture is drawn with it. 264 desks and moments for Clear, as many for Frost, Prism and Solid | Whether Windows really sends the event, how long it takes, movement, the menus and panels, Alt+Tab, real icons, a graphics card |
| **The Windows round** (lane 3 writes it, first run 27 December) | The real app through the same events, with a picture and the log's look after each | A real graphics card, a real blur, how smooth it is |
| **The owner's PC** (on 26 December the orchestrator goes through it) | The rest | |

**No blur, ever, on the dock and the widgets in Clear.** On the owner's graphics card names and wallpaper stand sharp behind them (the orchestrator, 26 December, 17:04); only menus, panels, previews and Settings blur. So since 17:08 the drawn round puts a sharp file name right behind every text of dock and widgets, in all eight states and in Auto, and measures two things: our text against what is behind it, and how far the name still stands out.

## The score

A find counts for who saw it first on the screen or in a picture. Withdrawn finds don't count.

| Build | Owner first | Orchestrator first | Tester first |
|---|---|---|---|
| 36bda0cb, the Spotify build, 26 December | **5:** KD-439, KD-440, KD-441, KD-443, KD-444 | **11:** the orchestrator on the owner's PC, KD-447 to KD-456 and KD-462 | **5:** KD-446, KD-457, and from lane 3's first Windows round KD-458, KD-459, KD-460 (the same in that build) |
| 9c595397, the machines-only build, 26 December | | **2:** the orchestrator on the owner's PC, KD-469 and KD-470 | **1:** KD-468, lane 3's Windows round |
| the first try build, 51969551483, 26 December | | | **3:** KD-471, KD-472 and KD-473, lane 3's Windows round; stopped before anyone installed it |
| the second try build, 51978301638, 26 December | | | **1:** KD-475, lane 3's Windows round; stopped before anyone installed it |
| the night build, 51987494719, 1af4a437, 26 December | | | **4:** KD-478, KD-479 and KD-484, from the pictures; KD-480, from the full run, found by the orchestrator at the same time; stopped before anyone installed it |
| the mended night build, 51997978748, aae92bc8, 26 December | | | **7:** KD-487, from the start check; KD-488 and KD-499, from the pictures; KD-489, from the Edit dock check; KD-496, KD-497 and KD-498, from Design shots; not installed yet. KD-498 came with KD-439, which I had passed without a Design run |

## Rounds

### 26 December, 20:55: the second try build, 51978301638. STOPPED
**KD-475, S1, found first by lane 3's Windows round (51985324134):** Kaleo hangs about a second after every start, on every machine whose part has ended, and stays hung. In the log that was read the watchdog put the taskbar back each time. Cause, read in the code by lane 3 and by me: `island/look.rs:299` from d3416193 asks for the glass's lock while it already holds it, at the Island's first look. Every PC would hang.
- **Why nobody saw it before:** the mend was passed on its code and its drawings, and had never started on Windows. I passed it too. **New rule: no app code goes into a build for the owner before it has started once on real Windows, with the dock and the Island on screen.**
- **The start check, the orchestrator's addition, before the taskbar jobs:** a desk with 100 and more icons, five starts, each answers for 60 seconds with a Scene change and a hover on the Island in between. Both taskbar jobs were green on this hanging build (39 and 40 cases), so green there says nothing about hanging. Lane 3 writes it; it has to be red on this build first.
- Everything else in this round is NOT JUDGED: the widgets' patches, the Island over icons, the dock's patches, the text under the lowest icon name. Seen in the log: Kaleo now learns the icons' places (111 of them, after 0.1 s).

### 26 December, 19:43: the first try build, 51969551483. STOPPED
**KD-471, S2, found first by lane 3's Windows round (51976130912):** Kaleo never learns where the desktop's icons are, so every text in every widget has a nearly solid patch, on an empty part of the desktop too. Clear doesn't look clear. Seen in the pictures and in the log of two machines, at every try; read in the code: the question can't work from the thread it is asked on, on any PC. Lane 4 mends it, a second try build follows.
- **Why the drawn round didn't see it:** it gives the app the icons' places itself. Whether Windows tells them can only be seen on Windows. From now on an unanswered question is red in the Windows round.
- **KD-472, open:** in 3 of 10 states the dock has no patches over icons though its log says so. Lane 3 looks for the reason.
- The Island over icons: known, its mend came after this build. Closed and Dark it can hardly be read there.
- **KD-473, S2 until it is understood, lane 2:** once (chill-light-02) the dock did not come for 10 s with the pointer lying still on the bottom edge. Second sighting.
- **Light app menus and a light calendar on dark desks** (Code, Game, Night, Stream on Auto): KD-448, mended tomorrow.
- **NOT JUDGED, needs a real blur:** the calendar over a widget (create-auto-05) and an app menu over icon names (code-auto-03): what lies behind runs through the words here.
- **In order in 393 pictures:** start, away and back, over a light and a dark window, windows closed and minimised, wallpaper and Scene changed, the hovered Island each time, the four glasses.

### 26 December, 19:32: KD-470's mend, [#472](https://github.com/ZemichaelX/kaleodock-app/pull/472) at 089d466e. PASSED here, NOT JUDGED on Windows
A window that opens behind the dock while it shows now gives it the look of a reveal: Dark over a dark window, Light over a light one. The milky bar is gone.
- **How it was judged:** the dock was drawn in its old look over a new window, the mend read that picture as it would read the screen, and the answer was held against a reveal and drawn again. 8 Scenes; Clear, Prism and Frost; windows full of words, flat, with a status bar, with a photo, with few words, and behind half the dock.
- **Result:** the right tone in 128 of 128. The same amount of glass in 115. In 13 it differs (dark photos get more, five others less); looked at each kind, every text reads.
- **What it could make worse:** about 0.3 s in the old look over the new window. A single word behind the very middle of the dock isn't found until the next reveal.
- **NOT SEEN:** the real screen, the pointer on an icon while the window comes, a film behind the dock. The overnight run has four cases on Windows (comes-dark and comes-light, flat and with words), with the pointer on an icon.

### 26 December, 18:55: an End for the Island's timer (KD-450), lane 4's 426339b2. One change first

28 pictures over desktop icons: hover card and panel, timer alone and beside music, four Scenes in Light and Dark. It fits everywhere and reads.
- **To change:** the button is a cross. In a card that means "close this", and here it ends a session of 25 minutes with no way back. It becomes the word End, a pill like "+1 min".
- What it could make worse: a press meant for Pause can end the session, the two are 8 px apart.
- NOT SEEN: real Windows, the longest line ("of 15 min, long break"). Goes in tomorrow, not tonight.

### 26 December, 18:49: a window opens behind the dock while it shows (KD-470). A hole in this round, closed

The orchestrator saw it on the owner's PC: a milky white bar over a black window. The round should have shown it first and didn't: it opened only a light window while the dock was out, and the black bar that leaves on dark desktops was drawn and passed as it read. Both are now events of their own (6a, 6b), and a dock whose tone is the opposite of the window behind it is a fault, however well it reads.
Today's code in Auto: Desktop, Focus, Chill and Create stay Light at 70 to 72 % over a dark window; Game, Stream, Night and Code stay Dark at 67 % over a light one. Eight of eight wrong one way. After a reveal all are right.

### 26 December, 18:46: the Island over desktop icons, lane 4's d3416193, for tonight's branch. PASSED

38 pictures before and after: closed, hovered and as a panel, over icons, eight Scenes in Light and Dark. Every line reads now, no icon's edge runs through a letter, the cover art stays free.
- What it could make worse: on the hover card the box covers nearly the whole card, so over icons little glass is left there. The orchestrator has the picture.
- S4, later: a tile in the panel that is switched off is see-through, so names run through its words.
- NOT in the try build. NOT SEEN: real Windows, 125 %, a real player.

### 26 December, 18:36: lane 4's head fcb4f603 on tonight's branch, for the try build. PASSED

172 drawn pictures. The rule gave the same look as at 18:12 in every case, so the sheets of the events count from there; all eight Scenes in Light and Dark, and the same on a desktop full of icons, opened again. Every other picture compared with the one from 18:12: only clock hands, music bars, the volume's track and the active app's tile differ.
- **Widgets on icons (KD-462): good now.** Plain rounded boxes behind each block of text, clear glass between them. "December, week 52" has its box. The empty part of a track shows again, in the dock's volume too. If Explorer gives no answer, the last known places stand.
- The glass on the desktop never goes over 30 % (six tests, some 40,000 cases), and every text without icons behind it stays at 4.5 or more.
- What it could make worse: large widgets with charts get so many boxes over icons that little clear glass is left there; a control that fades in gets its box only once it stands.
- **Left for tonight's branch:** the closed Island over an icon still has the icon in its song's name, worst in Light in Game, Night and Code.
- S4, later: a box is a little wider on its right than on its left ("Set city").
- NOT SEEN: whether real Windows says where its icons are and how fast, a graphics card, anything that moves. Lane 3's round on the real build shows the first.

### 26 December, 18:35: the try build's Windows round tried out on the machines-only app (run 51966337735, 7 parts, all green)

- The new part, all of Kaleo on a desktop full of icons (40 pictures, all looked at), works and shows the "before": names and icons through every text of the dock, the widgets and the closed Island.
- The desk step works: on 2 of 7 machines Windows had left "System Properties" and "Performance Options" on the desk; both were closed.
- **Nine of its ten pictures named "Island hovered" show the closed Island.** The check's doing: Kaleo started while the pointer lay where the Island comes up, and the next pointer went to exactly that pixel again. Lane 3 mends it before the try build. By the code there is a very small fault of the app in it as well, KD-468.
- NOT SEEN: as in the rounds before.

### 26 December, 18:12: lane 4's combined head 78bb5f83 on tonight's branch, about 180 drawn pictures. NOT PASSED, widgets on icons only

- **Good:** Light on dark pictures reads now (worst tenth 4.2 and up, before 3.0). On the desktop the glass never goes over 30 % (my six tests, some 40,000 cases). Every tone as asked, the Island opens in the tone it had. The dock over icons: even pills behind song, network, sound and clock, no name runs through; between them the glass stays clear.
- **Not good, KD-462:** the cover behind a widget's text follows each line and looks like a torn cloud. "December, week 52" in the small Date widget has none. The empty part of a track is gone where a cover lies behind it. The closed Island's song still has icons running through it. I tried plain rounded boxes on the same page: calm. Asked of lane 4.
- What the mend could make worse: a widget on a crowded desktop shows solid boxes behind its texts; if Windows doesn't say where the icons are, every tile is covered.
- NOT SEEN: whether real Windows answers where its icons are, a graphics card, the hover card over icons, anything that moves.

### 26 December, 17:56: lane 3's second round on Windows, 354 pictures (run 51963009529), with the machines-only app 9c595397

That app has the clear glass, but not the help at the text, the new Island or the wallpaper mend. All dock and Island strips opened, and every scene's menu, previews and calendar in Auto; none of the reds below is new.
- **Good: KD-404 in both directions.** Over a light and over a dark window, in all eight Scenes, Light and Dark, the dock has more glass, keeps its tone and reads; the window's words are faded behind it. Once the windows are gone it is as clear as before. Closed for the machines, the owner's PC still has to show it over a light window.
- Good: three times away and back, and every wallpaper change that Kaleo heard of: the same look each time.
- **KD-460 seen on Windows.** Another picture set by a program and a slideshow's next picture: not read again within 15 s, and the text stays dark on a dark picture, also after the dock was away and back. Explorer's "Set as desktop background" (605 ms) and the old way that is told to every window (219 ms) are heard. The mend covers all four.
- **KD-462 seen on Windows, widgets on desktop icons.** The icons are as bad as their names: a date over the Chrome icon, "Memory" and "25% in use" over a yellow folder.
- KD-448 again: in Game, Stream, Night and Code with Auto the menu is light on a dark desk; Stream's calendar too.
- NOT SEEN: a graphics card's blur, real apps, anything that moves.

### 26 December, 17:40: the help right at the text, ce037875 on tonight's branch. NOT PASSED, one thing left

116 pictures drawn, both tones and Auto, all eight states, icons with names on the desktop; all sheets of the Clear glass at the start opened, the ones after events not opened, since this head changes and gets its full round again.
- Good: the glass stays at 30 at most, Auto looks as before, Dark over a light picture reads now, with a dark bar, dark wells and a dark clock face under it.
- NOT PASSED: Light over a dark picture (Game, Night, Code, partly Stream). The small lines on the widgets stay grey on grey. Within 2 pixels of the letters 4.1 to 5.3:1 in the middle, 3.0 to 3.4 in the worst tenth. A number just over 4.5 was no pass here, the eye said no.
- Tried in the drawn page: a glow 2.6 times the help's strength in Light reads well and shows no patch. A soft patch under every line looks like smoke in both tones, so not that one. Lane 4 has both.
- KD-465, S4, lane 4, after tonight: in Focus one widget of six (Next event) is clearly milkier than the five beside it (30 against 0), in Light and Auto, because a brighter patch of the picture lies behind it.
- What the mend could make worse: a glow round big digits, and all inks at full strength, so less difference between main and small text.
- NOT SEEN: the Island's own help (comes with lane 4's merge), names behind the texts (KD-462, second part), a real graphics card.

### 26 December, 17:08: names right behind the texts, d6de5c73 + 03bef857. NOT PASSED, the build waits as before

48 pictures, all opened. **KD-462, S2, lane 4, blocks the try build:** a desktop icon's name runs right through the song's title, the clock, the date and the widgets' text lines, in every Scene, in Light, in Dark and in Auto. The right tone doesn't help. Our text 1.6 to 8.4:1 against what is behind it, the name stands out by 1.6 to 12.8. Seen first by the orchestrator in the owner's video; the tester had it in the Windows pictures at 16:50, but took the missing blur for the test machine's fault. It wasn't.
Wanted, from the orchestrator: a soft backing of its own for each tile whose text has a name or icon behind it, the same for all tiles of the bar, a soft one for clock and date too, on widgets under the text lines only; the bar between stays clear. Aim: our text about 4.5:1, the name no longer readable (about 1.3).

### 26 December, 17:00: the whole round on Windows, run 51956555218 (build 8ea77a95, older than the owner's). Trial of the round, 283 pictures

Every Scene in Light, Dark and Auto after each event, and the four glasses. Opened as strips of dock and Island and as full desks.

- **KD-460, S2, new, lane 5, also in tonight's code:** the wallpaper changed outside Kaleo, and dock, widgets and Island keep ink and glass of the old picture: dark on dark, pale on pale, in all 16 states. Away and back doesn't help, a Scene change does. Windows sends no word for this way of changing it (known since KD-329, mended for Kaleo's own changes only). Not known yet: whether Windows' own Settings and "Set as desktop background" send one. Lane 3 settles that.
- **KD-404, known, mended since:** the dock over a window of the other tone can't be read, dark over light as well. The second round, on tonight's code, judges it.
- **Right:** three reveals never changed a look, a Scene there and back neither, Solid is solid and Frost hides the names behind it.
- **Watch:** once in about 170 times the dock didn't come in within 10 s with the pointer at the edge.
- **NOT TAKEN:** 9 pictures, 8 of the open Island where it is two pills (the round's own pointer), 1 for the line above.

### 26 December, 16:50: the first pictures from Windows, "beside Windows" (run 51956555218, an older build). Trial of the round itself

12 of 12 pictures, all opened: the same desk with Windows' taskbar and with Kaleo, Light and Dark, 14 windows, icons down to the lowest row, music.

- **KD-458, S3, new, lane 3, before launch:** a dialog that no window on the screen owns ("System Properties") is in Windows' Alt+Tab and not in ours. Once behind another window it can't be reached with it. Seen in both pictures.
- **KD-459, S4, new, lane 3, only if tiny:** the Alt+Tab card covers the lower half of the Island and cuts its second line.
- **Looks wrong, needs a real PC:** names of desktop icons run at full strength through the text of dock and widgets, and window text through the titles in Alt+Tab. The runner can't blur; a real graphics card doesn't either (17:04, see KD-462). Line 49 of the PC list, tonight on the owner's PC. That the widgets lie on the icons is the test's doing.
- **Known:** minimised windows as icons (KD-440, #450); the machine gives 1920 x 1080 at 125 %, not 1200.

### 26 December, 16:55: the Island's piece, d6de5c73 + 03bef857 (KD-441, KD-446, KD-457). RIGHT in the pictures

Drawn round with the app's own rule for the open Island. It opens in the tone it had, in all eight states. Open on the desktop at most 60 % (before up to 93), closed 30. Over a window 88 and 93 %, and the page's words no longer run through the song's title. In Auto dock, widgets and Island have one tone on every desk.
**Could make worse:** it is now thicker over windows than before; and it is dark over a light sky with dark hills below, where the pill alone would be light.
NOT SEEN: the change while a wallpaper fades in (its own Windows check runs tonight), a real blur, movement.

### 26 December, 16:45: 87e38786 + d6de5c73, the glass mend's first part. NOT PASSED, his build waits

Drawn round, 100 pictures, seven sheets opened, before and after side by side.

- **Clear is clear now.** On the desktop no dock, widget or closed Island is above 30 % (before: 178 of 192 docks), in all eight states, in Auto, Light and Dark. Names of desktop icons change nothing, three reveals are equal, over windows all is as before. In Auto every measured text has 7.7:1 or more.
- **What stops it: a tone picked against the picture.** Light on Game, Stream, Night and Code, Dark on the Desktop, Focus, Chill and Create: the small texts have 1.6 to 3.9:1. The date in the dock, the song's artist, "Then free until 16:00" and "Saturday" nearly vanish. The brief's second part, the help at the text, has to come with it; lane 4 does it first now.
- **KD-457, S3, new, lane 4, before launch:** the open Island on the desktop is nearly solid with a picked tone: 86 to 88 % in Light on dark pictures, 89 to 93 % in Dark on light ones. The brief lets it have more than 30, but the desktop must still be seen through it.
- **Could make worse:** exactly the small texts above; and names of desktop icons now show through the dock's upper edge, close over the song's title.

NOT SEEN: everything in the right column of the first table above.

### 26 December, 16:30: fe8b0497, tonight's branch before the mend. NOT PASSED

Drawn round: 100 pictures, looked at on six sheets (Frost, Prism and Solid in two Scenes only). No picture of it goes to the owner; this is the "before".

- **KD-443, Clear isn't clear, blocker.** Of the looks on the desktop, above 30 %: the dock 178 of 192; of 72 each: the resting Island 44, Next event 44, CPU 32, clock 30, music 30, weather 24, date 24. In 18 of 24 desks the dock is thinner at the start and thick from the first reveal on. Prism has the same.
- **Next to each other, Clear, Frost and Prism are hard to tell apart in Light on a dark picture,** and next to Solid only a shade greyer. Same cause.
- **KD-446, S3, new, lane 4, before launch:** the open Island over a light window in Light or Auto. The lines of the page run through the song's title, and the card's edge disappears. The dock got a rule against that with KD-411, the Island never did.
- **Right:** the tone is always the one asked for. Three reveals give the same dock. With the windows gone the dock is as before. Solid is solid. Dark on dark pictures is clear and reads.

NOT SEEN: everything in the right column of the first table above.
