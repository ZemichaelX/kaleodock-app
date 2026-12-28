# Text on every background

A launch rule since 26 December, 19:50, the owner's wish: **text must be readable on every background, in every case, for good.** No launch while a cell here is red or known from a drawing only.

**Second version, 28 December, for the morning build** (56523ccd, installer 18003093087): every figure is the lowest one measured on its Windows pictures, read by lane 3, unless a cell says otherwise. The first version, of the evening build of 26 December, is in this file's history. The test build (1b5a19dc) gets its own column once its rounds are read.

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

Limits: 4.5 for text, 3 for signs, large text and switched-off buttons. **The figures are for Clear.** In Prism, Frost and Solid only the dock and the closed Island over windows, both over plain wallpapers, and the widgets there have been read, in the Desktop Scene. For everything that opens, **Frost was read on 28 December** (run 52198227104, 90 cells, a tone picked against the ground and Auto): lowest 4.6, nothing red; **Prism the same morning** (52199811553, 90 cells): lowest 4.6, nothing red, in the Desktop Scene; its glow in Stream's lime and Night's yellow is measured with the mild greys. **Solid the same morning** (52202150084, over a light and a dark window, 30 cells and 14 side docks): lowest 4.7, nothing red. The mild greys came last and are clean too, lowest 4.5. Mild greys behind a menu or panel are worked out only (5.1), measured after them. Settings and the license window have one glass of their own.

| Surface | Lowest measured | Word | What is open |
|---|---|---|---|
| **Dock, over windows** | 5.0; beside a low dark window 7.3 | test Windows | KD-511: the bar stays light there with 70 % glass, after launch |
| **Dock, half light half dark wallpaper** | 4.5 | test Windows | |
| **Dock on a side** | 7.4 in Light, 11.8 in Dark | test Windows in Clear, the other three glasses too | |
| **Dock, over icon names, on Always** | right on the build before, not measured on this one | **gap** | On the test build's list. With Hide on Never, the default, no name can lie behind the dock |
| **Dock, a window that is half light, half dark** | the same | **gap** | The same list |
| **Island, closed** | 5.1; half and half wallpaper 4.4 | test Windows | 4.4 is a named exception. KD-617: some starts are soft, 4.2, asked for as an exception |
| **Island, hovered** | 5.1 | test Windows in Clear, the other three glasses too | KD-590 and KD-591 over icons, named exceptions |
| **Island, open** | 4.9 | test Windows in Clear, the other three glasses too | |
| **Widgets, wallpapers that are light, dark, or half and half** | 4.3 | test Windows | Seven words at 4.3 to 4.45, KD-582, named exceptions |
| **Widgets, middle greys, and wallpapers with such parts** | 3.3 | **exception** | KD-510. Kaleo's own and Windows' own wallpapers have such parts. **With the ink of the test build still red at 100 %** (161415970352, 22 widgets in M, L and S): 14 real words at 3.15 to 4.2 on Focus' and Chill's first pictures, all of them read to the eye. The 7 on Focus are in the darkest ink already. **At 125 % no real word under 4.3** (161415970743, 24 widgets, one at 4.45; 15 under 4.5 and 10 under 4.3 before the ink); the five widgets that were missing (161449733592, 1b5a19dc): lowest 4.55; **not judged:** the '12' of Date L on Focus, found at two of four places, 5.1 and 4.2, reads to the eye. **At 150 % no real word under 4.5** (161415970793, 27 widgets, its 11 red lines are the check's own; the last three, Timer L, Month L and Date L on Chill, 161449734001, 24 pictures, lowest 5.5). So the 14 words are a matter of 100 % only; a named exception of the core chat, first update. Each widget stands where Kaleo puts a new one, which is another part of the picture at each scale |
| **Widgets over icons** | reads, on nearly solid panels | test Windows | KD-462: first thing of the first update |
| **Menu of an app** | 4.6 | test Windows in Clear, the other three glasses too | KD-601: one first menu on the owner's PC was sharp behind, eight pictures in the morning |
| **Menu of the dock itself** | 5.1 | test Windows in all four glasses | In lane 3's round |
| **Tooltips, one line** | 5.0 | test Windows in Clear, the other three glasses too | |
| **Tooltips, second line** (sound, battery, two windows) | 4.7 by drawing | **gap**; in Prism **4.0 to 4.2 by drawing** | KD-626. Light letters over light ground, Prism only. Measured on Windows next; half the glow in the tooltip mends it |
| **Messages** | 6.8 at rest | test Windows in Clear, the other three glasses too | KD-569: for up to 0.4 s on a new wallpaper in the old ink, 4.1, after launch |
| **Control Center** | 6.7 | test Windows in Clear, the other three glasses too | |
| **Clock and calendar** | 5.3 | test Windows in Clear, the other three glasses too | |
| **Hidden icons** | 5.4 | test Windows in Clear, the other three glasses too | |
| **Languages** | 4.7 | test Windows in Clear, the other three glasses too | |
| **Notifications** | 4.9, with a full list 4.7 | test Windows in Clear, the other three glasses too | The small link under the list was never drawn there: line 128 of the real PC list |
| **Search** | 4.8 | test Windows in Clear, the other three glasses too | |
| **Previews** | 4.7 | test Windows in Clear, the other three glasses too | Titles over a window's words by eye only |
| **Alt+Tab** | 4.7 | test Windows in Clear, the other three glasses too | **red** on a PC that draws its blur black, KD-498, asked for as an exception |
| **Edit dock** | 5.5; 'Undo' switched off 3.3 | test Windows in Clear, the other three glasses too | |
| **Settings** | 4.6 | test Windows | |
| **License window** | 4.6; switched off 4.2 | test Windows | |
| **Setup** | 10.5; switched off 3.1 | test Windows | Not looked at at 250 and 300 % |

**No blur on the test machines.** Whatever has Windows' blur behind it was measured without one. The owner's PC has shown the second build with its blur: no text there was found hard to read but KD-601.

**Texts read by eye only:** the battery's number, the bell on a dock at the bottom.

## After each event

| Event | What was read on Windows | Word |
|---|---|---|
| A start over a light and over a dark window | Dock, Island and widgets, three starts each | test Windows |
| A window comes or goes behind it | Dock and Island. The dock can take up to 0.5 s to turn, KD-566 | test Windows |
| Change of wallpaper | Dock, Island, widgets, messages (KD-569) | test Windows |
| Change of Scene, all eight | On the build before; this one only in the start check | **gap**, on the test build's list |
| Hide on Always, the dock comes up again | On the build before | **gap**, on the test build's list |
| Win+D | Widgets and dock. KD-463: no dock at all after some full-screen windows | **red** in this build; right on test Windows in the test build |

## What stands between this table and a launch

1. **KD-463**, mended in the test build only. **KD-510**, better in the test build, not green: 14 words at 100 % need an exception or stay red.
2. **KD-626, the second line of a tooltip in Prism,** and the small hovered Island in Prism in Stream and Night with a song alone: next, lane 3. Mild greys under all that opens are read (52203037175, 134 cells, Frost, Clear, Prism): lowest 4.5, nothing red. So all four glasses are clean over light, dark, busy and grey grounds but for this.
3. The other four gaps: lane 3 runs them on the test build after its first wave; if that build falls, on the morning build.
4. The core chat's word on KD-498 and KD-617.
5. The owner's PC: KD-601's eight pictures, line 128.
