# Kaleo Dock architecture

Kept current with every PR. Last updated: step 3 (memory room, app names, TranslucentTB).

## The shape of it

```mermaid
flowchart LR
  subgraph app["kaleo-dock.exe (one process)"]
    direction TB
    shell["App shell (src-tauri)\nwindows, IPC, wiring"]
    core["kaleo-core services\ntaskbar · appbar · apps · settings · diagnostics"]
    guard["taskbar-guard\nhide/restore, journal"]
    shell --> core --> guard
  end
  subgraph wv["WebView2 (shared profile)"]
    ui["Dock UI\nReact, thin view"]
    pv["Popups: menus, previews, tooltip\n(one window, made after start-up)"]
  end
  wd["kaleo-watchdog.exe\n(detached)"]
  explorer["Explorer\ntaskbar, AppBars"]
  disk[("%LOCALAPPDATA%\\KaleoDock\njournal · settings · logs · WebView2")]

  ui <-- "typed IPC\ncommands up, events down" --> shell
  pv <-- "typed IPC" --> shell
  core -- "DWM thumbnails" --> pv
  core -- "SHAppBarMessage, ShowWindowAsync" --> explorer
  explorer -- "ABN_*, TaskbarCreated,\nWinEvent show" --> core
  wd -- "waits on process handle" --> app
  app -- "waits on process handle" --> wd
  wd -- "restore on exit" --> explorer
  guard --- disk
  wd --- disk
```

Three crates of Rust and one thin UI:

| Part | Job | Depends on |
|---|---|---|
| `crates/taskbar-guard` | Hide and restore the Windows taskbar, the on-disk restore journal, crash-safe writes, rotating logs. Shared by the app and the watchdog so both restore with the same code. | `windows` only |
| `crates/watchdog` (`kaleo-watchdog.exe`) | Waits for the app to end, then restores the taskbar. Also `--restore` (uninstaller, sign-in safety net) and `--status` (CI, support). Idle: 0.8 MB private memory, no CPU (measured). | `taskbar-guard` |
| `crates/core` (`kaleo-core`) | The system services. Each has its own module, error type and a seam (trait or pure function) so its logic is unit-tested on Linux CI. No UI code. | `taskbar-guard`, `windows` |
| `src-tauri` (`kaleo-dock.exe`) | The app shell: creates windows, owns the IPC contract, wires services to windows. No business logic. | `kaleo-core`, Tauri 2 |
| `src/` | React + TypeScript UI. Draws what the core says; never polls it. | generated IPC bindings, generated tokens |

## Window model

**Decision for v1: as few WebView2 windows as the surfaces allow, all
sharing one WebView2 profile; heavy surfaces stay native.** Surfaces that
are never on screen together share a window. See "Measurements" for why.

- **Dock**: one transparent, always-on-top WebView2 window, registered as an
  AppBar. It covers the glass bar and, while the gap to the screen edge is
  inside our reserved band, that gap too (see "Reserved space").
- **Dock shadow**: a native layered window (`WS_EX_LAYERED |
  WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`), no web view, directly below the
  dock in the z-order. See "Dock shadow".
- **Popups** (step 3): the menus, the window previews, the tooltip and an
  app dragged off the dock share one transparent WebView2 window
  (`src-tauri/src/popups.rs`, label `popup`, page `index.html?view=popup`).
  They are never on screen together, so each takes the window in turn
  (`popups::claim`): whatever held it is hidden first, a menu always gets
  it, and previews and tooltips wait while a menu is open, as the
  taskbar's do. Each keeps its own logic and its own UI component; the
  ones that don't hold the window draw nothing. The window takes the name
  of what holds it ("Kaleo Dock menu", "Kaleo Dock previews", "Kaleo Dock
  tooltip"), which Narrator reads and CI finds it by. Until step 2 these
  were three web views; one saves the page, renderer share and GPU
  surfaces of the other two (see "Measurements").
- **Menus** (right-click): in the popups' window, made 1.2 s after the
  dock is on screen (or at the first right-click, if that comes sooner)
  (`src-tauri/src/menu.rs`) and drawn to
  the Figma App menu (464:27614) by `src/menu/Menu.tsx`. The core sizes and
  places it (`kaleo_core::menu`): centred over the icon it belongs to, 8 DIP
  beside the glass, slid along the dock just enough to stay on the screen,
  never over the dock. It is shown clipped to one pixel, the UI paints the
  menu and answers `menu_drawn`, and only then is the card revealed, so a
  stale menu never flashes. It takes the keyboard while open, as the
  taskbar's menus do, and closes on a choice, Esc, losing the keyboard, a
  press on the dock or a second right-click on its app. Closing without a
  choice gives the keyboard back to the window that was in front, and so
  does a choice, except one that opens Settings or the license window: that
  window takes it. With Settings or the license window in front before, it
  goes back there (`Tracker::returns_to`), not to the app behind it. It
  shares the dock's renderer process and drops to Low memory with it.
- **Window previews** (step 2, `src-tauri/src/preview.rs`): in the popups'
  window, kept hidden until used, so start-up never waits for it. It draws the glass card, titles and close buttons; the
  thumbnails are DWM thumbnails (`DwmRegisterThumbnail`) that Windows draws
  live into it at rectangles the core lays out (`kaleo_core::preview`). It is
  a tool window with `WS_EX_NOACTIVATE`: never focused, never in Alt+Tab. It
  follows the dock's memory level. A layout shows in two steps so the
  thumbnails never sit on bare glass: the window shows (still empty), the
  core sends the layout, the UI paints and answers `preview_drawn`, and only
  then do the thumbnails go on (or after 200 ms at most). The window has to
  show first because a hidden web view does not paint. Hiding clears the
  card before the window goes, so the next show starts from empty glass.
  Windows blurs what is behind it, clipped to the card's rounded corners
  (`kaleo_core::win::backdrop`): a composition visual under the web view,
  painted with the host backdrop brush and clipped by a rounded rectangle,
  the same shape as the window region that clips the content. Windows 11's
  system backdrops switch off while a window is inactive, and this window
  is never active, so they don't fit. The older per-window blur
  (`SetWindowCompositionAttribute`) ignores the window region on Windows 11
  and filled the card's square corners; it is kept only where the host
  backdrop isn't offered (Windows 10), where it follows the region. It wears the shared glass (`src/styles/glass.css`), its
  shadow drawn by a layered window of its own (`SurfaceShadow`, as the
  menus and tooltip have), and with Windows' transparency effects off it
  is drawn solid with no blur (see "Transparency effects off"). With more windows than fit in the work area, tiles
  shrink to 120 DIP thumbnails and then the card scrolls by whole tiles;
  only tiles wholly in view get a thumbnail. The wheel scrolls it through a
  low-level mouse hook that exists only while the card is on screen: an
  inactive web view does not reliably get wheel turns, and the hook takes
  the turns over the card so the window behind doesn't scroll too. Every
  other mouse event passes straight on. The hook only records the turn: the
  card is laid out from a zero-delay timer, because Windows can call the
  hook from inside the dock's own window moves.
- **Tooltip and dragged app** (`src-tauri/src/flyout.rs`,
  `src/flyout/Flyout.tsx`): in the popups' window. As a tooltip it is
  blurred behind,
  clipped to its rounded label and has a shadow window under it. As an app
  dragged off the dock it has no blur and no clip: Windows blurs a window's
  whole box, which showed as a grey box round the faded tile, so the
  transparent pixels around the tile simply show what is behind. Hovering
  wakes only the dock's web view to Normal memory; the popups' window
  wakes after the dock's first hover frame
  (`memory::hover_drawn`), so the shared renderer is not busy with them
  while it draws that frame.
- **Island, toast** (steps 5): decided from the numbers below. Every web view
  in the same profile shares one browser and one GPU process; what each extra
  surface costs is a renderer process, unless renderers are shared.
- **Settings** (step 7): a web view created on open and destroyed on close, so
  it costs nothing while closed.

The dock window never takes clicks over another app: a WebView2 window
takes clicks on its transparent pixels too, so any margin around the glass
would swallow clicks meant for the app behind it (a maximised browser's
scrollbar arrow, for example). Hover magnification grows icons beyond the
glass, so the window always has 16 DIP (on the M dock, scaled with the
size) of room on its inner side, and the glass is anchored to the
screen-edge side (`grownPx` in the placement). The window is clipped (its
region) to the glass's band plus a box for each icon magnify has grown
past the glass, which the page reports every frame they move
(`src/dock/raised.ts`, `set_dock_raised`; a box is counted at the bigger of
its spring and its target, so it is ahead of the icon as it grows). So the
clear room above the icons neither shows nor takes the pointer, magnified
or not: a click there reaches the window behind at once, as on the
taskbar. During a drag (something lifted into the room) and while the
dock moves the whole window is unclipped; a drag's lift clips again 250 ms
after it lands. The same shape answers "is the pointer on the dock" for
the previews and the icon drag (`dock::takes_pointer`). Only the clip
changes: the window was once resized for hover instead, and Windows
showed one frame of the old picture in the new rectangle at every
crossing (the dock a room's height too high, icons
dimmed). CI watches frames across 40 crossings for that, and clicks just
above a magnified icon, which must reach the window behind (`design.ps1`).

Anything that measures the dock (auto-hide's "a window is in the way",
fullscreen detection, the Island's position, popups' anchors) uses the
glass (`Geometry.glass`, `placed.glass`), never the window: the window is
taller than the glass by the room, and the reservation is the glass and
its gap only.

## Reserved space

"Keep windows clear of the dock" (setting `dock.reserveSpace`, on by default):

- **On**: the dock sits 8 px from the screen edge and the band covers the
  dock and that gap. Maximised windows end exactly at the dock's top, so no
  status bar or download bar is ever covered.
- **Off**: the dock floats 20 px from the edge and nothing is reserved.
  Maximised windows run under it. The AppBar stays registered with an empty
  band, so we still hear when a full-screen app opens.

Reserved band in physical pixels. Height and gap are each rounded up at the
scale and then added, so the band's inner edge is exactly the glass's top at
every scale (a unit test checks this from 100% to 350% on every edge). The
UI lays the glass out from the core's physical pixel values for the same
reason. The Windows 11 taskbar reserves 48 at 100%.

WebView2 rounds the page up to whole CSS pixels: when the window's physical
size over the scale is not a whole number (86 px at 125% is 68.8 CSS px), the
page is 69 CSS px and its bottom 0.2 CSS px lie past the window's edge. A glass
anchored to the page's bottom would then sit up to 2 physical px low, and
the row between a maximised window and the glass would show the desktop. So
the core also sends the window's physical size, and the UI measures the far
sides (bottom and right) from the window, not the page (`overreach` in
`glassLayout.ts`). The CI safety suite reads the screen row at the band's
inner edge and checks that it is drawn glass, not the bare desktop.

| Dock size | Height (DIP) | 100% | 125% | 150% | 175% | Share of a 1080 p screen at 100% |
|---|---|---|---|---|---|---|
| S | 48 | 56 | 70 | 84 | 98 | 5.2% |
| M (default) | 62 | 70 | 88 | 105 | 123 | 6.5% |
| L | 76 | 84 | 105 | 126 | 147 | 7.8% |
| Setting off | | 0 | 0 | 0 | 0 | 0 |

Sizes S 48, M 62 and L 76 are final (owner, 2026-12-08). The CI safety suite
maximises a real window at 1920 x 1080 and checks that its bottom edge is the
dock's top for every size at 100, 125, 150 and 175%, with the scale and the
setting changed while the dock runs. With the setting off, it checks that the
dock floats 20 px up and that a click under it reaches the app.

### Never waiting on Explorer

Every AppBar message and every taskbar change waits for Explorer to answer,
and Explorer can be slow (a display scale change: 276 to 410 ms on the
owner's PC) or never answer (a limited-token dock on the CI runner). They
all go to one thread of their own (`shell_calls`), in order, and the UI
thread doesn't wait for any of them:

- At start and on a display change the dock is placed at once by the band
  it asks for, or by the band Explorer granted that same request before.
  When Explorer grants another, it posts `BandAnswered` and the dock is
  placed by it. Requests made while Explorer is busy go as one.
- Registering the AppBar, hiding the taskbar (at start, after Explorer
  restarts, after sleep) and putting it back when the watchdog is lost are
  sent the same way. When one has finished, `TaskbarSettled` is posted;
  the start-up mark `taskbar_hidden` is taken then.
- Every answer is logged with `explorer_ms`, how long Explorer took.

Two waits are left, both at the very end, where the taskbar must be back
before the process goes: sign-out or shutdown (`SessionEnding`) and the
app's own quit, up to 3 s each (`app::restore_at_the_end`). Neither waits
behind the queue: the calls still queued are dropped, calls sent after that
(giving the band back) each get a thread of their own, and the restore runs
at once on its own thread. If a taskbar change is still running on a hung
Explorer (it holds the taskbar service), a fresh guard restores from the
journal, as the panic hook does, and once that change has finished the
service restores again and stops hiding for good (`TaskbarService::end`),
so a hide that was already running can't land after the restore. The
watchdog puts the taskbar back if Explorer takes longer.

A show is only posted to Explorer (`ShowWindowAsync`), so every restore
waits, up to 2 s from its start, to see the primary taskbar visible, and
posts the show again every 100 ms it isn't (`TaskbarGuard::restore`,
`Shown`). "taskbar restored" is logged only once it is seen; otherwise a
warning names how often the show was asked again. On CI the app once ended
60 ms after asking, with the taskbar still hidden (safety job, run
51317728937). The CI safety suite suspends Explorer with a band
request stuck on it, presses Quit and checks the dock is gone within 5 s
and the taskbar is back once Explorer runs again.

If the Explorer thread's loop ever ended, the dock would treat it as a lost
watchdog and put the taskbar back; later calls are then made inline. A panic
on that thread ends the process (`panic = "abort"`) after the panic hook has
restored the taskbar, the same path as any panic, so it adds no new exit
and no row to the crash rules table.

### Turning the setting on or off

The glass moves 12 px (at 100%) between its two gaps, animated with a
transform only (240 ms, the `dockPlacementChange` token; instant with
reduced motion). The window can't animate, so:

1. The core reserves the new band and stretches the dock window over the old
   and new places, then tells the UI the glass moved `movePx` toward the edge.
2. The UI anchors the glass to the window's screen-edge side (which did not
   move), at its new place, and plays a transform from the old place to none.
3. At the end the UI anchors the glass to the side that will stay put when
   the window shrinks, waits for that frame, and calls `dockSettled`.
4. The core shrinks the window to the new place and shows the shadow again.

Because every resize happens on the side the glass is not anchored to, the
glass never jumps. If the UI never answers, the core finishes on its own
after 1.5 s. The shadow is hidden during the 240 ms move.

Dock settings edited in `settings.json` apply while the app runs (a thread
waits on a folder change notification; a file that doesn't parse is ignored
until it does). The taskbar mode applies at the next start.

## Dock shadow

The Clear glass's drop shadow (`0 12px 32px`, 12% `#16181B` light, 28% black
dark) is drawn by Rust into a premultiplied bitmap: an anti-aliased rounded
rectangle, Gaussian-blurred (three box passes) and cut out under the glass,
as CSS does. Compared with Chromium's own `box-shadow` at the same values the
alpha differs by at most 6 of 255 (mean 0.4).

The bitmap goes to the compositor with `UpdateLayeredWindow` and our copy is
freed at once, so at idle the shadow costs no CPU and almost no memory in our
process (the surface lives in DWM; see the measurements). It is redrawn only
when the glass size, the scale or light/dark changes (Scenes will add their
tint to the same key), and only moved otherwise. Hidden behind full-screen
apps, during the gap animation and in high contrast (where the web view drops
its shadows too).

It never takes a click: it is layered and `WS_EX_TRANSPARENT` (clicks go to
the window under it), never activated, and answers every hit test with
`HTTRANSPARENT`. The safety tests hit-test every 8 px of it with an app
underneath and click through it just above the dock.

Its cost is measured in CI with and without it; see "Measurements".

## Measurements

Measured by CI on every push (`scripts/ci/measure.ps1`, job "Performance"), on
a GitHub Windows Server VM: 2 vCPUs (AMD EPYC 7763), no GPU, 1024x768 at 100%.
Start-up and CPU will likely be better on a typical Windows 11 PC. With a real
GPU, WebView2's GPU process may hold more memory than it does here: worth a
look in Task Manager (Details, sum the kaleo-dock, kaleo-watchdog and
msedgewebview2 rows) on a real PC.
Each run starts the dock, waits 15 s, then samples 30 s; by then the dock has
been idle for over 10 s and WebView2 is at its Low memory target, as it would
be for a user doing something else. Numbers below are from run 48144520402
(commit d0ab10a); start-up varies by about 0.3 s between runs on these VMs.
Every step on the way to the first frame logs `startup mark step=..
at_ms=..` (`kaleo_core::win::startup::mark`): the instance check, Tauri's
setup, the dock window, the page starting and loaded, the watchdog launched,
running and ready, the apps listed and named, the window shown and the UI
painted. The job prints them side by side for every run, and for any start
over 1 s names the step where it fell behind ("Starts over 1 s" in the job
summary).

How to read the memory columns. Every one is summed over the whole process
tree: the app, the watchdog and every WebView2 process (browser, renderer,
GPU, utility, crash handler).
- **Private bytes** (commit, Task Manager's Commit size): memory the
  processes have reserved for themselves, in RAM or paged out. Reported, with
  no absolute cap (WebView2 commits far more than it uses), but a leak
  signal: at idle it may grow by at most 10 MB between the 5 and 60 minute
  readings of the memory soak (decisions.md, memory budget).
- **Private working set**: what Task Manager's Memory column shows, the
  part of the private bytes in RAM right now. Held to the 150 MB budget.
- **Working set, shared pages split**: pages in RAM, each shared page
  divided between the processes that share it. Reported, not held to the
  budget: it counts pages the dock's processes share with each other and
  with every other WebView2 app (its runtime's code), which Windows drops
  first when memory runs short.
- **Working set, summed**: each process's working set added up, so a page
  shared by five processes counts five times. Reported, not held to the
  budget.

The hour-long memory runs (`memory-soak` in CI) read all four every 2
minutes, idle and in use, and also with the dock in use (the pointer on it,
the Control Center open) at minute 0, 10 and 60. They fail on any reading of
the private working set (Task Manager's Memory) at or over 150 MB, if idle
private bytes grow by more than 10 MB from minute 6 to minute 60, or if
memory still rises over the last 40 minutes by more than 0.1 MB a minute
(decisions.md, memory budget). Read more often, the dock is still used the
same 108 times in the hour.

### Start-up and idle cost of what ships

| Run | Start to dock on screen | Idle CPU (all processes) | Private bytes (commit) | Working set | Private working set (Task Manager's Memory) |
|---|---|---|---|---|---|
| Installed, first start (profile warmed by the installer) | 970 ms | 0.10% | 99.5 MB | 51.1 MB | 8.2 MB |
| Installed, second start | 946 ms | 0.10% | 94.4 MB | 49.5 MB | 7.6 MB |
| Installed, third start | 925 ms | 0.08% | 98.5 MB | 49.4 MB | 7.5 MB |
| Installed, cold WebView2 profile (no warm-up) | 1 641 ms | 0.16% | 92.7 MB | 48.8 MB | 6.8 MB |
| Bench: dock, shipped settings | 856 ms | 0.16% | 95.3 MB | 50.7 MB | 7.9 MB |

### RAM by process (installed build, third start, idle)

| Process | Private bytes | Working set | Private working set | CPU over 30 s |
|---|---|---|---|---|
| kaleo-dock | 5.9 MB | 23.9 MB | 4.1 MB | 0 ms |
| webview2 browser | 33.1 MB | 1.4 MB | 0.6 MB | 47 ms |
| webview2 crashpad-handler | 3.4 MB | 17.9 MB | 2.0 MB | 0 ms |
| webview2 utility:mojom | 10.7 MB | 0.0 MB | 0.0 MB | 0 ms |
| webview2 gpu-process | 12.2 MB | 0.0 MB | 0.0 MB | 0 ms |
| webview2 utility:mojom | 7.4 MB | 0.0 MB | 0.0 MB | 0 ms |
| webview2 renderer | 24.7 MB | 0.0 MB | 0.0 MB | 0 ms |
| kaleo-watchdog | 1.1 MB | 6.2 MB | 0.8 MB | 0 ms |
| **Total (8 processes)** | **98.5 MB** | 49.4 MB | 7.5 MB | 0.08% of 2 CPUs |

### Window architecture options (bench build)

| Scenario | Processes | Private bytes | Private working set | Idle CPU |
|---|---|---|---|---|
| dock, shipped settings | 8 | 95.3 MB | 7.9 MB | 0.16% |
| dock without the shadow window | 8 | 92.7 MB | 6.7 MB | 0.10% |
| dock, memory kept Normal (no idle trim) | 8 | 95.5 MB | 59.6 MB | 0.18% |
| dock + 1 web view, own renderers, Normal | 9 | 121.4 MB | 75.6 MB | 0.05% |
| dock + 3 web views, own renderers, Normal | 11 | 173.1 MB | 107.4 MB | 0.16% |
| dock + 1 web view, shared renderer, Normal | 8 | 97.0 MB | 61.1 MB | 0.10% |
| dock + 3 web views, shared renderer, Normal | 8 | 107.4 MB | 71.0 MB | 0.05% |
| dock + 1 web view, shipped settings | 8 | 97.6 MB | 7.0 MB | 0.16% |
| dock + 3 web views, shipped settings | 9 | 127.6 MB | 8.7 MB | 0.21% |
| dock + native layered window, Normal | 8 | 93.3 MB | 57.2 MB | 0.05% |

### Dock shadow cost

| | With shadow | Without | Difference |
|---|---|---|---|
| Private bytes, our processes | 95.3 MB | 92.7 MB | +2.6 MB |
| Private working set, our processes | 7.9 MB | 6.7 MB | +1.2 MB |
| DWM private working set | 30.7 MB | 30.2 MB | +0.5 MB |
| Idle CPU, all processes | 0.16% | 0.10% | noise |
| Bitmap handed to DWM | 504 KB | | |
| Render, once per size, scale or theme | 14 to 50 ms | | |

### First hover: pointer enter to the first frame that shows it

| Case | Median | Max | Hovers that reached a frame | Found the dock at Low |
|---|---|---|---|---|
| After 15 s idle, shipped (Low when idle) | 12.5 ms | 18.0 ms | 6 of 6 | 6 |
| After 15 s idle, memory kept Normal | 14.1 ms | 15.9 ms | 6 of 6 | 0 |
| After 15 s idle, memory kept Normal, no shadow window | 13.5 ms | 14.9 ms | 6 of 6 | 0 |
| Warm: 1 s after the pointer left | 4.8 ms | 6.2 ms | 6 of 6 | 0 |

Against the budgets:
- **Idle CPU, under 1%:** 0.08 to 0.16% for all 8 processes together.
- **RAM, under 150 MB in total:** about 8 MB in Task Manager's terms
  (private working set), WebView2 included; 94 to 99 MB of private bytes.
- **Start-up, under 1 s:** 0.6 to 0.97 s from process start to the dock on
  screen, the first start after installing included. The installer creates
  the WebView2 profile in a hidden window (`kaleo-dock --warm-up`, 3.5 s, part
  of the 5.8 s silent install); without that, the first start took 5.5 s on a
  fresh VM and 1.6 s with WebView2 already used once. On the slower runners of
  2026-12-24 the first start without it took 7.6 to 13.6 s, nearly all of it in
  the first web view (WebView2 starting its browser process for the first
  time: 6.3 of 7.1 s); with it, 6.7 s in the installer and 1.1 s to the dock.
  An installer run as administrator has it done as the user
  (`KALEO_WARM_UP_AS_USER` in `src-tauri/nsis/hooks.nsh`).
- **First hover, under 100 ms:** 12.5 ms median, 18 ms worst, after 15 s idle
  at the Low memory target; 4.8 ms median when warm. Every hover reached a
  frame.

### The card of a slow start

A start by the user's own hand that takes more than 2 s says so (owner,
2026-12-24): a small card where the dock will be, "Starting Kaleo Dock. The
first start takes a few seconds."; on later starts only the first sentence.

- `crates/core/src/starting.rs` holds the rules, the layout and the pixels;
  `win/starting.rs` the window: layered, no web view, on a thread of its own.
  It takes no click and no keyboard, and stays away from a full-screen app.
- The 2 s count from the click, that is from the process's start. By hand
  means the Start menu, a double click or the installer's last page. Not by
  hand: Windows' start at sign-in (`--at-sign-in` in the `Run` entry), the
  copy the license starts (`--after`) and the one an update starts
  (`--after-update`). A second click while any of them starts makes it due 2 s
  after that click.
- It goes (`starting::over`) once the dock's first frame is on screen, just
  before the taskbar is hidden; when the license window comes instead; before
  the message that the dock couldn't start; on every way out; and with the
  process, however that ends. It never touches the taskbar.
- Its words are Funnel Sans, drawn by GDI from a small static cut of the font
  (`crates/core/src/starting/funnel-sans.ttf`, weight 500, basic Latin, 12 KB,
  licence beside it), else Segoe UI. Made from the web font with fontTools:
  the pages' own copy lives inside the web views, which is what this can't
  wait for.
- `scripts/ci/starting.ps1` checks it with the measurement build's
  `start-slow`.

### WebView2 preload

The dock's first web view stalled the UI thread for 709 to 2,512 ms on CI
runners (`surfaces::build`, inside wry's `new_in_hwnd`). The stack of one,
1,812 ms in, was loading WebView2's client DLL (`EmbeddedBrowserWebView`)
inside `CreateCoreWebView2EnvironmentWithOptions`. Since the preload
(`src-tauri/src/preload.rs`), a thread of its own makes the same
environment just after the instance check, with the folder and options
wry uses (copied from wry 0.58.2's `create_environment`), so that loading
is done by the time the dock asks. Making the environment does not start
the browser process; the first web view does. The early environment is
let go once the first web view is built.

WebView2 refuses a second set of options for one folder while a browser
process runs for it. With the bench's `preload-differs` (one more browser
argument in the early environment) it did not refuse: no browser process
was running yet. Should the dock's first web view be refused all the
same, its second try lets the early environment go, waits up to 5 s for
any browser process of its to end, and builds again, with a warning in
the log. A Checks test (`src-tauri/tests/wry_version.rs`) fails when wry
in Cargo.lock is no longer 0.58.2, to compare the two again.

The dock's web view is built only once the preload is done, made or not,
and at most 5 s after setup asks (`preload::after_ready`); the event loop
runs meanwhile. Built while the preload was still inside WebView2, the UI
thread waited on a lock in `CreateSharedWebViewEnvironmentInternal` for
1,282 ms (the DND quit job of run 51361446310). The log says how long the
dock waited, and warns if it was built before the preload was done.

Before and after, on CI: measured on the preload's own run (to be filled in
from that run before it lands).

### Memory on a PC in use (step 3)

The tables above are at idle, after the dock's web views dropped to the Low
memory target. On the owner's Windows 11 PC the same build showed about
130 MB in Task Manager: on a PC in use Windows hands the trimmed pages back
as soon as anything touches them, and a real GPU gives WebView2's GPU
process far more than this VM's software renderer does. So, from step 3:

- **The budget check is the owner's PC**, with `scripts/memory.ps1` (it
  ships beside the installer). It restarts the dock, reads Task Manager's
  memory at 45 s and 10 min by process, and prints one line starting
  `KALEO-MEMORY v1` to paste into the PR. CI runs it too, shortened, in
  Windows PowerShell 5.1.
- **Which step costs what** (KD-406): `memory.ps1 -Steps` says what to
  click, reads every process after it and again once the dock was left
  alone, and after the pointer was on the dock once, twice over, and
  prints one line starting `KALEO-MEMORY-STEPS v1`.
  `scripts/ci/memory-steps.ps1` does the same steps by itself in the
  Performance job, three rounds and once by key alone.
- **CI catches growth at Normal.** The perf job also measures with the trim
  off ("Kept at Normal") and fails above `scripts/ci/memory-baseline.json`:
  the memory at 45 s and the commit after use (the middle reading from 75 to
  105 s, where nothing moves), 5 MB allowed on each. They track what pages,
  renderers and surfaces cost, which the trimmed reading hides. The memory
  at 120 s is written down, not judged: Windows takes pages back from about
  105 s to 160 s, so it swings by 14 MB (KD-323).

What step 3 cut, at Normal on CI:

- **The popups share one web view** (menus, previews, tooltip, the dragged
  app). Each web view at Normal costs about 10 to 14 MB here even with the
  shared renderer ("dock + 1 web view" against "dock + 3 web views", shared
  renderer, Normal, above), more with a real GPU. Two fewer.
- **WebView2 options**, each measured alone against "dock, memory kept
  Normal" (84.7 MB, 9 processes; run of commit e2cca38):

| Option | Memory | Processes | Ships |
|---|---|---|---|
| Network service in the browser process (`NetworkServiceInProcess2`) | 81.2 MB (-3.5) | 8 | Yes |
| V8 lite mode (`--js-flags=--lite-mode`) | 82.9 MB (-1.8) | 9 | No: slows the script that draws the hover |
| GPU in the browser process (`--in-process-gpu`) | 84.3 MB (-0.4) | 8 | No: moves the memory, and a GPU crash would take every web view with it |
| No background networking | 84.6 MB | 9 | No: no change |
| No component updates | 85.3 MB | 9 | No: no change |
| No crash reporter | 87.7 MB | 9 | No: no change (the handler stays) |
| No spare renderer, no back-forward cache | 85.7 MB | 9 | No: no change |
| All of the above | 75.4 MB | 7 | |

The bench build keeps the switches (`off=`, `on=`, `switch=` in
`KALEO_BENCH`) to measure the next one.

With both in: "dock, memory kept Normal" 76.4 to 76.8 MB in 8 processes
(from 84.7 MB in 9, and 105 to 109 MB in 10 at the end of step 2). The gated
reading, kept at Normal and used, came out at 67, 71.5 and 73.4 MB over
three runs (commits 6df75f3 and eee3fdf), so the baseline is the middle one,
71.5 MB, with 8 MB of room for run to run noise.

**What grew since.** One page process for every window (step 6) took this
reading to 59 to 64 MB on 21 December 2026, with the baseline left at 71.5,
so the growth after it stayed out of sight until it passed the limit: 80.3 MB
at d67e98a, in MB by process:

| | 21 Dec, d7be937 | 23 Dec, d67e98a |
|---|---|---|
| Pages (renderer) | 20.6 | 30.2 |
| WebView2 browser | 24.0 | 27.6 |
| Kaleo Dock | 6.5 | 11.1 |
| GPU | 6.2 | 6.6 |
| Watchdog, storage, crash handler | 4.6 | 4.8 |

- **The start-up script was held at two bytes a character.** The browser
  keeps a page's script as text while the page is open, at one byte a
  character if all of it is Latin-1. Twelve curly quotes and dashes doubled
  it, in every window. The build now writes them as escapes
  (`scripts/one-byte.ts`; `src/built.test.ts` fails on one that isn't).
  With the dock, the popups and the Island open in Chrome on Linux, the page
  process went from 34.4 to 32.4 MB (five starts each).
- **Our own process built what only the bindings need.** At every start it
  collected the types of all commands (844 KB), which it now leaves to the
  bindings test: the app takes its commands and its events alone (295 KB).
- **Tauri kept every permission's description** (545 KB, for as long as the
  app runs), through its default feature `dynamic-acl`, which is off now.
  Both are heap bytes counted on Linux, and both had grown with the commands,
  77 to 305. What each window may call is checked as before.
- **What the rest is made of:** the bench part `memory-parts` logs our own
  process's private pages by stacks, modules and other blocks, and each
  heap's size, at 130 s, after the reading. Performance prints it as
  `KALEO_MEMORY_PARTS`, and once more with 21 widgets and the Control Center
  open (`memory-parts=58`).
- **Tried and left out**, in Chrome too: a script per window (1.0 MB, and
  nothing on top of the above), icons built only when drawn, and leaving out
  the design tokens the app doesn't use (no change for either).

What the numbers decided:
- **Low 10 s after the last use of any of Kaleo's windows** (KD-406,
  `src-tauri/src/memory.rs`). Low trims once, and until then only the
  pointer leaving the dock set it: what a Scene's key, Settings or a widget
  brought back stayed until the pointer next came to the dock. Now a window
  shown or hidden, a key, press, wheel or pointer move in a page and a
  switched Scene each start the wait again, and put web views at Low back
  at Normal, so the next Low is a change and not the level they have. While
  the pointer is on the dock, a menu, panel, search or previews are open or
  a drag is on, nothing goes Low. One timer runs from the last use, and none
  once all is Low. What it gives back is still to be measured on Windows
  (`scripts/ci/memory-steps.ps1`, by key alone).
- **Low memory target when idle, Normal on hover.** Keeping WebView2 at
  Normal costs about 50 MB of private working set for nothing while the dock
  waits. Low gives it back, and the first hover after idle is as quick as on a
  dock that was never trimmed (12.5 against 14.1 ms median in this run; the
  two trade places between runs), far inside the 100 ms budget. The switch
  back to Normal itself takes under 0.1 ms on the UI thread.
- **One renderer for every web view** (`--renderer-process-limit=1` and
  `--process-per-site`). At Normal, one extra web view costs about 19 MB of
  private working set in its own renderer and about 5 MB in the shared one,
  so the Island and toast will share it. At idle (Low) the difference all
  but disappears. The limit alone did not put the dock's page and the
  popups' page together: WebView2's own process list showed a renderer each
  (step 6). `--process-per-site` does, measured below.
- **Native shadow.** No measurable CPU at idle. The compositor holds the
  504 KB bitmap (+0.5 MB in DWM), and our process keeps 0.2 to 1.6 MB more
  between runs, most likely the render's scratch memory that the heap holds
  on to. Its one-off render runs just after the dock appears, so it doesn't
  delay start-up.

### The whole process tree over an hour (step 6)

CI, the installed build at 4624d51 (before `--process-per-site`), private
bytes and the two working sets, in MB, summed over every process:

| Run | Minute | Private bytes | Private working set | Working set, shared split | Working set, summed |
|---|---|---|---|---|---|
| Idle | 0 | 131.0 | 71.9 | 185.2 | 313.8 |
| Idle | 10 | 129.7 | 32.0 | 63.0 | 109.7 |
| Idle | 60 | 128.2 | 29.7 | 60.9 | 102.9 |
| In use | 0 | 135.4 | 77.5 | 199.6 | 350.6 |
| In use | 10 | 155.9 | 40.9 | 86.0 | 137.5 |
| In use | 60 | 164.2 | 41.4 | 84.9 | 134.7 |

Both level off. In use, the two renderers grew from 30 and 23 MB of private
bytes to 45 and 41 MB and held there; the browser process (38 MB), the GPU
process (12.5), the dock (14) and the storage utility (7.4) stayed flat.
The renderers held one page each: the dock's and the popups'.

Each option on its own, the bench build in use for 20 minutes (private
bytes of the whole tree at minute 20, in use):

| Option | Processes | Private bytes | Renderers |
|---|---|---|---|
| Shipped at 4624d51 (`--renderer-process-limit=1`), two runs | 8 | 163.7, 159.1 | 45.4 + 40.2, 41.8 + 38.0 |
| No spare renderer (`SpareRendererForSitePerProcess` off) | 8 | 157.0 | 41.3 + 37.6 |
| Smaller V8 young space (`--max-semi-space-size=1`) | 8 | 162.0 | 45.6 + 38.5 |
| One renderer per site (`--process-per-site`) | 7 | 129.9 | 52.2 |
| `--process-per-site` and the smaller young space | 7 | 125.8 | 48.2 |

`--process-per-site` ships: one renderer holds both pages, which saves about
34 MB in use. The other two land within 5 MB of the shipped build, the
spread between two runs of the same build here (163.7 and 159.1 MB), so they
stay out.

With it shipped (a7ee518), the same hour-long runs, 7 processes:

| Run | Minute | Private bytes | Private working set | Working set, shared split | Working set, summed |
|---|---|---|---|---|---|
| Idle | 0 | 112.0 | 67.0 | 177.9 | 300.5 |
| Idle | 10 | 108.2 | 30.2 | 60.3 | 95.6 |
| Idle | 60 | 107.6 | 26.8 | 56.6 | 93.0 |
| In use | 0 | 115.1 | 71.1 | 191.4 | 323.5 |
| In use | 10 | 123.6 | 36.2 | 81.3 | 117.9 |
| In use | 60 | 129.5 | 37.0 | 80.7 | 116.5 |

Idle levels off. In use, the one renderer grew from 33 to 44 MB of private
bytes in the first 5 minutes and then by about 1.5 MB every 20 minutes
(48.6 to 50.4 MB over the last 20), under the soak's 0.1 MB a minute gate.

Three hours in use (85a11f0, 343 rounds) checked that it levels off. The
renderer reached 50.5 MB of private bytes at minute 60 and stayed between
51.9 and 53.4 MB over the last hour. The whole tree read 124.3 MB at minute
10 and 133.9 MB at minute 180 (in a round); over the last hour, at rest, it
moved between 129.7 and 131.7 MB (+0.026 MB a minute). The browser process
still adds about 0.4 MB an hour.

One renderer costs neither start nor hover. On the same runner, in the same
run, the two settings alternated (the bench's `limit-only` switch gives the
renderer limit alone):

| Measure | One renderer | Renderer limit alone |
|---|---|---|
| Dock drawn on screen, median of 8 starts | 399 ms (395 to 417) | 411 ms (399 to 488) |
| Page loaded to the second frame, median of 8 | 78 ms | 81 ms |
| Warm hover, 36 in 3 rounds, two runs | 4.85 and 13.0 ms | 4.95 and 13.25 ms |
| Warm hover without tooltips, 36, two runs | 4.8 and 13.05 ms | 4.8 and 13.05 ms |
| Hover after 15 s idle, 12, two runs | 9.1 and 10.1 ms | 9.7 and 10.1 ms |

Single samples had put one renderer behind (one start 55 ms later, one pass
of 12 warm hovers 1.6 ms slower); alternating rounds show both were the
runner's spread. The second run's runner drew every hover a frame later.

The working set with shared pages split is over 150 MB for the first
minute after start (178 to 191 MB). The shared pages are WebView2's: its
runtime's code and the memory its processes share. Once the dock has gone
to the Low memory target they leave the working set, and it is 45 to 81 MB
from minute 10.

### The page process recycle (step 6)

The 5.5-hour runs (CI run 50905305708, 330 minutes each) found where the
tree still grows: only in the one WebView2 renderer process every page
shares (the dock, previews, menus, panels). Left alone its committed memory
went from 29.7 to 33.1 MB over 315 minutes (about 0.65 MB an hour); in use
from 31 to 55 MB (15 MB in the first hour, then about 0.9 MB an hour).
Every other process stayed flat. The bench's probes found the pages' DOM,
listeners and JavaScript heap flat or bounded, and the Low memory target
trims the renderer's working set but not its committed memory. The growth
is inside WebView2, so the dock recycles the process (`recycle.rs`, the
rules in `kaleo_core::recycle`).

What one opening costs (KD-321; the 40-minute probes of CI runs 51727127596
and 51752052594, one action back to back, committed memory of the whole tree
from minute 10 on):

| Action | Openings a minute | MB a minute | A single opening |
|---|---|---|---|
| The dock's menu | 24 | 0.138, 0.086 | 5.8, 3.6 KB |
| Control Center | 16 | 0.144, 0.132 | 9.0, 8.4 KB |
| Previews | 20 | 0.083, 0.062 | 4.1, 3.1 KB |

It is a climb, in the page process, and it doesn't come back when the menu
closes. The pages hold nothing more: elements and callbacks are the same at
minute 0 and 40, listeners from minute 15, the JavaScript heap moves between
6 and 8 MB, and Task Manager's Memory stays flat (32 to 34 MB with the
menu). Beside it the graphics process takes 1.0 MB more once, at a different
minute in each run, and then stays. 100 menus a day are about half a
megabyte, which the recycle below gives back. Over its limit a probe makes
its job red: 0.2 MB a minute for these three, 2.0 for the UI Automation ones,
0.1 for the rest.

The two storms (50 no-op events or commands a second to the dock's page) are
judged by what the page keeps. Each event leaves garbage behind, which
climbs until WebView2 clears it: the page's committed memory runs between 49
and 64 MB, at the same moments in every run (nine readings each in six runs,
23 to 25 December 2026, within 2 to 5 MB of each other minute for minute).
So they are read every minute for 90 minutes, and the lowest reading of
every ten is the floor: in a plain Chromium under the same storm a thorough
clearing came about every 8 minutes, a lighter one between two of them. The
floors' slope, with twice its standard error either way, must lie under 0.1
MB a minute. A slope that can't be told from the limit is NOT JUDGED and
red, and so is a storm that didn't reach the page: the page counts what it
took (`src/bench/storm.ts`).

When it runs. All of these at once, and nothing polls:

- nobody can see the dock, one of two ways:
  - the screen is dark: the session is locked (`WM_WTSSESSION_CHANGE`,
    after `WTSRegisterSessionNotification` on the dock window) or the
    display is off (`GUID_CONSOLE_DISPLAY_STATE` by
    `RegisterPowerSettingNotification`; dimmed counts as on), and it has
    stayed so for 5 s (the user may unlock right away; coming back within
    5 s cancels it);
  - or, for PCs that never lock or turn the screen off, the dock is
    covered: a full-screen app is in front of it on its monitor
    (`ABN_FULLSCREENAPP`, which already sends the dock behind it) or the
    app hid the dock window (auto-hide, a later step, feeds this input),
    without a break for 30 minutes, and Windows has heard no input at all
    for 30 minutes (`GetLastInputInfo`: keyboard, mouse, touch or pen, in
    any app, the dock and its popups included; a gamepad doesn't count,
    which is harmless, as the dock stays behind the game). Half an hour
    of nobody touching the PC while something full-screen plays: a pause
    to read or think never counts, and at about 20 MB a day nothing is
    lost by waiting.
    The input time is read only when a look wakes: one timer when the dock
    is covered, due 30 minutes later, and if input came meanwhile, one
    more when 30 minutes without input would end, never sooner than a
    minute after the last;
- nothing is open on the dock: no menu, panel or previews, no drag, and the
  dock doesn't have the keyboard;
- the renderer's committed memory (its process found with WebView2's
  `GetProcessInfos`, kind renderer) is at least 20 MB over where it settled.
  It settled at its reading 10 minutes after start, or after the last
  recycle (one reading each time, not a timer that repeats). It is read
  again only when the dock is out of sight and due, and then every 30
  minutes while it stays out of sight (a long night locked, a kiosk page
  that stays full screen).

How. Every web view goes to `about:blank`, and each says when it has got
there (WebView2's NavigationCompleted with the blank address). Only once
every page has, within 2 s, does the app end the old renderer; if one
hasn't, nothing is ended, the pages load again and the recycle is skipped
(`a page did not leave its process in time`). Ending the process as soon as
the pages were asked to leave ended them mid-way: from f9eacdf to b914bfd
every recycle job run reported each page's process ending "beside a
recycle". The app ends the old
renderer (`TerminateProcess` on its own child, exit code 1, which WebView2
reports as ended, not crashed); a kernel wait on its process handle says
when (5 s at most). Leaving alone never ended it: a blank page stays in the
process it left, and with one shared renderer (`--renderer-process-limit=1`,
`--process-per-site`) there is no other process to move to. The first
Windows run of the recycle job showed that (22 Dec 2026: 5 of 5 skipped,
the old process stayed). Then every page loads its own page again, in a new
renderer, and asks the core for its state as it does on any load (apps and
icons, placement, tray, Control Center, solid look, panel, menu, previews,
tooltip). Windows keep their visibility; nothing touches the taskbar or its
watchdog. The log says `memory: recycled page process before=X MB after=Y MB
ms=Z` with the old and new process ids, or `memory: recycle skipped
(reason)`.

Why it's invisible. It only starts behind the lock screen, a dark display,
a full-screen app or a dock the app hid, with nothing open on the dock.
The end, the reload and the reloaded dock page's first frame all happen
while the dock is still out of sight: the recycle waits (10 s at most) for
the page to report it drew and logs `memory: the reloaded dock page drew
drawn_ms=N drawn_unseen=true`. The recycle job fails if any run says
`drawn_unseen=false`, and its `real-lock` run locks and unlocks the
session for real and checks every grab from the first one of the desktop.
GitHub's hosted runners refuse the unlock (`tscon`, Windows error 7045:
the session access is denied), so there that run first asks `tscon` and,
on 7045 only, locks nothing and reports "NOT JUDGED", never a pass; the
real lock is on the owner's PC test list. Any other `tscon` error, and
anything after an unlock that worked, still fails.

A page that hasn't reached `about:blank` within 2 s: the recycle ends
nothing, logs the page and how long it waited (`memory: a page did not
leave its process`), loads the blank pages again and stops the late one's
navigation, so a page still showing is never loaded again (if it went
blank all the same, it loads again then). Nothing ended means nothing to
count as a crash. The recycle is tried again 30 minutes later while the
dock stays out of sight, as after any skip. The wait runs on the async
runtime, driven by the web views' NavigationCompleted events and a timer;
the UI thread never waits on it.
WebView2's own `TrySuspend` with the Low target is measured beside the
recycle (`suspend-compare.ps1`). If
the dock comes back in sight while the pages are blank, the recycle still
finishes: the old process normally exits soon after the pages leave (the
recycled line's `ms` says how soon), and the wait for it is cut to 1 s
from that moment (then the
pages load anyway and the recycle is logged as skipped). Meanwhile the
dock shows only what its page draws: the blank page draws nothing, and the
dock's shadow, a window of its own that would otherwise show without its
glass, stays hidden from the moment the dock page leaves until the
reloaded page reports a frame drawn (the same report the first start
waits for, `dock_ready`). Whoever hides the dock window (auto-hide) must
show it again the same way. If anything fails (no process list, a process
that can't be watched or doesn't exit, a page that won't leave), every
page that left loads again and the recycle is logged as skipped. A page
that won't leave keeps its process: the app ends it only once every page
has left.

When the page process ends on its own (`page_crash.rs`, the rule in
`kaleo_core::page_crash`). Every web view listens for WebView2's
`ProcessFailed`. If the page process ends (a crash, or something else ending
it), each page loads again in a new one. More than 3 crashes in 10 minutes,
or WebView2's browser process ending (every web view goes with it), and the
app quits through its usual exit, which puts the Windows taskbar back: a
dock that can't stay drawn must never leave the user without a taskbar.

Crash rules. WebView2's report doesn't say which process ended, so the app holds a
handle on every page process (taken when WebView2 says its processes
changed) and, on each report, looks which of them exited since the last
report and with what exit code. The crash lines name each one as pid:code.
Every report is judged by the table below, and nothing else: no time
window, no guess. Each row is one case of
`page_crash::tests::every_row_of_the_rules_table` (rows 14 and 15:
`rows_fourteen_and_fifteen_quit_within_the_window`); a change to the rules
changes this table and that test together.

"Told already": this web view was told of the last ending judged. "Same
process": it was running when the last counted crash was counted. "The
recycle's": a process the recycle ended and hasn't seen exit. The last
column is for a page that isn't the recycle's blank; the recycle's blank is
always left to the recycle, which loads it again, unless the app quits.

| # | Report: what exited since the last report | Recycle under way | Same or new process | Counted | Page does |
|---|---|---|---|---|---|
| 1 | The recycle's processes, with its exit code (1) | Yes | The recycle's | No | Loads again |
| 2 | The recycle's processes, a clean exit (0) | Yes | The recycle's | No | Loads again |
| 3 | The recycle's process, with any other code | Yes | The recycle's | Yes | Loads again |
| 4 | The recycle's process and another | Yes | New | Yes | Loads again |
| 5 | A process that isn't the recycle's, with any code but 0 | Yes | New | Yes | Loads again |
| 6 | A process started after the last counted crash | No | New | Yes | Loads again |
| 7 | Only processes running at the last counted crash, to a web view not told of it | No | Same | No | Loads again |
| 8 | Nothing, to a web view not told of the last ending | Either | Same | No | As decided then |
| 9 | Nothing, to a web view told already | No | New | Yes | Loads again |
| 10 | Nothing, to a web view told already | Yes | Same | No | As decided then |
| 11 | Nothing, and nothing decided yet | No | New | Yes | Loads again |
| 12 | Nothing, and nothing decided yet | Yes | The recycle's | No | Loads again |
| 13 | Any process, to a web view told already | No | New | Yes | Loads again |
| 14 | A counted crash, more than 3 within 10 minutes | Either | Either | Yes | Quits (the taskbar comes back) |
| 15 | A counted crash, older ones past 10 minutes | Either | Either | Yes | Loads again |
| 16 | A process that isn't the recycle's, a clean exit (0) | Yes | The recycle's | No | Loads again |
| 17 | Any process, a clean exit (0) | No | New | Yes | Loads again |

Rows 9 and 13 are the told-before rule: each web view is told of one
ending once, so a second report to it is a new ending even before Windows
marks its process ended (CI on e38f461: the third crash passed uncounted
without it). Row 10 holds it off while a recycle is under way, whose
ending can be told early. Row 12 is the same for the first ending the app
ever sees. Row 16: while the recycle runs, Chromium can start and close a
page process of its own, which exits cleanly; a crash never does (CI on
5b3b640 and 503050a: without it every recycle counted as a crash, and a
real crash soon after quit the app at once). Counting may pass a crash over; loading the page again never
does (`page_crash::act`).

CI (taskbar safety): one page process crashes, 30 s later every process
from the start ends (the dock's original among them): the dock page comes
back, the taskbar stays hidden, the late end isn't counted, and two more
whole crashes don't quit. Ten recycles in a row
must never quit the app (the recycle job runs ten and fails on any crash
line or a shown taskbar), and a crash of the new page process seconds after
a recycle must count (the job's last step kills it). Helper processes (GPU,
utility) only log: WebView2 starts them again itself.

CI (`recycle` job, `scripts/ci/recycle.ps1`, run twice): the bench
build's `recycle-now` stands in for the lock (a named event, threshold
ignored) and for the unlock (a second one). Five recycles in a row on one
start; each must end in a new renderer (the old one gone), with the dock
drawn (at least half of its picture from before, first-start's measure) in
every grab of the bottom of the screen for 3 s from the unlock, and the
saved settings and app order unchanged. The `hidden` run does the same for
the covered rule: a real window of another process covers the bottom half
of the screen (the run fails if the dock still shows), the bench's
hidden-and-idle cue says the app hid the dock and nobody touched the PC
for the 30 minutes, the recycled line must say the dock was covered, and
every grab from the moment the cover is gone must show the dock.

The long recycle runs (`memory-soak` with the bench's
`recycle-at-threshold=MB`, 330 minutes left alone at 1 MB and in use at
5 MB, with the one page process the app ships with: `renderer-limit`) prove
what recycling does to memory: the bench recycles whenever the
page process has grown that much past where it settled, seen or not. The
shipped 20 MB would be met never left alone and once at most in use in
5.5 hours (the page process grew 3.4 MB and 24 MB). They fail unless there
is at least one recycle and none skipped once begun, every reading of the
tree stays under 150 MB, the page process settles again after each
recycle within 3 MB of where it first settled (the same age, 10 minutes;
3 MB is well under the 20 MB threshold and above one reading's wobble),
and over the last third the tree less its page process passes the long
runs' 7-day rule while the page process never reads above its first
settled value plus the threshold plus 5 MB. The plain long runs and their
judge are as they were.

## Tone (Auto)

The dock's ink follows the wallpaper behind it (`docs/decisions.md`: Auto
follows the Scene and the wallpaper tone). `kaleo_core::tone` is pure and
unit-tested; `kaleo_core::win::wallpaper` and the app's `tone` module feed it.

1. `IDesktopWallpaper` gives the picture set for the dock's monitor, its fit
   (Center, Tile, Stretch, Fit, Fill, Span) and the background colour.
2. WIC reads the picture through a scaler, at most 256 px on its longer side;
   the full-size picture is never held. It is read again only when the file,
   its modified time, the fit or the colour changes.
3. `tone::coverage` works out which part of the picture lies under the
   dock's glass for that fit, and how much of the glass is over the plain
   background colour instead (Center, Fit, Tile). Those pixels are averaged
   in linear light.
4. `tone::pick` lays each tone's Clear glass fill over that colour, as the
   web view blends it, and measures the contrast of each tone's ink there.
   The tone whose ink wins by 1.25 times or more is used. A mid-tone picture,
   where neither ink clearly wins, and a wallpaper that can't be read, follow
   Windows' app theme.
5. The tone goes to every web view as its `prefers-color-scheme`
   (`WebviewWindow::set_theme`, which WebView2 applies as its preferred colour
   scheme), so the CSS is unchanged. WebView2 keeps that scheme per profile,
   and all our windows share one: making a window, or telling one, sets it for
   every page. So it is always the desk's tone. The dock can have the other
   tone (over a window, or where its texts can't be read in the desk's), and
   its page is told that by name with its guard (`GlassView::dock_tone`, set
   as `data-tone` on the page), as the widgets, the Island, the toast and the
   popups are. Until 27 December the dock had its tone from the scheme too,
   and the popups' window, made a second after the start, turned the dock's
   page to the desk's tone; the read of the window behind it then took a dark
   window for a light one (KD-478).

**A new wallpaper's look is worked out before it is up (KD-444).** Kaleo's
own picture is read on a thread of its own while Windows puts it up, from
the copy in the size of the screens (docs/wallpapers.md), and what the texts
over it are judged on is made there too (`glass::read_ahead`). The moment
Windows names the picture the tone thread picks the look from that, before
the journal is written a second time. One line in the log says how long each
step of a change took, from the click on (`wallpapers: a change, step by
step`): `steps` until Windows named it, `ink` until our windows had the look.
It can't see when Windows paints; `scripts/ci/wallpaper.ps1` films that.

**The ink is kept from one start to the next (KD-357).** A run's first read
of the wallpaper's pixels takes about a second while the web view starts
(`pixels_read=1169` of `picture_ms=1171`, run 51843048295), and until it
ended the dock had the ink of Windows' app theme: drawn at 749 ms, its text
flipped at 1637 ms. So the tone thread writes the pick to `tone.json` in the
app's folder (`kaleo_core::tone_kept`, tested), with what it was picked for:
the app's build, a hash of the wallpaper's path (never the path), the file's
date, the fit, the background colour, the dock's screen, Windows' app theme,
the glass style, the Scene, and whether the surfaces are solid. It holds the
desk's ink and the dock's own, which is the other one where the dock's texts
can't be read in the desk's.

- When the dock is first placed the thread asks Windows what it shows, a few
  milliseconds, and where all of it is as the file says the dock starts in
  the kept inks, before the picture is read. Only on Auto: a tone the user
  chose wins as before.
- The first look always runs. It confirms the inks or corrects them, and a
  correction is logged once (`tone: kept ink corrected`).
- A file that is missing, cut off, of another shape or from another build is
  no pick: the start is as it was before.
- The file is written on the tone thread, only when the pick or what it was
  made for changes. A wallpaper that could not be read is no pick to keep.
- Where no kept ink is likely to hold (a first start, a new wallpaper), the
  thread reads the wallpaper as it starts, before the dock is placed: the
  same work, a little earlier.
- On a PC that has just got Kaleo that read took 3.4 s, 0.6 s longer than the
  dock took to be drawn, with dark texts on a dark wallpaper (KD-525). So
  where nothing is kept the dock starts in the ink of Windows' app theme and
  in the glass that reads over anything (`Desk::before_a_look`), until its
  first look. The order of the start is the same.
- Uninstall deletes `tone.json`, also where the user keeps their settings.

A thread does the reading. It sleeps on a channel and is woken when the dock
is placed somewhere new (start, a display or monitor change, a new size) and
on `WM_SETTINGCHANGE`. A burst of requests is read once. Scenes will add
their own request when they land. The design job checks a light wallpaper
with Windows in dark mode (Light ink), a dark wallpaper set while the dock
runs (Dark ink, no restart) and a mid-grey one (Windows decides).

### The dock over windows (KD-404, KD-411)

With "Hide the dock" on Always or on "When a window is in the way" the dock
keeps no room: it comes in over whatever is there. Picked from the wallpaper,
its ink stood dark on a dark window over a light wallpaper, and the app's
words stood sharp through the Clear glass. So a dock that can lie over
windows is read on what the screen shows at its place
(`src-tauri/src/dock_behind.rs`, `kaleo_core::glass::Behind`):

- **Before each reveal**, while the glass is away past the screen's edge, the
  screen is copied at the glass's place: one small copy, on the main thread,
  before the slide begins, timed in a debug line. The dock's own rule then
  reads on it in the wallpaper's place, and the tone it starts from is picked
  for what is there. A reveal that begins while the glass is still on its way
  out reads nothing and keeps its look, so the dock is never in its own
  picture. What was read is never logged, kept or written.
- **Words behind it.** Where a window is there and has something to read in it
  (six or more looks that stand out 2:1 from the 16 DIP around them), the dock
  takes at least the glass it has over what it can't read at all, about three
  quarters of glass/guard, as the Island has over windows. Its text reads and
  the words behind it are left at about 2:1. A flat place gets none for that.
- **With Windows' blur behind the glass** (KD-661,
  `kaleo_core::glass::readable::blurred`). Those three quarters look like a
  solid bar. So over a window, in Clear and Prism, the popups' blur
  (`win::backdrop`) lies under the dock's page in the glass's shape: it takes
  the words away by itself, and the glass keeps 24 to 48% of glass/guard's
  colour in Light and 20 to 44% in Dark, as much as the clock and the signs
  need where they stand. On Auto they pick the tone; what is behind the icons
  doesn't count. A text that needs more has a tile, as on the bare desktop, and
  there are no patches. The blur can't slide in step with the page, so it
  comes as the glass is all but in and goes as that leaves. It is held against
  what was read before once it is there; a black one (KD-343) goes for the run.
  Without that blur (Windows 10, a black one, `KALEO_BLUR=off`) the rule above
  holds, with its patches.
- **On the desktop, Clear is clear** (KD-443,
  `docs/clear-glass-and-wallpaper.md`). With no window behind it the dock is
  read on the wallpaper alone: the names of the desktop's icons pick no tone
  and add no glass.
- **Without a slide** (KD-478). As Kaleo starts, the dock is shown over
  Windows' taskbar, which goes once the dock has drawn. What will be behind it
  is read before its page draws, right beside the taskbar, the card of a slow
  start and the dock itself (`glass::comes::beside_what_goes`: the last lines
  of a window in full size, which ends there), on a thread of its own, so the
  start doesn't wait for it, and the watch runs from then on. It is read once
  more as it shows, though Windows tells of nothing: once the taskbar has
  gone, after Hide goes from Never to another choice, a new size or screen, a
  full-screen app, the lock screen, a dark display and a page drawn again. On
  a new edge it is read before it slides in.
  While its page isn't drawn, an app has the whole screen or the PC is locked
  no read is waited for.
- **While it shows**, a watch on its place (`win::behind`: the window in
  front, minimise and restore, cloak, and the move, hide or end of the window
  under it; it tells at once and once more half a second after the last of
  them) says the window behind may have changed. The same window in the same
  place changes nothing, and no window any more is the wallpaper again, at
  once. Another window is read once it has stood still for 0.3 s and nobody
  holds it (`glass::comes`), and once more 1.2 s later for an app that draws
  late. The dock is in the picture then, so it is read
  where the dock draws nothing of its own (`glass::beside`, KD-470): the
  colours through its glass, in the free margin between its rim and its
  icons, with what the glass itself adds there taken out again
  (`glass::made`, the pages' own fill, shade and glow); words around it too.
  Magnified icons cover a part of that margin, and a slot more to both sides
  while they grow or go back. What they cover takes the paper of a whole stretch beside
  them, never the colour of one line of pixels, which may be the coloured edge
  of a letter; the patches behind the dock's texts take that paper as it is
  (KD-520). Where they leave nothing free, on a dock of two or three icons, it
  is read again once they are back (KD-523).
  From both the place behind the glass is put together and the dock's rule
  reads that, so the dock looks as it would after a reveal. It doesn't blink,
  move or leave a screen recording for it. Where nothing can be read it takes
  the glass that reads over anything. Not found: words that lie only behind
  the middle of the glass, with none around it, until the next reveal.
  A new wallpaper while it shows: what was read of the bare desktop is
  dropped.
- **A clear gadget** (KD-496). A window blended pixel by pixel that doesn't
  fill the screen counts, and Windows doesn't say where it is clear. So what
  was read is held against the wallpaper, square by square and without the
  icons' places (`Desk::seen_through`, `beside::Shown::only_wallpaper`): where
  it is the wallpaper the desktop is bare. Such a window is named together
  with what is under it (`stands::behind`), so what comes and goes there is
  still news. Missed: a few words it draws on a wallpaper that is as busy.
- **Under the desktop** a window is behind nothing. Win+D and the like lift
  the desktop over the windows and leave them where they are, so whoever asks
  what is behind the dock, in its way or under the Island goes through the
  windows from the top down to the desktop, and no further
  (`desktop_layer::windows_over_desktop`, KD-461). The watches hear it from
  Windows: another window in front, or another order of Explorer's windows
  (`win/shell_order.rs`).
- **Frost** with its picture, and Solid, show nothing through: they stay
  read on the wallpaper they draw.
- **A page that scrolls** (KD-479) raises no event Windows tells of. With a
  window behind it the dock looks once a second whether the user did anything
  since, every five seconds after a minute without input, and only after
  input reads the colours behind its texts again (`Comes::looks`). That moves
  the patches' colours and nothing else. Nothing looks over the bare desktop,
  under a clear gadget or while the dock is hidden.
  `scripts/ci/dock-behind-cost.ps1` measures it with and without.
- **Never** (KD-524): Windows keeps the windows in full size clear of the
  dock, and any other can be dragged under it. The same watch runs, and
  nothing is read until a window reaches 8 DIP into the glass
  (`stands::well_within`). One in full size never counts there: at a start it
  still lies under the dock until the band is granted, and the dock would
  turn its ink and back. The watch starts once the taskbar has gone.
- While the dock is hidden nothing is read and nothing watched.
- Other apps' tray icons are judged on the same ground. `tone.json` keeps
  the dock's ink on the wallpaper, never the one it has over a window.

Where a text needs more than those 30% it gets the rest right behind its
letters and nowhere else (`TextLook::help`, `data-help`), with full ink in
place of faint ink and the wells in the glass's own colour. Where the texts
read as they are, as in Auto over a plain picture, there is none of it.

In a widget and in the Island that is a soft patch behind each line
(`data-patched`, src/glass/patch.ts, KD-484): the glass's own colour, blurred,
12 px past the letters beside and 8 px above and below. A line that reads on
the glass alone has none (`Desk::read_alone`, `WidgetLook::alone`), nor has one
on a ground of its own. A shade in the letters' shape
used to do this, and it was a quarter of what the core asked for at most: a
thin letter blurred is next to nothing. So what counts is what the screen
shows. `scripts/help.mjs` (with `scripts/readable.mjs`) asks for 40% behind
every text of every widget in a real browser, takes a picture and fails where
less than that lies beside the letters. The patches are drawn when the look or
what the surface shows changes, and nothing runs in between. The dock's texts
have their own (`right_behind`, below), on Auto too.

**A desktop icon's name behind a text** (KD-462, `kaleo_core::glass::names`).
Windows draws the names sharp, and on many PCs nothing blurs them behind
clear glass. Where one lies behind a text, what is right behind the text
covers it (`WidgetLook::backed`, `data-backed`): 95% of the
glass's own colour, so the name stands out by 1.3:1 at most and full ink
reads. On a widget an icon behind
one of its lines gives one plain rounded box behind each block of what it
draws, 9 px past it beside and 6 px above and below, and boxes that touch are
one (`src/glass/cover.ts`; a clock's face and a ring keep their round shape).
A line with a value at its right end is one box across. Tracks and wells on a
cover are the ink's, or they would vanish on it. `scripts/readable.mjs` checks
in a real browser that every text of every widget, at every size, lies on a
box. The Island has no boxes (KD-570): they were a second shape with a hard edge
inside the pill. Its core reads the screen once behind the place it opens to and
says where a name's letters and an icon's picture really are and what colour the
glass has there (`readable/named.rs`, `IslandGlass::names`), and its page puts a
soft patch in that colour behind the piece of a line a name runs behind, and
none behind the rest (`src/glass/named.ts`). A picture stays, and is dimmed to
60% only behind a text that would miss 4.5 on it or a sign that would miss 3.
Behind a song's line and its times the patch is no wider than they are. An icon
nobody saw there, or that wasn't drawn yet when the screen was read (KD-579),
counts with all of its place, so a name is never left through.
The glass between stays clear. Only for Clear and
Prism on the bare desktop: over a window the rule above holds.

**What lies behind the dock's texts** (KD-479, KD-499,
`Desk::dock_patches`, src/dock/patches.ts). Each text and sign can have a soft
patch right behind it, in the colour the bar shows at that very place, so what
is behind is covered and the patch isn't seen. The page says where its texts
are (`report_dock_texts`), the core which have one. Two things keep a wrong
patch off the bar: each message says which tone it is for, and the page draws
it only while the dock is in that one (KD-478); and each has a number that
counts up, so an answer that comes late never puts old colours back over an
event that was newer (KD-514). Which text has one:

- Over a window all of them, in the same turn, and none once it is gone.
- On the bare desktop only the text that lies on an icon. Over the icon's
  name the patch is whole and reaches past the text as far as the bar goes, so
  no line is cut through its letters. Over its picture there is one only
  where the text would have under 4.5:1 (a sign 3:1) without, and then of 60%
  (`OVER_PICTURE`): a picture has no words to hide. What the picture shows is
  read off the screen before the dock comes in, with the rest of that strip;
  the darkest and the brightest of it under the text decide, once for each
  icon, wallpaper, tone and place. Until it was read there is a patch: to
  read comes first. Start has none over a picture, it is one.
- On bare glass only in a tone the user picked (Light, Dark or Windows'),
  which can go against the wallpaper (KD-484). Clear stays at 30% there, and a
  text that has under 4.5:1 on it (a sign 3:1) can't be helped unseen. So it
  stands on a tile as the widgets have, in the same glass with the same rim:
  search on a round one, the tray from the arrow to the clock on one pill, or
  each on its own where the tray shows tiles anyway. As soon as one text of the
  tray needs it, all of it has it. Pill and tiles are denser by the same
  percent, what the one needs that needs most and no more; a tone in which all
  read has none. `glass::right_behind` says how much; the shade around the
  letters isn't counted and goes where the tile is. Thin letters measure
  fainter than their ink, the more so the fewer pixels they have, so size S
  and a screen at 100% get a little more, and dark letters more than light
  ones. A name under the pill is covered in
  the bar's plain colour, so that its patch can't be told from the pill.
- Behind solid glass and Frost's picture none. The bar's own glass, tone and
  guard are the same with and without.

The colour is the glass's fill over what is there, in five steps along the
text: over a wallpaper the average, over a window the middle one, its paper
and not its letters. Where the ink wouldn't have 6:1 on it, it goes towards
glass/guard's colour until it has. Start has no letters, so its patch always
keeps the bar's colour.

A window that is scrolled tells nobody. While one is behind the dock, Kaleo
asks Windows once a second whether there was any input since the last read
(`GetLastInputInfo`; every 5 s after a minute without), and only then copies
the strip again (`Comes::looks`). That moves the patches' colours alone, from
one to the next in 240 ms. A film that plays there without any input isn't
followed.

Where the icons are is asked of the shell (`win::desktop_icons`,
`IFolderView`): on a thread of its own with 1 s at most, so neither the main
thread nor a reveal waits. The shell says where an icon is and not how much
room its name takes, so each name is measured there with the font Windows
writes it in, in the width the grid gives it (`labels.rs`, KD-576): all of its
lines, as it shows them when it is selected, 200 ms for all of them together.
The name is let go at once, and not kept, sent or logged. One that can't be
measured has all the room of its cell. A name counts at its own place: an icon
that only stands beside a widget or the Island covers nothing on it, and of a
widget's blocks only those a name or a picture lies behind have a box
(`WidgetLook::over`). Without an answer the
last places stand; if there never was one, an icon may be anywhere, and until
the first answer or that second nothing is covered, so nothing flashes at the
start. It is asked when the dock is placed (start, screen, scale,
edge, Explorer's restart), at each reveal, when the glass changes, and a
quarter of a second after the desktop's own window says an icon came, went,
moved, was renamed or hidden (an event hook on that one thread). "Show desktop icons"
off means no icons; with Hide on Never Windows keeps them clear of the dock.
Nothing polls; without an answer it asks again five times, 3 s apart, and
then waits for the next of these. Windows has no event for a new icon spacing
alone; the next reveal hears of it. The log says how many icons, how long it
took and how much is covered, never a name.

Not covered: a window that changes what it draws without moving (a page
scrolled from dark to light under a dock that shows); a dock that has not
been away yet (with "When a window is in the way" it starts over the desktop
and is read on the wallpaper until its first hide); and nothing waits for the
dock's page to have drawn a new ink before the slide begins.

## Glass styles, and light or dark

Settings, Glass (`src/glass/GlassPage.tsx`) has two choices, both saved in
settings.json as `glass: { style, tone }` and applied at once.

**Style**: Clear (default), Prism, Frost, Solid. Each page has it on its root
as `data-glass` before its first frame (`src/glass/follow.ts`), and
`src/styles/glass.css` does the rest, from Figma's effect styles Prism
glass/Scene, Material/Frost and Material/Solid. Solid goes the way "Transparency
effects off" goes (`solid::wanted`), in glass/solid instead of page/raised.

**Frost's blur** is a still picture, not a live one. What is behind the dock
and the widgets is the wallpaper, so the tone thread, which already holds the
wallpaper at 256 px, draws it at one cell per 12 DIP, blurs it (Figma's 30,
which is a standard deviation of 15 DIP) and hands it to those two pages as a
58 KB bitmap, which they stretch back over the screen (`kaleo_core::glass`).
It is made again only when the wallpaper, the screen or the style changes, and
dropped with the style, so it costs nothing at idle and doesn't depend on
Windows' backdrop, which CI can't show. The dock keeps showing the wallpaper
when a window is behind it. The Island and the toast move over apps, so they
take the picture's average colour there (not an Island that reads its own tone
from what is behind it: that tone was picked for what shows through). Popups have Windows' own blur.

**Light or dark**: Auto (default, the rule above), Light, Dark, Match Windows
(Windows' app mode, followed live). A tone the user asks for is always the one
they get. On Auto, Settings has the wallpaper's tone like the widgets,
whatever window is behind it, and follows a Scene while it is open.

**On the desktop, Clear is clear** (KD-443). With no window behind it, a
surface in Clear or Prism (the dock, a widget, the closed Island) never
becomes a plate, whatever the wallpaper, the icons, the Scene or the tone. It
starts at the style's own fill and gets more of glass/guard's colour in steps
of 1%, for its texts only and to 30% at most (`DESKTOP_MOST`); a mark in the
accent never asks for more. A wallpaper that can't be read is no reason for
more either. Each surface with more than its style's own fill says so in one
log line: which one, how much, and which text asked (its ink and its place).
The open Island has 60% there at most (`DESKTOP_OPEN_MOST`). Over a window and
in popups the glass that reads there stays, and Frost and Solid are as they
were.

**What can be read decides** (`kaleo_core::glass`, `text_look`). The dock,
each widget and each popup is judged by its own texts (`glass/texts.rs`,
written by `scripts/readable.mjs` from the tests' own faces) over what is
behind it: the desk's tone, then on Auto the other one, then as little
glass/guard as it takes (on the desktop within the limit above). Popups read the screen and lie on Windows' blur, so
each text needs 4.5:1 on every 16 DIP average behind them. The dock and the
widgets are judged line by line, by how bright the wallpaper in the line's box
is on the screen, through the glass: the middle must give 4.5:1, and the 5th
and the 95th percentile 3:1. A line that has that needs no guard. So both the
dark and the light of fine stripes (blinds, a city's windows, big letters)
count, and a speck doesn't. In the dock, where a tile can be anywhere, every
48 by 16 DIP counts as a line. Frost blurs the wallpaper, so it is judged on
the averages. For that the
tone thread reads the picture once more at a pixel for every 2 DIP (960 by 540
on most screens), when the wallpaper, the screen or the style changes, and
keeps those pixels (1.5 MB). Nothing runs in between. The Settings window can
be moved over anything, so its cover is as thick as its faintest text needs
over any grey: Light 62%, Dark 70%.

## Transparency effects off

When Windows' "Transparency effects" (Settings > Personalization > Colors)
is off, every surface is drawn solid: the dock, its tiles, the menus, the
previews, the tooltip and an app dragged off the dock all take
`surface/cover` in Figma's Surface mode Solid, which is page/raised (Light
#F8F6F1, Dark #181A1F; Figma 811:102608 and 811:102613), in place of the
Clear glass fill, and keep their rim,
highlight, shade and shadow. The popups' window drops Windows' blur behind
it, which the solid fill would cover anyway.

- Energy saver on (battery saver before Windows 11 24H2) counts the same,
  whatever the user's glass, and off again brings their glass back (KD-214).
  Windows takes its own acrylic away then, and the blur behind ours may come
  out black, where dark text on Clear glass is 1.02:1. Nobody has to have
  seen it first. Settings, Glass says why. Windows calls the app when it
  goes on or off (`PowerWatch::battery_saver`, `solid::saver_changed`).
- The setting is read once at start (`solid::start`), then again only on
  `WM_SETTINGCHANGE`, which Settings broadcasts when the switch moves. No
  thread, no timer: at idle it costs nothing, and one byte of state.
- A change goes to every page at once as `SolidChanged`; each page sets
  `data-surface="solid"` on its root (`src/styles/solid.ts`) and
  `glass.css` swaps the fill. A page asks `getSolid` once before its first frame (a call of about
  a millisecond), so it never shows the wrong one first. What is on screen,
  a menu included, changes in place: no restart, nothing reopens. A popup
  open through the switch to solid takes the dock's tone too.
- Solid too, whatever the setting, where no graphics adapter draws
  Windows' blur (KD-071): a virtual machine or CI runner with no GPU, which
  lists only Microsoft's software or basic display adapters
  (`kaleo_core::adapters`). There Windows draws the blur black, and a Light
  menu was dark text on #1A1919. Asked once at start through DXGI, which
  only lists the adapters (`theme::blur_drawn`, its milliseconds logged);
  if Windows won't list them the blur is taken as drawn, as before.
  `KALEO_BLUR=off` (screenshots on such a PC) keeps the glass, without the
  blur. The design job proves it where the blur draws black (`100-no-blur`).
- Settings and the license window have Windows' blur behind windows of their
  own. Each looks at it as the popups do (`popup_blur`), and one black blur
  found anywhere holds for all: the popups and these two turn solid, since
  their glass over black is a dull grey (KD-371). It is written down for the
  next start. Kaleo's Alt+Tab may be the first popup of all and is gone
  before that look is done, so it is looked at right after it shows too, on
  the glass beside the windows' pictures (KD-398). Black twice, 50 ms apart:
  it turns solid at once and a doubt is written down (`blur-doubt`). While
  there is one, Alt+Tab and the previews are solid from their first frame. It
  ends when a menu, a panel or a tooltip is seen to have a real blur; if that
  took a new glass, the next start begins with it again. The dock has no blur
  and keeps its glass. Where the blur was seen to be real with the same Windows
  and drivers (`blur-real.json`), a black one is not written down for good
  (KD-690): the popups are solid for now, and after 10 minutes, an hour, four
  hours, or 20 seconds after the PC woke, all glass is made from scratch with
  a new compositor and the next menu, panel or tooltip judges it. `Solid` says both to
  the pages: `everywhere`, and `windows` for these two.
- The tone rule is untouched. While solid, nothing shows through a popup,
  so it takes the dock's tone instead of reading the screen, and never
  needs glass/guard. Switched back on, the next popup reads the screen
  again and the guard logic applies as before.

The design job switches the setting off and on again while the dock runs,
over the light and the dark wallpaper, with a menu open through the
switch. It measures each surface's fill against `surface/cover`, checks the
dock is glass again afterwards, and shoots every state.

## Tray tiles

The battery, Wi-Fi, sound and clock tiles at the dock's end (Figma 425:22901,
hover and press 431:24357). One thread (`src-tauri/src/tray.rs`) owns the
readers and sleeps on a channel; Windows' own notifications wake it, it
re-reads only the part that changed and sends `TrayChanged` only when the
view differs. Nothing polls.

| Tile | Read with | Woken by |
|---|---|---|
| Battery | `GetSystemPowerStatus` | `PowerSettingRegisterNotification` (callback) for the percentage left and the power source |
| Wi-Fi | WLAN API for the radio and the adapter's state; WinRT `NetworkInformation` for the connected network's name and signal bars (no location permission needed) | `WlanRegisterNotification` (ACM and MSM, scan results ignored) and `NetworkStatusChanged` |
| Wired | WinRT `NetworkInformation`: the internet connection profile's adapter type (Ethernet) and how far it reaches | `NetworkStatusChanged` |
| Sound | Core Audio: the default playback device, its volume, mute and form factor (headphones or speakers) | `IMMNotificationClient` (device added, removed, new default) and `IAudioEndpointVolumeCallback` |
| Clock | The user's locale and short time pattern (12 or 24 hours) | `WM_SETTINGCHANGE`; the page ticks on a timer set to the next minute (or second, with seconds on) |

- A part the PC doesn't have is left out: no battery on a desktop, no
  playback device.
- The network tile shows Wi-Fi or wired, as Windows does: Windows' own
  Ethernet glyph (from its icon font) when the internet goes over the
  cable, even with Wi-Fi connected too, or when Wi-Fi isn't connected and
  a cable reaches the local network ("No internet"). A PC without Wi-Fi
  always shows the wired glyph ("Not connected" without a cable).
- Two-line tooltips (Figma 431:24357) after the dock's usual rest: the
  battery's percentage and power mode over the time left or to full
  (Windows' own estimate; the power mode from `PowerGetEffectiveOverlayScheme`),
  and the sound's device and interface name over the volume. The tray
  thread writes the text when asked (`showTileTooltip`), so it never goes
  stale, and the popups' window shows it as a `note`.
- The volume slider and the mute button go back through the same thread
  (`setVolume`, `setMuted`), and Windows' own volume notification updates
  every view, so the flyout, keys and the tile never disagree.
- A click opens Windows' own panel for now (battery saver, the network
  list, sound settings, the notification centre) until the Control Center
  lands. Right-click on the clock: Show seconds or Hide seconds, and Date
  and time settings.
- The tiles can be reordered: dragged along the tray (the others slide
  to open its place; the volume slider keeps its own drag), or moved one
  place with Alt+Shift and an arrow while one has the focus, as apps are.
  Narrator says where it went. The order is `dock.trayOrder` in
  settings.json, all four tiles, Windows' order to start. A tile the PC
  lacks keeps its place in the list, so it comes back there; a hand edit
  with a name we don't know or a tile left out is mended, not rejected.
- "Show seconds" is `dock.clockSeconds` in settings.json: saved from the
  menu, applied live, also when the file is edited by hand.
- The log has state changes (charging, Wi-Fi off or connected, headphones,
  clock format), never a network's name.
- Short of room (more apps than fit), battery, Wi-Fi and sound become bare
  glyphs and the clock keeps its time; on a side edge they stack as bare
  glyphs, and the clock stands the weekday and day under the time.
- The bench build takes `KALEO_TRAY_SAMPLE`, a tray as JSON, so the design
  job can shoot every state on a runner with no battery or Wi-Fi.

## Control Center (plumbing)

The Control Center's state and actions, ready for its UI. Its readers live
on the tray thread but only while the Control Center watches
(`watchControl(true)` on open, `false` on close): a PC that never opens it
loads none of them, and closed, none of them wakes the thread.
`ControlChanged` carries the whole view, or `null` once it stops watching;
`getControl` gives it to a page that reloads.

| Part | Read and set with | Woken by | When it can't |
|---|---|---|---|
| Wi-Fi and Bluetooth | WinRT `Windows.Devices.Radios` (the API Windows' own quick settings use; no admin) | `Radio.StateChanged` | Off by a hardware switch or airplane mode shows as `disabled`; a refused switch (Privacy, "Let apps control device radios" off) opens Windows' page for that radio |
| Brightness | The display driver's brightness controls on `\\.\LCD`, snapped to the levels the screen supports | `GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS` power notification | No built-in screen: no slider. A refused set opens Windows' display page. External monitors are not covered |
| Battery saver (energy saver since Windows 11 24H2) | `GetSystemPowerStatus`, and the level 24H2 sends with its notification: on in "standard" as well as "high savings" | `GUID_ENERGY_SAVER_STATUS` and `GUID_POWER_SAVING_STATUS` power notifications | Windows has no public way for an app to switch it: the tile opens Windows' page |
| Playback devices | Core Audio: every active playback device, its name and form factor, which is the default | The tray's own `IMMNotificationClient` | Switching uses Windows' undocumented `IPolicyConfig` (apps and media roles, like the Sound panel's "Set Default"; the default for calls is left alone). If it fails or the default didn't change, Windows' sound settings open |
| Airplane mode | Not read | | The tile opens Windows' own page (`openSettingsTile`) |
| Do Not Disturb | Windows' quiet-hours profile, read and switched in a short-lived `kaleo-watchdog --quiet-*` helper (an undocumented object served by another process must never be able to freeze the dock) from the "quiet" thread (`src-tauri/src/quiet.rs`). The journal records who made each change; every exit keeps a switch by hand and puts back only Kaleo's own change (docs/research-system-features.md). Only a name with Windows' shape (`Microsoft.QuietHoursProfile.` then letters and digits) is ever kept, journaled or sent to Windows: on two CI runs a read came back as four stray characters, was journaled as the user's profile, and every later switch and put-back sent it to Windows, which refused each with 0x80070057. Such a read is asked for three more times, a second apart (150 ms for a put-back: Quit waits 2 s for all of it); if it stays garbage (once for over two and a half minutes, run 51529172648), the name Windows saved in the key the watcher listens to stands in for it, if exactly one of Windows' three names is in there. With none, and the journal saying the last change was Kaleo's own, that change's profile stands in, so what is owed is still sent. Windows can also make garbage of a name it is sent, and save that (job 160232837013: the put-back's); while only garbage shows after a switch or a put-back, its name is sent again, three times at most, and if that fails too the journal stays for the next start (KD-380). With none and no such journal it is an error, and nothing is sent. The watchdog's log has what Windows said, as hex, either way (KD-202). A journal holding such a name reads as corrupt (Windows is left as it is). A journal that is there but can't be read (another program holding it) is not corrupt (KD-091): every read tries again for up to 1 s, and if it still can't be read a switch is refused (journaling over it would forget what Kaleo owes, and a Scene's on would count as the user's own) and an exit leaves Windows as it is and keeps the journal for the watchdog, the next start or the sign-in safety net. Before, a journal held as Kaleo quit was deleted, and Kaleo's own on stayed for good | A watcher on Windows' saved setting (`RegNotifyChangeKeyValue`), and each Control Center open. Windows' server restarts after a switch, so a read asks again up to four times a second apart while it is gone (0x800706BA), and after a start-up with no answer the quiet thread tries again by itself at 2 s, 15 s and 2 min (the design job's dock once read a second after the script's switch and stayed Kaleo-only). A switch made here before Windows is there is sent to it then, as whoever switched it, and the tile waits meanwhile (KD-200: it was read as "off, as Windows has it", and the user's on was lost). With nothing switched, or a Scene that came and went, Windows' own state counts; on in Windows already, it is the user's and no Scene or Smart moment takes it back | Kaleo-only quiet, and a refused switch opens Windows' notifications page |
| Warm screen | Kaleo's own tint (`MagSetFullscreenColorEffect`, `src-tauri/src/warm.rs`), never "Night light" | | |
| Volume | `TrayView.sound`, as for the tile | | |

- Every refused action ends on Windows' page for it, never on a tile that
  silently does nothing.
- The log has what was switched and whether it worked, never a device's
  or a network's name.
- `crates/core/tests/control_windows.rs` runs the readers on the CI
  machines and checks that `IPolicyConfig` is still there (a made-up
  device is refused by the call, not because the class or the interface
  is gone).

## Other apps' tray icons and Hidden icons

Mirrored from Explorer's notification area by a UI Automation thread
(`src-tauri/src/tray_icons.rs`; the full account is in
docs/tray-research.md). Which icons show in the dock and which in the
Hidden icons flyout is Kaleo's own list (`kaleo_core::tray_places`,
`trayIcons` in settings.json), never Windows' settings.

- `TrayIconsChanged` carries every icon in order, the dock's first, each
  with `hidden`; the dock draws the shown ones after the chevron, the
  flyout (a panel in the popups' window, `PanelKind::Hidden`) the rest.
- A drag between the two windows goes through the core
  (`src-tauri/src/icon_drag.rs`): the source page keeps the pointer and
  sends screen positions (`dragTrayIcon`); the core hit-tests the flyout,
  then the dock, and sends `IconDragged` to the other page, which draws
  the place and answers with `iconDropSlot`. `endTrayIconDrag` places the
  icon (`placeTrayIcon`), saved on a short-lived thread.
- The flyout opened mid-drag (resting on the chevron) leaves the keyboard
  where it is, so the drag isn't broken, and takes it after the drop.

## Event flow

Nothing polls. Every reaction starts from a Windows event:

| Windows event | Who hears it | What happens |
|---|---|---|
| Process ends (any reason) | watchdog, blocked in `WaitForSingleObject` | Restores the taskbar unless a new instance is running |
| Watchdog ends | app, blocked in `WaitForSingleObject` on a thread | Starts a new one (at most 5 a minute, then gives the taskbar back) |
| `ABN_POSCHANGED` | dock window subclass | Re-claims the band. An unchanged band or window is not sent again (the shell answers every `ABM_SETPOS` with this notification), and a fight with another AppBar is rate-limited |
| `ABN_FULLSCREENAPP` | dock window subclass | Dock steps behind the full-screen app, returns after. Whether an app has the screen is Windows' own word or the dock's look at the windows. Windows' "busy" is also said of much that is no full-screen app, and the dock, the Island and the Scenes' keys went away for it: a clear window over the whole screen, clicks through it or not (a recorder's, NVIDIA's, KD-333; Snipping Tool's as it picks or records, KD-405), any tool window there, whatever it is drawn on, an ordinary maximised window once the dock hides by itself and keeps no room, and the bare desktop in front (KD-405). So busy counts only while a solid window that isn't an ordinary maximised one is the first solid one to fill a screen, and no ordinary window of another program is in front there. With nothing filling a screen it counts only with several screens (KD-274) and never with the desktop in front (`kaleo_core::cover::shell_says_fullscreen`). A Direct3D full screen and a presentation always count. With a clear, click-through overlay over a screen Windows sends no notice for a full-screen app that starts under it (run 51793807572, where Windows' own word was not even "busy"). So while such an overlay fills a screen and no app has it by Windows' word, the dock guards: it looks at each change of the window in front, and at a move of that window that makes it cover its screen, steps back at once, and after the app has gone guards again, also where Windows itself says that the app closed. The guard ends at the first look after the overlay has gone. An overlay that starts after the dock is seen as Windows tells of a shown window. Each look asks Windows' word on a thread of its own, one at a time, and a look that Windows' notice overtook is not taken (KD-346). A look that comes back while the dock is busy is freed all the same and made again, so the dock never stops looking (KD-353). With "Show desktop" (Win+D) the desktop lies over the app and the user is on it, so no app has the screen then, whatever Windows says: the dock, the Island, cards, reminders and the Scenes' keys are back. The dock guards meanwhile, hears the order of Explorer's windows too, and at the app's return goes by its own look at the windows, on the spot, as Explorer is busy then (`kaleo_core::cover::app_is_under_the_desktop`, KD-463). No timer. |
| `TaskbarCreated` (Explorer restarted) | dock window subclass | Re-registers the AppBar, hides the new taskbar, re-hooks it. A dock that started before Explorer (early at sign-in) does its first hide here |
| `WM_WINDOWPOSCHANGED` that left the dock out of the topmost windows; `EVENT_SYSTEM_FOREGROUND` | dock window subclass; window tracker | The dock takes its place on top back and reads whether it got it (KD-405, `kaleo_core::on_top`), as it does each time it is placed, comes in from hiding or comes back from a full-screen app. Not while an app has the whole screen, and never against another topmost window. Taken away more than 10 times in 5 s, it is left alone for 30 s; a reveal sets it all the same. Kaleo's own open menu or panel stays over the dock |
| `EVENT_OBJECT_LOCATIONCHANGE` of the pointer (`OBJID_CURSOR`) | a thread of its own, asleep; hooked only while the dock is hidden | The pointer is on the hidden dock's strip and Windows finds the dock there, no button held: the wait at the edge begins, as when the page says that the pointer has come. The page can miss a pointer that jumps there and lies still, and then neither the dock nor the taskbar would come (KD-473, `kaleo_core::win::edge_pointer`). It looks once as the strip is there too, for a pointer that got there first. Coming out this way, the dock looks after 300 ms, and again each 300 ms while the pointer is on it, whether it may hide, until the page says that the pointer is there |
| `EVENT_OBJECT_SHOW` on the taskbar | WinEvent hook (out of context) | Hides it again. Shown more than 10 times in 5 s (another taskbar tool fighting us), it is left visible for 30 s, then hidden again, so neither spins nor gives up for good (`kaleo_core::taskbar::ShowRate`). The hook hears only shows after it is on, so as it goes on, and at each later settle of a taskbar change, the dock looks once whether the taskbar is up and hides it if so (not while the dock holds it up or a pause runs). The INFO line can't tell such a show from the dock's own hide still on its way to Explorer, and says so. The hook stays on while it watches the same taskbar of the same Explorer, so no show falls between taking it off and putting it on (KD-399) |
| Another window in front, minimised, restored or cloaked; the one over the desktop (or in front) moves, hides or closes | the `cover` thread, only while widgets are on the desktop | Looks whether an opaque app window hides the widgets' whole area (`kaleo_core::cover`). Cloaked windows, tool windows, see-through ones (overlays) and topmost ones that aren't a full-screen game don't count. If so, or if the session is locked or the screen off, the widgets' page is told it is hidden (the controller's `IsVisible`), so its clocks and readings stop; it is told otherwise as soon as they can be seen. Covering waits 500 ms for the windows to settle, uncovering doesn't. What rings or reminds is kept in the core and goes on |
| `WM_DISPLAYCHANGE`, `WM_DPICHANGED` | dock window subclass | Re-claims the band at the new size and scale |
| `PBT_APMRESUMEAUTOMATIC` | dock window subclass | Re-asserts the hide and the band after sleep |
| `WM_ENDSESSION` | dock window subclass | Restores the taskbar before sign-out or shutdown |
| `WM_SETTINGCHANGE`, `WM_SYSCOLORCHANGE` | dock window subclass | Transparency effects and the clock's format are read again; if they changed, every surface turns solid or back to glass. The tone looks at the wallpaper again (a new wallpaper and a slideshow step set by Windows, and a new app theme, arrive this way); the shadow is redrawn if its look changed and hidden in high contrast. A new work area arrives this way too: 0.5 s after the last change (and after each claim of the band) the widgets and the Island move to it |
| `Control Panel\Desktop` in the user's registry was written (`RegNotifyChangeKeyValue`) | `win/wallpaper_watch.rs`, blocked on a thread | A wallpaper set through `IDesktopWallpaper` is broadcast to nobody (KD-460), but Windows writes each one down there. Looks whether Windows' picture is another than the one the ink is from: at once, 0.15 s after the last notice and 1 s after it, at most once each 0.3 s in between (`kaleo_core::looks`). Only another picture is read. Not while Kaleo itself is changing it. The dock takes the same look each time it comes in, and doesn't wait for it |
| Energy saver's power notifications | Windows' thread, `solid.rs` | On, every surface turns solid; off, back to the user's glass. An open Settings window is told |
| Battery level or power source changes | power callback, to the tray thread | The battery tile is read again |
| WLAN notification, `NetworkStatusChanged` | the tray thread | The Wi-Fi tile is read again |
| Default playback device changes, volume or mute changes | Core Audio callbacks, to the tray thread | The sound tile is read again |
| A file in the data folder changes | settings thread, blocked in `WaitForSingleObject` | Re-reads `settings.json`, applies dock changes live |
| Named event `Local\KaleoDock.Quit` | app, blocked on a thread | Clean exit (`kaleo-dock.exe --quit`, the installer) |
| Named event `Local\KaleoDock.Show` | the same thread | A second launch: the dock pulses and sets `Local\KaleoDock.Shown` so that copy exits at once. Once Settings exists (step 7), a second launch opens it instead |

Messages that move windows are posted back to the window's own queue and
handled on their own turn, so handlers never run inside another window
message.

Core to UI: the core owns each domain's state and pushes changes as typed
events (`DockPlacementChanged`, `AppsChanged`, `AppIconsAdded`,
`PreviewChanged`, `SolidChanged`, `TrayChanged`, `ControlChanged`). The UI listens first, then asks once
(`getDockPlacement`, `getApps`, `getAppIcons`, `getPreview`, `getSolid`, `getTray`, `getControl`), and an event wins over an answer
still on its way. `DockPlacement` carries the edge, the size, the setting,
the glass's depth and gap and the hover room in physical pixels.

"Position" is `dock.edge` in settings.json: bottom (the default), top, left
or right. While `DockPlacement.changing` is true the UI slides the dock out
past its old edge, says `dockSlid`, and slides it in from the new one, both on
the dock's 240 ms curve (reduced motion fades). The core's order
(`EdgeChange` in dock.rs): the glass leaves (`hidden`, `changing`); on
`dockSlid` the window goes to the new edge and asks Explorer for its band
there, clipped to one clear pixel so nothing shows; the page draws the glass
away past the new edge and says `dockSlid` again; only then does the window
show and the glass come in (`hidden` false), and `changing` ends with the last
`dockSlid`. Each step has the slide's 1 s timeout. Menus and panels close
first. A dock that isn't on screen (hidden, behind a full-screen app, not shown
yet) is simply placed on the new edge; one hidden by auto-hide comes back
there. Auto-hide waits for the change to end. On a side edge the docked
widgets are small tiles after the apps: the glyph over its figure, on up to
two lines, or the glyph alone when the figure doesn't fit (`data-tight`), with
the rest in the tile's tooltip. Every pinned widget has one, so a dock moved
to a side leaves none out (`sideTiles.test.tsx`). A tile that is words on a
wide dock gives a short value for it (`Small` and `Fit` in `Small.tsx`), as
several forms, longest first: the first that fits is written, measured in the
tile, and none is ever cut. A test that draws a tile, on any edge, fails if
none of its forms fits a small one (`src/test/smallTile.ts`). Buttons stand in
a column. A new kind that says
nothing of the small tile still gets its glyph, with its figure if it has one.
On every edge the last pinned widgets go behind the "+3" tile
(`MoreWidgets.tsx`) when the dock is too short. They stay in the page, not
drawn, and the tile sends the core what each says for a menu (`Owner::MoreWidgets`),
again whenever that changes while the menu is open, and only then. The core
answers with the row that was chosen, and the page clicks the hidden tile, so
a row can't do anything its tile doesn't. What opens from it is placed by the
+3 tile (`anchor.ts`).
`DockPulse` asks for the second-launch pulse (a 360 ms dip and glow,
transform and opacity only; with reduced motion, the glow alone).

## Apps

The apps service (`kaleo_core::win::apps`) runs on its own thread with a
COM apartment and a hidden message window. It starts with the watchdog,
before the dock window exists, so its first list is usually ready when the
UI asks.

- **Which windows**: the taskbar's rule. Visible, not cloaked (other
  virtual desktops, suspended Store apps), not a tool window unless it asks
  for a taskbar button, not owned, with a title, and not ours.
- **Grouping**: like the taskbar, by AppUserModelID when the window or its
  process has one (Store apps, Chrome profiles, Office), else by program
  path. UWP frames (`ApplicationFrameWindow`) are attributed to the app
  inside. File Explorer's windows carry no AppUserModelID; they get
  Explorer's (`Microsoft.Windows.Explorer`), so they join its pin. A window
  without an AppUserModelID joins a pin with the same program, or with the
  same program file one folder down: apps that update themselves (Figma,
  Discord, Slack) pin a launcher whose window runs from `app-<version>\`.
- **Names and icons**: from `shell:AppsFolder`, the same list Start uses,
  matched by AppUserModelID or program path; icons from the shell at the
  size the dock draws them (`icon_px`: 28 DIP x magnification x scale), as
  PNGs, sent to the UI once each and again only when the size changes.
- **Start button**: first in the dock. A click is one Windows-key press
  through `SendInput` (`kaleo_core::win::start`), so Start opens exactly as
  with the key, wherever Windows puts it. Start closes when it loses the
  foreground, which a click on the dock does as the button goes down, so by
  the time the click arrives Start may already be closed. The apps service
  watches Start's window (shown, hidden, cloaked) with its window events:
  a click presses the key while Start is open (to close it) or when it has
  been closed for 500 ms or more (to open it), and does nothing when the
  click itself just closed it.
- **Pins**: in `settings.json` (`apps.pinned`). The first start with this
  version copies the taskbar's pins in, in the taskbar's order, Store apps
  included. They come from Explorer's own list (the `Favorites` value under
  `HKCU\...\Explorer\Taskband`), read and never written. Its format is
  undocumented: `kaleo_core::taskband` takes it apart defensively (each
  entry is checked to be a well-formed ID list, anything else is skipped)
  and the shell turns each ID list into an item. A packaged app's entry
  also carries its AppUserModelID as text, so one that doesn't open as an
  item is still found by that ID, in its place. Packaged apps (Store and
  MSIX) start by AppUserModelID through `shell:AppsFolder`. If the list
  can't be read, the pinned shortcuts folder is used instead (desktop apps
  only). Settings version 4 copies the pins in once more, adding only the
  ones missing, because earlier test builds missed packaged apps.
- **Order**: one list of every app on the dock, in dock order
  (`kaleo_core::apps::Arranger`, pure logic, unit tested). A new pin goes
  after the pin before it in settings; a newly running app that is not
  pinned goes last; an app that leaves the dock leaves the list. A drag or
  Alt+Shift+arrow moves an app in it (`Command::Drag`), and the pins are
  then saved in the order they show. The dock draws the move at once and
  the next app list confirms it.
- **Drag**: the UI does the gesture (`src/dock/useDrag.ts`, geometry in
  `drag.ts`): it waits for Windows' drag threshold (`get_drag_threshold`,
  physical px), captures the pointer and moves the slots through the
  magnify engine's springs, so drag and magnify never fight over one
  transform. The dock window never takes the keyboard from a click, so
  while a drag runs (`drag_started`) the core holds Esc as a hotkey on the
  dock window and lets it go at the drop or the first Esc
  (`ShellEvent::DragEscape`, event `drag-escape`). The drop, cancel or
  keyboard move goes to the core as `drag_app`, which logs it.
- **Window state**: one tracker (`kaleo_core::tracker`, pure logic, unit
  tested) holds the windows, their app, title, minimised state, attention,
  the window in front and the order they were last used. The events below
  feed it, each applied the moment it arrives and reading only the window
  it names; the full window list is read once at start and again after
  Explorer restarts or the PC wakes. The dock's look is drawn from it.
- **Click**: decided from Windows as it is when the click lands. The
  service reads the foreground window and each of the app's windows again
  (`IsWindow`, `IsIconic`), corrects the tracker where it differs (and logs
  that), then decides (`tracker::decide`) as `docs/dock-behaviour.md`
  says: start, bring forward, minimise, show the previews (several
  windows) or, with Ctrl, the next window. A minimise or restore the dock
  asked for and Windows has not carried out yet counts as done for up to
  1 s, so quick clicks act on the state the click before left. Each click
  is logged at info ("apps: click": app, what was in front, the decision,
  the result).
- **No activation**: the dock window is `WS_EX_NOACTIVATE` and answers
  `WM_MOUSEACTIVATE` with `MA_NOACTIVATE`, as the taskbar does, so a click
  never makes it the active window. When it minimises the app in front,
  Windows hands the front to the next app, never to the dock. It takes the
  keyboard only for its shortcut and for a menu opened from the keyboard.
- **Starting**: an app started from the dock is marked starting
  (`kaleo_core::apps::Starting`) until it has a window more than when it
  was started, or for 10 s. The slot pulses (opacity only; a steady dim
  with reduced motion) and reads "starting", and plain clicks on it are
  ignored meanwhile, so a slow app is not started again and again. Shift or
  middle click still starts another copy. A one-shot timer ends the state
  at 10 s; nothing polls.
- **Attention**: a flashing window marks its app until the window comes
  to the front. The slot uses the Figma Attention state's soft accent glow
  and tinted well, with a wider dot, never an outline: a crisp accent line
  is the keyboard focus ring.
- **Keyboard and screen readers**: Ctrl+Win+Alt+D focuses the dock,
  and Win+Alt+D where Windows doesn't keep it for its clock
  (`kaleo_core::win::hotkey`, `RegisterHotKey` on its own thread; the log
  says which it got). Focus lands on the app in front, else the first app; Tab and the
  arrow keys move, Enter opens, the menu key or Shift+F10 opens the menu.
  The dock is a landmark named "Kaleo Dock" holding a list named "Apps";
  each app is a button in a list item, named for its app, window count and
  state ("Telegram, 1 window, wants attention"). WebView2 hands this to UI
  Automation, so Narrator reads it.
- **Menu**: recent files where Windows keeps them for the app
  (`IApplicationDocumentLists`), the app, pin or unpin, close the window(s).
  Shift+right-click on a running app opens the window menu instead
  (restore, minimise, maximise, close).
- **Not in v1**: taskbar badges and progress. Windows has no public API
  for them (`ITaskbarList3` is read only by Explorer; reading it means
  hooking Explorer, which we never do). The attention state (a window
  flashing) is built. After v1 a short read-only test checks whether UI
  Automation on the hidden taskbar can read badge counts, with no hooks or
  injection; they come back only if that is reliable.

Events it follows (no polling):

| Windows event | What happens |
|---|---|
| Shell hook: window created, destroyed, activated, flashed, redrawn (title), replaced | The tracker, for that window |
| WinEvent: foreground, minimise start and end, show, hide, destroy, cloak, uncloak | The tracker, for that window |
| Explorer restarted (`TaskbarCreated`), the PC woke | The tracker, from the full window list |
| Settings file changed (pins) | Re-arrange |
| Dock size or display scale changed | Icons made again at the new size |

The tracker changes at once; what the dock shows is sent in one
`AppsChanged` per burst (15 ms after the first change), and only when
something the dock shows changed. A hung app's "ghost" window counts as the
hung window and never gets a slot of its own.

## One copy at a time

The running copy *owns* the named mutex `Local\KaleoDock.Instance` on its
main thread. Ownership, not the mutex existing, is the lock, so:

- Shutdown releases it on purpose, in `RunEvent::Exit`, right after the dock
  has removed its AppBar and restored the taskbar, and before the web view and
  the process are torn down. Left to the process's end, the lock was only
  freed when Windows closed the handle, after WebView2 shut down: about 2 s
  on CI. A new copy started right after a quit waits only for the restore
  (tens of ms).
- Once those steps are done, the app ends its own process
  (`app::end_after_the_steps`) instead of leaving it to Tauri's `exit`,
  which runs the main thread's `thread_local!` clean-up inside `ExitProcess`:
  a window let go of there could end the quit with an exception, after the
  taskbar was back (KD-648). `scripts/ci/exit-check.ps1` fails a job whose
  watchdog saw the app end that way.
- No other process can hold it. A handle opened by the watchdog, a child
  process or a WebView2 process grants no ownership, and ownership is never
  inherited. A copy that dies owning it leaves it abandoned, and the next
  copy takes it at once.
- A starting copy that finds it owned sets `Local\KaleoDock.Show` and waits,
  in the kernel, for whichever comes first: the lock (the other copy was
  exiting) or `Local\KaleoDock.Shown` (it is running and answered). An
  exiting copy no longer answers, so a quick relaunch becomes the new dock.
  With no answer in 3 s (the other copy is still starting), the new copy
  exits.
- The watchdog holds the lock for each restore attempt. A copy starting at
  that moment waits for the restore to finish instead of having its hide
  undone.

## Never without a taskbar

At start the dock takes the taskbar's place in this order (`dock.rs`), so
the bottom of the screen is never empty, however long WebView2 takes to
load the page (seconds on a fresh profile):

1. The watchdog is running. The dock is placed where it will stay, as if
   the taskbar were already gone, and shown over the taskbar. The AppBar
   band isn't claimed yet: Windows would put it above the taskbar.
2. The UI draws a frame while the window is shown. The page can't tell
   whether its window is on screen, so it reports each frame it draws and
   the core counts the second report that arrives after the window was
   shown: the UI began that frame after the window was on screen.
3. Only then is the taskbar hidden and the band claimed. Both give the
   same place, so the dock doesn't move.

If the page never draws, the taskbar is never hidden. CI proves the order
on a fresh install, a cold WebView2 profile and an ordinary start
(`scripts/ci/first-start.ps1`): it grabs the bottom of the screen as fast
as the runner allows and fails on any grab taken with the taskbar down
that shows less than half of the dock's settled picture: nothing there,
an empty window or the dock's backdrop alone. It must see the gap on
23a038c, the build that hid the taskbar as soon as the watchdog was up.

Every exit path is covered by at least one layer, and all layers use the same
idempotent `restore`:

| How the app ends | What restores the taskbar |
|---|---|
| Quit from the dock menu, `--quit` | The app, on `RunEvent::Exit`, before it lets a new copy start |
| Quit while the event loop is held (WebView2 waits, pumping messages, while a web view is made, with no limit) | After 2 s the quit thread posts `QuitNow` to the dock's window, whose hook runs the same exit steps (`app::exit_steps`, at most once) and ends the process with code 0; logged as a warning naming the web views being made |
| Quit and no exit step has started within 5 s (or the steps haven't finished in 10 s) | The quit thread ends the app (exit code 3), logged as an error, "exit: stalled"; the watchdog restores, as after End task. Every CI job fails on that line (`scripts/ci/exit-check.ps1`) |
| Panic (any thread) | Panic hook restores first, then logs (release builds abort on panic) |
| Crash, End task, End process tree, `taskkill /F` | The watchdog. It is started through a short-lived middle process, so it is not in the app's process tree and dies with neither |
| Watchdog killed | The app starts a new one |
| Both killed, power loss | Sign-in safety net: a per-user `RunOnce` value that runs `kaleo-watchdog --restore` at the next sign-in. It exists only while the taskbar is hidden |
| Sign-out, shutdown | `WM_ENDSESSION` restores before the session ends |
| Explorer restart | Explorer brings the taskbar back itself; the app hides the new one again |
| Install over, uninstall | Installer hooks ask the app to quit, kill it if needed, run `--restore`, then stop the watchdog. Always, whatever the uninstaller keeps They end only programs of this account in this Windows session, also when the installer runs as administrator (KD-176), and never a watchdog before the taskbar was seen back or while a dock may still run. |
| Watchdog can't start | The app never hides the taskbar; the dock sits above it |
| The page never draws (WebView2 can't render) | The app never hides the taskbar; it stays where it was |
| The dock's web view can't be made, twice (WebView2 refuses it) | The app restores (a taskbar a killed copy left hidden comes back), tells the watchdog its start is over, says "Kaleo Dock couldn't start. Your Windows taskbar is back." and ends with code 1 |
| The start hangs: no dock drawn and no license window within the start limit (WebView2 never answers, and the UI thread waits on it for good, KD-065) | The watchdog. The app makes a named event before it starts the watchdog (`Local\KaleoDock.Settled.<pid>.<created>`) and sets it once the dock has drawn or the license window runs instead; the watchdog waits on it beside the app's process handle, without polling. The limit is 60 s, counted from when the watchdog begins to watch: the app starts it once it holds the instance lock, so a previous copy (the restart after a license key) has ended by then, and the taskbar is on screen the whole time (KD-122). It is 20 s when the journal says the taskbar is hidden or can't be read (a dock and its watchdog were both killed), as the user has no taskbar meanwhile. At the limit it ends the app (exit code 0x4065), restores, and says the same in a message of its own. One web view took 9 s on a CI runner; each step of a start logs how long it took (`startup mark ... took_ms`). CI: `taskbar-safety.ps1`, a start that hangs where the dock is built (`start-hang`) and one with WebView2 blocked, each after both were killed with the taskbar hidden; the taskbar must be seen within 30 s |

The rules in `taskbar-guard`:

1. The original state goes to a journal on disk before anything changes.
2. A journal from an earlier run is never overwritten: after a crash the live
   state is ours, not the user's.
3. Restore shows the taskbar first, then puts auto-hide back, both in
   Explorer (`ABM_SETSTATE`) and where Windows saves it for the user
   (`StuckRects3`, byte 8, which Explorer reads back when it starts or
   reloads its settings). It writes the saved copy only to put the user's
   own value back, and only if it differs. The journal is then marked
   restored, not deleted.
4. The watchdog verifies the restore: it checks the live and saved values
   after 1, 3 and 5 s, sets the value again if Windows changed it back (and
   logs that loudly in `watchdog.log`, which Copy diagnostics includes), and
   deletes the journal only after three checks in a row held. Until then the
   journal carries the user's original forward: a dock that starts meanwhile
   reads the original from it, never the live value, which may be ours or
   one Windows changed. A failed restore keeps the journal for the next try.
   A restore counts as verified only when auto-hide held AND the primary
   taskbar was seen on screen; no taskbar window yet is not verified either.
   A show is only posted to Explorer, so when the restore doesn't see the
   taskbar within 2 s the watchdog looks and asks again, a quarter second
   first and each gap twice the last up to 8 s, for at least a minute
   (`ShowRetry`), and `finish` refuses while it is not on screen. Until it
   is seen the journal and the sign-in safety net stay; if it never is,
   `--restore` fails. The uninstaller reads that: it asks once more, and if
   that fails too it keeps `kaleo-watchdog.exe`, the safety net and the
   journal, so the next sign-in shows the taskbar (the one case where an
   uninstall leaves a file behind). CI judges "back" with a program of its
   own (`scripts/ci/TaskbarSeen.cs`) that asks Windows what is on screen at
   the bottom edge, right after every safety case's ending and before the
   harness restores anything itself, and freezes Explorer for 10 s while
   the dock ends (and for 15 s during an uninstall) to prove the journal
   and the net stay.
   A whole restore holds the restores' turn (`RestoreTurn`), so restores
   run one after another and a busy instance lock means a dock, never a
   restore: a `--restore` that finds one under way waits for it, then
   restores and verifies itself and returns that (KD-032). A restore that
   fails, an auto-hide call Windows refused included, is tried again on
   the same growing gap for at least a minute, and one that isn't verified
   arms the sign-in safety net again before it ends, as Windows deletes a
   `RunOnce` value before running it (KD-033). The uninstaller counts only
   "0" from `--restore` as seen: nsExec's "error" and a missing watchdog
   are not. A start that shows no dock (the trial over, a key to check)
   restores first when the journal says hidden (KD-034).
5. After an unexpected end (End task, a crash: any exit code but 0) with
   the user's auto-hide on, the watchdog also shows the taskbar for 3 s,
   by moving its window to where Explorer shows it on hover, then back.
   Otherwise the restored taskbar is back but hidden, and the screen's edge
   looks empty. The setting is not touched, and if the pointer is on the
   taskbar when the 3 s end, Explorer hides it as usual.
6. A corrupt journal (read, and not JSON or of an unknown version)
   restores to a pinned, visible taskbar. A journal that is there but
   can't be read (another program holding it) is not corrupt (KD-080):
   every read of it tries again for up to 1 s (`read_patiently`), and if
   it still can't be read the restore shows the taskbar, leaves auto-hide
   alone, keeps the journal and the safety net, and fails
   (`JournalUnreadable`), so the watchdog tries again, for at least a
   minute, until it can. A hide refuses to start on one, as the live
   setting may be one an earlier run set. Before, a journal held for a
   moment at a Quit switched the user's auto-hide off for good.
7. Restorers skip if a Kaleo Dock instance is running (it owns
   `Local\KaleoDock.Instance`), so a late watchdog can't undo a new instance.
   They hold the lock while they restore, so a new instance can't start
   halfway through one.

What we change in Windows, all undone on every path above: taskbar auto-hide
(Explorer's own setting), the primary taskbar window's visibility, and the
`RunOnce` value. Secondary-monitor taskbars are never hidden (they follow the
global auto-hide setting); per-screen docks come later.

## A part that can't be drawn

React empties a whole window when one component throws. So each desktop
widget, each widget tile, each tray tile, each state of the Island and each
popup stands in a `Guard` of its own (`src/fault`), and so does every page. A
widget's card or tile then says it couldn't be shown and has Try again; the
Island, the tray and a page try again by themselves, after a second and then
ever longer, up to a minute. A new view from the core tries again too. The log
gets one line, which part it was and why, at most three times for the same
fault. What an error quotes is left out of it (`kaleo_core::fault`), as that
can be a note or an event's title.

## IPC contract

- Declared once in `src-tauri/src/ipc.rs`: commands and events with typed
  payloads. `src/ipc/bindings.ts` is generated (`pnpm ipc`) and a test fails
  if it is stale.
- Each command must be listed in `src-tauri/build.rs` and granted per window in
  `src-tauri/capabilities/`. The dock window can call its own commands
  (placement, menu, apps, Start, show and hide previews, drag); the previews window only
  its own (focus or close a window, scroll, say a layout is painted, hover);
  the menu window only its own (read the menu, say it is painted, choose).
  All can listen to events; nothing else.
- Strict CSP, no remote content, `freezePrototype`, no global Tauri object.

## Design tokens

Two sources, one generator (`pnpm tokens`, `scripts/gen-tokens.mjs`):

- `design/tokens.json` is the Figma export (file `z9CWaJptH31WsgsGn3m8hi`,
  handed over in `design-handoff/tokens/`), copied byte for byte: every
  collection, mode, text style and effect style. Replace the file with a new
  export; never edit it.
- `design/app-tokens.json` holds only what Figma has no variable for: the
  dock's geometry (heights, gaps, inset, radius) and motion. For now also
  `marksOnLight`, what accent/mark is in the light tone per Scene, until
  Figma has those.

A CSS name in both is an error, so a value lives in one place and the app
can't drift from Figma. The generator writes `src/styles/tokens.css`,
`src/design/tokens.ts` and `crates/core/src/tokens.rs` (dock geometry, the
tone inks and fills, and the Clear/Surface shadow, for the AppBar, the
window and the shadow bitmap). CI regenerates them and fails if they differ.
The generator refuses `#FFFFFF`; a test scans the UI for it too.

Modes are attributes, as in Figma: `data-scene`, `data-tone`,
`data-surface` (Glass, Guard, Solid) and `data-context` (App, Site). The
defaults (Desktop, Light or Dark as Windows says, Glass, App) sit on
`:root`, so an attribute on the root element wins. An alias into a
primitive is written out; an alias into another collection stays a `var()`.
Because a `var()` in a custom property resolves where it is declared,
Surface and Context, which alias Tone, are declared again on every element
with its own `data-tone`. The Scene goes on the root element: every page
follows the one that is on (`src/scenes/follow.ts`), "desktop" with none.
Each accent reads differently over a wallpaper, so a switch also makes the
dock and the widgets look again whether their texts can be read
(`glass::scene_on`).

## Scenes

`kaleo_core::scenes` has the rules, `src-tauri/src/scenes/win.rs` puts one
on. What is on screen is always the settings' own `apps.pinned` and
`widgets`, so few other parts need to know about Scenes, and a change made
while one is on is that Scene's. A switch puts both away under the Scene
that was on (or as the user's Desktop) and takes out the next one's, in one
write of settings.json by its one writer. Only once that is saved is it
given to the apps service, the widgets, Do Not Disturb and the pages
(`SettingsWriter::change_now`). If it can't be saved, what was on stays on,
and a toast and the Scenes page say so. Every other change that can't be
written (a full disk) is kept by the writer and tried again after 1 s, then
ever longer up to every 30 s, and once more at the quit. It counts meanwhile:
the dock and the Settings window read the settings through
`settings_write::read`, which has it. After 5 s the user is told, once, in a
toast (KD-163).

- **A change carries its Scene.** Pins are changed on the apps thread and
  widgets on the main thread, and both hear of a switch a moment after it is
  saved. A list to save says which Scene it is of (`save_pins`,
  `save_widgets`), and one for another Scene than the one that is on changes
  that one only. Shown again before its last change was saved, a Scene keeps
  the change (`scenes::Changes`).
- **Widgets put away aren't removed.** Their numbers are never given to
  another widget (`WidgetLayout::above`), what they keep stays, and those
  that ring, remind or tint the screen go on, unseen, as one that waits for
  room does.
- **Do Not Disturb** is Kaleo's own change (`Origin::Auto`), so every way out
  puts it back. Leaving the Scene does too, unless it was on before or the
  user has switched it since (`SceneQuiet`), or a Smart moment still wants
  it: then it stays on and is the moment's (`moments::holds_quiet`). A
  moment that ends in a Scene that wants it leaves it to the Scene in turn.
  Switched off by hand in a Scene, it stays off until that Scene is left,
  also after a restart (`quietOff`). Windows' first good answer after the
  start, which can take minutes, is not taken for the user's switch.
- **The first time** a Scene turns on it gets what the site shows for it
  (`scenes/begin.rs`): its widgets, and in the dock its apps that the Start
  menu lists, with the user's own pin of one where there is one. An app is
  found by its name, by its name with something in brackets behind it ("OBS
  Studio (64bit)"), or else by its program or AUMID. The Start menu is listed
  on a thread of its own; until the list is there, the Scene has a copy of the
  Desktop's apps and remembers it (`Scene::given`), also over a restart. It
  gets its own once the list comes, unless the user has changed its pins by
  then. With none of its apps installed it keeps the copy.
- **Widget numbers** are given out by `widgets::take_numbers` alone, for the
  user's new widgets and for those a Scene starts with, so two made at the
  same moment never share one.
- **Keys** are `RegisterHotKey` ones, held on the widget shortcuts' thread,
  which sleeps until a press. They are given back while a full-screen app
  is in front. One that another app has is shown as such in Settings.
- **An open menu** closes with a switch. "Pin to dock" and "Unpin from dock"
  are for the Scene the menu was opened in (`scenes::Pins::change_in`), and a
  click still on its way when the menu goes counts (`kaleo_core::menu::PutAway`).
- **By themselves** (`kaleo_core::scenes::auto`): with an app, at a time, and
  Game with a full-screen game, until the game closes. A game goes before an
  app and an app before a time. Of two alike the one that began last wins;
  their order is saved (`ScenesSettings::began`), so it also does after a
  restart (KD-118), and what is new at the start began after those. What was
  on before is saved
  (`ScenesSettings::back`) and comes back after the last reason ends, also
  after a restart. A switch by hand wins until the reason has ended and
  begun again, also after a restart (KD-109): what it turned down is saved
  with its reason (`ScenesSettings::turned_down`: the app, the game, or when
  that day's hours began, `kaleo_core::hours`), counts at the start only
  while that same reason still holds, and goes from the file once it has
  ended. An app is known by its program and its AUMID together, with the pins
  of every place (`scenes::open`): the dock's own key for it depends on the
  pins that are shown, so it changes with the Scene (KD-117). And whatever a
  reason does, a Scene that turned itself off doesn't turn itself on again
  for the same one within a minute (`auto::REST`). One that is gone within
  ten seconds twice in a row isn't tried again until its reason has been gone
  for a minute. One thread sleeps until the dock's list of apps changes or a
  full-screen app comes or goes; it looks at the clock, once a minute, only
  while a Scene has a time. A game is one that a store or Windows' own game
  list on this PC knows, or one that Windows says draws the whole screen.

## Files on disk

Everything lives in `%LOCALAPPDATA%\KaleoDock`. An update keeps everything.
An uninstall keeps what the user made and removes what comes back by itself;
its first page says so. The "Also remove my settings" checkbox there (or
`/DELETEAPPDATA`) removes the whole folder.

| | Uninstalled and installed again |
|---|---|
| Settings, widgets and their places, Scenes, pins, the shelf, alarms, Smart moments, the lists widgets keep, the app times (`usage.json`), the last songs (`played.json`) | Kept, each in its file here; the uninstaller names the last two |
| What the user put into widgets (notes, cities, times, commands) | Kept: the web storage, `WebView2\EBWebView\Default\Local Storage`, a few KB. The rest of the profile goes |
| The license key | Kept, and the start after a reinstall takes the PC's spot back |
| Start with Windows | The entry in Windows goes. If it was on, the empty file `start-with-windows` says so, and the next start puts it back |
| Start with Windows, first time | A first install turns it on once, when its dock has drawn for the first time (KD-584, `crates/core/src/first_install.rs`). The empty file `first-install`, made before the first settings and never beside any that are there, says that it is still to do; it goes before the entry is made, or when the user uses the switch. So an update and a reinstall that kept the settings never turn it on, and "Also remove my settings" makes the next install a first one. An entry Windows' Startup page has turned off is never touched |
| Downloaded wallpapers | Go. A picked one is downloaded again when its Scene is on, and the Scene's own shows until then. The desktop's own is the user's, in Pictures |
| Accounts connected in widgets, and the calendar's secret link (KD-296) | Go, from Windows Credential Manager and from `calendar.json`; the uninstaller says so. If another program holds that file it is emptied, or marked with `calendar.removed` as the app does it |

What widgets hold has to be read by every later version. One entry of each
kind, as written in December 2026, is in
`src/widgets/fixtures/kept-2026-12.json` and never changes
(`src/widgets/kept.test.ts`), as the files of old settings versions are in
`crates/core/src/settings/`. The storage belongs to the pages' address: a
change of it (`useHttpsScheme`) would empty every widget.

| File | Written how |
|---|---|
| `settings.json` | Version 7 (v2 gained the `dock` section: size and "Keep windows clear of the dock"; v3 the `apps` section: pinned apps, and whether the taskbar's pins were copied in; v4 copies packaged pins in again; v5 the clock's `clockSeconds`; v6 the tray tiles' `trayOrder`; v7 `trayIcons`: which of other apps' tray icons show in the dock and which in Hidden icons, by program). Migrated on load, atomic write (temp file, flush, rename). What the file and this build don't share costs only itself, whatever the versions say (KD-077, KD-078; `crates/core/src/settings/known.rs`): a missing field has its default, an unknown field is kept in the file and not used, a value that can't be read has its default with a line in the log, and a pin or widget that can't be read stays in the file, not shown. Unknown fields are found by `deny_unknown_fields`, so every struct in the settings needs it; a new field needs only its default, and a version step only if an older file should get something else. Only a file that isn't JSON is damaged. It is kept as `settings.corrupt-<time>.json` and `settings.last-good.json` takes its place: the file as it was at the last start or clean Quit that read all of it (at a Quit after the last write, and never by a run that couldn't read it). Defaults are used if that is bad too (KD-079). Either way the user may have had widgets that aren't in what was loaded, so nothing widgets kept is deleted, at that start or later: `lostWidgets` in the file is the highest number they can have had, `WidgetsView::forget` is false while it is there, and new widgets are numbered above it (`LoadOutcome::unseen`). Such a run saves as ever: only `LoadOutcome::not_kept` says that one doesn't, for the toast (KD-090). A file another program holds is tried for three seconds at the start and a quarter of a second for a change. One that still can't be read at the start is left alone (KD-062): that run uses defaults and saves nothing. A toast says so once, and what widgets, alarms and pages kept of the user's isn't forgotten either (`WidgetsView::forget`). Alarms that were set ring in that run too, from `alarms.json`, which it leaves as it is. In a run on a newer version's file every kept alarm rings and stays kept, also one of a widget this version can't see (KD-063). `alarms.json` has the same rule for itself: a start tries it for three seconds and then writes nothing to it in that run. What couldn't be read is said in one toast, whichever files it was (`not_read.rs`); without `alarms.json` the Alarm widgets' own lists still ring, only the missed ones aren't known. A file from a newer version is never overwritten and never taken as damaged: a copy is kept as `settings.v<version>.json`, and every field this version knows is used, so the pins and widgets stay. What it can't read is left out as above. Each version step is checked against `crates/core/src/settings/v12.json` (KD-048), and the files of every branch against this build (`settings/store/tests.rs`). |
| `taskbar-journal.json` | Atomic write; exists only while the taskbar is hidden |
| `alarms.json` | The alarms to come and the ones missed. The same atomic write as the settings, flushed to the disk; no file when there are none. A damaged file (cut short, empty, zeros, a value this build doesn't know) keeps every alarm that can be read, is copied to `alarms.corrupt-<ms>.json` before anything is written over it, and says so in one toast; a file with more in it from a newer version is copied without one (KD-127, `src-tauri/src/local/ring/file.rs`) |
| `widgets.json` | A copy of what widgets keep in the pages' storage (notes, to-dos, timers, cities, a repository, feeds, saved links), as that can't say when the disk is full. Each entry has its time; the dock's page puts the two together at each start and the newer one counts. Written 0.4 s after a change with the same atomic write; one that fails is tried again after 2 s, then ever longer up to 30 s, and the widget says "Not saved yet." until it is written. One another program holds is read later and merged, never written over unread; a damaged one is kept as a copy. The log gets the kind of error and how many entries, no keys and no text (KD-163, `src-tauri/src/local/saved.rs`) |
| `logs\kaleo.log`, `logs\watchdog.log` | Rotating, 1 MB x 4 and 128 KB x 2. Local only. "Copy diagnostics" in the dock menu copies the last 200 lines, versions and settings, with the user's profile path masked |
| `WebView2\` | The shared WebView2 profile, with what the user put into widgets in its web storage |

## Quality gates (CI)

Linux: rustfmt, clippy `-D warnings` with pedantic, no `unwrap`/`expect`/
`panic` outside tests, one unsafe operation per block with a `SAFETY` comment,
`cargo test`, `cargo deny`, generated files current, `tsc` strict, ESLint
strict type-checked, Vitest.
Windows: clippy and tests for the Windows code, NSIS installer, the taskbar
safety tests on a real desktop, the installer pages, the apps (open, click,
previews, menu, pin, close) driven with real mouse input and read through UI
Automation, the dock behaviour matrix (every scenario in
`docs/dock-behaviour.md` 20 times, no failure allowed), design shots at 100%
and 125% over light and dark wallpapers, the page process recycle (5 in a
row, the dock drawn from the unlock on), and the measurements above.

## Other taskbar tools

Kaleo Dock hides the Windows taskbar with Windows' own calls (auto-hide
and `ShowWindow`), and keeps it hidden with an `EVENT_OBJECT_SHOW` hook. It
never touches another tool's settings or windows. Tools that restyle the
taskbar rather than hide it run alongside it.

- **TranslucentTB** (the owner uses it): it restyles the taskbar from
  inside Explorer. CI fetches its latest release and runs every taskbar
  safety test a second time with it running (job "Taskbar safety tests,
  alongside TranslucentTB"): quit, End task, the process tree killed, a
  killed watchdog, both killed, a panic, an Explorer restart, auto-hide
  kept, the reserved band at every scale, uninstall. Two more tests: with
  the dock running the taskbar stays hidden for 20 s (no stretch on screen
  over 0.5 s, and the dock never has to pause its re-hide), and it stays
  hidden while TranslucentTB quits and starts again.


## License: a paid key is never lost, and never "the trial ended"

A key's token is good for 30 days offline. Once it runs out, or is gone
after an uninstall, the saved key is its own state (`Standing::KeyToCheck`),
never the trial's end (KD-017, KD-038). At start the dock stays off and the
license window opens; the site is asked straight away, then every 30 s, and
when it confirms the key the dock starts by itself. While the dock runs, a
token that runs out is checked once; if that doesn't help, the dock quits to
that window, with the taskbar back.

**Pauses.** Every answer that leaves no usable token, and no answer at all,
goes through `stuck()`: it notes when (an `Instant`, so putting the PC's
clock right doesn't stop the tries) and what is in the way. The next ask is
30 s later with the dock held back, an hour later while it runs (KD-035,
KD-042).

**What the window says** (`LicenseTrouble`): no connection; the PC's clock is
wrong (the token is good by the site's `Date`, not by this PC's clock); the
key is on 3 other PCs, with the key field and Try again (KD-039); the license
can't be saved; the site doesn't know a key that worked here ("We couldn't
confirm your key", with Try again, the support address and a way to type
another key); this PC was taken off the key; the key is no longer active,
with the support address; the license was refunded, only where the site says
`"reason": "refund"` beside `revoked`; the user
released this PC; the license can't be read. In all of these, and wherever
`LicenseView.paid` is set, nothing offers to sell a license and nothing says
that the 7 days are up, the trial's reminder included. No price is shown
anywhere in the app (KD-044).
A typed key also has its own words for a refund, and for a site that
answered but couldn't say (429, 503, any other error): "busy", never "can't
reach" (KD-099). A Wi-Fi login page in the site's place still counts as not
reached. With neither file readable, nothing in the app counts trial days,
says the trial is over or shows the trial's reminder (KD-102).

**What ends a saved key** (`kaleo_core::license::held`). Only the site's
`revoked`, or `not_activated` with `"reason": "support"` beside it: support took
this PC off the key, so the user types it again (KD-040). `revoked` turns the key off and leaves it
here without its token, because a payment that was disputed can end well: the
site is asked once a day, after 90 days once a week, and once it sends a token
the dock starts by itself. Why it went is kept (`Gone`) and said until
a key is typed. Every other answer keeps the key and the token, `invalid_key`
too (KD-137): the key worked here, and a site with a restored backup or a
wrong database would say that to every customer at once. The site is asked
again after the usual pause and the token's 30 days run. If they run out, the
dock goes off as after 30 days offline, and the key is asked for again by
itself. For a key that is being typed, `invalid_key` means a wrong key. `not_activated` alone means that this PC has no spot, and not why: an uninstall
freed it, or another Windows account of this PC did, which has the same device
ID (KD-161). The app then sends `activate` in the same check. With a spot free,
nothing is seen of it. With none, the token goes, the key stays, and the window
says that the key is on 3 other PCs until one is free. Every check starts with
`validate`, also after a reinstall, so a PC that support took off never takes
its spot back by itself.

"Release this PC", and the uninstaller, take the spot for free only when the
answer has `released`, `true` or `false` (this PC had no spot any more). An
empty 200 frees nothing: the key stays.

`license/held/lives.rs` plays whole customer lives against 28 kinds of wrong
answers, each once, for a day and for 40 days.

**The file** (`kaleo_core::license::store`). `license.json` and a second copy,
`license.copy.json`, both protected for the Windows user:

- A save counts once the file reads back as written; then the copy is
  written. A save that fails is tried again every 30 s without asking the
  site, and no new copy of the app starts before the file has the license
  that copy would read (KD-036).
- Only "file not found" is a new install. Any other failure is tried again
  for 3 s, then the copy counts. With neither readable the dock runs on a
  trial in memory, the files are tried again each minute, and nothing is
  written over them until a key is typed (KD-037). The license window opens at
  every such start and asks for the key, because a paid key may be in there (a
  Windows password reset by an administrator makes both unreadable). A typed
  key writes both files anew. The trial in memory ends after 7 days like any
  other: no file can say so, so the new copy of the app is told with
  `--trial-over`. A start by hand after that begins a new one (KD-060). If the file is missing but the copy
  holds a key, the key is taken from the copy.

**The end waits for a full-screen app** (`license::held::Hold`, KD-282). When
the trial is over, or the 30-day check failed, the dock goes and the license
window comes up, but not over a game, a film or a slide show:
`cover::fullscreen_in_front` is asked every minute, for 4 hours at most.
Nothing else delays the end, Do not disturb neither. While it waits, the
license window says that the dock stays until then, not that it starts by
itself (`STILL_ON` in `LicenseWindow.tsx`).

**The days left are the hours left, rounded up** (KD-288): 7 at the start. In
the last 24 hours the time stands in their place, "Ends today at 18:40". The
reminder comes with 48 hours left and once more with 24.

**At sign-in (KD-584).** Started by Windows (`--at-sign-in`) with the trial
over and never a key here, the license window opens once. `endShown` in
`license.json` keeps that it was on screen, from whatever start. After that
such a start shows nothing: it puts back what an ended copy may have left
(the taskbar, a wallpaper) and quits (`license::Start::Quiet`). A start by
hand meanwhile opens the window and it stays. With a key, or after one,
every start is as above.

**Clock.** The trial and the token are judged by the latest time this PC has
seen, so days that passed don't come back. A clock that is held back does
stretch both; accepted for version 1 (KD-041). A clock that was ahead for a
moment can end the trial too early: once it is right again, "Your 7 days are
up" says to write to us (`Held::ended_by_a_jump`).

CI: the License path job runs the bench build against a stand-in for the site
(`crates/core/examples/license_server.rs`, a test key) through 18 cases;
`scripts/ci/license-path.ps1` lists them.
