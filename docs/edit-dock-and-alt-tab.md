# Edit dock (KD-417) and a wider Alt+Tab (KD-418)

The owner's decisions, 26 December 2026. Both go in before launch, after the
build that is being tested now. They don't hold that build up.

Working order for each: read this and the code it names, post pictures first
(sample data only, 1536 x 960 at 125 %, Dark and Light, made with the app's
own components), wait for the orchestrator's word on them, then wire it up.

## KD-417: Edit dock

What the website's Edit panel does, in the app, reduced to what an app needs.

### The way in
- One way only: right-click on empty dock glass or on Start, first row
  "Edit dock" (`dock_rows` in src-tauri/src/menu.rs). When an update waits,
  "Restart to update" stays above it. The menu key opens the same menu.
- No button in the dock, no button in Settings, no note at the first start.
- "Widgets" stays in the menu: that is where widgets for the desktop are.

### The panel
- Rises next to the dock, 12 px away, centred on it: above a bottom dock,
  below a top one, beside a left or right one. 720 px wide, at most 460 px
  high and never more than 60 % of the work area. Radius 24, padding 16, the
  shared glass, tone and guard read from what is behind it like every popup.
- Top row: "Edit dock"; beside it, in secondary ink, whose dock it is
  ("Create", or "Desktop"); at the right Undo (icon button) and Done (accent).
- Then a search field and two segments, Apps and Widgets. Typing looks in both
  and shows the hits of both under their names. The top rows stay, the tiles
  scroll. Nothing may be cut at the panel's edge.
- Apps: every app the search knows, once each, by its real icon (32 px) and
  name (two lines at most). Those in the dock come first, the rest A to Z.
  The order is made when the panel opens and stays: no tile moves when pressed.
- Widgets: every kind that has a dock tile (`docks` in src/library/core.ts),
  with its glyph and name.
- In the dock: a thin accent ring and a dot. Not in it: a small plus on hover.
  Never by colour alone.

### What it does
- Press a tile: in or out of the dock at once. An app goes behind the last
  pinned one, a widget behind the last widget.
- Drag a tile from the panel into the dock: it lands where it is let go, the
  neighbours move apart as in a normal drag (useDrag.ts, icon_drag.rs). Let go
  anywhere else: nothing changes.
- In the dock, while editing: each pinned app and each widget has a small
  minus at its corner (18 px drawn, 24 px to hit, whole inside the dock's
  window at every size and edge). Apps and widgets can both be dragged to a
  new place. Start, search, tray and clock have no minus and stay. An app that
  only runs has no minus. A pinned app that runs and is taken out stays until
  it closes, as on Windows' taskbar.
- While editing, pressing an icon or a tile opens nothing; magnify, previews
  and tooltips are off. No wiggling.
- Undo (also Ctrl+Z) takes back the last change, as many as were made since
  the panel opened.
- Every change is saved as it is made, into the Scene that is on. A crash or
  End task loses nothing.
- Done, Esc (first clears the search) or a press in another app closes it. A
  press on the dock doesn't. A full-screen app and the lock screen close it.
  A Scene change keeps it open and shows the new Scene's dock.
- With "Hide the dock" on, the dock stays out until the panel has closed.
- More widgets than the dock has room for: the "+3" tile as today.

### Left out on purpose
Position, Size, Shape, Scene, glass style, battery style, setup code. They have
their pages in Settings. The website isn't changed.

### It is right when
- it opens once, at its final size, within 100 ms of the press, and never jumps
- no new web view and no polling; memory is back where it was 60 s after Done
- keyboard alone does all of it: Tab, arrows in the grid, Enter in and out,
  Alt+Shift+arrow moves in the dock; Narrator says name, "in the dock" or not,
  and each change
- Dark, Light, solid (transparency off), contrast themes, 200 % text, reduced
  motion, four edges, sizes S, M and L, all eight docks
- on Windows, filmed: open, add an app, add a widget, drag one in from the
  panel, reorder an app and a widget, minus, three times Undo, Done, restart:
  the dock is as it was left. The same with Hide on Always over a maximised
  window. Any frame that can't be judged is red.

## KD-418: Alt+Tab, wider and better

Today: a fixed card 944 px wide (61 % of the owner's screen), four windows in
a row, every window in the same 200 x 124 box, tall and wide windows with empty
room beside them, a line of instructions, and no mouse at all.

### Size and layout
- It grows sideways first: as wide as its windows need, up to the work area
  less 48 px at each side, never above 1680 px. Few windows: it hugs them.
- Each picture has its window's own shape: one height for all, the width by the
  window's ratio, between 0.6 and 2.0. The card is never narrower than 148 px.
- Picture height 168 px while all fit in one row, 140 in two, 116 in three. The
  largest that fits is taken, chosen once when it opens; filtering doesn't
  change it. Never above 80 % of the work area's height; more than three rows
  scroll by rows as today.
- Rows are centred, the last one too. 12 px between cards, 16 px inside.
- Each card: app icon 20 px, title in one line, the picture under it, radius 8
  on the picture. A minimised window: its app icon at 48 px in a 16:10 box.
- The chosen card: accent tile and 2 px rim as today.
- The line of instructions goes. The filter field shows once something is
  typed. "5 to 12 of 19" stays only when rows are out of view. What the keys do
  is said in Settings under its switch, and by Narrator.

### Mouse
- Press a card: that window comes forward and the switcher closes, also while
  Alt is still held (its release is masked as after Esc).
- The pointer chooses a card only once it has moved: no card lights up under a
  pointer that just rests there (that rule stays).
- On hover a close button at the card's top right; it closes that window, the
  card goes and the switcher stays. A window that asks to save stays in it.

### Keys
- Tab, Shift+Tab, Left, Right as today, by last use (KD-407). Up and Down go to
  the nearest card in the row above or below, not to the next one.

### It is right when
- it shows within the 250 ms that are allowed, with 19 windows, at 100, 125 and
  150 % (KD-358 failed there; the card is bigger now, so measure this first).
  The ratios come from the windows' own rectangles, without registering a
  picture before the card is laid out. If it can't be held, the size gives way,
  not the 250 ms.
- a quick Alt+Tab still shows nothing and goes to the last window
- 1, 2, 5, 9 and 19 windows; one tall phone-like window, one ultra-wide one, one
  minimised; Dark and Light; over a light, a dark and a half-and-half screen;
  screens of 1280, 1536, 1920 and 2560 px
- it stays off by default, and Windows' own Alt+Tab is there whenever ours isn't
