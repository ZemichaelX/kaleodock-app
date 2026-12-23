import type { DragEvent, ReactNode } from "react";
import { GLYPH_ICON, ShelfIcon } from "./ShelfIcon";
import { NOT_KEPT } from "./types";
import type { ShelfActions, ShelfItem, ShelfView } from "./types";
import "./shelf.css";

// The File shelf (Figma "File shelf" 930:41220): files parked for later.
// S is the count with a stack of thumbnails, M the first four files, L the
// list with size, where each came from and Clear all. The dock tile is
// the count with stacked thumbnails. It keeps links, never copies.

/** A file's picture: its thumbnail where the shell has one, else its kind's icon. */
export function Thumb({ item, small = false }: { item: ShelfItem | null; small?: boolean }) {
  return (
    <span className="shelf-thumb" data-small={small} data-missing={item?.missing === true}>
      {item?.thumb ? (
        <img src={item.thumb} alt="" draggable={false} />
      ) : item && !small ? (
        <ShelfIcon name={GLYPH_ICON[item.glyph]} />
      ) : null}
    </span>
  );
}

/** Dragging a row out: the core carries the file itself; the page's own drag never starts. */
export function dragOut(actions: ShelfActions, item: ShelfItem) {
  const { dragOut: carry } = actions;
  if (!carry || item.missing) return undefined;
  return (event: DragEvent<HTMLElement>) => {
    event.preventDefault();
    carry(item.path);
  };
}

function Head({ children }: { children?: ReactNode }) {
  return (
    <span className="shelf-head">
      <span className="shelf-title">
        <ShelfIcon name="tray-add" size={20} />
        <span>File shelf</span>
      </span>
      {children}
    </span>
  );
}

/** While what is parked can't be kept: the one line that says so. */
export function NotKept() {
  return (
    <span className="shelf-label shelf-note" role="status">
      {NOT_KEPT}
    </span>
  );
}

/** The newest three as a fanned stack, the newest in front (930:41221). */
function Stack({ items }: { items: readonly ShelfItem[] }) {
  // Drawn back to front: the third newest, the second, the newest.
  const shown = [items[2] ?? null, items[1] ?? null, items[0] ?? null];
  return (
    <span className="shelf-stack" aria-hidden="true">
      {shown.map((item, at) => (
        <span key={at} className="shelf-card" data-at={at} data-empty={item === null}>
          {item?.thumb ? (
            <img src={item.thumb} alt="" draggable={false} />
          ) : item ? (
            <ShelfIcon name={GLYPH_ICON[item.glyph]} />
          ) : null}
        </span>
      ))}
    </span>
  );
}

/** "4" and "files": the count as a figure and its word. */
function countParts(view: ShelfView): { figure: string; word: string } {
  const count = view.items.length;
  return { figure: String(count), word: count === 1 ? "file" : "files" };
}

function Row({ item, detail, actions }: { item: ShelfItem; detail: string; actions: ShelfActions }) {
  const carry = dragOut(actions, item);
  return (
    <span className="shelf-row" draggable={carry !== undefined} onDragStart={carry} title={item.name}>
      <Thumb item={item} />
      <span className="shelf-words">
        <span className="shelf-name">{item.name}</span>
        <span className="shelf-detail">{detail}</span>
      </span>
    </span>
  );
}

function DropZone({ more }: { more: boolean }) {
  return (
    <span className="shelf-drop">
      <ShelfIcon name="tray-add" size={20} />
      <span>{more ? "Drop more files here" : "Drop files here"}</span>
    </span>
  );
}

/** The widget's inside at S, M or L. The widgets' window draws the card around it. */
export function ShelfFace({
  size,
  view,
  actions,
}: {
  size: "S" | "M" | "L";
  view: ShelfView;
  actions: ShelfActions;
}) {
  const empty = view.items.length === 0;
  // S has room for the count only: there the line is the face's own name
  // and its tooltip.
  const label = `File shelf, ${view.count}${view.notKept && size === "S" ? `. ${NOT_KEPT}` : ""}`;
  if (size === "S") {
    const { figure, word } = countParts(view);
    return (
      <div
        className="shelf-face"
        data-size="S"
        role="group"
        aria-label={label}
        title={view.notKept ? NOT_KEPT : undefined}
        onPointerEnter={actions.look}
      >
        <Head />
        <span className="shelf-s">
          <Stack items={view.items} />
          <span className="shelf-count">
            <span className="shelf-figure">{figure}</span>
            <span className="shelf-label">{word}</span>
          </span>
        </span>
      </div>
    );
  }
  if (size === "M") {
    return (
      <div className="shelf-face" data-size="M" role="group" aria-label={label} onPointerEnter={actions.look}>
        <Head>{empty ? null : <span className="shelf-chip">{view.count}</span>}</Head>
        {empty ? (
          <DropZone more={false} />
        ) : (
          <span className="shelf-grid">
            {/* The line takes the room of the grid's second row. */}
            {view.items.slice(0, view.notKept ? 2 : 4).map((item) => (
              <Row
                key={item.path}
                item={item}
                detail={item.missing ? "Moved or deleted" : item.size || item.detail}
                actions={actions}
              />
            ))}
          </span>
        )}
        {view.notKept ? <NotKept /> : null}
      </div>
    );
  }
  return (
    <div className="shelf-face" data-size="L" role="group" aria-label={label} onPointerEnter={actions.look}>
      <Head />
      <span className="shelf-list">
        {view.items.slice(0, 4).map((item) => (
          <Row key={item.path} item={item} detail={item.detail} actions={actions} />
        ))}
        <DropZone more={!empty} />
      </span>
      {view.notKept ? <NotKept /> : null}
      <span className="shelf-foot">
        <span className="shelf-label shelf-total">
          {empty ? "Files you park for later" : view.total || view.summary}
        </span>
        <button type="button" className="shelf-button" disabled={empty} onClick={actions.clearAll}>
          Clear all
        </button>
      </span>
    </div>
  );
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
