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

/**
 * The dock tile's inside (930:41289): three stacked thumbnails, the count
 * and "files". The dock draws the pill, its menu and its press; the words
 * use the dock sheet's own styles.
 */
export function ShelfTile({ view }: { view: ShelfView }) {
  const { figure, word } = countParts(view);
  const shown = [view.items[2] ?? null, view.items[1] ?? null, view.items[0] ?? null];
  return (
    <>
      <span className="shelf-stack-dock" aria-hidden="true">
        {shown.map((item, at) => (
          <span key={at} className="shelf-thumb" data-small="true" data-at={at} data-empty={item === null}>
            {item?.thumb ? <img src={item.thumb} alt="" draggable={false} /> : null}
          </span>
        ))}
      </span>
      <span className="dock-w-figure">{figure}</span>
      <span className="dock-w-label">{word}</span>
    </>
  );
}
