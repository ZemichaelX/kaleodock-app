# Other apps' tray icons: mirroring research

Question from the owner (PR 6): with the taskbar hidden, can the dock show
other apps' tray icons (Discord, OneDrive, Steam) by mirroring the ones
Explorer keeps hosting behind the hidden taskbar, and forward left, right
and double clicks, without taking over the tray window?

Method: a CI probe on a real Windows 11 24H2 shell (GitHub's
windows-2025 runner: Explorer 10.0.26100, the XAML taskbar). A small test
app adds a modern icon (`NOTIFYICON_VERSION_4`) and a legacy one, logs
every message Windows sends it, and changes its tooltip, icon and balloon
on command. The script hides the taskbar the way the dock does (auto-hide
on, then `SW_HIDE`) and tries every route. Branch
`claude/sharp-tesla-o2ndiz`: `scripts/ci/tray-probe.ps1`,
`scripts/ci/TrayProbe.cs`, `scripts/ci/TrayNotifyProbe.cs`. The ARM
runner was dropped: its shell sits at first sign-in and has no tray.

## What works

| Need | Route | Result |
|---|---|---|
| List the icons | UI Automation, buttons with AutomationId `NotifyItemIcon` | Works visible. **Hidden: a search from `Shell_TrayWnd` finds nothing, but a search from its XAML bridge child window (`DesktopWindowContentBridge`) finds every one.** |
| Tooltip text | The button's Name | Live: Name-changed events arrive within a frame, taskbar hidden or not. |
| New and removed icons | UIA structure-changed events | Arrive while hidden. |
| Left click | UIA `Invoke` | The app gets `WM_LBUTTONDOWN`, `WM_LBUTTONUP`, `NIN_SELECT` and may take the foreground (its window came to the front every time). Hidden too. Modern and legacy icons. |
| Right click | UIA `SetFocus`, then Shift+F10 (or the menu key) | The app gets `WM_RBUTTONDOWN`, `WM_RBUTTONUP`, `WM_CONTEXTMENU` and its own menu opens with the foreground. Hidden too. Both kinds. |
| Explorer restart | `TaskbarCreated` | Apps re-add their icons; a new search from the new bridge window finds them. |
| Balloons | Nothing to mirror | On Windows 11 a balloon becomes a Windows notification. It arrived (the notification count went up) the same with the taskbar hidden. |

## What breaks

1. **Icon pictures.** There is no live source for another app's tray icon
   while Explorer hosts it:
   - UI Automation gives no pixels;
   - `PrintWindow` on the hidden taskbar is all black (also when shown collapsed);
   - the shell's record in `HKCU\Control Panel\NotifyIconSettings` holds a PNG (`IconSnapshot`) of the first icon it saw, and it did not change after an icon change or an Explorer restart;
   - the shell's own tray data interface (`ITrayNotify`, which Windows' old tray settings used) registers on 24H2 but never calls back.

   So a mirrored icon would be a still picture: the snapshot, or the app's own program icon. Discord's unread badge, OneDrive's syncing, paused or error states, and any other icon that changes would not show. We do know when an icon changed (the event arrives), just not what it looks like.
2. **Windows' "Hidden icons".** Only icons promoted to the taskbar are in
   the tree. A new app's icon starts in Windows' overflow, which exists
   only while its flyout is open, and the flyout is a window on screen.
   Reaching them would mean either opening that flyout or setting
   `IsPromoted` for every icon. The second is a change to Windows' settings
   that outlives the app, which our rules forbid. So the user would have to
   turn each icon on in Windows' Settings > Taskbar > Other system tray
   icons before it shows in the dock.
3. **Double click** arrives as two single clicks: two `Invoke`s give two
   `NIN_SELECT`s, never `WM_LBUTTONDBLCLK`. Apps that act only on the
   double click (some older ones) won't respond.
4. **Menu position.** With Shift+F10, Windows passes the app the icon's
   spot on the hidden taskbar (bottom right corner). Apps that place
   their menu there (the probe did) open it in that corner, not above
   our tile. Apps that use the pointer's position are fine, because the
   pointer is on our tile.
5. **Keyboard focus** moves into Explorer's hidden tray for the right
   click; we must hand it back when the menu closes.
6. **Hover popups.** Apps that draw their own popup on hover (`NIN_POPUPOPEN`) never get it: we can't hover a hidden button.

## Risk to the taskbar rule

Low for the routes above. Nothing changes the taskbar's visibility,
auto-hide or any setting:
- it only reads UI Automation and calls `Invoke` and `SetFocus`;
- no registry writes;
- no showing the bar, not even collapsed, which also found nothing.

The real risks are elsewhere:
- **Hangs.** A UI Automation call into a hung Explorer blocks. It must run on its own thread with timeouts, so the dock and its watchdog never wait on it.
- **Cost.** A UI Automation client loads UIAutomationCore and keeps event handlers in Explorer. Memory and idle CPU need measuring against the 5 MB step limit before it ships.

## The alternative

Taking over the tray means running our own `Shell_TrayWnd` that receives
`Shell_NotifyIcon` calls first, the way RetroBar and Cairo do. It fixes
breaks 1 to 4 and 6: live icons, every icon, real double clicks, menus
where we want them. But it changes who owns the notification area while
we run. Any exit path that leaves our window behind breaks every app's
tray icon until Explorer restarts, so it needs the same watchdog care as
the taskbar itself. The owner asked not to do this first.

## Recommendation

Mirroring is workable for clicks and tooltips, but the icons would be
still pictures, and only for icons the user has turned on in Windows.
For apps people mostly open from the tray (Steam, OneDrive's window,
Discord), that may be enough. For apps whose icon carries status (OneDrive
sync, Discord unread, VPNs), it is not. That trade-off is a product
decision, so it goes to the owner before anything is built.

## What was built (the owner's option b)

The owner picked mirroring now, and our own tray host for live icons later
as a step of its own with full exit-path tests.

- `kaleo_core::win::tray_icons`: the UI Automation client. Windows' own
  two-second limits on every call (`SetConnectionTimeout`,
  `SetTransactionTimeout`). Structure and name events only wake its thread,
  and only events from the icons: each event brings its sender's
  `AutomationId` with it (a cache request), so the filter asks Explorer
  nothing. Name changes from the clock or other parts of the taskbar, and
  children added anywhere but the icons, are dropped there. The name
  handler is a COM object written by hand: the windows crate's generated
  one frees the event's value, which Windows frees again, and that double
  free corrupted the dock's heap in CI (exit code 0xc0000374).
- `src-tauri/src/tray_icons.rs`: that thread. It waits 120 ms for the rest
  of a burst, reads once, and tells the dock only when the list changed.
  Clicks go through it too; nothing else waits on it. `TaskbarCreated`
  makes it find the notification area again; a new Explorer makes the
  bridge window a moment after the taskbar, so it tries again over 31 s
  rather than watch the wrong window. A watch set up while Explorer starts
  got no events at all in CI (an icon whose app ended stayed), so it
  watches again 2, 5, 10 and 20 s after it starts watching, reading each
  time, never on a repeating timer; it also reads once 600 ms after each
  change. The log holds counts (icons, pictures, events heard), never
  tooltips.
- Icons that go: Windows raises no event at all when an icon goes while
  the taskbar is hidden (CI: nothing reached the dock, not even an event
  the filter drops). An app that ends closes its windows, which the dock
  already hears for its own list. The thread notes the top-level windows
  there are when the icons change; when one of those closes it reads once
  500 ms later, one read for a whole burst. Tooltips, menus and popups
  that come and go later aren't noted (CI: closing them woke the thread 3
  times in 10 idle seconds). Nothing happens while no window closes.
- Names: once an icon's tooltip changes, Windows 11 names it by the
  tooltip it came with, a space, then the new one (`Kaleo test icon Kaleo
  test icon renamed`). The dock drops that start: the name it first saw
  the icon with, or a start the new tooltip repeats. After Explorer
  restarts, the name is the tooltip alone again.
- Pictures (`kaleo_core::tray_pictures`): Windows' record of the icon in
  `HKCU\Control Panel\NotifyIconSettings`, read only, matched by tooltip,
  then first line, then the program's name. Its saved picture, else the
  program's own icon, else the tooltip's first letter in a well. Never
  another app's picture.
- The dock shows them as bare 20 px pictures in 40 px tiles before ours
  (Figma 833:39939). A click is Invoke, the right button (or Shift+F10)
  opens the app's menu, and resting shows the tooltip after the same 400 ms
  as an app.
- Hidden icons (Figma 462:27334, 834:40816): Kaleo's own list, never
  Windows' settings. `trayIcons` in settings.json (v7) keeps which icons
  show in the dock and which sit in the flyout, in order, by program (the
  executable in Windows' record, lower-cased; the first tooltip when there
  is none; `#2` for a second icon of one program). New icons show in the
  dock after the known ones. The chevron (Figma "Tray overflow") sits
  before the mirrored icons and opens the flyout, 216 px wide, three
  40 px wells a row.
- Dragging between them: the page the drag starts in keeps the pointer
  and sends its screen position to the core, which hit-tests the flyout
  first, then the dock, and tells the other window, which draws the
  dashed place and the picture under the pointer and says which place.
  On release the core places the icon there; let go outside both and
  nothing moves. Resting 400 ms on the chevron mid-drag opens the flyout
  without taking the keyboard, so the drag goes on; it takes the keyboard
  after the drop. Alt+Shift+arrows move an icon one place, round the ring
  dock to flyout.
- After an app's tray menu closes, the keyboard is not handed back to the
  dock (left out of v1, the owner's call).
- CI (`scripts/ci/tray-icons.ps1`, in the apps job): a test app's icon,
  turned on in Windows as a person would, must show with a picture, take
  a left and a right click, follow a tooltip change, hide with a real
  drag (onto the chevron, rest, into the flyout) and be saved in
  settings.json, come back after Explorer restarts still in the flyout,
  show again on the dock with a drag out, go when its app ends, and the
  taskbar must be back on quit, with the dock's exit code 0. After the
  restart, 10 s with nothing changing may wake the thread at most twice.

### Copy for Settings (the owner's wording, for the Settings step)

> Icons Windows keeps in its own overflow show here once you turn them on
> in Windows Settings > Taskbar > Other system tray icons.

## Windows 10: its tray is mirrored too

Windows 10 has no notification area of the kind above. Its tray is three
classic toolbars: one in the tray's pager, the tray's own (icons Windows
shows for a while) and the overflow window's. Found on Windows 10's kind
of shell (windows-2022, build 20348) by a facts job, with the taskbar
hidden the way Kaleo hides it:

- **The icons and their tooltips**: UI Automation sees each as a button
  in those toolbars. The dock mirrors all three, the overflow's too: with
  the taskbar hidden there is no other way to them. Windows' own volume,
  network and battery icons sit in the same toolbars with fixed ids and
  are left out; the dock has tiles for them.
- **Left click**: UI Automation's Invoke, as on Windows 11.
- **Right click**: the keyboard on the icon and Shift+F10 reach nothing
  while the taskbar is hidden, and neither do mouse messages, UI
  Automation's own `ShowContextMenu` or a context-menu message for the
  icon's place. What does: the icon made its toolbar's hot item
  (`TB_SETHOTITEM` with its index), then the context-menu message as the
  keyboard sends it. Plain numbers to the toolbar's window.
- **Picture, program, and an app that ended**: Windows draws a hidden
  toolbar blank, writes its record of icons late (`IconStreams`, one
  value for all icons, so a fresh icon has none), and keeps the icon of
  an app that ended without taking it away. Explorer's own tray interface
  (`ITrayNotify`) tells all three: it calls back for every icon with
  tooltip, program, picture and the app's window, and again when one
  changes. It is not documented; Windows' old Notification Area Icons
  page used it and Chrome does. The orchestrator ruled it in (24 Dec
  2026). It reads only. `crates/core/src/win/tray_notify.rs` listens on a
  thread of its own and sleeps on the icons' processes, so nothing polls.
  On Windows 11's shell it registers and never calls back (build 26100),
  so Windows 11 stays on its records.

The picture's order, by the orchestrator: Explorer's live picture, else
Windows' record, else the program's own icon, else the first letter of
the icon's name in a neutral well. Never a plain glyph.

## An icon that can't be seen on the dock

Many tray icons are a flat glyph in one ink, drawn for Windows' own
taskbar: on Windows 10 that is dark, so they are light. On a light dock
they could hardly be seen (CI run 51541323206: Windows' Safely Remove
Hardware). The core finds a picture's one flat ink
(`tray_pictures::flat_ink`: nine tenths of what can be seen within a few
steps of one colour) and asks the dock's glass about it
(`glass::readable::Desk::well_for`): the ink against the glass as it is
where the tray is, its fill and guard over what is behind it, at 3:1 as
for the dock's own glyphs. So it is not light against dark alone: a mid
grey icon on mid glass is caught too. Under 3:1 the dock draws a neutral
behind the picture, the dark one (ink/800) under a light glyph and the
light one (paper/100) under a dark glyph, whichever sets the glyph off
more. A picture in several colours carries its own contrast and gets
none. The wells are asked again whenever the dock's look is settled (a
new wallpaper, tone, style or guard) and told only if one changed.

In Hidden icons the icon stands on a tile that is almost its panel's
tone, so the same glyph was as faint there (KD-192: a light one on the
light tile 1.21:1, a dark one on the dark tile 1.63:1), and most tray
icons live there. The core says on which tone of list a glyph is faint
(`FaintOn::of`: its ink against the panel's own ground in each tone), and
the list backs it with that tone's ink, by the tone its panel was given
as it opened. No grey is faint on both.

In Windows' high contrast the ground is Windows' own, light or dark by
its theme and not by our tone, so the well measured against our glass
says nothing there. A backed icon keeps an edge in Windows' text colour,
and is filled with that colour only where the icon is as light, or as
dark, as the theme's ground (`src/styles/forced.css`: the ground's own
lightness decides, in the stylesheet). Without that a light icon on a
dark theme would sit on a light plate and be hidden. The first try drew
nothing in high contrast, and `scripts/forced.mjs` caught it: a part that
shows as we draw it must show there too.

## The "Windows taskbar" tile: the net under the mirror

Where the mirror finds no tray it can watch after its tries (half a
minute), on a Windows whose tray is neither of the two above, the dock
shows one tile in place of other apps' icons. It began as Windows 10's
stand-in before its tray was mirrored. The
pointer on the tile brings the Windows taskbar up in front of the dock;
it stays while the pointer is on the tile, on the taskbar or on its hidden
icons, or while a menu is open, and goes 700 ms after the pointer is on
none of them. Enter and a tap on the tile bring it up too (KD-177): the
tile is a button. Until the pointer has reached the taskbar it waits
three seconds, not 700 ms, since the taskbar can be on another edge than
the dock. After Enter the taskbar gets the keyboard and stays up while it
has it. From then on the hold is the keyboard's: it goes when the keyboard
leaves the taskbar, whatever the mouse does, even resting on the tile.
Esc hides the taskbar and gives the dock the keyboard back; with a menu of
the taskbar open (a tray icon's), Esc closes that menu first. Nothing runs while the taskbar is hidden; while it is held
up the dock looks five times a second. Quit, crash and every other way out
give the taskbar back as before. CI tries it on Windows 11 with the bench
switch `windows-tray` (scripts/ci/windows-tray.ps1).
