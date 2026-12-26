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
| **The owner's PC** | The rest | |

## The score

A find counts for who saw it first on the screen or in a picture. Withdrawn finds don't count.

| Build | Owner first | Tester first |
|---|---|---|
| 36bda0cb, the Spotify build, 26 December | **5:** KD-439, KD-440, KD-441, KD-443, KD-444 | **1:** KD-446 (same rule in that build) |
| the try build, 26 December | | |

## Rounds

### 26 December, 16:30: fe8b0497, tonight's branch before the mend. NOT PASSED

Drawn round: 100 pictures, looked at on six sheets (Frost, Prism and Solid in two Scenes only). No picture of it goes to the owner; this is the "before".

- **KD-443, Clear isn't clear, blocker.** Of the looks on the desktop, above 30 %: the dock 178 of 192; of 72 each: the resting Island 44, Next event 44, CPU 32, clock 30, music 30, weather 24, date 24. In 18 of 24 desks the dock is thinner at the start and thick from the first reveal on. Prism has the same.
- **Next to each other, Clear, Frost and Prism are hard to tell apart in Light on a dark picture,** and next to Solid only a shade greyer. Same cause.
- **KD-446, S3, new, lane 4, before launch:** the open Island over a light window in Light or Auto. The lines of the page run through the song's title, and the card's edge disappears. The dock got a rule against that with KD-411, the Island never did.
- **Right:** the tone is always the one asked for. Three reveals give the same dock. With the windows gone the dock is as before. Solid is solid. Dark on dark pictures is clear and reads.

NOT SEEN: everything in the right column of the first table above.
