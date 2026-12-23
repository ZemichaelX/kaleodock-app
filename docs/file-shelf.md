# The File shelf

Lane 4. Design: Figma "File shelf" 930:41220 (S, M, L and the dock tile, on the Widgets page) and "File shelf flyout" 932:41930.

## What it is

Files you park for later. Drag files from anywhere onto the shelf's tile in the dock, they wait there, and you drag them out into any app.

- It keeps **links**, never copies. A file that was moved or deleted shows as "Moved or deleted", with Remove.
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
| event `ShelfChanged` | | | `start`'s `tell`, to every page that listens |

`ShelfContents` has the shape of `ShelfView` in `src/shelf/types.ts` (without `thumb`, until the shell's picture is read).

In `src/shelf`, each on a `ShelfCore` (`shelfCore.ts`: `read`, `listen`, `add`, `remove`, `clearAll`, `dragOut`):

- `ShelfWidget({ size, core })`: the desktop widget.
- `ShelfDockTile({ core, frame, onOpen })`: the dock's tile in the shell's frame, labelled "File shelf, 4 files"; a press calls `onOpen`.
- `ShelfPanel({ core })`: the tile's flyout, 340 wide.

They read the shelf when they are made and again on `ShelfChanged`. Before the first answer they draw nothing.

### 3. What is left (the lead and lane 2)

- **The registry entry**: kind `FileShelf`, name "File shelf", sizes S, M and L, and it docks; its place in the library.
- **The core object** in `src/ipc/core.ts`: `read` is `shelf_read`, `listen` the `ShelfChanged` event, `add` is `shelf_add`, `remove` is `shelf_remove`, `clearAll` is `shelf_clear`.
- **The flyout's window**: a press on the tile opens `<ShelfPanel core />` in the popups' window, like the other panels. It is the first flyout of a dock tile.
- **A drop of files on the tile** (and on the widget): its paths go to `core.add(paths)`. The dock's window already accepts files; a drop anywhere else on the dock stays what it is today.

### 4. Two Windows calls still to write (`crates/core/src/win/`)

- **Dragging a file out** (then a `shelf_drag(path)` command and `core.dragOut`; until then a row can't be dragged out, and the faces don't offer it). An OLE drag (`DoDragDrop`) that carries the one file as `CF_HDROP`, so any app takes it as it would from Explorer. Only `shelf::drag_path` decides which file: a page can't make the dock hand out a file that was not parked.
- **Thumbnails.** The shell's picture for a path (`IShellItemImageFactory`, 64 px), as a `data:` URL in `Item.thumb`, for images. Without it every file shows its kind's icon, which is how it looks now.

## Decisions

- The newest file is on top, and in front of the stack.
- A file parked again moves to the top. Windows ignores case and takes either slash, so `C:\A.txt` and `c:/a.txt` are one file.
- Only full paths are parked: a drive or a share. No relative paths, no `shell:` names, no device paths.
- The shelf holds 100 links.
- A folder can be parked. It says "Folder" and where it is.
- M shows the size under each name; a missing file says "Moved or deleted" there.
- Empty, S shows "0 files" with three outlines, M and L show "Drop files here", and the flyout says how files get here.
- Removing a link never touches the file.
