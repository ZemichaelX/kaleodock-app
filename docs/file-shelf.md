# The File shelf

Lane 4. Design: Figma "File shelf" 930:41220 (S, M, L and the dock tile, on the Widgets page) and "File shelf flyout" 932:41930.

## What it is

Files you park for later. Drag files from anywhere onto the shelf's tile in the dock, they wait there, and you drag them out into any app.

- It keeps **links**, never copies. A file that was moved or deleted shows as "Moved or deleted", with Remove. One whose drive isn't there now (a network drive while the network is away, a stick that was pulled out) shows as "Drive not connected" and is back with the drive.
- The links are kept on this PC (`%LOCALAPPDATA%\KaleoDock\shelf.json`) across restarts until cleared. Nothing is sent anywhere and no path is written to the log.
- A file is never opened or read: only its size and whether it is still there.
- **S**: the count and a stack of the newest three. **M**: the first four with their size. **L**: the list with kind, size and the folder each came from, where more can be dropped, the total and Clear all.
- **Dock tile**: three stacked thumbnails and the count. A click opens the flyout. Only this tile catches drops for the shelf.
- **Flyout**: every file. Drag a row out (a grip shows on hover), Remove on hover or on a missing file, Clear all.
- The newest is on top. A file parked twice moves to the top instead of showing twice. The shelf holds 100: parking more lets the oldest go.

## What is built, and where

| Part | File | State |
|---|---|---|
| The rules: links, order, no doubles, the cap, the saved file, names, kinds, sizes and the words | `crates/core/src/shelf.rs` | Done, 10 tests, runs on any OS |
| The widget's faces (S, M, L) and the dock tile's inside | `src/shelf/FileShelf.tsx` | Done, 8 tests, checked against Figma in both tones |
| The flyout | `src/shelf/ShelfFlyout.tsx` | Done, 4 tests, checked against Figma in both tones |
| Its Kitset icons (tray-add, file-text, file-zip, file-remove, grip-vertical) | `src/shelf/icons.ts`, made by `scripts/gen-shelf-icons.mjs` | Done, the way lane 2's `gen-local-icons.mjs` does it |
| Run time: loading and saving the file, what the disk says, adding, removing, clearing, which file may be dragged out | `src-tauri/src/shelf.rs` | Compiled and started (`mod shelf;`, `start_shelf`). Type-checked for Windows; its rules are the core's tests |

## What is left, all in shared files (the lead's half, placed after the freeze)

### 1. Done: the modules are compiled and the links load at start

`pub mod shelf;` in `crates/core/src/lib.rs`, `mod shelf;` in `src-tauri/src/lib.rs`, and `start_shelf` in `src-tauri/src/app.rs` are in the PR as a "For the lead" commit, so the shelf's tests run in CI. Until the three parts below exist, a change to the shelf is only counted in the log and nothing shows in the app.

### 2. Done: the commands and the faces on the core

In the PR for the tile and the flyout, as a "For the lead" commit (`ipc.rs`, `build.rs`, `app.rs`, bindings, generated permissions, grants for the widgets', the dock's and the popups' windows):

| Command or event | Arguments | Returns | Calls |
|---|---|---|---|
| `shelf_read` (async: a sleeping drive can take a moment) | | `ShelfContents` | `shelf::view()` |
| `shelf_add` (async) | `paths: Vec<String>` | how many are new | `shelf::add(&paths)` |
| `shelf_remove` | `path: String` | | `shelf::remove(&path)` |
| `shelf_clear` | | | `shelf::clear()` |
| `shelf_drag` | `path: String` | | `shelf::drag(&path)`; returns at once, the drag runs on its own thread |
| event `ShelfChanged` | | | `start`'s `tell`, to every page that listens |

`ShelfContents` has the shape of `ShelfView` in `src/shelf/types.ts`, each image with its `thumb`.

In `src/shelf`, each on a `ShelfCore` (`shelfCore.ts`: `read`, `listen`, `add`, `remove`, `clearAll`, `dragOut`):

- `ShelfWidget({ size, core })`: the desktop widget.
- `ShelfDockTile({ core, frame, onOpen })`: the dock's tile in the shell's frame, labelled "File shelf, 4 files"; a press calls `onOpen`.
- `ShelfPanel({ core })`: the tile's flyout, 340 wide.

They read the shelf when they are made and again on `ShelfChanged`. Before the first answer they draw nothing.

### 3. Placed in the app

The tester's comparison gave lane 4 the shelf's registry entry, its window and the drop on its tile. They are in, over the lead's and lane 2's files in commits marked for them.

- **The registry entry**: kind `FileShelf`, "File shelf", S, M and L, and it docks. In the library under Files.
- **The cores** in `src/ipc/core.ts`: one `tauriShelf` for the desktop widget, the dock's tile and the flyout.
- **The flyout** is one of the dock's panels (the popups' window): a press on the tile opens it above the tile, a press again, Esc or a click elsewhere closes it. Its code is loaded when the tile first opens it. In the panel it is a group, the panel being the dialog.
- **A drop of files** on the tile in the dock, or on the widget on the desktop, parks them. The app holds the dropped paths for two seconds and tells the window where the drop was; the shelf under it answers "mine" (`shelf_take_dropped`) and the links are kept. The paths never pass through a page. A drop anywhere else on the dock or the desktop stays what it was.
- **The dock tile's code** is in files of its own (`ShelfDockTile.tsx`, `ShelfTile.tsx`), so the dock loads no widget with it.
- A shelf on a page with no core behind it (the library's preview has a sample) shows as empty.

### 4. Written, not yet run on Windows: the two Windows calls (`crates/core/src/win/shelf.rs`)

Both are in the same "For the lead" commit as the commands, type-checked and linted for Windows. Neither has run on a real PC.

- **Dragging a file out**: `drag_out(path)`, an OLE drag (`DoDragDrop`) with the shell's own data object for the file, which carries it as `CF_HDROP`, so any app takes it as it would from Explorer. It is offered as a copy or a link, never a move: the file stays where it is whatever takes it. It runs on a thread of its own (`shelf-drag`), never the UI thread, so the app goes on answering for as long as the file is held; OLE is started on that thread and ended when the drag is over. `shelf_drag` returns at once. One drag at a time: a second one asked for while one runs is dropped.
  - Two guards against a drop nobody meant. If the button is already up when the drag would start, nothing is begun: a drag started then would drop the file at once on whatever lies under the pointer. And while the drag runs, whether the button is still held is read from the mouse itself (`GetAsyncKeyState`), not from the key state Windows passes to the drop source: that one is the dragging thread's own, and a thread made for the drag has never seen the button go down. Nothing is shared with the UI thread.
  - The button is the mouse's main one: the right one where the user swapped the buttons in Windows (`GetSystemMetrics(SM_SWAPBUTTON)`), since Windows reports a held button by its physical side.
  - The disk is asked again when the drag is asked for. A file that is gone is not carried, and the pages are told, so its row reads "Moved or deleted".
  - The command is `shelf_drag(path)`, and the page's `core.dragOut(path)`. Only `shelf::drag_path` decides which file: the path is checked against the shelf, so a page can't make the dock hand out a file that was not parked.
  - The log says how a drag ended ("taken", "let go or cancelled", "not begun"), never which file.
- **Thumbnails**: `picture(path, 64)`, the shell's thumbnail for an image (`IShellItemImageFactory`, thumbnails only), as a PNG. `shelf_read` puts it in each image's `thumb` as a `data:` URL, for the first 12 images on the shelf; every other file, and an image the shell has no thumbnail of, shows its kind's icon. The pictures are read off the UI thread and are not kept or written anywhere.

What to look at on its first run: that a drag from the flyout's panel starts while the web view still has the mouse (the page's `dragstart` is cancelled and the command sent; Windows' drag then takes the mouse over), that the page does not think the button is still down afterwards, and that `ui-stalls.log` stays empty across a long drag.

### 5. A file moved or deleted in Explorer

Nothing tells Kaleo when a parked file is moved or deleted, and it does not watch folders. The core asks the disk on every read of the shelf, and the page reads when a face is made, when the shelf changed, when its page comes back into sight, when the pointer comes onto the widget or the flyout (once per coming on; not again while a read is on its way), when the dock tile is pressed, and when a drag is refused because the file is gone. Never on a timer.

### 6. The shelf's file is never written over unread

`shelf.json` is read once at start-up.

- Not there: an empty shelf.
- There, and it can't be read just now (in use, no access, a slow drive): it is tried again for three seconds, off the UI thread (`crates/core/src/patient.rs`). What is parked meanwhile is kept in memory and joined to it when it is read. Nothing is written meanwhile.
- Still held after the three seconds: it is left alone for this run (KD-131). Nothing is written over it, and it keeps its name, so the next start reads it again. Before, it was renamed after three seconds and never read again, and the files parked in it were gone from the shelf for good. The shelf starts empty for this run and says so in one line, "Files you add now won't be kept after a restart.", on M, L and the flyout; S has room for the count only, so there it is the face's name for a screen reader and its tooltip. On M the line takes the room of the second row of files. The view carries it as `notKept`. During the three seconds of tries nothing is said: what is parked then is joined to the list and kept.
- Read, and not a shelf this build knows (damaged, or from a newer version): the shelf starts empty, and the file stays as it is until something is parked. Before that save writes a new file, the old one is kept beside it as a copy, `shelf.damaged-<time>.json`. If the copy can't be made, nothing is written and the line above shows.
- A save writes the whole shelf beside its file, flushes it to the disk and swaps it in, the same write as the settings', so a crash or a power cut leaves the old file or the new one, never half of one. A save that fails shows the same line until one works.

The rule is the one the Island's and Smart moments' files follow (`crates/core/src/kept.rs`, docs/kept-choices.md); `kaleo_core::shelf::open` applies it to the shelf.

## The flyout in the dock's panel: height and keyboard

The same two rules as the bell's list (docs/notifications.md), since both sit in the dock's panel:

- **Height.** The flyout is never taller than the room beside the dock (`--panel-room`). Six rows show and more scroll, as before; on a short screen fewer rows show and the head, the lines and the foot keep their place.
- **Keyboard.** Opened from the keyboard, the first row's remove button takes the focus once the flyout is loaded; with nothing parked the flyout itself takes it. After a file is removed with its button the focus goes to the button of the row that takes its place (the next, or the one before if it was the last); with no row left, or after Clear all, to the flyout itself. Never to the page. The helpers are in `src/notifications/focus.ts`.

## Decisions

- The newest file is on top, and in front of the stack.
- A file parked again moves to the top. Windows ignores case and takes either slash, so `C:\A.txt` and `c:/a.txt` are one file.
- Only full paths are parked: a drive or a share. No relative paths, no `shell:` names, no device paths.
- The shelf holds 100 links.
- A folder can be parked. It says "Folder" and where it is.
- The flyout says how many files there are once, in its foot, in L's words ("24.9 MB in 4 files", or "3 files here, 1 missing"). The files start where the head does, and the grip that shows while the pointer is on a row stands on the right, before the remove button. "Clear all" is the button Notifications has (`src/notifications/button.css`). Figma has the count twice and the grip in front, which left 28 empty pixels (KD-243).
- M shows the size under each name; a missing file says "Moved or deleted" there.
- Empty, every size says "Drop files here" (S beside its three outlines), the dock tile says "Drop files", and the flyout says how files get here. None says "0 files": a count nobody can act on. "Clear all" comes with the first file; an empty L and an empty flyout have no button, and the empty flyout has no foot.
- Removing a link never touches the file.
