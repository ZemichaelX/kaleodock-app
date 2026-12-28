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
- **Pointer.** The window is larger than the Island (it also holds the shadow, and room for the surface to grow), so it never takes the pointer: it is click-through for good. Whatever a mouse, a finger or a pen does beside the Island reaches the window behind, as the user did it.
- **A sensor takes the pointer instead.** A small native window that draws nothing, cut to exactly the visible surface, on a thread of its own (`crates/core/src/win/sensor.rs`). It tells what the pointer does on the surface (moves, leaving, presses and releases with their place, the wheel), and the page acts on that: it opens the hover level, marks the button under the pointer, presses a button on a press and release that both land on it, seeks on the timeline, turns the volume, opens the panel on a click on the surface itself.
  - **There is no mouse hook, no guard window, and no press is ever sent again or made up.** Nothing of ours is ever in the way beside the surface, so there is nothing to give back in time. A page that hangs, an app whose own thread stalls, an admin's window behind (which a lower process may neither watch nor take from): none of them can leave a window of ours holding the pointer where the Island is not.
  - **The sensor's thread never waits on the app's.** The app leaves the new shape under a lock and posts a message; the sensor's thread cuts its own window. What it tells goes out from its own thread.
  - **Only what is drawn and stays takes the pointer.** One function decides it (`covered` in `src/island/shape.ts`): what the surface draws now and will still draw where it rests. Shrinking, that is the smaller shape at once, though the surface is still drawn large: a click on the part going away reaches the window behind. Growing, it follows the surface as it grows, a frame behind and never past where it will rest: a click on a part not yet drawn reaches the window behind. The parts are cut to whole pixels inwards along the curves, so a press two pixels off the visible edge is never the Island's (the outermost pixel of a curve may pass through instead).
  - **Moving the pointer into the level while it opens keeps it open.** The pointer then leaves the part that takes it for a part still to come. Whether it left the Island is settled once the surface rests: the sensor says at once if the surface grew under the pointer; if it did not, the pointer has left and the level closes as usual. So a pointer that really leaves while the level opens closes it a little later than the usual 250 ms: when it has finished opening.
  - **A page that starts to load has no surface** and is not live until the new page says so. Hidden (a full-screen app in front), nothing is covered.
  - **A finger and a pen** are told like a mouse, marked as touch. They do not hover: the first tap opens the hover level (it closes four seconds after the last tap), a tap on a control presses it, a second tap on the surface opens the panel.
  - **The page gets no pointer of its own**, so its styles can't use `:hover` or `:active`: the page marks the button under the pointer (`data-hover`) and the one held down (`data-press`). The pointer keeps the arrow over the Island.
  - **A screen reader that asks what is under the pointer** would find the sensor's window, which lies over the Island. So that window answers UI Automation with nothing of its own and one child: the Island's web content, by its window. UI Automation takes the content's own tree from there.
  - **What it costs.** While the surface moves, the page tells the core its shape once a frame, only when it changed by a screen pixel. At rest, nothing. The sensor's thread sleeps in its message loop.
  - **The log** says when the pointer comes onto the surface and when it leaves (never where), where the surface rests when that changes, and when it starts to move and comes to rest.

  CI proves it on a real desktop (`scripts/ci/island-pointer.ps1`), on `next` and on any PR that touches the Island. A window behind the Island logs everything the mouse does on it, in order, and holds a text box with the keyboard. The pointer rests on the surface, moves to a point 3 px outside it (each end, above, below, each of the four curves), and clicks, double-clicks, right-clicks, middle-clicks or drags. The window behind must get exactly that, the first press at the point, a left click within 250 ms, and the text box must keep the keyboard. At 100%, 125%, 150% and 175%: with the page alive, hung for half a minute, gone during a recycle and reloaded; with the app's own thread asleep for five seconds; a finger's and a pen's tap beside the Island after one on it, and a finger's while a mouse rests on it; a click just inside the larger shape while the hover level opens and while it closes; the pointer moved down into the opening level (it stays open, with no close and reopen); a click on the hover level's button while the level is still opening (it reaches the button, nothing reaches the window behind); in the gap of a split; and with the dock at a lower integrity level than the window behind (an admin's window). UI Automation's element at the middle of the hover level's button must be that button, and a real click there must do what the button does. UI Automation's answer stands in for Narrator, which cannot be run on the runner.
- **Tone.** The Island's tone is its own. The dock's tone is read from the wallpaper behind the dock, but the Island sits at the top of the screen over other programs' windows, and dark glass over a light window is light grey under light ink. So it has a look of its own (`kaleo_core::island::look`, `src-tauri/src/island/look.rs`), picked while it is closed for the whole place it opens to: before it shows, when it comes to rest closed, when another window comes under it (`kaleo_core::win::behind`, window events, no polling; any window that can be seen there, also one the taskbar doesn't show, as a dialog or a small video: KD-496; Kaleo's own Settings and license window count as an app's do, no other window of Kaleo's does: KD-516) and when the wallpaper is another one. A gadget that is clear there is none: what the screen shows beside the closed Island and through its glass is held against the wallpaper, without the icons' places (`kaleo_core::glass::pill`), and where it is the wallpaper the desktop is bare. What that can miss: a few words a gadget draws right behind the closed Island where its own texts have a soft patch, or on a wallpaper as busy as words. A clear gadget over one of Kaleo's own widgets still counts as a window. It is light only where all of that place is, and once it opens the tone stays (KD-441). **On the bare desktop** in Clear or Prism it is read on the wallpaper alone, not on the names of the icons, and is no plate: 30% of glass/guard at most closed, 60% open (KD-443). **Open over a window** it has the glass that reads over anything, so the window's words don't run through its texts (KD-446); once no window is there it is clear again. The page puts `data-tone` and `data-guarded` on its root and resolves its ink there. A new look is drawn before the window shows (`IslandLook`, answered by `island_look_drawn`; after 300 ms it shows anyway), so it never shows in one tone and turns to another. What a window draws inside itself (a page scrolled from dark to light) raises no event: the Island keeps its look until the window moves, another comes to the front, or the Island next shows.
- **Join.** Only a link to a known meeting service gets a Join button. An event's own link is often its web page (a booking page, a Meetup page, the organiser's site), and notes hold links to documents; Join must not open those. One list, `MEETING_HOSTS` in `src/island/hover.tsx`: Zoom (`zoom.us`, `zoomgov.com`), Google Meet (`meet.google.com`), Microsoft Teams (`teams.microsoft.com`, `teams.live.com`), Webex (`webex.com`), GoTo (`meet.goto.com`, `gotomeeting.com`, `gotomeet.me`), Whereby (`whereby.com`) and Jitsi (`meet.jit.si`). A link matches if its host, as the browser parses it, is one of these or a subdomain of one, never as a part of a name: `zoom.us.evil.com` and `zoom.us@evil.com` do not match. The event's own link is looked at first, then its place, then its notes, and the first https link that matches wins. None: no Join. The link is never logged, and the core opens only a plain `https://` address.
- **What lies on the bare desktop.** Where the name of an icon (KD-462) or a text of one of Kaleo's widgets (KD-497) lies behind the Island, a soft patch in the glass's own colour covers it right behind the piece of the line it runs behind (KD-570). An icon's picture stays, dimmed only where a text or a sign wouldn't read on it. Behind the song's line and its times the patch is no wider than they are. An icon beside the Island changes nothing (KD-576). A widget with no text there changes nothing.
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
| `crates/core/src/win/sensor.rs` (new), `win/mod.rs` | `PointerSensor`: a thread with a layered window at 1/255 opacity and no title, cut by `popup::clip_parts` to the parts it is told, that tells what the pointer does on them; and two small UI Automation providers that give the Island's web content as its child | The Island's window never takes the pointer; this takes it, on the surface only. |
| `src-tauri/src/ipc.rs`, `build.rs` | Commands `island_hit(parts, resting)` and `island_open_link(link)`, event `IslandInput` | The page says where the pointer may be taken. Join opens a link. The page hears what the pointer did. |
| `src-tauri/capabilities/island.json` | `allow-island-hit`, `allow-island-open-link`, `allow-press-media-button`, `allow-set-volume`, `allow-set-quiet` | The hover level's controls. Nothing else is added. |
| `src-tauri/src/app.rs` | A `start_island` helper: starts the sensor (`island::pointer_input`) and gives it to the Island with how the page is told | |
| `src/ipc/core.ts` | `tauriIslandCore.controls` | Wires the commands to the page. |
| `src/ipc/bindings.ts`, `permissions/autogenerated/*` | Generated | |
| `src-tauri/src/bench.rs` | Scenario `island-hang`: the event `Local\KaleoBenchIslandHang` calls `island::bench_hang` (the Island's page runs a loop for half a minute), and `Local\KaleoBenchIslandFreeze` calls `island::bench_freeze` (the app's own thread sleeps five seconds) | A page that hangs and an app that stalls, for CI. Bench build only. |
| `scripts/ci/island-pointer.ps1` (new), `.github/workflows/ci.yml` | The job "Island pointer", on `next`, by hand and on a PR that touches the Island | The owner's ruling: normal input beside the Island, proved on Windows. |
| `scripts/ci/backdrop.ps1`, `scripts/ci/Win32.ps1` | `-EventLog`: the backdrop logs every press, release, double-click and held move, in order, and holds a text box that logs if it loses the keyboard | What the job judges by. |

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
