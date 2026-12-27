# Measuring text on every background: the first try

Prototype for the launch rule "text must be readable on every background". The real one becomes a step of `scripts/ci/look-round.ps1`. Boxes were set by hand on pictures of run 51976130912 (JPEG from the log). No picture is in this repo: they show the real wallpapers.

| Text | Worst contrast | What lies behind stands out | Wanted |
|---|---|---|---|
| Dark Island closed over icons, song | 1.4 | | red |
| Dark Island closed over icons, artist | 1.7 | | red |
| App menu, "Pin to dock" over "notes 70" | 7.9 | 1.9 | red |
| App menu, "Close all 2 windows" over a folder | not measured | 1.7 | |
| Widget texts over icons, with their cover (8) | 14.5 or more | 1.1 or less (6 of the 8 have a name or icon behind them) | green |
| Widget texts over the empty desktop (7) | 15.3 or more | | green |

- **Worst contrast** (`measure.py`): the text's ink against the pixels right beside its letters, in the worst stretch one line height wide. Limit 4.5, for icons and large text 3.
- **What lies behind stands out** (`behind.py`): a second picture of the same place without Kaleo shows where names and icon edges are; in the first picture they are held against their own surroundings. A name in the other tone than the text has good contrast and still runs through the letters, so contrast alone passes "Pin to dock". Proposed limit 1.3, the app's own for a covered name (`NAME_COVER`).
- **Glass over the bare desktop**: how far a spot has gone from the wallpaper's colour to the glass's. Light Clear widgets: 9 to 11 % on open glass, 100 % on the patches behind the texts. Limit 30 %.

## Decided by KD Tester, 2026-12-26

- What stands out behind a text: at most 1.3. It doesn't get looser without them; numbers between 1.1 and 1.7 are shown with their picture first.
- Red counts for the dock, its tiles and the widgets in Clear and Prism, and for the Island until the owner's PC has shown a blur behind it. Menus, panels, previews and Settings are NOT JUDGED with their number, because the test machine has no blur. NOT JUDGED is no pass and blocks the launch.
- A text that UI Automation doesn't find is listed by name as NOT MEASURED and counts as a gap.
- Step 1 (the measure as a script on the seven parts) starts after the round on the second try build.
- Later it runs on every build before a try build.
- KD-479, decided by the orchestrator: over a window all of the dock's texts have the soft backing together, also those with nothing behind them; that is no red patch. It has to be gone once the window is. Over the bare desktop only a text that lies on an icon's name may have it; anywhere else it is red.
- So each picture is judged by its own line `BEHIND THE DOCK` in the log (`desktop`, or `window` with how much of the dock it fills), which look-round.ps1 reads from Windows. `not known` is NOT JUDGED.

## The dock's soft patch (KD-479, KD-499): what the round judges

From KD Tester, 27 December 2026, with the core chat's rulings. Lane 2 builds the patch (drawings 932f4f9a), this round proves it with pictures from Windows. Red on aae92bc8 first. A run only on KD Tester's word.

Cases, each in Light and Dark, on a flat and on a busy wallpaper:

1. Bare desktop, an icon's name behind search, next event and the clock.
2. A sign over an icon's picture (sound, on a side dock).
3. A window with words behind the row.
4. A window whose words scroll, filmed: the patch doesn't flicker.
5. The window or the name goes: the patch goes too.

What counts, measured from the screenshot:

| Behind the text or sign | Text | Sign | What stands out behind |
|---|---|---|---|
| A name or words | 4.5 to 1 | 3 to 1 | at most 1.3 |
| An icon's picture | 4.5 to 1 at every spot | 3 to 1 at every spot | not counted, its edge may stay visible |

- Over a picture the patch (60 %) comes only where the text or sign would fall under its limit without it. A yellow folder behind a sign in Light: a patch there is red. A yellow folder in Dark, a black picture in Light, a pale one in Dark: no patch there is red.
- No patch where nothing lies behind.
- A name's lower line is covered down to the glass, never cut through the middle of its letters. Its two ends left and right may stay.
- Measured are the signs without a tile: search, arrow, network, sound, bell. The language is a letter, so it needs 4.5.
- Start's logo is on the list over a name and over a window with words: what lies behind it may stand out by 1.3 at most. Its own 3 to 1 isn't measured, as it has its own colours. Over an icon's picture it gets no patch and isn't measured.
- The app icons are left out everywhere.

## A tone picked by hand against the wallpaper (KD-484)

From KD Tester, 27 December 2026, with the core chat's decision. Lane 4 mends the widgets, lane 2 the dock.

- 4.5 to 1 for every small text, 3 to 1 for the dock's signs, measured from the screen and not from what the app reckons.
- A stronger shade at the letters, if that gets there without a visible halo. Else a soft patch right at each text, in the picked tone's own glass colour, and none where the text reads without it.
- Clear glass stays at 30 %.
- The dock's right end is one shared shape, not six spots. Where the help can be seen (a tone picked against the wallpaper) it is one pill from the arrow to the clock with the height, corners, fill and rim of the tiles next to it, and search gets the same as a round one. A spot of its own under a single sign there is red.
- Where the help is meant not to be seen (an icon's name behind, in the bar's own colour) it stays soft. On Auto, where the texts read, there is none.
- In widgets and the Island: one patch per line.
- The proof is Night in Light, Chill in Dark and Focus in Dark, with their twins on Auto: `states.py`. It ends with one line per state on whether a shade or patch may be seen where the text reads without. That line says where to look; the picture decides.
- Before: aae92bc8 (round 52002108797) has 9 red of 17, 9 of 19 and 11 of 20 in these three.

## The full table, estimated

8 backgrounds (light, dark, busy, half and half wallpaper; icon names; light, dark, mixed window) x 3 tones x 4 glasses = 96 states.

| Pictures | Count |
|---|---|
| Dock, tiles, closed Island and widgets, all in one | 96 |
| 12 that open one at a time: Island hovered, Island open, app menu, previews, tooltip, toast, Control Center, calendar, hidden icons, search, Alt+Tab, Edit panel | 1,152 |
| Settings (one page), license window, setup | 288 |
| Events, crossed: 15 surfaces, 8 events, Light and Dark | 240 |

About 1,780 pictures. At 6 s (measured so far) to 10 s each: 180 to 300 machine minutes, on 11 machines 16 to 27 minutes each, plus starting up. One night is enough. Pictures of red places only go into the log; all of them would be hundreds of MB.
