import type { ShelfView } from "./types";
import "./shelf.css";

// The dock tile's inside, in a file of its own: the dock loads it with the
// first shelf tile and must not load the widget's faces or the flyout with
// it (FileShelf.tsx, ShelfFlyout.tsx).

/** "4" and "files": the count as a figure and its word. */
export function countParts(view: ShelfView): { figure: string; word: string } {
  const count = view.items.length;
  return { figure: String(count), word: count === 1 ? "file" : "files" };
}

/** What an empty shelf's tile says in place of "0 files": what to do with it. */
export const EMPTY_TILE = "Drop files";

/**
 * The dock tile's inside (930:41289): three stacked thumbnails, the count
 * and "files". The dock draws the pill, its menu and its press; the words
 * use the dock sheet's own styles.
 *
 * Before the shelf has been read (`view` is `null`) it is the stack
 * alone, empty: the tile is never blank, and it says no count it doesn't
 * know. Read and empty, it says "Drop files". On a side dock the tile keeps the stack as its glyph
 * (`data-side`, src/dock/DockWidgets.css); it is 24 px wide.
 */
export function ShelfTile({ view }: { view: ShelfView | null }) {
  const items = view?.items ?? [];
  const shown = [items[2] ?? null, items[1] ?? null, items[0] ?? null];
  const parts = view ? countParts(view) : null;
  return (
    <>
      <span className="shelf-stack-dock" data-side="glyph" aria-hidden="true">
        {shown.map((item, at) => (
          <span key={at} className="shelf-thumb" data-small="true" data-at={at} data-empty={item === null}>
            {item?.thumb ? <img src={item.thumb} alt="" draggable={false} /> : null}
          </span>
        ))}
      </span>
      {parts && items.length === 0 ? <span className="dock-w-label">{EMPTY_TILE}</span> : null}
      {parts && items.length > 0 ? (
        <>
          <span className="dock-w-figure">{parts.figure}</span>
          <span className="dock-w-label">{parts.word}</span>
        </>
      ) : null}
    </>
  );
}
