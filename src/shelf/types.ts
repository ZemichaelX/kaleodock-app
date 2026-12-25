// What the File shelf draws, as the core gives it
// (crates/core/src/shelf.rs keeps the same shapes).

/** Which picture stands for a file where it has no thumbnail. */
export type ShelfGlyph = "file" | "text" | "zip" | "image" | "folder" | "missing";

/** One parked file. */
export interface ShelfItem {
  /** The link: sent back to remove it or drag it out. */
  path: string;
  /** "Pitch deck v3.pdf". */
  name: string;
  /** "4.8 MB", or empty for a folder or a missing file. */
  size: string;
  /** "PDF, 4.8 MB, Downloads", "Moved or deleted" or "Drive not connected". */
  detail: string;
  glyph: ShelfGlyph;
  missing: boolean;
  /** A small picture of the file, a `data:` URL, where the shell has one. */
  thumb?: string | null;
}

export interface ShelfView {
  /** Newest first. */
  items: ShelfItem[];
  /** "4 files", "1 file", "No files". */
  count: string;
  /** "24.9 MB in 4 files", or empty with none there. */
  total: string;
  /** "3 files here, 1 missing", or empty with none. */
  summary: string;
  /**
   * The shelf's own file could be neither read nor set aside: what is
   * parked now is not kept after a restart, and the shelf says so.
   */
  notKept?: boolean;
  /**
   * "The 3 oldest files came off the shelf to make room.", when the last
   * parking went past the 100 the shelf holds (KD-308); empty or missing
   * otherwise. The core writes it.
   */
  madeRoom?: string;
}

/**
 * The one line the shelf has to say, if any: that nothing is kept comes
 * first, since it is about every file; then that it made room.
 */
export function shelfNote(view: Pick<ShelfView, "notKept" | "madeRoom">): string {
  return view.notKept ? NOT_KEPT : (view.madeRoom ?? "");
}

/** The one line the shelf shows while what is parked can't be kept. */
export const NOT_KEPT = "Files you add now won’t be kept after a restart.";

/** What the shelf's controls ask of the core. */
export interface ShelfActions {
  /** Takes one link off the shelf. The file itself is never touched. */
  remove: (path: string) => void;
  clearAll: () => void;
  /**
   * A row was dragged: the core carries the file itself to whatever app
   * it is dropped on. Missing where the core can't.
   */
  dragOut?: ((path: string) => void) | undefined;
  /** The dock tile was pressed: the flyout opens. */
  open?: (() => void) | undefined;
  /** The pointer came onto the shelf: it looks at its files again. */
  look?: (() => void) | undefined;
}
