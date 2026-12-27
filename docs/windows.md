# The app's windows

Every top-level window Kaleo Dock creates, what Windows actually has for it,
and why the owner's four glitches happened. Read before adding a window or
touching how one is created, shown, clipped or activated.

The tables are read back from Windows on GitHub's Windows Server 2025
runner by `scripts/ci/windows.ps1` (job `window-probe`): `GetWindowLongPtr`
for the styles, `GetWindowRgn`, `DwmGetWindowAttribute` and a real
`WM_NCHITTEST` sent along the dock's top edge. Nothing here is quoted from
the code. The glitches were recorded by `scripts/ci/glitches.ps1` (job
`glitch-watch`), which grabs every composed frame while it repeats what
the owner did.

## The rule

Every window of ours is made by one path:

- web view windows (dock, popups, warm-up, bench): `src-tauri/src/surfaces.rs`
  builds them, and `build` hands each one to `frameless::adopt`;
- native windows (both shadows, the apps listener): `frameless::adopt`
  right after `CreateWindowExW`.

`crates/core/src/win/frameless.rs` gives a window this shape and keeps it
for its whole life:

| | What it is | Why |
| --- | --- | --- |
| Style | `WS_POPUP`. Never `WS_CAPTION` (`WS_BORDER` + `WS_DLGFRAME`), `WS_THICKFRAME`, `WS_SYSMENU`, `WS_MINIMIZEBOX`, `WS_MAXIMIZEBOX`, scroll bars | With none of them Windows has no caption, frame or button to draw, by any path |
| Ex style | `WS_EX_TOOLWINDOW` + `WS_EX_NOACTIVATE`. Never `WS_EX_WINDOWEDGE`, `CLIENTEDGE`, `STATICEDGE`, `DLGMODALFRAME`, `APPWINDOW` | Out of Alt+Tab and the taskbar; a click never activates it |
| `WM_NCCALCSIZE` | 0: the whole window is client area | Nothing outside the content |
| `WM_NCPAINT`, `0xAE`, `0xAF` | 0, never reach `DefWindowProc` | No frame or caption painted |
| `WM_NCACTIVATE` | default with `lParam = -1` | State recorded, nothing repainted |
| `WM_NCHITTEST` | default, then any caption, button, border or sizing code becomes `HTCLIENT` | Never a resize arrow, never a tracked caption button |
| `WM_SETCURSOR` | a frame code (should one arrive) gets the arrow | Same |
| `WM_MOUSEACTIVATE` | `MA_NOACTIVATE` | A click leaves the keyboard where it was |
| `WM_SYSCOMMAND` | size, move, minimise, maximise and the system menu refused | Nothing to size or move |
| `WM_STYLECHANGING` | the new style is corrected before it lands | The window library rewrites styles when one of its flags changes; it can't bring the frame back |
| DWM | non-client rendering off, `ALLOW_NCPAINT` 0, transitions off, corners not rounded, no border colour | The compositor draws no frame, border or show animation either; the content draws its own corners |

At a start the dock comes first (KD-513). The windows a start makes on its
own (the Island, the widgets on the desktop, a toast) wait until the dock is
on screen and Explorer has hidden the taskbar, then come one after another,
each queued once the one before is made, so the dock's own messages pass
between them (`surfaces::after_dock_shown`, `kaleo_core::dock_first`). Made
while the taskbar goes, they would hold the dock's thread when Explorer's
answer comes back, and the band, the move of a full-size window and the
dock's first read behind it (KD-478) would come later. Where Explorer
doesn't answer, they come 1 s after the dock's show. Making a web view holds the UI thread until the
page process has made it, so one made before the dock's first show delays
it: in a start check's start the widgets' and the Island's took 377 ms of
it (170 and 207 ms, between the dock's own and its show), and a work-area
change right after a start once made the Island's in the
middle of it (738 ms with nothing answering, the dock on screen after
2133 ms). A dock that never shows keeps them back for 6 s at most. The
windows the user asks for (Settings, the license) never wait: with no dock
the license window can be all there is.

The license window alone is more like an app's (`frameless::adopt_as`,
KD-350): it doesn't stand above the others, so it can be covered, by the
browser that "Buy a license" opens too. A click on what shows of it brings it
forward (no `WS_EX_NOACTIVATE`, `WM_MOUSEACTIVATE` left to Windows). While no
dock runs it is also `WS_EX_APPWINDOW` and no tool window: it has a button on
Windows' taskbar and stands in Alt+Tab. In every state a second start of Kaleo
Dock brings it to the front.

Keyboard: a menu or a panel that needs typing asks for it (an empty
input event, then `SetForegroundWindow`). The dock's shortcut does the
same. A click never gives it.

- A menu or a panel (`handoff::take`) asks once its page answers. The
  page's own window belongs to the browser's thread and shares its input
  queue with ours, so a browser still drawing the panel would hold the
  dock's thread for as long as it takes (KD-334: up to 843 ms). The page is
  sent an empty message, without waiting; its answer, usually a millisecond
  or two later, starts the handover. If Windows says no, a timer tries
  again, up to five times, 15 ms apart. A panel closed meanwhile takes
  nothing. The log says how it went: `panels: keyboard … waited=… held=…`,
  where `held` is how long the dock's thread stood still, and each step at
  debug (`handoff:`).
- Every web view window gives its focus straight to its page
  (`page_focus.rs`). The window library is left out: on every focus it
  asked Windows for all 256 keys one by one, for key events no page of
  ours uses.

## Inventory

Process `kaleo-dock.exe` unless named. "Activation": whether Windows can
make it the active window, and who does.

### Before: 787ee74 and a8139d3 (both the same here)

| Window | Class | Style, read back | Ex style, read back | DWM, read back | `WM_NCHITTEST` | `WM_NCCALCSIZE` | `WM_NCACTIVATE` | `WM_ACTIVATE` | Activation | Owner | Z band |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Dock "Kaleo Dock" | `Tauri Window` | `0x14CB0000` VISIBLE CLIPSIBLINGS **CAPTION** (BORDER+DLGFRAME) **SYSMENU MINIMIZEBOX MAXIMIZEBOX**; an overlapped window, not `WS_POPUP`; no THICKFRAME | `0x08000198` TOPMOST ACCEPTFILES TOOLWINDOW **WINDOWEDGE** NOACTIVATE | region at rest (`0,16-960,86`, glass and lift room) with **non-client rendering off**; hovering, 787ee74 dropped the region (rendering back on), a8139d3 kept a complex one (off); corners default, no backdrop, immersive dark 1 | the window library, then `DefWindowProc`: `HTCLIENT` at every point probed (not resizable) | the window library: 0 (frame has no area) | the window library records focus, then `DefWindowProc` (**paints the caption** where non-client rendering is off). Also called directly, past every subclass, by the window library's `set_theme` (TRUE then FALSE) | subclass notes it | Not by a click (`MA_NOACTIVATE` in a subclass); the dock's shortcut | none | topmost; its shadow right below it |
| Popup, one window for every popup | `Tauri Window` | `0x14CB0000`, same as the dock | `0x08000198`, same | rounded or clipped region whenever shown (**rendering off**); corners default, no backdrop, dark 1 | as the dock: `HTCLIENT` | 0 | subclass passed `-1` for messages; the direct `set_theme` calls still reached `DefWindowProc` | inactive: closes a menu or panel | Not by a click (`WS_EX_NOACTIVATE`); menus and panels take the keyboard on purpose | none | topmost; its shadow right below it |
| Dock shadow | `KaleoDockShadow` | `0x94000000` POPUP VISIBLE CLIPSIBLINGS | `0x080800A8` TOPMOST TRANSPARENT TOOLWINDOW LAYERED NOACTIVATE | rendering off (layered) | `DefWindowProc`; transparent to the pointer | default (no frame) | default (no frame) | none | Never | none | topmost, directly below the dock |
| Popup shadow | `KaleoGlassShadow` | as the dock shadow | as the dock shadow | as above | as above | default | default | none | Never | none | topmost, directly below the popup |
| Apps listener | `KaleoDockApps` | `0x84000000` POPUP CLIPSIBLINGS, never shown | `0x00000080` TOOLWINDOW | none | default | default | default | none | Never shown | none | none (hidden) |
| Event target | `Tao Thread Event Target` | `0x94000000` POPUP VISIBLE, 16x16 | `0x080800A0` TRANSPARENT TOOLWINDOW LAYERED NOACTIVATE | none | default | default | default | none | Never | none | normal, fully transparent; the window library's message window |
| Warm-up (installer only, `--warm-up`) | `Tauri Window` | as the dock | as the dock | as the dock | as the dock | 0 | as the dock | none | Never shown | none | never shown |

Not ours to style, listed so nothing is missed:

- WebView2's processes (browser, GPU, renderers, crash handler): hidden
  `Chrome_WidgetWin_0` message windows, one hidden
  `Chrome_WidgetWin_0` with a full frame at `104,104` that is never shown,
  and Windows' `Default IME` and `MSCTFIME UI` windows. Each web view's
  content is a child window (`Chrome_RenderWidgetHostHWND`) inside one of
  ours, so our shape covers it.
- The watchdog (`kaleo-dock-watchdog.exe`) is its own process and creates
  no window.

Read back from run 49759396857, job `window-probe`.

### After: this branch

| Window | Class | Style, read back | Ex style, read back | DWM, read back | `WM_NCHITTEST` | `WM_NCCALCSIZE` | `WM_NCACTIVATE` | `WM_ACTIVATE` | Activation | Owner | Z band |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Dock "Kaleo Dock" | `Tauri Window` | `0x94000000` POPUP VISIBLE CLIPSIBLINGS | `0x08000098` TOPMOST ACCEPTFILES TOOLWINDOW NOACTIVATE | region (glass, and magnified icons while hovered); non-client rendering off; corners not rounded (1); no backdrop; dark 1 | `frameless`: any frame code becomes `HTCLIENT`; read back `HTCLIENT` everywhere | 0 | default with `-1`: nothing painted. The window library's direct `set_theme` calls reach `DefWindowProc`, which has no caption to paint | subclass notes it | Not by a click (`MA_NOACTIVATE`); the dock's shortcut | none | topmost; its shadow right below it |
| Popup, one window for every popup | `Tauri Window` | `0x94000000`, same | `0x08000098`, same | rounded region when shown; as the dock | as the dock | 0 | as the dock | inactive: closes a menu or panel | Not by a click; menus and panels take the keyboard on purpose | none | topmost; its shadow right below it |
| Dock shadow, popup shadow | `KaleoDockShadow`, `KaleoGlassShadow` | `0x94000000` POPUP VISIBLE CLIPSIBLINGS | `0x080800A8` TOPMOST TRANSPARENT TOOLWINDOW LAYERED NOACTIVATE | corners not rounded (1); otherwise as before | `frameless`, and transparent to the pointer | 0 | `-1` | none | Never | none | topmost, right below their window |
| Starting card (not yet read back by `window-probe`) | `KaleoDockStarting` | as the shadows | as the shadows | as the shadows | `frameless`, and transparent to the pointer | 0 | `-1` | none | Never | none | topmost; only in a slow start by hand, gone before the taskbar is hidden |
| Apps listener | `KaleoDockApps` | `0x84000000` POPUP CLIPSIBLINGS, never shown | `0x08000080` TOOLWINDOW NOACTIVATE | corners not rounded (1) | `frameless` | 0 | `-1` | none | Never shown | none | none (hidden) |
| Event target | `Tao Thread Event Target` | unchanged: the window library's own message window, already a pop-up with no frame | unchanged | none | default | default | default | none | Never | none | normal, fully transparent |
| Island "Kaleo Dock Island" (step 8, not yet read back by `window-probe`) | `Tauri Window` | as the popup (made by `surfaces.rs`) | as the popup, plus TRANSPARENT LAYERED: the pointer passes through it (`set_ignore_cursor_events`); the compact level has nothing to press | as the dock, no region: the page draws the pill and its shadow | as the dock | 0 | `-1` | none | Never | none | topmost; shown only while something is live, hidden behind full-screen apps |
| Warm-up (installer only) | `Tauri Window` | as the dock (made by `surfaces.rs`) | as the dock | as the dock | as the dock | 0 | `-1` | none | Never shown | none | never shown |

Read back from run 49767635073, job `window-probe` (11c311b): at rest,
hovering File Explorer and with the battery's panel open. Every window of
ours now reads `WS_POPUP` with no frame style, and `TOOLWINDOW` +
`NOACTIVATE` with no edge. The WebView2 windows and the watchdog are as
before.

### Peek (step 13, not yet read back by `window-probe`)

Two windows of `kaleo_core::win::peek`, made when Peek starts (the pointer
rested 500 ms on a preview) and destroyed when it ends, so none exists at
idle. Neither is ever activated, and every other window, the peeked one
included, is only read: nothing is set on another app's window.

| Window | Class | Style | Ex style | DWM | `WM_NCHITTEST` | Activation | Owner | Z band | Lifetime |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Peek surface "Kaleo Dock peek" | `KaleoPeek` | POPUP (made by `frameless`) | TOPMOST TRANSPARENT TOOLWINDOW LAYERED NOACTIVATE; layered alpha 0 to 255, only to fade | corners not rounded (`frameless`); from the back, a `DwmRegisterThumbnail` of the desktop's window (`Progman`, or the `WorkerW` behind the icons) at opacity 255, or, if DWM won't take it, the wallpaper painted from Windows' settings (`IDesktopWallpaper`, read only); then a thumbnail of every other shown window on the monitor (not cloaked, not a tool window, not ours; at most 32) at its visible frame (`DWMWA_EXTENDED_FRAME_BOUNDS`), opacity 38 (15%), in z-order | `HTTRANSPARENT`: clicks go to the window below | Never | none | topmost, right below the lens | covers the peeked window's monitor while Peek is on, hidden if neither wallpaper path works; fades out over 120 ms (at once with animation effects off) and destroys itself; every thumbnail is unregistered as it goes (`WM_NCDESTROY`), and a window that closes during Peek has its thumbnail unregistered at once |
| Peek lens "Kaleo Dock peek window" | `KaleoPeekWindow` | as the surface | as the surface; colour key, so only the thumbnail shows | as the surface; a `DwmRegisterThumbnail` of the peeked window at its own place and size (`fSourceClientAreaOnly` false, opacity 255) | `HTTRANSPARENT` | Never | none | topmost, right below the dock (the previews raised above it) | the peeked window's rect cut to its monitor (a minimised window's restored rect); destroyed with its thumbnail the moment Peek ends or moves on |

Peek ends on leaving the tiles, a click, Esc, a menu, the previews
closing, the window closing, and first thing in the dock's exit (no
fade there). A crash or kill ends the process, and Windows destroys the
windows with it.

## The four glitches

The reviewer's reading was that the dock and panels were normal
captioned, resizable, activatable windows with the frame only hidden. The
table says:

- **Captioned: yes.** Both are overlapped windows with `WS_CAPTION`,
  `WS_SYSMENU` and both boxes, plus `WS_EX_WINDOWEDGE`. The window library
  keeps these on an undecorated window and only gives the frame no area
  (`WM_NCCALCSIZE` answers 0).
- **Resizable: no.** No `WS_THICKFRAME`, and a real `WM_NCHITTEST` got
  `HTCLIENT` at every point along the top edge, both builds.
- **Activatable by a click: no.** `WS_EX_NOACTIVATE` and `MA_NOACTIVATE`.
  Menus and panels do take the keyboard on purpose.
- **Frame only hidden: yes, and that is the cause.** Windows paints a
  caption and frame from a window's styles and its window rectangle, not
  from the non-client size. While the compositor renders a window's
  non-client area that paint goes nowhere. But **a window with a region
  has non-client rendering turned off** (read back above: off whenever a
  region is set), and then `DefWindowProc` paints the frame itself, in the
  look the theme gives it: a frame, a small caption with the title and a
  close button. It paints into the window's own surface, over
  our pixels. The dock always has a region (it is how its clear room lets
  clicks through) and so does every shown popup (rounded corners).

What makes `DefWindowProc` paint it: `WM_NCACTIVATE` (an activation
change, or the window library's `set_theme` calling it directly with
TRUE then FALSE), `WM_SETTEXT` (the popup was renamed for each role:
"Kaleo Dock tooltip", "Kaleo Dock Control Center", ...), and `WM_NCPAINT`
after a region or frame change. What it paints stays in the surface until
that part is drawn again. Our web view draws through the compositor on a
child window, and where its page is clear (the dock's room, a popup's
margin), the parent's surface shows through, caption and all.

Below, each glitch as the owner recorded it on 787ee74, what the watcher
saw on the same build on GitHub's runner, and the cause.

### 1. A resize arrow at the dock's top edge, and a grey frame for one frame

- **The grey frame** is the caption above (its light grey band) and the
  frame user32 paints with it. On 787ee74 the hover state removed the dock's
  region for as long as the pointer was on it (read back: region none
  while hovering, non-client rendering back on). Each region change sends
  the window a non-client paint, so the frame was painted while the region
  was off, and the next region change showed what had been painted, for a
  frame, until the page drew over it. The watcher caught it in the hover
  crossings: [the caption over the glass](screenshots/windows/787ee74-caption-over-glass.png),
  and, in run 49795213515 on 806a0f1, on the first crossing after each of five starts
  ([frame](screenshots/windows/787ee74-caption-after-start.png), match
  0.51 against the caption Windows draws on the runner). This build's best
  match anywhere in that run is 0.11.
- **The red button** is that caption's close button, drawn for an active
  caption when `DefWindowProc` receives `WM_NCACTIVATE` TRUE: the window
  library sends exactly that, directly, each time the dock's tone is set
  (`set_theme`). With visual styles on, as on the owner's PC, the active
  close button is red; the runner draws without them, so the watcher's
  reference shows the same caption with a plain ×
  ([reference, active](screenshots/windows/reference-caption-active.png)).
- **The resize arrow is not the dock's.** A real `WM_NCHITTEST` along the
  top edge got `HTCLIENT` at every point on both builds, the dock has no
  sizing frame, and the watcher saw only the arrow there in every crossing.
  The clear room above the glass lets the pointer through (the previous
  round, on purpose), so above the glass the cursor is the window behind
  it. A window snapped or sized to the work area ends at the glass top,
  and its own bottom edge gives the resize arrow there, as it does above
  Windows' taskbar. The watcher crosses such an edge (Notepad's bottom at
  the glass top): Notepad's own `size-ns` cursor, 8 or 9 times on each build,
  and never a resize cursor over the dock.

### 2. A "Kaleo Dock" title bar with an X, just above the dock, for over a second

The same caption, seen whole. Windows painted it into the dock's own
surface at the window's top, the clear room above the glass: [title](screenshots/windows/787ee74-caption-title.png),
[close button](screenshots/windows/787ee74-caption-close.png). What
painted it: `WM_NCACTIVATE` (the window library's `set_theme`, and any
activation change that reaches the dock), `WM_SETTEXT` (each popup role
renamed the popup window, which repaints its caption), and the non-client
paint after a region change. It stays because nothing repaints that part
of the surface: the page draws on a child window and is clear there. When
the dock next changes its region (the pointer arriving, an app window
moving over it) it shows, and it is gone only when that part is painted
again.

On the runner (run 49795213515 on 806a0f1), 787ee74 shows the caption whole, across the glass
top with the pointer away, after the tone flipped to light
([frame](screenshots/windows/787ee74-caption-tone-flip.png)) and after the
activation message reached the dock at rest
([frame](screenshots/windows/787ee74-caption-activation.png)): 152 frames,
matching up to 0.79. On the owner's PC it came while switching apps and
minimising; on the runner those never painted it (no frame above 0.14 in
any run), so for that path the owner's recording stays the check. The
cause is the same either way, and the fix removes it at the root: this
build has no caption to paint, and the same actions give 0 frames, best
match 0.11.

### 3. The battery panel: the wrong content for a frame, no animation, a late value

See Panels below. On the runner, 787ee74's panels go from hidden to fully
shown, and back, between two frames on every close and on many opens:
73 frames in run 49795213515 on 806a0f1. This build fades over 4 to 5 grabbed frames and none is
flagged.

### 4. The battery tile a plain dark disc while its panel is open

See Tray tiles below: the hover fill won over the open fill in the
glyph-only layout, and the open glyph is dark. On the runner, in the dark
tone with the tray down to its glyphs (17 pinned apps, size L) and the
pointer left on the tile, 787ee74's open battery and Wi-Fi tiles have no
ink at all against their fill (0.000 in every frame, 5 opens each). This
build: 0.18 and 0.22, the glyph showing.

### Fixed once

Every one of these needs a window with a caption or a frame to paint.
None of ours has one now (After, above), and `frameless` keeps it that
way: a style change can't add one back, the messages that paint one end
in the subclass, and the compositor is told to draw no frame or border.
A window made any other way fails review: `surfaces.rs` is the only
place a web view window is built, and every `CreateWindowExW` of ours is
followed by `frameless::adopt`.

### 5. A pale bar along the dock's top edge, past the rounded corners (KD-007)

Seen in CI pictures and on the owner's PC (Windows 11, 125%, 5b3b640): 6 to 7 px high, square, wider than the glass's rounded corners, gone after an app icon is dragged. It adds a fixed colour to whatever is behind it: (7,25,116) became (198,230,255) at the left end, more to the right. That is Windows' classic inactive caption gradient, 191,205,219 to 215,228,242, drawn by GDI with alpha 0, which the compositor adds instead of blending.

Why it was there: tao creates every top-level window with `WS_CAPTION`, and the frame only comes off in `frameless::adopt`, after WebView2 has been made. The window library's `set_theme` (the builder's `.theme(...)`) calls `DefWindowProc(WM_NCACTIVATE)` directly, past every subclass (the inventory above). With the caption still there, that paints an inactive caption into the window's own surface. About 22 px of caption from the window's top, less the 16 DIP room the clip cuts off, leaves the 6 to 7 px seen. Tauri clears a transparent window's own surface on each `WM_PAINT`, but the dock's clip is set without a redraw, so nothing painted over it until a drag took the clip off and the window was repainted.

Fix: every web view window is made with no redirection surface (`no_redirection_bitmap(true)` in `surfaces::builder`, WS_EX_NOREDIRECTIONBITMAP). WebView2 draws through DirectComposition and doesn't need one, so the window has nothing of its own for Windows to paint a caption into, and nothing to clear. A diagnostic split on CI (kd007.rs, never landed) showed it: filling the dock's surface with magenta turned the bar magenta, so the bar was that surface; clearing it 1 s after the show took it away for good, so the clear inside WM_WINDOWPOSCHANGED came too early; and the dock made with no surface showed no bar at all. Every surface was then shot with and without one, light and dark (dock, menu, panel, tooltip, toast, Island, Settings, license window): the same to the pixel but for the bar, the pointer and the dock behind a toast or Settings.

The glitch job fails when any pixel at the glass's two top corners, outside the rounded edge, is brighter than the backdrop by more than 24, judged right after each of six starts with the pointer away. The same check runs on 8fb183a, the last build with a surface, and must see the bar there (`-Expect corners`). It then looks at the 3x3 px at each top corner of a menu's, a toast's and the Island's windows (every surface is rounded by at least 8 px, so those pixels show the backdrop), and again at the dock and a menu after a theme change (apps and Windows dark) and a live scale change to 125%. The toast comes from the measurement build's `toast-cue`, the Island from its Do Not Disturb cue.

## Windows' text size (KD-144)

Settings, Accessibility, Text size (100% to 225%) comes on top of every monitor's scale. WebView2 left to itself multiplies each page by it (`RasterizationScale`), while our windows are sized by the app: at 150% the license window lost its buttons and at 200% every tile of the dock was cut. So the app says how large each page is drawn (`src-tauri/src/page_scale.rs`, the rule itself in `kaleo_core::page_scale`):

- By default a window's page has the monitor's scale. That is the dock, the Island, the desktop widgets, menus, previews and every other popup, and any window added later.
- `license`, `settings`, `toast` (Kaleo's questions) and the card of a slow start have the monitor's scale times the text size, and their windows are sized with the same number. They stop growing where the page would no longer fit the screen: the license window needs 464 x 344 CSS pixels, Settings 664 x 344.
- `surfaces::build` sets it before the page loads. It is set again when a window comes to a screen of another scale and when the text size changes (Windows' own event, and with it on `WM_SETTINGCHANGE`; nothing polls). At 100% WebView2 is left alone.

A window that grows sizes itself with `page_scale::on` or `page_scale::at`, never with the monitor's scale. Design shots checks it at 150% and 200%, at a start and changed while the dock, Settings and the license window are open, and at 200% on 1280 x 720.

## Panels

All panels and popups share one web view (`popups.rs`); the Control
Center's battery, sound and network panels are one page. Before, a panel
was shown clipped to one clear pixel, the page was told what to show, and
the window was un-clipped as soon as the page said it had laid out
(`panel_drawn`) or after 150 ms. Three faults followed:

- the page reported its size from an effect, before its new frame reached
  the screen, so the un-clip could show the previous panel's last frame
  (Speakers and a brightness slider) for a frame;
- the un-clip is a region change: hidden to fully shown between two
  frames, nothing to animate;
- the Control Center's reading (brightness, time to full) started when it
  opened, so the first frame had defaults (brightness 0) and "Charging"
  became "About 21 min to full" a moment later.

Now (`panel.rs`, `ControlCenter.tsx`):

1. **Prepare.** The window is placed, clipped and transparent. The page
   gets the panel with a new `seq` and stage `prepare`. It renders nothing
   for that `seq` until its content is ready: for the Control Center that
   means its reading has arrived (the tray keeps the last one, so a reopen
   has it at once) or 300 ms passed, and then values that are still
   unknown are left out rather than filled in later. A new `seq` is a new
   element, so nothing from the last panel can be on screen.
2. **Show.** After two animation frames the page reports its size; the
   window is un-clipped while the page is still at opacity 0, and the
   stage becomes `show`. The page fades in and rises 8 px over the
   Island's new-content time (260 ms, `--kd-ease-standard`); the shadow
   fades with it. Values that change while open change in place, in a
   panel of fixed layout.
3. **Leave.** Closing sets stage `leave`: the page fades out over the
   Island's old-content time (120 ms, `--kd-ease-exit`) and says when it
   is done (`panel_left`); only then is the window hidden. A panel opened
   meanwhile waits for that.

**The window of an open panel never moves (KD-416).** It used to be exactly
as big as the card, so a card that changed size moved the window's top
left, and Windows moved what was already drawn with it: for a frame the old
card stood at the top of the new place over an empty foot. Now the window
takes all the room beside the dock as the panel opens
(`flyout::PanelFrame`), and the card is a rounded part of it: the window's
region, the glass (`popup::round_at`) and the shadow are put round the card.
The page draws the card at the same place (`PanelFrame.tsx`, told by
`PanelView.frame`): at the window's foot for a dock at the bottom, at its
top for a dock at the top, and beside a side dock with its bottom edge
where it opened, as long as there is room above.

- **A card that changes size while it shows glides**, 240 ms on
  `--kd-ease-standard`, from its edge at the dock. The page holds it at the
  old size before anything of the new one is painted
  (`src/control/panelSize.ts`), says the new size with `panel_drawn(…,
  glide)`, and starts once the core has answered: the region holds both
  sizes by then. The core moves the glass and the shadow on the same curve
  (`flyout::glide`), 32 ms later where the card grows, so bare glass never
  shows past the card. With animations off in Windows it takes one step.
- **On Windows 10** the blur follows the region, not a shape of its own, so
  it is off during a glide and on again at its end.
- **A first size waits for the window.** The page has the last panel's
  window until WebView2 hears of the new one; it reports nothing before its
  own height fits (150 ms at most). A menu's page waits for its window the
  same way (`Menu.tsx`): in the shorter window of the menu before, its rows
  stood elsewhere (KD-438).
- Scripts that ask where a panel is get its card, not its window
  (`Get-WindowRect` in `scripts/ci/Win32.ps1`).

**The screen is read while the page draws (KD-428).** A panel's tone comes
from what is behind it, and reading that took 20 to 56 ms on the runner,
before the page was told anything. Now a thread reads it while the page
draws the panel in the last panel's look. The panel shows once both are done
and the page has drawn it in the look that was read (`flyout::Unseen`): after
a wrong guess the page is told the right look, changes to it without a
transition while it is still invisible, and says so (`panel_drawn(…, look)`).
If the reading takes longer than the page may (400 ms), the panel shows with
guard in Windows' tone. The log has the parts: `panels: shown … ms=` from the
click, `queued=` until the panel was opened, and from there `read=` and
`page=` side by side; `relooked=true` is a wrong guess.

The glitch job opens the notifications panel six times with Windows' answer
held back 600 ms and 24 notifications long (`slow-notes=600` in the
measurement build), then the Control Center, the clock and Hidden icons. It
films each opening for a second and a half and fails when the card is on the
screen later than 100 ms after the press (a frame more on the film, which is
50 ms coarse; exactly 100 ms from the click by the app's log), fades in
through another tone than its own, has a second size, moves its
bottom edge, or has its head, foot or shadow drawn anywhere but where the
card is. The first opening is over a blue backdrop, where the card's edge can
be told from what is behind it as it grows (KD-429). What it can't tell it calls NOT JUDGED, which is red too.

Start search (`search.rs`, `src/search/Search.tsx`) is a panel too: the
same popups window, renamed "Kaleo Dock search" while it holds search, with
the same stages, clip, shadow and blur. It differs in three ways: it is
placed from the Start button's left edge (top edge on a side dock) rather
than centred on what opened it; its height is the Figma 560 px or the room
between the dock and the screen's far edge, whichever is less, fixed while
it is open so typing never resizes the window; and choosing a result closes
it without taking the keyboard back, so what was chosen keeps the front.
`windows.ps1` records the inventory with search open, and `memory-soak.ps1`
reads memory with it open beside the Control Center.

Windows' blur behind a window cannot fade: it is on or off. It is turned
on when the fade-in completes and off when leaving starts, so the glass
fades in clear and the blur settles under it. CI runs with the blur off
(the runner draws it black), except the corner check (`corners.ps1`),
which keeps it on: black outside a card's rounded corners there is the
blur not clipped to the card.

## Tray tiles

A tile whose panel is open shows `accent/on-tile` on `accent/tile` (Figma
996:62241, "Measured", 5.6:1), whatever else applies. Before, in the icon
layout and on side edges, the hover rule came later in `Tray.css` with the
same weight, so with the pointer still on the tile it had just clicked,
the open glyph sat on the hover fill. In the dark tone that is a dark
glyph on a dark fill: the plain dark disc. Hover now skips an open tile,
and `src/tray/openTile.test.ts` fails if any hover selector forgets to.

Figma's open tile has no ring; the reviewer's note mentions "raised fill
plus the accent ring". The app follows Figma until the owner says
otherwise.

## Checking it

- `window-probe` prints the inventory for the last recorded build and this
  one: at rest, hovering, and with a panel open.
- `glitch-watch` runs the owner's actions on 787ee74, where it must find
  glitches 1, 3 and 4 (and finds 2 through the tone flip and the
  activation message; a warning says so if the runner ever stops painting
  it), and on this build, where it must find none. See the header of
  `scripts/ci/glitches.ps1` for what it judges.
- The runner grabs these areas at a median of 20 frames a second (lowest
  19), with each window's state read per frame. A caption that lasts a
  single 60 Hz frame could fall between two grabs; the ones the runner
  produces last 64 ms or more. A pop is judged as hidden to shown with
  nothing between, which the 260 ms fade can't give at 20 a second.
- A caption is matched by its shapes: each row's and column's mean is
  taken out of the reference and the frame first, so bands such as the
  glass's rim don't count (0.14 at most) and the faint caption on 787ee74
  does (0.43 to 0.79). Frames at 0.3 or more fail.
