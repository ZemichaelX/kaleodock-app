import { useId } from "react";
import { Icon } from "../design/Icon";
import { lookAttributes } from "../design/look";
import type { GlassLook } from "../ipc/core";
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
}

/**
 * Kaleo's Alt+Tab (Figma "Alt+Tab switcher" 689:64838: Default, Filtering,
 * No match). The keyboard stays with the window in front: the dock's hook
 * reads the keys, so this page only shows what it is told. Narrator reads
 * it as a list box whose chosen option is named.
 */
export function Switcher({ windows, selected, filter, total, look }: SwitcherProps) {
  const ids = useId();
  const optionId = (at: number) => `${ids}-${String(at)}`;
  const chosen = windows[selected];
  return (
    <section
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
              aria-label={`${window.title}, ${window.app}`}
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
