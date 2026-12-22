# The Island's hover level

Lane 4. Design: Figma "Island 2.0" 729:74138, Level=Hover (728:113228 to 728:113315) and the motion note 730:78015. Behaviour: docs/island-2.md on the `spec-island-2` branch.

## What it does

Rest the pointer on the Island for 150 ms and it opens to the live state's controls. It closes 250 ms after the pointer leaves. Coming back in that time keeps it open, and a pointer that only passes over never opens it.

| State | Hover level |
|---|---|
| Music | cover, title, artist, previous, play or pause, next, and the timeline with time played and time left. The wheel turns the PC's volume 2% a notch, and the volume shows in place of the timeline while it turns. A track with no length shows the volume all the time. |
| Timer | time left, +1 min, pause or resume |
| Charging | "82%, charging" and "Full at 23:10, in 48 min" |
| App launched | the app's icon, its name, "Opened just now" |
| Do Not Disturb | Turn off |
| Next event | title, "In 30 min, 22:00", the place if it has one, and Join when the event has a meeting link |

The state under the pointer stays while the hover level is open, past its own time: a plug-in's 6 seconds, a timer you paused from the Island (so you can start it again), music paused for more than 30 seconds.

A tap (touch or pen) opens the hover level at once. It closes 4 seconds after the last touch.

## How it is built

Files: `src/island/` (page), `src-tauri/src/island.rs` (window), `crates/core/src/island.rs` (the pointer rule).

- **One surface.** Four copies of one glass box, each showing one corner of it. The clips between the copies never change: two halves are clipped at the centre line, and two bands meet on one line that the page moves to the surface's middle. Width and height change by transform alone. The rim, the inner shadows and the fill are the real `kd-glass`.
- **The corner radius is the one thing that is painted.** See "The radius" below.
- **Shadow.** One per resting height (44, 64, 108), drawn once. Between two heights the two nearest are stretched to the surface and cross-faded, so no shadow is drawn again mid-move.
- **Content.** Every state is drawn at both levels from the start (warm, hidden), in fixed-size layers under one clip that follows the surface. The clip is four boxes that never change, one in the other, each with one round corner, each moved by transform so its corner is the surface's. Content only fades. Text never scales.
- **Springs and delays.** From `src/island/island-motion.json`, the file the site can import too. Open 380/36, close 640/50 starting 60 ms after the content leaves, content in from 80 ms (140 ms on close).
- **Reduced motion.** The old shape fades out under the new one in 150 ms. No size change.
- **Pointer.** The window is larger than the Island, so it lets the pointer through. A click beside the Island reaches what is under it. Only while the pointer is on the surface does the window take it. The page tells the core which parts the surface covers. While the pointer is elsewhere, a sensor (a window that draws nothing) lies over the surface and hands the pointer over when it arrives.
- **The window gives the pointer back without the page.** A page can hang, and a recycle reloads it on purpose. A window that still took the pointer then would be an unseen strip that eats clicks at the top of the screen. Four things hold in the core, whatever the page does:
  1. Every event is checked against where the pointer really is. The page saying "the pointer is on me" counts only while it is on the surface's parts.
  2. The parts are never outside the visible shape. Along the curves they are cut to whole pixels inwards, so a press two pixels off the visible edge is never the Island's (the outermost pixel of a curve may pass through instead).
  3. While the window takes the pointer, a low-level mouse hook, there only for that time, sees each move and press before Windows has chosen a window for it. The moment one is off the surface, the window lets the pointer through, and only then does the event go on, to the window that is really under it. So nothing of ours ever takes a press beside the surface, and **no press is ever sent again or made up**: a double-click, a drag, a right or a middle click there reach the window behind exactly as the user made them. It is the same kind of hook the previews use for the wheel (`crates/core/src/win/wheel.rs`): on the UI thread, every event passed straight on.
  4. A page that starts to load has no surface and is not live until the new page says so.

  The net under the hook: while the window takes the pointer, the sensor's window also lies over the rest of the Island's window. If the hook is ever not there (Windows drops a hook whose thread did not answer in time), the pointer arriving on that window still lets the Island's window go. A press that reaches the net is not passed on; the log says the net was used (`island: the guard window caught the pointer`), and CI fails on that line.

  What a hook costs: while the pointer is on the Island, every mouse event waits on the dock's UI thread for the few comparisons it takes. Nothing while the pointer is elsewhere.

  A finger never makes the window take the pointer. Windows gives a touch to its window before any hook sees it, so the window could not let go in time: it must not be holding on. A tap on the surface is told to the page as a tap, with its place (`IslandTap`), and the page does what was tapped: the first tap opens the hover level, a tap on one of its controls presses it, and it stays open four seconds after the last tap, as before. The window stays click-through throughout, so a tap beside the Island always reaches the window behind. What the user sees is the same as before; what changes is that nothing beside the Island is ever taken.

  One case is left, and it needs both at once: while a mouse rests on the Island (so the window holds the pointer for the mouse), a finger tapping the empty part of the Island's window beside the surface is taken by that window, because a window is click-through as a whole or not at all. To close it, the Island's shadow would have to move to a click-through window of its own, as the dock's is, so the Island's window can be cut to the surface while it holds the pointer. Not done here; the lead's call.

  The hook sees every mouse event on the PC while it is in. Nothing from it is ever logged but that it was put in and taken out (`island: hook installed`, `island: hook removed`). Windows takes a low-level hook out, silently, when its thread did not answer in time: when the hang detector reports a UI stall (over 250 ms) while the window holds the pointer, the hook is put back (`island: hook put back`) and the pointer is checked where it is, so a window holding on with the pointer elsewhere lets go at once.

  CI proves the rest on a real desktop in the full tier (`scripts/ci/island-pointer.ps1`, in the patch). A window behind the Island logs everything the mouse does on it, in order. The pointer rests on the surface, moves to a point 3 px outside it (each end, above, below, each of the four curves), and clicks, double-clicks, right-clicks, middle-clicks or drags. The window behind must get exactly that: nothing lost, nothing doubled, nothing extra, the click within 250 ms, and the hook taken out again by the time each check is judged. With the page alive, with the page hung (the bench build's `island-hang` cue makes its script loop for half a minute), while a recycle has the page gone, and on the reloaded page, at 100% and 125%.

  Why not `TrackMouseEvent` and `WM_MOUSELEAVE`: the pointer over the Island belongs to the web view's own windows, in another process, and a leave is only told to the thread that owns the window the pointer was on.
- **Keyboard.** The hover level opens for the pointer and for touch, and its buttons are not in the Tab order of any other window: the Island never takes focus at this level. The same actions from the keyboard: the media keys for play, pause, next and previous; the volume keys; Do Not Disturb in the Control Center; the Focus widget's own buttons for the timer; the Next event widget for Join. The panel level (the next PR) opens from the keyboard and holds every control.

## Measured

In Chromium, with a fake core (`pnpm vite`, a local preview page):

- 100 opens and closes, every other one cut short: no frame over 16.8 ms at 60 Hz.
- No layout during a morph (Chromium's layout count before and after: 0).
- No line across the surface where its two bands meet: 560 frames of opening and closing at ten display scales (100%, 110%, 125%, 133%, 150%, 175%, 200%, 225%, 250%, 300%), scanned row by row.
- No animation frame is asked for once it has settled.
- Contrast, both tones, three wallpapers each, every state at both levels: all text 4.5:1 or more, every hover control 3:1 or more.

### The radius

Everything that moves is a transform or an opacity, except the corner radius, which is set on the four copies each frame while it changes (22 at 44 high, 32 at 64, 28 at 108).

Why it is not a scale: the surface is the shared glass, with a 1 px rim, a 1 px highlight under the top edge and an 8 px shade above the bottom edge, all following the outline. Scaling a corner evenly changes those with it (the rim would be 0.7 px at 44 high and 1.45 px at 64). Scaling it unevenly turns the arc into part of an ellipse. And two of the three morphs are pill to pill, where the radius is half the height at every frame. So a corner whose radius changes under a rim that stays 1 px is not a moved or scaled copy of any one picture.

What it costs, traced in Chromium with software drawing (no GPU here), one open and one close of Music:

| | Layouts | Paints | Raster, all threads |
|---|---|---|---|
| Before this change (clips and radius set each frame) | 2 | 257 | 310 ms |
| Now (radius only) | 1 | 176 | 291 ms |
| With the radius held still (not shipped, to see its share) | 1 | 19 | 35 ms |

So the radius is nearly all of what is drawn again: about 5 ms a frame on the raster threads here, for the 300 ms a morph lasts, and nothing at rest. No frame ran long (above). On a GPU it should be far less, but that is not measured.

If that is still too much, the next step is to draw the surface as nine parts, so only four 32 px corners are drawn again instead of four copies of the box. That means building the glass recipe from its parts inside the Island, apart from `kd-glass`. It is the lead's call, since that recipe is shared.

Not measured here: real Windows. The frame times on the owner's PC are the release gate (docs/island-2.md, section 7).

## What the lead adds (shared files)

The exact change is a patch in the PR's description, under "For the lead". With it applied, `cargo clippy` (Windows and Linux targets), `cargo test --workspace`, `pnpm typecheck`, `pnpm lint` and `pnpm test` pass. Without it this branch does not build: the lane's own `crates/core/src/island.rs` needs its `pub mod island;` line in `crates/core/src/lib.rs`, which is a shared file and so is in the patch (docs/lanes.md, rule 5).

| File | Change | Why |
|---|---|---|
| `crates/core/src/lib.rs` | `pub mod island;` | The pointer rule's module. |
| `crates/core/src/win/sensor.rs` (new), `win/mod.rs` | `PointerSensor`: a layered window at 1/255 opacity, shaped by `popup::clip_parts`, that says when the pointer comes onto the surface; and, only while the Island's window takes the pointer, a `WH_MOUSE_LL` hook that says when the pointer is off it | The window can't see the pointer while it lets it through, and must let it through again before Windows routes a press beside the surface, without the page. Nothing runs while the pointer is elsewhere. |
| `src-tauri/src/ipc.rs`, `build.rs` | Commands `island_hit(parts, inside)` and `island_open_link(link)`, events `IslandPointer(pressed)` and `IslandTap { x, y }` | The page says where the surface is. Join opens a link. The page hears that the pointer came, or that a finger tapped and where. |
| `crates/core/src/win/hang.rs` | `after_stall(run)`: called each time the UI thread answers again after a stall | The Island puts its mouse hook back (Windows drops one whose thread did not answer). |
| `src-tauri/capabilities/island.json` | `allow-island-hit`, `allow-island-open-link`, `allow-press-media-button`, `allow-set-volume`, `allow-set-quiet` | The hover level's controls. Nothing else is added. |
| `src-tauri/src/app.rs` | A `start_island` helper: makes the sensor and gives it to the Island (`island::pointer_sensed`, `island::pointer_tapped`), and tells it of UI stalls (`island::ui_stalled`) | |
| `src/ipc/core.ts` | `tauriIslandCore.controls` | Wires the commands to the page. |
| `src/ipc/bindings.ts`, `permissions/autogenerated/*` | Generated | |
| `src-tauri/src/bench.rs` | Scenario `island-hang`: the event `Local\KaleoBenchIslandHang` calls `island::bench_hang`, which makes the Island's page run a loop for half a minute | A page that hangs, for CI. Bench build only. |
| `scripts/ci/island-pointer.ps1` (new), `.github/workflows/ci.yml` | The full-tier job "Island pointer" | The owner's ruling: normal input beside the Island, proved on Windows. Written blind: it has not run. |
| `scripts/ci/backdrop.ps1`, `scripts/ci/Win32.ps1` | `-EventLog`: the backdrop logs every press, release, double-click and held move, in order | What the job judges by. |

`island_open_link` only opens a plain `https://` address (`kaleo_core::island::meeting_link`, with tests). The link is never logged.

## Asked of other lanes

- **Lane 2 (Now playing).** Seeking: a `seek(positionMs)` on the media session and whether the app can seek. The timeline is built to drag (`IslandControls.seek`); without it, it only shows.
- **Lane 2 (Focus timer).** The Island no longer reads or writes the Focus timers' storage. It takes them as `FocusTimers` (`src/island/timer.ts`) through `IslandControls.timers`, and needs four typed functions from `src/widgets/focus.ts`:
  - `runningEntry(now): { id, focus } | null`: the running timer that ends first, with its widget's id;
  - `entry(id, now): { id, focus } | null`: one widget's timer, running or paused;
  - `addMinute(id, now)`: one more minute on it;
  - `toggle(id, now)`: pause it, or start it again.

  Once they are there, `src/ipc/core.ts` hands them over as `controls.timers` (one line, the lead's). Until then the Island shows the running timer through `runningTimer`, as part 1 does, and the Timer's hover level has no buttons.
- **Lead (tone).** The contrast guard: a page/raised backing when the Island's tone doesn't match the wallpaper behind it. It needs the wallpaper's tone under the Island from `kaleo_core::tone`. Today the Island uses the dock's tone. On a mid-grey wallpaper in the light tone, the badge's glyph measures 1.95:1 and the music bars 2.26:1 (both already so in the compact level).
- **Lead (CI).** Design shots of the hover level. The states to shoot: Music, Music volume, Timer, Charging, App launched, Do Not Disturb, Next event, each light and dark, 100% and 125%.
