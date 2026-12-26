# Clear stays clear (KD-443), and a new wallpaper at once (KD-444)

The owner, 26 December, 15:51, on build 36bda0cb: "if you're on clear glass everything in light and dark should have clear, whether you change the wallpaper to a light one or a dark one." And the wallpaper has to change at once. He calls the first a very bad, big bug that comes first and must never come back. Both are before launch.

Checked in his video (77 s, frame by frame), his log and the code at 45e270eb. Nothing of his screen is in this file.

## KD-443: Clear turns solid. Blocker. Lane 4, one piece with KD-441

### What he sees
With Clear on, the bar is a nearly solid white or black plate in almost every Scene. In his log of the afternoon, 56 dock looks: 17 without guard, 39 with 55 to 72 %. The bar is clear only in the moment after a wallpaper came up while it showed (Chill), and turns solid at its next reveal. Next to it in Settings, Clear and Solid look the same. The Island on a light desktop has 62 %, the Now playing widget goes from clear to thick with one wallpaper while the weather next to it stays clear.

### Three causes
1. **The names of the desktop's icons count as words behind the dock** (KD-411, new in this build). His lowest row of icons reaches under the dock. `Desk::words_behind` finds more than six looks, `dock_look` gives the whole bar what it would need over anything at all (`over_anything`): 67 in Dark, 70 to 72 in Light. At every reveal, on every wallpaper. A wallpaper that comes up while the dock shows drops what was read (`after_wallpaper`), so it is clear until the next reveal.
2. **The guard jumps.** `first_that_reads` tries the style's own fill (Clear: Light 10 %, Dark 20 %) and then begins at `least_guard`: 62 and 55. Nothing lies between. I ran our own rule over his wallpapers' colours, from the style's fill up in steps of 1 %. What the dock really needs, texts and marks:

| behind it | needs | gets |
|---|---|---|
| beige, sage, peach (Light) | 10 % | 10, or 70 with icons' names |
| teal (Light) | 10 to 21 % | 62 |
| dark red, dark green, night city (Dark) | 20 % | 55 to 67 |
| a bright orange streak (Dark) | 24 % | 55 |
| Island on beige or sage (Light) | 28 to 36 % | 62 |

3. **One faint mark thickens a whole surface.** Now playing on teal: its texts need 10 %, the bar in the accent 31 to 46 %, so the card gets 62.

### The rule from now on
**On the desktop, Clear is clear.** With no window behind it, a surface in Clear or Prism never becomes a plate, whatever the wallpaper, the icons, the Scene or the tone. Reading is solved where the text is, not by filling the surface.

1. The body of the dock, a widget and the closed Island: the style's own fill, and from there up only as far as needed in steps of 1 or 2 %. **At most 30 % on the desktop.** `least_guard` as a starting point goes away there.
2. Order of means: the right tone first; then a little more fill up to the limit; then help at the text alone: full ink in place of a faint one, a soft backing inside the tile or chip that needs it, a soft edge round a text without a tile (the clock). All chips in one bar get the same backing, never one of them another.
3. A mark in the accent that doesn't read takes a lighter or darker step of the accent, or ink. Never more glass.
4. Names and icons of the desktop never thicken the body and never pick the tone. Where a name lies right under a text (his media tile, his clock), the chip's own backing deals with it.
5. The same in Light, in Dark, in Auto, in Match Windows, for all Scenes and all wallpapers, his own pictures too.
6. The open Island and the popups have a blur and a lot of small text: they may have more, but the desktop behind must still be seen through them, and opening never changes the tone (KD-441).
7. Over a window the glass that reads over anything stays (KD-404, he is content with it). **KD-442 is withdrawn**: no 80 % there. As soon as the window is gone, clear again.
8. Frost and Solid stay as they are. Solid is the only style that looks solid. Transparency effects off, energy saver and a black blur stay solid as decided.
9. If a text can't reach 4.5:1 within the limit on a very busy picture (blinds, a city's windows), the means of point 2 decide, not the limit. Report the picture, don't raise the limit.

### So that it never comes back
- **A test on the rule** in core, over every colour on a coarse grid of the whole cube, stripes, and white and black names on top, both tones, all Scenes, all kinds of widgets, the dock and the closed Island: with no window behind, Clear and Prism are never above the limit, and every text and mark reads by the means above. Red on the old code first.
- **A test on the screen**, Windows, for every push that touches glass, tone, dock, Island, widgets or wallpaper: at least six wallpapers (light plain, light busy, teal, dark plain, dark busy, half and half), icons with names under the dock and the Island, in Light and Dark. Each time: set the wallpaper while the dock shows, hide and reveal it three times, change the Scene, open and close a window over it, open and close the Island. After each step the picture is compared with the bare wallpaper: at least 65 % of it comes through the body of each surface, and it differs clearly from the picture in Solid. Looking once after the change isn't enough: the fault came at the reveal after it.
- One log line whenever a surface on the desktop has more than its style's own fill: which one, how much, and which text asked for it.
- docs/architecture.md, "The dock over windows": the sentence on the icons' names goes, the rule above goes in.
- Pictures of all six wallpapers in both tones to me before the merge. I look at them as he would.

## KD-444: a new wallpaper comes up 1 to 2 seconds late. S2. Takes KD-421 forward from after launch, and belongs to KD-422

### Measured in his video, picture on screen after his click
Wallpapers picked in Settings while a Scene is on: about 1.0, 1.1, 1.35, 1.4, 1.8, 1.9 and 1.95 s. Switching Scene: about 1.15 and 1.2 s. (At 13:22, for two picks, it was 0.43 and 0.60 s. The times were taken while he recorded his screen.) Afterwards the glass is still the old one: widgets dark grey on the light picture or black text on dark red for another 0.5 to 1.3 s.

### What is known
- Each file is 5120 x 2880, his screen 1920 x 1200: more than six times the pixels. Windows, the tone and the fine look each open it at about the same time. His log: one read of its pixels took 1025 ms.
- Before the picture changes: the file is read in full and checked (`sound`), the journal is written and synced, `SetWallpaper`, then 20 ms looks until each screen names it, then `SetPosition(FILL)` every time, also when it is FILL already.
- Not known: how the time divides between them. First thing: one log line per change with the time of each step.

### Wanted
1. A copy of each wallpaper in the size of the user's largest screen, made once and quietly: for the pictures of all Scenes soon after the start, for a download when it is there, again when a larger screen comes. Windows gets this copy. The 5K file stays for larger screens. The journal, "stays when Kaleo is removed", the slideshow and the put-back must know the copy as Kaleo's.
2. The full check of a file once, when it arrives or the copy is made, not at each change.
3. `SetPosition` only if it isn't FILL.
4. The look of the dock, the Island and all widgets for a wallpaper is known before it comes up (worked out with the copy and kept). Glass, tone and picture change in the same moment. No surface shows the old look on the new picture.
5. The pick in Settings shows at once, as today. Quick clicks: the last one wins, the ones between are left out.
6. **Goal on his PC: the picture within 0.3 s of the click or Alt+number, the look within one frame or two of it.** If Windows alone needs longer with the small copy, say so with the number. Then we decide on a short fade.

Check on Windows: ten Scene changes and ten picks, time to the picture and time to the look, both in the report, worst value counts.
