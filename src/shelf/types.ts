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
  /** "PDF, 4.8 MB, Downloads", or "Moved or deleted". */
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
}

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
}
