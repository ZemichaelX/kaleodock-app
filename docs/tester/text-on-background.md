# Text on every background

A launch rule since 26 December, 19:50, the owner's wish: **text must be readable on every background, in every case, for good.** No launch while a cell here is red or known from a drawing only.

**First version, 27 December, from the evening build aae92bc8** (the look round's pictures, run 52002108797, measured by lane 3 from the screen). Most of it is still a gap. No cell is green yet, because each one also stands for glasses and tones nobody has measured. What is good so far is written beside it.

## What a cell says

| Word | It means |
|---|---|
| **real PC** | Seen right on a real PC |
| **test Windows** | Right on the test machines only |
| **drawing** | Right in a drawing only. Blocks the launch |
| **red** | Wrong somewhere. Blocks the launch |
| **gap** | Nobody has looked yet. Blocks the launch as well |

A cell stands for many cases: the tones Auto, Light and Dark, and the glasses Clear, Prism, Frost and Solid. **It shows the worst of them,** and names it.

## What is measured

- **Contrast, from the real screenshot,** not by eye and not from the app's own values: 4.5 to 1 for text, 3 to 1 for icons and large text. The worst spot along a text counts, not its average.
- **What stands out behind a text, measured too:** contrast alone passes a dark text over a white icon name, and nobody can read it. A name or an edge behind a text may stand out from its own surroundings by 1.3 to 1 at most. Lane 3's proof on today's pictures: a covered name 1.1, "Pin to dock" over "notes 70" 1.9.
- **Too much glass is red as well,** so that no mend for readable text brings the solid bar back: more than 30 % over the bare desktop, a plate, or a patch where nothing lies behind.
- **The dock's patches (KD-563, decided 27 December, 15:23, in place of the rule of 00:32 that all texts get theirs together):** a sign or text gets a patch only where something lies right behind it: a window's words, a name or a picture. Where only the wallpaper lies behind it there is none, also while a window lies under another part of the dock; one there is red. The patch has the bar's colour at its own place, never that of a window's letters.
- **How that backing looks (KD-479 and KD-499, decided 27 December):** a soft patch in the colour the bar itself shows at that place, in place of the filled tiles. A sign over an icon's picture gets it too, not only one over a name. Where the bar has room it covers a name's whole line, so no letters are cut through the middle; a name's two ends left and right may stay. Over a window whose words scroll it follows without flicker. It counts only with pictures from Windows, in both tones, on a flat and a busy wallpaper.
- **Over an icon's picture (decided 27 December):** the patch has 60 % of its strength, and it comes only where the text or sign would fall under its limit without it (4.5 to 1, signs 3 to 1). A yellow folder in Light needs none. The 1.3 is for names and words only, a picture's edge may stay visible. Start's logo counts like the apps' icons.
- **A tone picked by hand against the wallpaper (KD-484, decided 27 December):** Clear stays clear, never more than its 30 %. A text that isn't at 4.5 to 1 on the screen gets a stronger shade at its letters, or, if that isn't enough or shows as a halo, a soft patch right at the text in the picked tone's own glass colour. None where the text reads without it, that would be red. The app's own reckoning is no proof. In the dock, where that help can be seen, it takes the tiles' own look: one pill from the arrow to the clock, with the same height, corners, fill and rim as the tiles beside it, and a round one for search. In the widgets and the Island it's one soft patch per line. A patch that isn't meant to be seen, over an icon's name, stays soft in the bar's own colour.
- Lane 3's round on Windows measures. What the test machines can't show, blur above all, goes to the orchestrator as a list, for the owner's PC. Menus, panels, previews and Settings blur on a real card, so there they are **NOT JUDGED** until seen, which blocks the launch too. Dock, tiles, widgets and Island count as they are.

## The table

**Measured so far, Clear glass only:** the dock's signs without a tile in all 315 pictures of the round; the texts in the dock's tiles and on the closed Island only in Night, Chill and Focus, with a tone picked against the wallpaper and on Auto; the widgets' small texts in eight pictures against the wallpaper and a few that match. Prism, Frost and Solid: not measured anywhere, a gap in every row.

| Surface | Light wallpaper | Dark wallpaper | Busy | Half light, half dark | Icon names behind | Light window | Dark window | Mixed window |
|---|---|---|---|---|---|---|---|---|
| **Dock, signs and language** (no filled tile) | **red**, KD-484: arrow 2.52, search 1.97, language 4.10 (Focus in Dark) | **red**, KD-484: arrow 2.31, language 1.92 (Night in Light) | gap | gap | **red**, KD-499: a name through search, up to 11.3 where 1.3 is allowed; on Auto too | **red**, KD-563: white patches under Start, search and song, 1.9, with a light window 40 px under the right end | **red**, KD-563: grey patches, 1.6, and over dark Settings | gap |
| **Dock, texts in tiles** | gap. Clear 5 or more, on filled tiles that go with #499 | gap. The same | gap | **red** in drawings, KD-506: 2.4 to 3.6 on Auto | gap. Clear 5 or more on filled tiles | **red**, KD-479: words run through | **red**, KD-479 | gap |
| **Island, closed** | gap. Clear 5 or more | gap. Clear 5 or more | gap | gap | gap. Clear 5 or more | **red** over dialogs and small windows, KD-496 | **red**, KD-496 | **red**, KD-557: 1.5 on a light title bar over a dark page, Auto |
| **Island, hovered** | gap | gap | gap | gap | **red** over a widget's text, KD-497 | gap | gap | gap |
| **Island, open** | **red**, KD-485 (waiting tile), KD-502 (song on its way out) | **red**, KD-485, KD-502 | gap | gap | **red** over a widget's text, KD-497 | gap | gap | gap |
| **Widgets** | **red**, KD-484: 2.01 with the tone picked against the wallpaper; matching 5.87 or more | **red**, KD-484: 2.60; matching 5.87 or more | gap | gap | gap. Clear 14.5 or more with their cover | not possible | not possible | not possible |
| **Menus** | gap | gap | gap | gap | not judged, no blur there: a name stood out by 1.9 | not judged | not judged | gap |
| **Tooltips, toasts** | right on test Windows, run 52108066647: tooltips 5.0, toasts 7.7 at the lowest, Auto and both tones | the same | gap | gap | gap | right on test Windows, the same run; the dock's name closes when the window comes (KD-507 passed) | the same | gap |
| **Control Center** | **red**, KD-501 (waiting tile, 2.0 to 2.8 reckoned) | **red**, KD-501 (2.7 to 4.1 reckoned) | gap | gap | not judged | not judged | not judged | gap |
| **Clock and calendar, hidden icons, search** | not judged | not judged | gap | gap | not judged | not judged | not judged | gap |
| **Alt+Tab, Edit panel** | Alt+Tab right on test Windows, run 52108066647, 4.7 at the lowest; Edit panel not judged | Alt+Tab reads, 4.9, but **red** for its tone on Auto (KD-568); Edit panel not judged | gap | gap | not judged | Alt+Tab right on test Windows; Edit panel not judged | the same | gap |
| **Settings, license window, setup** | right on test Windows, run 52108066647: Settings 4.6 at the lowest in 84 pages, license window none red (KD-546). **Red:** setup's foot line in Dark 2.3 (KD-559, mend in the next build) | the same | gap | gap | gap | Settings and license window right on test Windows, the same run | the same | gap |

"Not judged" means that the test machine has no blur, so only a real PC can say. It blocks the launch like a gap. KD-501 and KD-502 are worked out from the colours, not measured.

## After each event

| Event | Dock | Island, closed | Widgets |
|---|---|---|---|
| Scene change | gap | gap | gap |
| Wallpaper changed from inside | **red** in a tone picked by hand, KD-484: arrow 2.25 to 2.36 | gap | **red** in a tone picked by hand, KD-484 |
| Wallpaper changed from outside | gap | gap | gap |
| A window comes or goes behind it | **red**, KD-479 | **red**, KD-496 | not possible |
| Hide and reveal | gap. The same red as at the start | does not hide | does not hide |
| Win+D | gap | gap | gap |
| Restart | gap | gap | gap |

## What closes the red cells

| Number | Where the mend is |
|---|---|
| KD-479, KD-499 | #499, build B |
| KD-484 | Lane 4, on top of #499, build B if it's ready in time |
| KD-496 | #493 and #495, build B |
| KD-485, KD-497 | #497 and #498, the build after B |
| KD-506 | Lane 4, with KD-484's core rule |
| KD-507 | Lane 4, with #471 (KD-448) |
| KD-501, KD-502 | Lane 4, the build after B |

## What closes the gaps

1. Build B's look round, with lane 3's `states.py` and `signs.py`: the dock, the closed Island and the widgets again, with the three states of KD-484 and their twins on Auto.
2. One night with the whole table, about 1,780 pictures by lane 3's estimate: the four glasses, the busy and the half light half dark wallpaper, everything that opens, and every event.
3. The owner's PC, for all that blurs: menus, tooltips, previews, Control Center, calendar, hidden icons, search, Alt+Tab, the Edit panel, Settings, the license window and setup.
