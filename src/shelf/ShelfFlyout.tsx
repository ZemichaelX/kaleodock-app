import { Icon } from "../design/Icon";
import { dragOut, NotKept, Thumb } from "./FileShelf";
import { ShelfIcon } from "./ShelfIcon";
import type { ShelfActions, ShelfView } from "./types";
import "./shelf.css";

// The File shelf's flyout (Figma "File shelf flyout" 932:41930), opened by
// a click on the shelf's dock tile. Every item: drag a row out into any
// app (the grip shows on hover), Remove on hover or on a missing file,
// and Clear all.

export function ShelfFlyout({
  view,
  actions,
  inPanel = false,
}: {
  view: ShelfView;
  actions: ShelfActions;
  /** Inside the dock's panel, which is the dialog: the flyout is then a group in it. */
  inPanel?: boolean;
}) {
  const empty = view.items.length === 0;
  return (
    <div
      className="shelf-flyout kd-glass"
      role={inPanel ? "group" : "dialog"}
      aria-label="File shelf"
      onPointerEnter={actions.look}
    >
      <div className="shelf-flyout-head">
        <ShelfIcon name="tray-add" size={20} />
        <h2 className="shelf-name">File shelf</h2>
        <span className="shelf-label">{view.count}</span>
      </div>
      <hr className="shelf-divider" />
      {empty ? (
        <p className="shelf-flyout-empty shelf-label">
          Drop files on the shelf&apos;s tile in the dock. They wait here until you drag them out.
        </p>
      ) : (
        <ul className="shelf-rows">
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
                <span className="shelf-grip" aria-hidden="true">
                  {carry ? <ShelfIcon name="grip-vertical" /> : null}
                </span>
                <Thumb item={item} />
                <span className="shelf-words">
                  <span className="shelf-name">{item.name}</span>
                  <span className="shelf-detail">{item.detail}</span>
                </span>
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
      {view.notKept ? <NotKept /> : null}
      <hr className="shelf-divider" />
      <div className="shelf-foot">
        <span className="shelf-label shelf-total">{empty ? "No files" : view.summary}</span>
        <button type="button" className="shelf-button" disabled={empty} onClick={actions.clearAll}>
          Clear all
        </button>
      </div>
    </div>
  );
}
