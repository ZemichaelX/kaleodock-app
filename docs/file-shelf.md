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
| Run time: loading and saving the file, what the disk says, adding, removing, clearing, which file may be dragged out | `src-tauri/src/shelf.rs` | Written. Not compiled until the lead adds `mod shelf;` (it is in the patch) |

## What the lead adds (shared files)

### 1. The patch, in the PR's description

Under "For the lead". The shared files are not touched on this branch, the `pub mod shelf;` line in `crates/core/src/lib.rs` among them. Until the patch lands, `crates/core/src/shelf.rs` is not compiled, so its tests do not run in CI; with the patch they do, and pass.

`pub mod shelf;` in `crates/core/src/lib.rs`, `mod shelf;` in `src-tauri/src/lib.rs`, and `start_shelf` in `src-tauri/src/app.rs` (one line in the start-up function, the rest in a function of its own). With it applied, `cargo clippy -D warnings` (Windows and Linux targets) and `cargo test --workspace` pass.

### 2. The widget's registry entry

- Kind `FileShelf`, name "File shelf", sizes S, M and L, and it docks.
- Its face: `<ShelfFace size view actions />`. Its tile's inside: `<ShelfTile view />`, in the dock's own pill.
- The flyout, opened by the tile's click: `<ShelfFlyout view actions />`, 340 wide, in the popups' window like the other panels.

### 3. IPC

Each is one line that calls `crate::shelf`. `ShelfView` and `Item` mirror `kaleo_core::shelf` (camelCase already). `src/shelf/types.ts` has the same shapes, plus `thumb`.

| Command | Arguments | Returns | Calls |
|---|---|---|---|
| `read_shelf` (async: a sleeping drive can take a moment) | | `ShelfView` | `shelf::view()` |
| `remove_from_shelf` | `path: String` | | `shelf::remove(&path)` |
| `clear_shelf` | | | `shelf::clear()` |
| `drag_from_shelf` | `path: String` | | starts the drag with `shelf::drag_path(&path)` |

Event `ShelfChanged` when `start`'s `tell` is called.

### 4. Three Windows calls (`crates/core/src/win/`)

- **Dropping files on the dock tile.** The dock's window already accepts files. When a drop lands on the shelf's tile, its paths go to `shelf::add(&paths)`. A drop anywhere else on the dock stays what it is today.
- **Dragging a file out.** An OLE drag (`DoDragDrop`) that carries the one file as `CF_HDROP`, so any app takes it as it would from Explorer. Only `shelf::drag_path` decides which file: a page can't make the dock hand out a file that was not parked.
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
