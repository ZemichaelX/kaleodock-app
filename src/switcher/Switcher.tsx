import { useEffect, useId, useRef, useState } from "react";
import type { Ref } from "react";
import { Icon } from "../design/Icon";
import { lookAttributes } from "../design/look";
import type { GlassLook, SwitcherCore, SwitcherView } from "../ipc/core";
import "./Switcher.css";

/** A window in the switcher: its title, its app, and the app's icon. */
export interface SwitcherWindow {
  id: string;
  title: string;
  app: string;
  /** The app's icon as a data URL; none while it loads. */
  icon?: string;
}

export interface SwitcherProps {
  /** The windows the filter lets through, most recent first. */
  windows: readonly SwitcherWindow[];
  /** Where the selection is in `windows`. */
  selected: number;
  /** What was typed while Alt is held; empty when not filtering. */
  filter: string;
  /** How many windows are open, filtered or not. */
  total: number;
  look: GlassLook;
  ref?: Ref<HTMLElement>;
}

/**
 * Kaleo's Alt+Tab (Figma "Alt+Tab switcher" 689:64838: Default, Filtering,
 * No match). The keyboard stays with the window in front: the dock's hook
 * reads the keys, so this page only shows what it is told. Narrator reads
 * it as a list box whose chosen option is named.
 */
export function Switcher({ windows, selected, filter, total, look, ref }: SwitcherProps) {
  const ids = useId();
  const optionId = (at: number) => `${ids}-${String(at)}`;
  const chosen = windows[selected];
  return (
    <section
      ref={ref}
      className="switcher kd-glass"
      role="dialog"
      aria-label="Switch windows"
      {...lookAttributes(look)}
    >
      {filter ? (
        <div className="switcher-field">
          <Icon name="search" size={16} />
          <span className="switcher-filter">{filter}</span>
          <span className="switcher-caption">Filtering windows</span>
        </div>
      ) : null}
      {windows.length === 0 && filter ? (
        <div className="switcher-none" role="status">
          <span className="switcher-none-title">{`No windows match “${filter}”`}</span>
          <p className="switcher-none-text">
            Backspace to edit, or let go of Alt to stay where you are.
          </p>
        </div>
      ) : (
        <div
          className="switcher-cards"
          role="listbox"
          aria-label="Open windows"
          aria-activedescendant={chosen ? optionId(selected) : undefined}
        >
          {windows.map((window, at) => (
            <div
              key={window.id}
              id={optionId(at)}
              className="switcher-card"
              role="option"
              aria-selected={at === selected}
              aria-label={window.title === window.app ? window.title : `${window.title}, ${window.app}`}
            >
              <div className="switcher-card-head">
                {window.icon ? (
                  <img className="switcher-icon" src={window.icon} alt="" width={16} height={16} />
                ) : (
                  <span className="switcher-icon" />
                )}
                <span className="switcher-title">{window.title}</span>
              </div>
              <div className="switcher-thumb" />
            </div>
          ))}
        </div>
      )}
      {windows.length > 0 || !filter ? (
        <p className="switcher-caption switcher-hint">
          {filter
            ? `${String(windows.length)} of ${String(total)} windows. Backspace clears the filter.`
            : "Hold Alt and press Tab to move, Shift + Tab to go back. Type to filter. Let go of Alt to switch."}
        </p>
      ) : null}
    </section>
  );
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
 * whole pixels and reported, and the core then sizes, places and shows the
 * window (src-tauri/src/switcher.rs). Only then does the dock keep the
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
    first = requestAnimationFrame(() => {
      second = requestAnimationFrame(() => {
        void core.switcherDrawn(view.seq, width, height);
      });
    });
    return () => {
      cancelAnimationFrame(first);
      cancelAnimationFrame(second);
    };
  }, [core, view]);

  if (!view) return null;
  const windows = view.windows.map(({ id, title, app, icon }) =>
    icon ? { id, title, app, icon } : { id, title, app },
  );
  return (
    <Switcher
      ref={rootRef}
      windows={windows}
      selected={view.selected}
      filter={view.filter}
      total={view.total}
      look={view.look}
    />
  );
}
