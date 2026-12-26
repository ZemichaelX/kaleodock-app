import { useEffect, useId, useRef, useState } from "react";
import type { PointerEvent, Ref } from "react";
import { Icon } from "../design/Icon";
import { lookAttributes } from "../design/look";
import type { GlassLook, SwitcherBox, SwitcherCore, SwitcherView } from "../ipc/core";
import "./Switcher.css";

/** Said by Narrator only: the card itself has no line of instructions. */
const KEYS =
  "Hold Alt and press Tab to move, Shift+Tab to go back, or use the arrow keys. Type to filter. Let go of Alt to switch, or press Esc to stay.";

/** A window in the switcher: its title, its app, and the app's icon. */
export interface SwitcherWindow {
  id: string;
  title: string;
  app: string;
  /** The app's icon as a data URL; none while it loads. */
  icon?: string;
  /** Windows draws its live picture in the card's box; without one (it is minimised) the box holds the icon. */
  picture?: boolean;
  /** Its picture's own size, in the window's shape. */
  width: number;
  height: number;
}

export interface SwitcherProps {
  /** The rows in view, each with its windows, most recent first (kaleo_core::switcher_rows). */
  rows: readonly (readonly SwitcherWindow[])[];
  /** Where the first window in view is among those the filter lets through. */
  from: number;
  /** How many windows the filter lets through. */
  count: number;
  /** Where the selection is among them. */
  selected: number;
  /** What was typed while Alt is held; empty when not filtering. */
  filter: string;
  /** How many windows are open, filtered or not. */
  total: number;
  /** The card's width. */
  width: number;
  /** The pictures' height: one that is lower stands in the middle of it. */
  picture: number;
  look: GlassLook;
  /** The pointer moved onto a window. */
  onPoint?: (id: string) => void;
  /** A window was pressed: it comes forward. */
  onChoose?: (id: string) => void;
  /** Its close button was pressed. */
  onClose?: (id: string) => void;
  ref?: Ref<HTMLElement>;
}

/**
 * The window under a pointer that has moved since the switcher opened. A
 * card that comes to lie under a resting one stays as it is: the browser
 * says "move" then too, at the place it was before.
 */
function usePointed(onPoint: ((id: string) => void) | undefined) {
  const [pointed, setPointed] = useState<string | null>(null);
  const at = useRef<{ x: number; y: number } | null>(null);
  return {
    pointed,
    move: (event: PointerEvent, id: string) => {
      const before = at.current;
      at.current = { x: event.screenX, y: event.screenY };
      if (!before || (before.x === event.screenX && before.y === event.screenY)) return;
      if (pointed === id) return;
      setPointed(id);
      onPoint?.(id);
    },
    leave: () => {
      setPointed(null);
    },
  };
}

/**
 * Kaleo's Alt+Tab (Figma "Alt+Tab switcher" 689:64838, wider since KD-418).
 * The keyboard stays with the window in front: the dock's hook reads the
 * keys, so this page only shows what it is told, and says what the pointer
 * does. Narrator reads it as a list box whose chosen option is named.
 */
export function Switcher({
  rows,
  from,
  count,
  selected,
  filter,
  total,
  width,
  picture,
  look,
  onPoint,
  onChoose,
  onClose,
  ref,
}: SwitcherProps) {
  const ids = useId();
  const optionId = (at: number) => `${ids}-${String(at)}`;
  const { pointed, move, leave } = usePointed(onPoint);
  const seen = rows.reduce((sum, row) => sum + row.length, 0);
  // Where each row starts among all the windows.
  const starts = rows.map((_, at) => rows.slice(0, at).reduce((sum, row) => sum + row.length, from));
  const inView = selected >= from && selected < from + seen;
  return (
    <section
      ref={ref}
      className="switcher kd-glass"
      role="dialog"
      aria-label="Switch windows"
      aria-description={KEYS}
      {...lookAttributes(look, { width })}
    >
      {filter ? (
        <div className="switcher-field">
          <Icon name="search" size={16} />
          <span className="switcher-filter">{filter}</span>
          <span className="switcher-caption">{`${String(count)} of ${String(total)}`}</span>
        </div>
      ) : null}
      {count === 0 && filter ? (
        <div className="switcher-none" role="status">
          <span className="switcher-none-title">{`No windows match “${filter}”`}</span>
          <p className="switcher-none-text">
            Backspace to edit, or let go of Alt to stay where you are.
          </p>
        </div>
      ) : (
        <div
          className="switcher-rows"
          role="listbox"
          aria-label="Open windows"
          aria-activedescendant={inView ? optionId(selected) : undefined}
          onPointerLeave={leave}
        >
          {rows.map((row, line) => (
            <div key={row[0]?.id} className="switcher-row" role="presentation">
              {row.map((window, place) => {
                const at = (starts[line] ?? from) + place;
                return (
                  <div
                    key={window.id}
                    id={optionId(at)}
                    className="switcher-card"
                    role="option"
                    data-pointed={window.id === pointed ? "" : undefined}
                    aria-selected={at === selected}
                    aria-posinset={at + 1}
                    aria-setsize={count}
                    aria-label={window.title === window.app ? window.title : `${window.title}, ${window.app}`}
                    onPointerMove={(event) => {
                      move(event, window.id);
                    }}
                    onPointerDown={(event) => {
                      if (event.button === 0) onChoose?.(window.id);
                    }}
                  >
                    <div className="switcher-card-head">
                      {window.icon ? (
                        <img className="switcher-icon" src={window.icon} alt="" width={20} height={20} />
                      ) : (
                        <span className="switcher-icon" />
                      )}
                      <span className="switcher-title">{window.title}</span>
                      <button
                        type="button"
                        className="switcher-close"
                        tabIndex={-1}
                        aria-label={`Close ${window.title}`}
                        onPointerDown={(event) => {
                          event.stopPropagation();
                        }}
                        onClick={() => onClose?.(window.id)}
                      >
                        <Icon name="close" size={16} />
                      </button>
                    </div>
                    <div className="switcher-space" style={{ height: picture }}>
                      <div
                        className="switcher-thumb"
                        data-picture={window.picture ? window.id : undefined}
                        style={{ width: window.width, height: window.height }}
                      >
                        {!window.picture && window.icon ? (
                          <img className="switcher-thumb-icon" src={window.icon} alt="" width={48} height={48} />
                        ) : null}
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          ))}
        </div>
      )}
      {seen < count ? (
        <p className="switcher-caption switcher-note">
          {`${String(from + 1)} to ${String(from + seen)} of ${String(count)}`}
        </p>
      ) : null}
    </section>
  );
}

/** Where the pictures go: each box left for one, from the card's corner in CSS pixels. */
function boxesIn(card: HTMLElement): SwitcherBox[] {
  const from = card.getBoundingClientRect();
  return [...card.querySelectorAll<HTMLElement>("[data-picture]")].map((space) => {
    const { left, top, width, height } = space.getBoundingClientRect();
    return { id: space.dataset.picture ?? "", x: left - from.left, y: top - from.top, width, height };
  });
}

/** The switcher from the core, and the latest one only. */
function useSwitcher(core: SwitcherCore): SwitcherView | null {
  const [view, setView] = useState<SwitcherView | null>(null);
  useEffect(() => {
    let active = true;
    let heard = false;
    let stop: (() => void) | undefined;
    void core
      .onSwitcher((next) => {
        heard = true;
        if (active) setView(next);
      })
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      });
    void core.getSwitcher().then((current) => {
      if (active && !heard) setView(current);
    });
    return () => {
      active = false;
      stop?.();
    };
  }, [core]);
  return view;
}

/**
 * The switcher in the popups' window: each view is laid out, measured in
 * whole pixels and reported with the boxes left for the windows' pictures,
 * and the core then sizes, places and shows the window and has Windows draw
 * the pictures in it (src-tauri/src/switcher.rs). Only then does the dock keep the
 * keys; until it does, Alt+Tab is Windows'.
 */
export function SwitcherPopup({ core }: { core: SwitcherCore }) {
  const view = useSwitcher(core);
  const rootRef = useRef<HTMLElement>(null);

  useEffect(() => {
    if (!view) return;
    let first = 0;
    let second = 0;
    const element = rootRef.current;
    if (!element) return;
    const box = element.getBoundingClientRect();
    const width = Math.ceil(box.width);
    const height = Math.ceil(box.height);
    const boxes = boxesIn(element);
    first = requestAnimationFrame(() => {
      second = requestAnimationFrame(() => {
        void core.switcherDrawn(view.seq, width, height, boxes);
      });
    });
    return () => {
      cancelAnimationFrame(first);
      cancelAnimationFrame(second);
    };
  }, [core, view]);

  if (!view) return null;
  const { rows, ...rest } = view;
  return (
    <Switcher
      ref={rootRef}
      {...rest}
      rows={rows.map((row) => row.map(({ icon, ...window }) => (icon ? { ...window, icon } : window)))}
      onPoint={(id) => void core.pointSwitcher(id)}
      onChoose={(id) => void core.chooseSwitcher(id)}
      onClose={(id) => void core.closeInSwitcher(id)}
    />
  );
}
