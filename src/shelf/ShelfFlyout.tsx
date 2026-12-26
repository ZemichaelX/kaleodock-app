import { useRef } from "react";
import { Icon } from "../design/Icon";
import { useFirstFocus, useFocusAfterRemoval } from "../notifications/focus";
import { useHalfRow } from "../notifications/halfRow";
import { dragOut, ShelfNote, Thumb } from "./FileShelf";
import { ShelfIcon } from "./ShelfIcon";
import { shelfNote } from "./types";
import type { ShelfActions, ShelfView } from "./types";
import "../notifications/button.css";
import "./shelf.css";

// The File shelf's flyout (Figma "File shelf flyout" 932:41930), opened by
// a click on the shelf's dock tile. Every item: drag a row out into any
// app (the grip shows on hover), Remove on hover or on a missing file,
// and Clear all.

export function ShelfFlyout({
  view,
  actions: asked,
  inPanel = false,
  takeFocus = false,
}: {
  view: ShelfView;
  actions: ShelfActions;
  /** Inside the dock's panel, which is the dialog: the flyout is then a group in it. */
  inPanel?: boolean;
  /** Opened from the keyboard and on screen: the first control takes the focus. */
  takeFocus?: boolean;
}) {
  const empty = view.items.length === 0;
  const root = useRef<HTMLDivElement>(null);
  const rows = useRef<HTMLUListElement>(null);
  // With more files than fit, half of the next row shows where the list
  // is cut (docs/lists-in-panels.md).
  useHalfRow(rows, ".shelf-flyout-row", view.items.length);
  // The flyout is loaded after its panel shows, so it takes the focus
  // itself once it is drawn (src/notifications/focus.ts).
  useFirstFocus(root, takeFocus, true);
  // A removed row takes its button with it, and the button had the focus:
  // it goes to the button of the row that takes its place, and with no
  // row left to the flyout itself. Never to the page.
  const taken = useFocusAfterRemoval(
    root,
    view.items.map((item) => item.path),
    ".shelf-flyout-row button",
  );
  const actions: ShelfActions = {
    ...asked,
    remove: (path) => {
      taken(path);
      asked.remove(path);
    },
    clearAll: () => {
      taken(null);
      asked.clearAll();
    },
  };
  return (
    <div
      ref={root}
      className="shelf-flyout kd-glass"
      role={inPanel ? "group" : "dialog"}
      aria-label="File shelf"
      // Never a tab stop; only where the focus rests when no control can take it.
      tabIndex={-1}
      onPointerEnter={actions.look}
    >
      <div className="shelf-flyout-head">
        <ShelfIcon name="tray-add" size={20} />
        <h2 className="shelf-name">File shelf</h2>
        {/* With files the foot says how many. */}
        {empty ? <span className="shelf-label">{view.count}</span> : null}
      </div>
      <hr className="shelf-divider" />
      {empty ? (
        <p className="shelf-flyout-empty shelf-label">
          Drop files on the shelf&apos;s tile in the dock. They wait here until you drag them out.
        </p>
      ) : (
        <ul ref={rows} className="shelf-rows half-row-list">
          {view.items.map((item) => {
            const carry = dragOut(actions, item);
            return (
              <li
                key={item.path}
                className="shelf-flyout-row"
                data-missing={item.missing}
                draggable={carry !== undefined}
                onDragStart={carry}
                title={item.name}
              >
                <Thumb item={item} />
                <span className="shelf-words">
                  <span className="shelf-name">{item.name}</span>
                  <span className="shelf-detail">{item.detail}</span>
                </span>
                {carry ? (
                  <span className="shelf-grip" aria-hidden="true">
                    <ShelfIcon name="grip-vertical" />
                  </span>
                ) : null}
                {item.missing ? (
                  <button
                    type="button"
                    className="shelf-button"
                    aria-label={`Remove ${item.name}`}
                    onClick={() => {
                      actions.remove(item.path);
                    }}
                  >
                    Remove
                  </button>
                ) : (
                  <button
                    type="button"
                    className="shelf-remove"
                    aria-label={`Remove ${item.name}`}
                    onClick={() => {
                      actions.remove(item.path);
                    }}
                  >
                    <Icon name="close" size={16} />
                  </button>
                )}
              </li>
            );
          })}
        </ul>
      )}
      {shelfNote(view) ? <ShelfNote text={shelfNote(view)} /> : null}
      {/* An empty shelf has no foot: its head says "No files" already, and
          there is nothing to clear. */}
      {empty ? null : (
        <>
          <hr className="shelf-divider" />
          <div className="shelf-foot">
            <span className="shelf-label shelf-total">{view.items.some((item) => item.missing) ? view.summary : view.total || view.summary}</span>
            <button type="button" className="shelf-button" onClick={actions.clearAll}>
              Clear all
            </button>
          </div>
        </>
      )}
    </div>
  );
}
