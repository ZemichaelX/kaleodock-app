# Dock behaviour: the Windows 11 taskbar is the spec

Updated 2026-12-22. The apps part of the dock does what the Windows 11
taskbar does, for every input and every app state, unless
`docs/decisions.md` says otherwise. Where the dock differs, this file says
so and why ("Differs"). The automated matrix in `scripts/ci/matrix.ps1`
runs the rows marked with a scenario id, 20 times each, on a real Windows
desktop.

## Words used here

- **Window**: a window the taskbar would show a button for: visible, not
  cloaked, and either unowned and not a tool window, or marked as an app
  window. Dialogs and other owned windows count as their owner.
- **App**: the windows that share an App User Model ID (AUMID), or, with
  none, a program path, plus a pin if there is one.
- **In front**: the foreground window, taken to its root owner, is one of
  the app's windows and is not minimised. A minimised window can stay the
  foreground window when nothing else is left to activate; it is not in
  front.
- **Last used**: of an app's windows, the one most recently in front.

## How the dock knows

- One window tracker owns the facts: the windows, their app, title,
  minimised state, attention, which window is in front and the order they
  were last used. It is fed by Windows events, each applied the moment it
  arrives: foreground, minimise start and end, show, hide, create,
  destroy, cloak, uncloak, title change and flash. It reads only the window
  an event names; the full window list is read once at start and again
  after Explorer restarts or the PC wakes.
- A window without a title is shown as the taskbar shows it, under its
  app's name: minimised, it couldn't be reached any other way (KD-171).
  Left out are Windows' own panes and the empty frame of a Store app that
  is still starting (`apps::shows_untitled`).
- Which windows count is the taskbar's own rule and nothing more
  (`is_taskbar_window`): visible, not cloaked, top-level, and either
  marked as an app window, or unowned and neither a tool window nor one
  that never takes the keyboard. No window is left out by its title or
  class beyond Windows' own shell windows. Looked at for "Non Client Input
  Sink Window", which another dock showed as an extra item (Seelen UI
  1224): apps built on Windows' newer app kit put that window over their
  title bar. As a part of the app's window (a child) or a window the app's
  window owns, it is not top-level or not unowned, and the rule leaves it
  out as the taskbar does. If an app ever made it top-level and unowned,
  the taskbar would show it and so would the dock: it is only left out
  where Windows' taskbar leaves it out (round 2F). Not tried on a PC with
  such an app.
- The dock's look is drawn from the tracker. Changes reach the dock in one
  message per burst of events, never more than one frame apart.
- **Every click decides from Windows as it is at that moment**: the
  foreground window and each window's minimised state are read again when
  the click lands. The tracker is corrected if it disagrees, and the
  disagreement is logged.
- What the dock has just asked Windows to do counts. A minimise or restore
  the dock asked for, which the app has not carried out yet, is treated as
  done for the next click (for up to 1 s), so two quick clicks always
  minimise then restore, never minimise twice.
- **The dock never takes activation from a mouse click**, as the taskbar
  never does (`WS_EX_NOACTIVATE`, and `MA_NOACTIVATE` for every click). So
  a click never changes what is in front by itself, and when the dock
  minimises the app in front, Windows hands the front to the next app,
  never to the dock. The dock only takes the keyboard when asked to: its
  shortcut, or a menu opened from the keyboard.
- Every click is logged with what was in front, what the dock decided and
  what Windows did ("apps: click" in the log).

The dock stays on top of ordinary windows, as the taskbar does. A
maximised one fills the whole screen once the dock hides by itself, since
the dock keeps no room then. Windows can call that busy, the word it also
has for a game, and it says it of Snipping Tool and of the bare desktop
too. The dock steps back only for a window that really has the screen: a
game, a film, F11 (KD-405). While a clear window lies over the screen, a
recorder's say, the hidden dock keeps its edge on top of it, so it still
comes in there; a dock that is shown stays where it is, so a screenshot
being picked isn't disturbed.

A pointer that is thrown to the edge and then lies still brings the hidden
dock out as well as one that moves along it: Windows says where the pointer
is, and so does the dock's page, and either word is enough (KD-473). Not
while a mouse button is held, as when a window is dragged past the edge.

Another program can take the dock's place on top away, so the dock looks
after each ask whether it has it, and asks again. The log says each time
that it had to, with no window's name in it. `scripts/ci/on-top.ps1` takes
the place away and looks who is there.

## Start button

| Input | Start closed | Start open |
|---|---|---|
| Click | Opens Start | Closes Start |
| Enter or Space (keyboard) | Opens Start | Closes Start |
| Right-click | The dock's own menu | The dock's own menu |

- Start opens and closes the way the Windows key does, wherever Windows
  puts it. Because a click on the dock no longer takes activation, the
  click itself never closes Start before it is handled: each click reads
  whether Start is open and presses the Windows key once. Scenario
  `start-toggle`.
- A press anywhere else on the dock, but on another app's tray icon, closes Windows'
  Start or search first: while one is open Windows gives the keyboard to
  nobody else, and it lay over Kaleo's search (KD-675). Scenario
  `search-over-start`.
- A click on an app's icon, a preview, an Alt+Tab or a Win+number closes
  Start, search, quick settings and the notification center too, and waits
  for them to go: while one is open Windows lets no other window in front,
  so the picked one stayed behind (KD-691, KD-693). Resting on an icon shows
  no previews while Start or search is open: they would lie under it, and a
  click on one would land in Start (KD-694). `front-window.ps1`.
- A menu or panel that Windows refused the keyboard closes on a press
  outside it, and once another window comes to the front (KD-659).
- Differs: the taskbar's Start button right-click opens the Quick Link
  menu (Win+X). The dock's empty glass and Start button open the dock's own
  menu; Win+X still works.

## More apps than fit

The Hidden icons arrow, the tray's tiles and the clock always stay whole,
on every edge. The labels go first, then pinned widgets from the end, behind
the **+3** tile (below). What gives way after that, in this order:

1. The app slots shrink, but never below those of an S dock. An S dock's
   own don't shrink.
2. Other apps' tray icons over four go behind the **Hidden icons** arrow,
   last first.
3. Apps go behind **More apps**, the last button of the list, last first,
   until three are left.
4. The last four tray icons go behind the arrow, last first.
5. Only then do the last three apps go too.

A new app's place counts from the moment it is there, before its icon
shows, so the clock never leaves the glass while it comes.

| Input | More apps |
|---|---|
| Click, Enter or Space | A list of the apps without a slot, in the dock's order |
| Again, Esc, or a click elsewhere | Closes the list |
| A row: click or Enter | What a click on the app does: a pinned app that isn't running starts |
| A row: right-click or the menu key | The app's own menu |

- The button carries what is behind it: the running dot, the wider dot
  when one is in front, the accent while one wants attention. Narrator
  hears the count and the same.
- The list follows the dock while it is open: a row comes, goes or changes
  its dot with its app, and the keyboard stays on its row. With no app
  left behind the button, the list closes.
- Hidden icons shows the tray icons without room first, then the ones the
  user hid. They keep their place in the dock's order and come back with
  the room; nothing is saved.
- An app keeps its place in the order, so making room (closing an app,
  a smaller dock) brings the first ones back. An app can't be dragged to
  the button.
- Differs: the taskbar's own overflow is a grid of icons; this is a list
  with names, in the menu the dock already has.

### Pinned widgets without room: the +3 tile

A tile stands after the last pinned widget there is room for and says how
many there is none for ("+3"). It is there only then, on every edge. The
last widgets go first, and they come back with the room; nothing is saved.

| Input | +3 |
|---|---|
| Pointer rests on it | A tooltip with their names |
| Click, Enter or Space | A list of them in the dock's order: icon, name and what each tile says |
| Again, Esc, or a click elsewhere | Closes the list |
| A row: click or Enter | What a click on its tile does. What opens from it opens beside +3 |
| A row: right-click or the menu key | The widget's own menu ("Unpin from dock") |

- The tiles behind it stay in the page, not drawn, so a row says what its
  tile would, and the list follows them while it is open. Closed, nothing
  watches them.
- A tile that only shows something does nothing on a click, and neither does
  its row: it doesn't light up under the pointer, and the list stays open. The
  arrows still reach it, for its menu.
- Narrator hears "More widgets, 3" and their names.

## Show desktop

Figma "Show desktop" (464:27682): the strip at the dock's far end, after
the clock, on every edge. Its button reaches to the glass's edge.

| Input | Windows on screen | Desktop shown |
|---|---|---|
| Click, Enter or Space on the strip | All out of the way | Back as they were |
| "Show desktop" in the dock's menu | The same | The same |

- Windows does it (the shell's own toggle), so the strip and Win+D stay in
  step. Scenario `show-desktop`.
- The desktop widgets stay, as they are part of the desktop. Windows lifts
  the desktop over every window, and a window at the bottom is under it, so
  the widgets' window goes up with the desktop and down again with it. It
  only moves its own place in the order of windows, when Windows says that
  the order changed or that another window came to the front
  (`win/desktop_layer.rs`). It never takes the keyboard, and a window that
  opens while the desktop is shown is over the widgets. The same for Win+D
  and Win+M, and for a look at the desktop with Win+comma
  (`scripts/ci/widgets-on-desktop.ps1`).
- A window under the shown desktop is in nobody's way: a dock or an Island
  that had stepped aside for it is back, in the tone the wallpaper asks for,
  and steps aside again when the window is back.
- The same with a full-screen app: on the desktop the dock is there, and it
  is under the app again when the app is back. Where Windows leaves a
  window over the desktop, a topmost one for example, the dock stays under
  it.
  A window that always lies under the desktop never had the screen, so it
  counts for nothing. What waits for a free screen (a toast, a reminder, the
  wallpaper question) may come on the shown desktop too, as the app isn't
  seen then. With a full-screen app under the desktop on one screen and
  another over it on a second one, the dock is back on the first.
- Its name shows after the pointer rests on it.
- Not built: Figma's peek (windows fade to outlines after 500 ms on the
  strip).

## Start search

Figma "Start search" (689:64611). The Search button sits right after
Start (Kitset search, 20 px in the 44 px slot; tooltip and Narrator name
"Search"). It is never dragged and apps never go before it.

| Input | Search closed | Search open |
|---|---|---|
| Click, Enter or Space on the Search button | Opens search | Closes search |
| Esc, a click elsewhere, opening a menu or another panel | | Closes search |
| Typing | | Filters the results as you type |
| Up, Down (and Left, Right among the pinned apps) | | Moves the selection |
| Enter | | Does the selected row's first action |
| Tab | | Moves to the actions beside the results |
| Right-click on an app, or the menu key (Shift+F10) on the selected app | | Opens its menu: "Pin to dock" or "Unpin from dock" |

- It opens 12 px above the dock (the flyout gap) as the other panels do,
  lined up with the Start button's left edge (top edge on a side dock),
  680 by 560 px, or shorter where the screen has less room. It takes the
  keyboard, so typing goes to its field, and gives it back on Esc or a
  click elsewhere. Choosing something hands the front to what was chosen.
- Narrator: the field is a combobox that controls a listbox; rows are
  options in groups ("Best match", "Apps", "Commands", "Windows"), and the selected
  one is the field's active descendant, so Narrator reads each row as the
  arrow keys move ("WordPad, App"; "84, Calculation").
- Empty: the dock's pinned apps, six to a row, and "All apps", every app
  A to Z. Nothing new is stored: no history, no recent files.
- Apps: every app the Start menu lists (`shell:AppsFolder`) and every app
  the dock shows. Ranked by how the name matches, best first: the whole
  name, its start, the start of a word in it, the start of every word
  typed, its initials ("vsc" for Visual Studio Code), anywhere in it.
  Ties go to the shorter name. Case and accents don't count ("cafe" finds
  "Café"). Enter does what Ctrl+click on the dock does: the last window
  used comes forward, or the app starts. The pane beside the results
  offers New window, Run as administrator (not for Store apps) and Open
  file location (where the program is known); a running app lists its
  windows there.
- An app's menu: one row, "Pin to dock" or "Unpin from dock", in the
  words of the app's menu in the dock, and it does what that menu does
  (pinned in the Scene that is on). It is drawn in the search card, not
  as a window of its own, so search keeps the keyboard and stays open
  for the next app. Esc closes the menu first, then search; a press
  elsewhere or Tab closes it too. A press that closes the menu does
  nothing else: the click it becomes is not handed to the row under it
  (KD-287). An app of the Start menu that the dock
  doesn't show is pinned from its Start entry; one the dock shows, as its
  own menu would pin it. Windows, sums and commands have no menu.
- Open windows: a window whose title matches is listed under "Windows"
  (an app whose name matches is listed once, as the app). Enter brings it
  forward. Titles are never logged.
- Commands: the Commands widget's own list and nothing else, found by the
  start of a word of their name or a few other words for them ("clipboard"
  finds Clear copied). At most four, after the apps; one whose name starts
  with the query goes before an app whose name doesn't ("lock" is Lock PC,
  not Clock). Enter does it and search closes; it stays open when Windows
  refuses, and for Empty bin, which asks for Enter again. What is typed is
  never run.
- Calculation: `+ - * / % ^` (and `× ÷`), brackets, the decimal mark of
  the Windows region (and `.`), a postfix `%` as a percent. Shown as a
  row ("= 84") when the text has an operator; Enter copies the result.
  Nothing shows for division by zero, an overflow or text over 200
  characters or 32 levels of brackets (`kaleo_core::calc`).
- No results: "No results for “…”", with a line saying what search covers.
- How: the Start menu's list is read on a thread of its own when search
  first opens, and kept in memory. It is read again on each open while a
  read takes under 50 ms, else when it is over 10 minutes old (checked at
  open; no timer). Each read is logged (`search: index apps=N ms=M`).
  Icons load only for the rows on screen and are dropped when search
  closes; nothing of search runs while it is closed. Nothing goes online.

Part 1 (this) covers the Search button, apps, open windows, Kaleo's
commands, calculation,
the empty state and no results. Left for later, each an owner decision
first: files and Recent files (needs a file index or history), Settings
pages, web results (which engine, and it would go online), the Scene
quick action, a timer quick action (there is no timer to start yet: the
Focus widget's pomodoro is fixed at 25 minutes and lives in the dock
page), and opening search from the Start button or the Windows key, as
the Figma notes as opt-in. Scenario `search`.

## App buttons: inputs

| Input | Not running | Running, not in front | In front |
|---|---|---|---|
| Click, one window | Starts the app | Brings it to the front, restoring it if minimised | Minimises it |
| Click, several windows | (n/a) | Shows the window previews | Shows the window previews |
| Ctrl+click | Starts the app | Brings the last used window to the front | Brings the next of its windows to the front, in the order they opened, wrapping round |
| Shift+click | Starts the app | Starts another copy | Starts another copy |
| Ctrl+Shift+click | Starts it as administrator | Starts another copy as administrator | Same |
| Middle click | Starts the app | Starts another copy | Starts another copy |
| Right-click | App menu | App menu | App menu |
| Shift+right-click | App menu | Window menu | Window menu |
| Wheel | Nothing | Nothing | Nothing |
| Hover | Tooltip (its name) after 400 ms | Window previews after 400 ms | Window previews after 400 ms |
| Drag | Moves the app along the dock | Same | Same |

Notes, row by row:

- **Click, one window**: scenarios `click-toggle`, `fast-clicks`,
  `click-during-animation`. A click on a minimised window restores it and
  brings it to the front. Fast clicks (under 300 ms apart) each act on the
  state the click before left: an even number leaves the app in front, an
  odd number leaves it minimised.
- **Click, several windows**: the taskbar's default (buttons combined)
  shows the thumbnails, and the dock shows its window previews at once,
  without the hover delay. A second click on the same app while they are
  open closes them. Clicking a preview brings that window to the front.
  Scenario `several-windows`.
- **Starting**: after a click starts an app, plain clicks are ignored
  until its first new window shows or 10 s pass, so a slow app (Slack,
  Teams) is never started twice. Shift+click and middle click still start
  another copy. Scenario `launch-once`.
- **Another copy of a folder**: File Explorer, Control Panel and Windows
  Tools are folders to Windows. Started again by their app id they only
  show the window they have, so another window of theirs is asked of
  `explorer.exe` (`apps::folder_app`, KD-408). File Explorer's opens
  where the user has it open, as Win+E does. A pinned shortcut to a folder
  of the user's own opens that folder, as before. Settings has one window, as
  in Windows. Scenario `explorer-new-window`.
- **A window that closes as the click lands**: if the app showed windows
  when it was clicked and has none by the time the click is handled, the
  click does nothing; it never starts the app by surprise. Scenario
  `windows-churn`.
- **Ctrl+Shift+click**: Windows asks for consent (UAC) for the app, as the
  taskbar does. Kaleo Dock itself never runs as administrator.
- **Wheel**: the taskbar does nothing with the wheel on a button. Over open
  window previews, the wheel moves through the windows when there are more
  than fit.
- **Hover**: the tooltip is the taskbar's (see Tooltip below). The
  previews follow the pointer from app to app at once once they are open,
  and close 250 ms after the pointer leaves both the app and the previews.
- **Drag**: as the taskbar. A press that moves further than Windows' drag
  threshold (`SM_CXDRAG`, 4 px at 100%) picks the app up; less than that
  stays a click, so a click that wobbles never becomes a drag. The icon
  lifts 12 px off the dock in a 48 px glass tile (Figma "Lifted",
  682:56979) and follows the pointer; the other apps slide apart over
  180 ms to show where it will land; releasing on the dock puts it there
  and it settles into the gap. Off the dock (Figma "Lifted outside",
  682:56984) the dock settles, the app's old place stays open, and its
  tile, faded to 55% as one layer (glass, rim and icon together), follows
  the pointer anywhere on the screen with "Let go to cancel" under it;
  letting go there puts it back. Nothing paints outside the tile's rounded
  shape and the label: the dragged tile has no backdrop blur, because
  Windows blurs a window's whole box, not its rounded shapes. Any app moves, pinned
  or running, and a running app that is not pinned can sit between pins.
  Pinned order is saved at once. An app that is not pinned keeps its place
  while it runs and leaves when it closes; pinning it keeps it where it
  is. Esc, or releasing off the dock, puts it back with nothing changed.
  Start and Search stay first; apps
  never go before them or past the widgets and the tray. Each drag
  is logged (`apps: drag`, with the app, from, to and the result).
  Scenarios `drag-reorder-restart`, `drag-unpinned-between-pins`,
  `drag-esc`, `drag-outside`, `drag-windows-churn`, `drag-magnify`,
  `click-wobble`. Differs: the taskbar switches to an app's window when a
  file is held over its button; the dock does not.
- **Win+1 to Win+9, Win+0**: act on the dock's apps, counted from the
  first app after Start and Search (Win+0 is the tenth), as on the taskbar: not
  running, it starts; running and not in front, its last-used window comes
  forward; its only window in front, it minimises; several windows, each
  press brings the next one forward. Win+Shift+number starts another
  copy, Win+Ctrl+number steps through the windows, Win+Ctrl+Shift+number
  starts it as administrator (Windows asks first), and Win+Alt+number
  opens its menu from the keyboard. Each press is logged
  (`shortcuts: Win+N`, with the slot and the decision). Scenario
  `win-number`. Differs only with an administrator's window in front:
  Windows keeps those keys from a program without administrator rights,
  so they go to the hidden taskbar as before.

## App buttons: states

| State | What the dock shows | What a click does |
|---|---|---|
| Not running (pinned) | Icon only | Starts it |
| Starting | Icon breathes (opacity), at most 10 s | Ignored (see Starting) |
| Running | A dot under the icon | Brings it to the front |
| In front | A soft well behind the icon and a 14 px pill under it | Minimises it (one window) |
| Minimised | A dot | Restores it and brings it to the front |
| Several windows | A dot | Shows the window previews |
| Wants attention (flashing) | Accent glow, tinted well, wider accent dot, slow pulse | Brings the flashing window to the front; the glow stops |
| Not responding (hung) | As running | Asks Windows; never waits for the app |
| Elevated (runs as administrator) | As running | Brings it to the front; minimise and close may be refused by Windows |
| Store (UWP) app | As running | As running |
| Closing | The slot closes once the last window is gone | Acts on what is left |

- **In front, while the dock has the keyboard** (after its shortcut, or
  with a menu open): the app that was in front keeps its well and pill,
  because it is where the keyboard goes back to, the same as the taskbar
  after Win+T. Enter on it brings it back to the front; it does not
  minimise it, because it is not in front.
- **Wants attention**: set when a window flashes (`FlashWindowEx`) while
  it is not in front. Cleared when any of the app's flashing windows comes
  to the front, or the window closes. Scenario `attention`.
- **Not responding**: Windows replaces a hung window with a "ghost" window
  that says "(Not Responding)". The ghost counts as the hung window; it
  never gets its own slot. Every call the dock makes to another app's
  window is asynchronous, so a hung app can never stall the dock. While
  the hung app has the front, a click on another app acts as it would on
  the taskbar; where Windows itself ignores clicks then (the matrix checks
  with a click on a plain window), the dock acts as soon as the hang ends.
  Scenario `hung-app`.
- **Elevated**: Windows does not let a program without administrator
  rights minimise or close an administrator's window. The dock asks, and
  if Windows refuses, the log says so; nothing in the dock breaks.
- **Store (UWP) apps** live in a frame window (`ApplicationFrameWindow`)
  whose app is found from the window inside it. Minimised Store apps can
  be suspended; their slot stays. Scenario `store-app` (Calculator, or Settings where Calculator is not installed).
- **Closing**: the slot of an app that is not pinned closes when its last
  window is destroyed. A pinned app's slot stays and loses its dot.

## Keyboard

- The shortcut (Ctrl+Win+Alt+D, and Win+Alt+D where Windows leaves it
  free) brings the dock to the front and puts keyboard focus on the
  app in front, else the first app after Start and Search. The focus ring shows at
  once. Scenario `shortcut-then-mouse`.
- Left and Right (Up and Down on a side dock) move between apps; Home and
  End go to the first and last. Enter or Space clicks the app (so a
  running app comes to the front and the keyboard goes with it). Shift+Enter
  starts another copy. Shift+F10 or the Menu key opens the app menu. Esc
  gives the keyboard back to the window that was in front. One that was
  minimised meanwhile stays minimised, here and when a panel or a menu
  closes.
- Alt+Shift+Left and Alt+Shift+Right (Up and Down on a side dock) move the
  focused app one place, as a drag would, and keep the focus on it.
  Narrator says its new place ("Notepad, moved to position 3 of 7").
- After the shortcut, mouse clicks behave exactly as without it: the next
  click decides from what is in front at that moment (the dock).
- F6 in the dock takes the keyboard on to the Island, then to each desktop
  widget as they are read (by row, from the left), and back to the dock;
  Shift+F6 goes the other way. The Island is left out while nothing is
  live, and a widget with windows over all of it. Nothing comes to the
  front for it: the widgets stay under the apps. In a widget the menu key
  opens its menu. On the Island Enter opens the panel. Esc gives the
  keyboard back to the window that had it, from everything on the dock,
  the Island and a widget. F6 is Kaleo's only while the keyboard is on the
  dock, the Island or a widget: no other app loses the key. Whether Shift is
  down is read from the keyboard as F6 goes down, not from the page, which
  can miss it while the keyboard is moving.
- Tab goes through the controls of the part that has the keyboard and
  stays at the last one (at the first with Shift+Tab); F6 is the way on.
  The keyboard is never on nothing: when what had it goes, it moves to
  what took the place, and with the last desktop widget it goes back to
  the window that had it. F6, Tab and Esc work even then.
- Win+T brings the dock forward with focus on the first app, as on the
  taskbar; each Win+T after moves to the next app, round to the first.
  Win+B puts focus on the tray: the Hidden icons chevron when it shows,
  else the first tile. Esc gives the keyboard back from either. A hidden
  dock comes back for these and for Win+number, and, as the taskbar does,
  when the Windows key alone opens Start (the hook sees it come up with no
  other key pressed since it went down; it takes nothing). Scenario
  `win-t`; the Windows key alone in `in-the-way.ps1`.
- How: while the dock stands in for the taskbar, a low-level keyboard hook
  on a thread of its own takes only Win+0 to Win+9, Win+T and Win+B (with
  the keys above) and lets every other key straight through. So that
  Windows doesn't open Start when the Windows key comes up after one of
  them, an unassigned key (0xE8) is pressed and released just before.
  The hook goes before the taskbar comes back on every orderly ending;
  any other ending ends the process, which removes it. Nothing in Windows
  is changed.
- Windows removes a low-level hook that answers late without telling the
  program, most often around sleep, the lock screen and a busy machine;
  the shortcuts and the masked Windows-key release would then stay off.
  So the hook is installed again, in front of any hook installed since:
  when the dock takes the keyboard (Win+T, Win+B, Win+N's menu,
  Win+Alt+D), on resume from sleep, on unlock, and on a display change or
  the display coming back on. Each reinstall is logged with its reason
  ("shortcuts: the keyboard hook is reinstalled, in front"). The CI
  `recycle` job's real-lock run fails if an unlock doesn't reinstall it.
- Kaleo's Alt+Tab is opt-in: "Use Kaleo Dock’s Alt+Tab" in the dock's menu,
  off by default. Off, the hook never touches Alt+Tab. On, Alt held and
  Tab shows the switcher (Figma 689:64838) centred on the dock's screen:
  the open windows the dock knows, most recent first, the second one
  chosen. Most recent is by when each was last in front, not by what lies
  on what: an always-on-top window lies over the one in use (KD-407). Nor
  does it matter whether a window is minimised: one that was just put away is
  the second card, as in Windows' own (KD-440). Windows not in front since
  the dock started come after those, the higher one first, then always-on-top
  ones, then minimised ones, the one minimised last first
  (`alt_tab::Place`). Tab and Right move
  on, Shift+Tab and Left go back, Up and Down go to the nearest window in
  the row above or below, and typing filters ("No windows match" when nothing does), with what the
  keys type on the keyboard that is on, so ü, ж and Space too, and with
  the English letters on them as well (a Russian keyboard finds
  "Chrome"; `search::fold` compares, as in Start search). A Chinese or
  Japanese keyboard puts words together in a window of its own, which the
  switcher can't have: there it filters by the Latin letters.
  Typing chooses the first match that isn't the window you come from, and
  that one only if nothing else matches. Backspace widens the filter, and
  with none left the window it opened on is chosen again. Esc closes it with nothing changed, and
  letting go of Alt brings the chosen window forward. Alt+Tab let go
  within 150 ms shows nothing and switches straight to the previous
  window. If the switcher isn't on screen 250 ms after the Tab, the dock
  sends Windows a Tab and Windows' own switcher opens instead; the dock's
  doesn't show any more then, however soon after it is ready (KD-439). What
  is behind it is read while its page lays the cards out in the look of the
  last time. The log line `Alt+Tab shown` has every step's ms from the Tab,
  `page_ms` aside, which the page counts itself. Alt's
  release after the switcher is masked like the Windows key's, so no
  menu bar opens. Given back with the other shortcuts. Scenarios
  `alt-tab-off`, `alt-tab-on`, `alt-tab-mouse`, `alt-tab-dead`, and
  `alt-tab-always-on-top` and `alt-tab-minimised`, which have Windows' own
  Alt+Tab take the same steps first.
- The mouse works in it too (KD-418). A click on a card brings that window
  forward and closes the switcher, also while Alt is still held: its release
  is masked as after Esc. The pointer chooses a card once it has moved by 4
  DIP; no card is chosen because it came to lie under a pointer at rest. The
  card the pointer chose has a close button at its top right. It asks the
  window to close, as its own does; the card goes when the window has, and
  one that asks to save stays. The switcher stays open meanwhile.
- If Kaleo hangs or is killed with the switcher open, Windows has the keys:
  its own Alt+Tab opens. A choice that Kaleo gets to more than a second late
  is dropped, and an Alt let go that it never heard of closes the switcher
  (`AltVerdict::LetGo`).
- The switcher is as wide as its windows need, 48 DIP from each side of the
  work area and never over 1680, and at most 80 % of its height
  (`kaleo_core::switcher_rows`). All pictures have one height and each its
  window's own width, from 0.6 to 2 times that. The height is the largest
  that fits, 168 in one row, 140 in two or 116 in three, and is chosen once,
  when it opens. A window wider than 2 to 1 has a lower picture in the middle
  of that height, and one that is smaller is not enlarged. A narrow window's
  picture stands under its icon at the left. The shapes come from the
  windows' rectangles, so no picture of an open window is asked for before
  the cards are laid out.
- In each box of the switcher Windows draws the window's live picture, whole,
  with square corners, as in the dock's previews. Of a minimised window
  Windows keeps the picture it had, so it is shown too (KD-440). Only where
  Windows has none, or nothing larger than a title bar
  (`kaleo_core::preview::is_whole`), the box holds the app's icon at 48 px;
  minimised windows are asked about before the cards are laid out, as their
  rectangles don't tell. The other pictures are asked for right after the
  switcher shows, and only for the cards in sight, so many
  windows don't cost it the 250 ms above. The switcher reads what is
  behind it once, before it shows, and takes the tone and guard its texts
  need there, as the menu and the previews do. The CI `design` job opens it
  over a white and a black window, and looks inside the boxes.
- With more rows than fit, the switcher shows as many whole ones as there is
  room for, and a line under them says which windows ("5 to 16 of 19").
  While typing, the card keeps the width and the pictures it opened with, and
  the field says how many match ("3 of 19"). What the keys do is said in
  Settings, Keyboard, under the switch, and by Narrator.

## App menu (right-click)

Figma "App menu - jump list" (826:35045), frames such as "Jump list -
Chrome - Light - Four petals" (829:34541) and "Jump list - long list -
125% - Light - Four petals" (835:41302); before it, "App menu"
(464:27614).

- Contents, top to bottom, as the Windows 11 taskbar's jump list:
  - The file groups, in one area with no divider between them:
    **Pinned** (what the user pinned in the app's jump list, in their
    order, up to 20), then the app's other groups in the app's order: the
    app's own categories under the app's names (Chrome's "Most visited",
    "Recently closed") and the lists Windows keeps for it, **Recent** or
    **Frequent**, up to 10 items each. An app that never set a list of its
    own gets Recent, as on the taskbar; an app that did gets Recent or
    Frequent only if it asked for them. A pinned item shows only under
    Pinned. Icons: a web page (globe), a folder (open folder), else a
    file.
  - A divider, **Tasks**: the app's own tasks (Chrome's "New window", "New
    Incognito window"), up to 16, separators left out. A task that opens a
    private window gets the eye-off icon, any other the monitor.
  - A divider, **New window** (or the app's name when it is not running:
    starts it), **Pin to dock** or **Unpin from dock**.
  - A divider, **End task** (see below) above **Close window** (one window,
    with the Alt+F4 hint) or **Close all N windows**.
  - A part with nothing in it is left out with its divider.
- Choosing a pinned or recent item opens it as the jump list does; a
  shortcut item (a browser's page, a task) runs its program with its
  arguments and working folder. Differs: the taskbar offers to pin or
  unpin an item on hover; the dock only reads the jump list, so it has no
  pin button on items.
- How the jump list is read (read only, nothing written anywhere):
  Recent and Frequent come from Windows (`IApplicationDocumentLists`).
  Windows has no API for an app's pinned items, its own categories or its
  tasks, so these are read from the files the taskbar keeps in
  `%APPDATA%\Microsoft\Windows\Recent`: `AutomaticDestinations\<id>.automaticDestinations-ms` (an OLE compound file whose `DestList` stream
  marks pinned entries and their order; each entry is a shortcut stream) and
  `CustomDestinations\<id>.customDestinations-ms` (the app's categories and
  tasks, each a shortcut). `<id>` is the CRC-64 Windows uses, of the app's
  AppUserModelID in upper case. Each file is copied into memory (at most 8
  and 4 MB) and read there: the compound file by Windows
  (`StgOpenStorageOnILockBytes`), each shortcut by the shell's own
  `IShellLinkW`; the layout around them is checked byte by byte
  (`crates/core/src/jumplist.rs`). Because the layouts are not documented
  by Microsoft, a file in a layout the dock doesn't know gives fewer items,
  never a wrong one: an unknown `DestList` version gives no Pinned, and an
  entry in a custom category that isn't a shortcut (its length can't be
  known) ends the reading of that file there, with Recent added in case it
  was further on. The log gets counts only, never names, paths or
  addresses.
- The menu never waits on the jump list for more than 250 ms (KD-281).
  Windows reads the list and can take as long as it likes: a recent file
  on a network share that no longer answers held the read, which ran on
  the apps thread, so the menu never opened and every other click on the
  dock waited behind it. Now the list is read on a thread of its own
  (`jumplist::read_within`, `kaleo_core::one_read`); after 250 ms the menu
  opens without it, with the app's own rows (New window, Pin, Close). A
  read that is still going for an app is waited on by the next
  right-click, and a second one is never started beside it. Nothing is
  asked about an item on a network share (a UNC path, or a drive Windows
  has as a network drive): its name and its icon come from its path, and
  a shortcut's from what the shortcut keeps. Opening it is the user's own
  click and goes to the share as it would from File Explorer.
- **End task**, as on the Windows 11 taskbar: shown only while the app is
  running and Windows' own setting is on (Settings, System, For
  developers, End task; read from
  `HKCU\...\Explorer\Advanced\TaskbarDeveloperSettings\TaskbarEndTask`,
  or `Advanced\TaskbarEndTask` where an early build kept it, each time
  the menu opens, never written). It ends at once, as Task Manager's End
  task does, each process that owns one of the app's windows (for a Store
  app, the app inside the frame, not the frame's host). An app opened from
  the dock is ended like any other. Never the dock or its own programs (its
  web view, its watchdog), never File Explorer or another part of the shell.
  An administrator's app can't be ended by the dock (it has no
  administrator rights): nothing happens and the log says so. Logged as
  `apps: end task` with the app, the counts, why any process was kept
  and its number (never its name). Scenarios `end-task` and
  `end-task-opened-from-dock`.
- Shift+right-click on a running app opens the **window menu** instead:
  one window gets Restore, Minimise, Maximise and Close (Alt+F4); several
  get Restore all windows, Minimise all windows and Close all N windows.
- Placement: centred over its icon, 12 px off the glass on the screen side
  (the flyout gap every part above the dock shares), slid along the dock
  just enough to stay 8 px inside the screen. It never covers the dock.
- Look: Clear glass card, 280 px wide (the dock's other menus 256), 8 px
  padding, 16 px corners; rows 32 px high with a 16 px icon, 12 px gap
  and 12 px side padding; the hovered or focused row gets the soft well;
  dividers are 1 px lines with 4 px above and below; headings (Pinned,
  Recent, Tasks) are captions.
- A long list: the menu is never taller than the room beside the dock
  less 24 px. Only the file groups give way and scroll (a 3 px bar, the
  wheel, or the keyboard moving onto a row); Tasks and the actions always
  show. Scenario `jump-list-tasks`.
- It opens with the pointer or the keyboard. From the keyboard, focus is
  on its first row. Up and Down move, Home and End jump, Enter chooses,
  Esc closes.
- It takes the keyboard while open, as the taskbar's menu does, and gives
  it back to the window that was in front when it closes without a choice.
  A choice acts on the windows as they are when it is chosen (a window
  that closed while the menu was open is skipped).
- It closes on a choice, Esc, a click anywhere else, a right-click on the
  same app, the dock's shortcut, or when the app it belongs to stops
  running and is not pinned. A right-click on another app opens that
  app's menu instead. Scenario `menu-while-windows-change`.
- The dock's own menu (right-click on the empty glass or on Start): Copy
  diagnostics, Quit Kaleo Dock. Same card and rules.

## Window previews

Figma "Window previews" (464:27495).

- Hover a running app for 400 ms, or click an app with several windows.
- Placement: centred over the app, 12 px off the glass (the flyout gap),
  and 12 px inside the work area's sides.
- One tile per window, in the order they opened, with its title and a
  live thumbnail; a minimised window shows the picture Windows kept of it,
  or its icon if there is none (KD-440). Click a tile: that
  window comes to the front.
- Close (Figma "Previews - close on hover" 830:36479): the close button
  (Kitset close, 20 px on the well, 8 px in from the tile's top-right)
  shows on the hovered tile, and on the tile that has the keyboard. Tab
  reaches it; Narrator reads "Close" and the window's title. A click on
  it, or Delete on a tile with the keyboard, closes that window the way
  its own close button does (`WM_CLOSE`): the app may ask to save, and
  nothing forces it. The tile goes once the window has, the previews lay
  out again, and close when no tile is left. The card shrinking from under
  a still pointer is not the pointer leaving: the previews stay until the
  pointer moves off the app and the previews, and close 250 ms later.
  Middle-click a tile: the same. Scenario `preview-close`.
- Peek (Figma "Previews - Peek" 830:36987): the pointer resting on a tile
  for 500 ms (Windows' own Peek delay) shows that window at its own place
  and size, with every other window on its screen faded to 15% over the
  wallpaper. The wallpaper shows as it is, with no dark layer over it. The
  dock and the previews stay above it, undimmed. A minimised window shows
  where it restores to. Moving to another tile peeks that one at once;
  leaving the tiles (back to the dock or away), a click, Esc, a menu
  opening, the previews closing and the dock quitting end it at once. A
  window that closes during Peek drops out of it. Peek fades in and out
  in 120 ms, with no fade when Windows' animation effects are off. No
  window is ever moved, restored, brought forward or faded itself: Peek
  draws live DWM thumbnails of them into a window of its own (the
  desktop, then the others in their order at 15%, then the peeked one at
  full). Scenario `peek`; design shot `c-peek` checks a bit of wallpaper
  is unchanged and a faded window is at most 20% of itself.
  Differs: Windows' Peek turns the other windows into glass outlines; it
  does that with a call Windows doesn't document, so the dock fades them
  instead. The wallpaper is the desktop's own window drawn by DWM (icons
  included); where DWM won't draw it, the dock paints the wallpaper
  picture from Windows' settings, without the icons.
- Thumbnail toolbar buttons (Figma "Previews - thumbnail buttons
  (optional)" 830:37783): not built. Differs: apps hand these buttons
  (`ITaskbarList3::ThumbBarAddButtons`, such as a media player's play and
  skip) to the taskbar itself, and Windows offers no supported way for
  another program to read them or press them.
- More than fit on the screen: the wheel moves by whole tiles.
- The previews close when a menu opens, when the app is clicked, or 250 ms
  after the pointer leaves both the app and the previews.
- They can open about two seconds after the dock starts. A rest of the
  pointer on an app, or a click on one with several windows, from before then
  is kept, and its previews open as soon as they can, unless the pointer has
  left the app or the dock or 10 seconds have passed (KD-376).

## A file dragged over the dock

As on the Windows 11 taskbar: a file or folder rested on a running app's
icon brings the app forward, so it can be dropped in the app's window.
Only files and folders, as File Explorer drags them: the dock is told of
a drag only when it carries file paths. An attachment dragged out of
Outlook, a link or a picture out of a browser, and text bring nothing
forward yet; they come after launch (KD-290).

| The file rests about 600 ms on | What happens |
|---|---|
| The icon of an app with one window | That window comes forward (restored if it was minimised). It is never minimised, also when it is in front already |
| The icon of an app with several windows | Its previews open |
| A preview | That window comes forward and the previews close |
| The icon of an app that isn't running | Nothing. Opening the file with the app comes after launch |
| Start, Search, "More apps", a widget, the glass | Nothing |
| The File shelf's tile | Nothing while it rests; a drop there parks the file, as before |

- Moving about on one icon doesn't start the wait over; moving to another
  icon does. Leaving the dock cancels it. Once a rest has counted, staying
  longer does nothing more.
- A drop on an app's icon does nothing.
- A dock that hides comes out for a file as it does for the pointer:
  the file rests at the dock's edge for the same short moment (120 ms)
  and the dock slides in, on every edge; it stays while the file is over
  it and hides again 300 ms after the file has left, unless previews the
  drag opened hold it (`drag_hold.rs` tells the dock's hide rule of a
  drag as the page tells it of the pointer, KD-285). Seen on Windows on
  all four edges: out after 119 to 152 ms, where the plain pointer takes
  115 to 120 ms (run 51698611372).
- No icon grows, lights up or shows its name while a file is dragged over
  it: the page hears no pointer while another program drags, and nothing
  is drawn for the rest either.
- Previews a drag opened follow the file as they follow the pointer: they
  stay while it is on their icon or on them, and close soon after it has
  left both.
- How: the dock's window hears the drag through a drop target of
  Kaleo's own (`kaleo_core::win::drop_target`), the page says which app's
  icon the file is on, once per change (`src/dock/useFileHold.ts`), and
  the core waits and acts (`kaleo_core::drag_hold` is the rule,
  `src-tauri/src/drag_hold.rs` the timer). Over the previews, their
  pointer hook says where the file is. Nothing runs while no file is over
  the dock.
- Why a target of Kaleo's own: the web view library registers one on the
  web view's windows once, when the web view is made. On the dock a drag
  stops at `Chrome_WidgetWin_0`, which is registered and answers None to
  every file, a program's own list and File Explorer's kind alike (run
  51684211434), so Tauri's `DragDropEvent` never came and neither a rest
  on an icon nor a drop on the File shelf's tile could work. Kaleo puts
  its own target on the dock's windows: those of its own process and those
  of the dock's own web view's browser process, which the web view names
  itself. A window of any other process is left alone. What sits on a
  window comes off first, and the target goes on again whenever those
  windows can have changed: when the web view is built, when its page has
  loaded, and when the dock has drawn. Never on a timer. One line in the
  log says what each window answered, only when that changes; no path and
  no file name is ever logged.
- It has to be on the web view's windows. A file over an icon is over two
  windows of the web view's browser process (`Chrome_RenderWidgetHostHWND`
  and `Chrome_WidgetWin_1`), and Windows offers the drag to those. With
  the target only on Kaleo's own windows above them, Windows let it on
  and the file was still answered None (run 51692858724). With it on
  those two as well, the file is answered Copy and the dock is told (run
  51698611372). A fifth window under the dock, `Intermediate D3D Window`,
  belongs to yet another process and is left alone.
- Seen on Windows (run 51698611372, all cases judged): a rest on an icon
  brings the window forward after about 595 ms, for a program's list of
  files and for File Explorer's kind alike; a rest on an app with two
  windows opens the previews and a rest on one picks it; a quick pass
  brings nothing forward; a drop on the File shelf's tile parks the file;
  a drop on an icon leaves the dock as it is, and its page loads nothing.
  Windows never refused to bring a window forward in the middle of a drag.
- What the pointer says (KD-300): a dragged file is told "copy" over the
  File shelf's tile only, and "no drop" on the rest of the dock, an app's
  icon included, where a drop does nothing. The page hears no pointer
  while another program drags, so it tells the core where its file-taking
  places are (`src/shelf/dropPlaces.ts`): when one comes or goes, when
  the window changes size, and when the core asks, which it does as a
  file comes over the dock, in case the tile has moved since. A page that
  starts loading takes its places with it. Windows hands a drop over only
  where the last answer was "copy", so a file let go on an icon ends the
  drag and nothing more. The dock is told of the file either way: a rest
  on an icon and a hidden dock coming out do not hang on the answer. Not
  run on Windows yet.
- A place can move while a file is held (KD-305). A dock that hides is
  asked as the file reaches the strip at the screen's edge, where its
  glass still stands off the screen, and then slides in with the file
  never leaving the window; icons can shift along the dock too. So the
  page says its places again each time it is told the file has moved,
  and when something on it has finished sliding. It never says the same
  twice, so a file over a dock that stands still costs nothing.
- The page's word on which icon the file is on counts only while the
  file is over the dock (KD-302). The page answers a moment after it is
  told where the file is, so on a quick pass its answer comes when the
  file has already left; heard then, it started a wait that nothing
  ended, and the window came forward for a file long gone.
- Nor does a word about an earlier visit count (KD-313). Each time the
  file comes over the dock from outside is a visit with a number; the
  core tells the page the number with the file's place, the page says it
  back with its answer, and only an answer about the visit that is on is
  heard. Without it a file that crossed an icon, left and was back over
  plain glass within milliseconds was over the dock again when the word
  about the icon arrived. The page also says "no icon" as the file
  leaves.
- The widgets' window has the same target and the same bound (KD-298):
  a file let go on the File shelf on the desktop is parked and one let go
  on Pinned files is pinned, and a dragged file is told "copy" over those
  two and "no drop" on the other widgets. The target goes on as the
  window is made and comes off before it is destroyed. Not run on Windows
  yet.

## Tooltip

Figma "Dock tooltip" (682:56978), rules 683:69688.

- Shows the app's name after the pointer rests on it for 400 ms, as on the
  Windows 11 taskbar; on Start, "Start"; on Search, "Search". With 2 or
  more windows the count follows the name
  ("Telegram 2 windows", the count in the secondary ink).
- It shows wherever resting does not open previews: on an app that is not
  running, and on a running app after a click, while the pointer stays.
- Goes as soon as the pointer leaves the app or presses. Never shown while
  window previews or a menu are open: previews or a menu opening take it
  away, and a drag starting does too.
- Placement: 12 px off the glass (the flyout gap) on the side away from
  the screen edge, centred on the icon, slid along the dock to stay 8 px
  inside the screen.
- Look: the shared glass (see Glass below) as a label, 32 px tall, 7 px by
  12 px padding, 10 px corners; Funnel Sans Medium 12/16.

## Glass

Figma "Glass" (389:20361). Every surface (the dock, window previews,
menus, tooltip, the dragged tile and its label) uses one style,
`src/styles/glass.css`:

- Fill: Clear glass, Light `#FBFAF7` at 10%, Dark `#0E1014` at 20%, over
  Windows' blur of what is behind (none behind the dock, which shows the
  wallpaper, or behind the dragged tile). With Windows' transparency
  effects off the fill is drawn solid.
- Rim: 1 px inside, a gradient from top to bottom. Dark 22% at the top,
  10% on the sides from 45% down, 3% at the bottom; Light 55% all round.
  Prism (when a Scene uses it) keeps the top and tints the sides with the
  Scene accent at 30%, the bottom at 6%.
- Highlight (inner, 0 1 0.5) and shade (inner, 0 -2 8).
- Drop shadow 0 12 32, 12% light, 28% dark: drawn by a native layered
  window under the dock and under each popup, so it can fall outside the
  popup's window; the "Let go to cancel" label draws it in CSS.
- Legibility: with this tint, ink keeps 4.5:1 over windows of the glass's
  own tone as far as mid-grey (Light glass down to `#737373`, Dark glass up
  to `#777777`), not over a window of the opposite tone. One desk, one tone
  (KD-448): in Auto each popup that opens from the dock (a menu, the
  previews, the tooltip, the dragged tile and its label, a panel) has the
  dock's tone as it opens, and a desktop widget's menu the desk's. Just
  before it shows, the screen where it goes is read in 16 px cells (Windows'
  blur mixes about that much into one). Where a text of that popup would
  have less than 4.5:1 over a cell, the fill is glass/guard
  (`--kd-glass-guard`, the site's and Figma's): the Clear base from 62%
  Light or 55% Dark up, as much as the faintest text needs, and never the
  other tone. At 125% a menu of a Dark dock over a white window has 70%, a
  panel 89%; of a Light dock over a black one 70% and 84%. An open popup
  keeps its look if the dock turns meanwhile. Alt+Tab and a toast
  have the desk's tone too, as the Island and the widgets have it (KD-568,
  KD-569: a dark picture's bright spots turned them Light alone). The pixels are
  averaged and dropped at once; nothing is kept. Previews and the dragged
  tile keep the look read when they first show (read again while on screen, they would
  read themselves). "Let go to cancel" travels with the pointer over
  whatever is there, so its label is solid (page/raised in the tone that was
  picked), whatever the glass style. Differs: Figma 682:56984 draws it in
  Clear glass, which can't be read over a window of the other tone (KD-377).

## The matrix

Each scenario runs 20 times in a row on the CI runner's desktop, with
small test apps the script builds (one window, two windows, a window that
flashes, a window that stops answering, a window that opens and closes on
a timer, a window with a jump list task). Any failure fails the job. A
flaky pass is a failure: the fix is to find the race, never to wait
longer.

| Id | What it checks |
|---|---|
| `click-toggle` | Click: in front, minimised, in front again. Minimising hands the front to the next app, never the dock |
| `fast-clicks` | 2 to 5 clicks under 300 ms apart: the end state follows the count |
| `click-during-animation` | A click while the window is still animating its minimise or restore |
| `next-app` | Minimise app A from the dock; Windows brings app B forward; the first click on B minimises B |
| `several-windows` | Click opens the previews; Ctrl+click cycles through the windows |
| `preview-close` | The close button on a hovered tile closes that window only; its app keeps running |
| `peek` | Resting on a tile shows Peek (topmost, click-through, the peeked window in its lens) without changing the window in front; leaving ends it within 300 ms and its windows are destroyed |
| `windows-churn` | Windows open and close while the app is being clicked |
| `shortcut-then-mouse` | The shortcut, the focus ring at once, Esc, then a mouse click |
| `menu-while-windows-change` | A menu stays usable and closes cleanly while its app's windows come and go |
| `end-task` | With Windows' End task setting off the row is absent; on, End task ends the app within 3 s and its slot closes |
| `end-task-opened-from-dock` | An app opened by a click on its pin (the dock is its parent) is ended by End task within 3 s; its pin stays, not running |
| `jump-list-tasks` | An app's own task shows under "Tasks"; choosing it runs it |
| `start-toggle` | Click opens Start, the next click closes it |
| `search-over-start` | Search opened over an open Start: Start goes, ours has the keyboard; the Windows key: ours goes |
| `search` | Search opens with the keyboard; "ProbeA" puts ProbeA first and Enter brings it forward with search gone; `12*(3+4)` shows a row named with 84; Esc closes search and gives the keyboard back |
| `attention` | A flash shows attention; bringing the window forward clears it |
| `hung-app` | A click on an app that stops answering never stalls the dock; a click on another app still acts |
| `store-app` | Calculator (Settings where it is not installed): click, minimise, restore |
| `drag-reorder-restart` | Drag a pin to a new place; after a restart the order is kept |
| `drag-unpinned-between-pins` | Drag a running app that is not pinned between two pins; it stays there, and leaves when it closes |
| `drag-esc` | Esc during a drag puts the app back; nothing moves or is saved |
| `drag-outside` | Releasing off the dock puts the app back; nothing moves or is saved |
| `drag-windows-churn` | The dragged app's windows open and close during the drag; the drop still lands |
| `drag-magnify` | A drag with magnify on lands where the slot showed |
| `click-wobble` | A press that wobbles a few pixels is still a click |
| `<id>-left`, `<id>-top` | `click-toggle`, `fast-clicks`, `click-during-animation`, `several-windows`, `click-wobble`, `drag-reorder-restart`, `drag-unpinned-between-pins` and `drag-esc` again, with the dock on the left and the top edge |
