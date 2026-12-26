import type { DragEvent, ReactNode, Ref } from "react";
import { GLYPH_ICON, ShelfIcon } from "./ShelfIcon";
import { countParts } from "./ShelfTile";
import { shelfNote } from "./types";
import type { ShelfActions, ShelfItem, ShelfView } from "./types";
import "../notifications/button.css";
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
        <ShelfIcon name="tray-add" size={16} />
        <span>File shelf</span>
      </span>
      {children}
    </span>
  );
}

/**
 * The one line the shelf has to say: that what is parked can't be kept,
 * or that the oldest files came off to make room.
 */
export function ShelfNote({ text }: { text: string }) {
  return (
    <span className="shelf-label shelf-note" role="status">
      {text}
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
  face,
}: {
  size: "S" | "M" | "L";
  view: ShelfView;
  actions: ShelfActions;
  /** The face's own element, for whoever needs its place (a drop of files). */
  face?: Ref<HTMLDivElement>;
}) {
  const empty = view.items.length === 0;
  // S has room for the count only: there the line is the face's own name
  // and its tooltip.
  const note = shelfNote(view);
  const label = `File shelf, ${view.count}${note && size === "S" ? `. ${note}` : ""}`;
  if (size === "S") {
    const { figure, word } = countParts(view);
    return (
      <div
        ref={face}
        className="shelf-face"
        data-size="S"
        role="group"
        aria-label={label}
        title={note || undefined}
        onPointerEnter={actions.look}
      >
        <Head />
        <span className="shelf-s">
          <Stack items={view.items} />
          {empty ? (
            // Nothing parked yet: what to do, as M and L say it, not "0 files".
            <span className="shelf-count">
              <span className="shelf-label">Drop files here</span>
            </span>
          ) : (
            <span className="shelf-count">
              <span className="shelf-figure">{figure}</span>
              <span className="shelf-label">{word}</span>
            </span>
          )}
        </span>
      </div>
    );
  }
  if (size === "M") {
    return (
      <div ref={face} className="shelf-face" data-size="M" role="group" aria-label={label} onPointerEnter={actions.look}>
        <Head>{empty ? null : <span className="shelf-chip">{view.count}</span>}</Head>
        {empty ? (
          <DropZone more={false} />
        ) : (
          <span className="shelf-grid">
            {/* The line takes the room of the grid's second row. */}
            {view.items.slice(0, note ? 2 : 4).map((item) => (
              <Row
                key={item.path}
                item={item}
                detail={item.missing ? item.detail : item.size || item.detail}
                actions={actions}
              />
            ))}
          </span>
        )}
        {note ? <ShelfNote text={note} /> : null}
      </div>
    );
  }
  return (
    <div ref={face} className="shelf-face" data-size="L" role="group" aria-label={label} onPointerEnter={actions.look}>
      <Head />
      <span className="shelf-list">
        {view.items.slice(0, 4).map((item) => (
          <Row key={item.path} item={item} detail={item.detail} actions={actions} />
        ))}
        <DropZone more={!empty} />
      </span>
      {note ? <ShelfNote text={note} /> : null}
      <span className="shelf-foot">
        <span className="shelf-label shelf-total">
          {empty ? "Files you park for later" : view.total || view.summary}
        </span>
        {/* Nothing to clear on an empty shelf: the button comes with the first file. */}
        {empty ? null : (
          <button type="button" className="shelf-button" onClick={actions.clearAll}>
            Clear all
          </button>
        )}
      </span>
    </div>
  );
}

export { ShelfTile } from "./ShelfTile";
