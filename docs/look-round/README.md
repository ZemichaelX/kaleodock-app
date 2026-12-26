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

## The full table, estimated

8 backgrounds (light, dark, busy, half and half wallpaper; icon names; light, dark, mixed window) x 3 tones x 4 glasses = 96 states.

| Pictures | Count |
|---|---|
| Dock, tiles, closed Island and widgets, all in one | 96 |
| 12 that open one at a time: Island hovered, Island open, app menu, previews, tooltip, toast, Control Center, calendar, hidden icons, search, Alt+Tab, Edit panel | 1,152 |
| Settings (one page), license window, setup | 288 |
| Events, crossed: 15 surfaces, 8 events, Light and Dark | 240 |

About 1,780 pictures. At 6 s (measured so far) to 10 s each: 180 to 300 machine minutes, on 11 machines 16 to 27 minutes each, plus starting up. One night is enough. Pictures of red places only go into the log; all of them would be hundreds of MB.
