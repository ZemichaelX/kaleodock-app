import { useEffect, useRef } from "react";
import type { KeyboardEvent } from "react";
import { Icon } from "../design/Icon";
import { useFirstFocus } from "../notifications/focus";
import { useHalfRow } from "../notifications/halfRow";
import { layoutLabel, useLanguage } from "./languageCore";
import type { LanguageListCore } from "./languageCore";
import "./language.css";

/** Windows' own shortcut for the same switch, shown beside the title. */
export const SHORTCUT = "Win + Space";

interface LanguagePanelProps {
  core: LanguageListCore;
  /** A layout was picked: the panel that holds the list closes. */
  onPicked?: () => void;
  /** Opened from the keyboard and on screen: the active layout takes the focus once the list is there. */
  takeFocus?: boolean;
}

/** Up and Down move between the layouts; Home and End go to the ends. */
function moveFocus(event: KeyboardEvent<HTMLDivElement>) {
  const step = { ArrowDown: 1, ArrowUp: -1, Home: -Infinity, End: Infinity }[event.key];
  if (step === undefined) return;
  const rows = [...event.currentTarget.querySelectorAll<HTMLElement>("[role='radio']")];
  if (rows.length === 0) return;
  event.preventDefault();
  const at = rows.findIndex((row) => row === document.activeElement);
  const next = Math.min(rows.length - 1, Math.max(0, at === -1 ? 0 : at + step));
  rows[next]?.focus();
}

/**
 * The keyboard layouts (Figma "Language flyout" 462:27482), in the panel
 * above the language tile: every layout installed, in Windows' order, with
 * a tick on the active one. A pick asks the app the user came from to
 * type in it, as Win + Space does, and closes the list. "Language
 * settings" opens Windows' own page: Kaleo installs and removes nothing.
 */
export default function LanguagePanel({ core, onPicked, takeFocus = false }: LanguagePanelProps) {
  const view = useLanguage(core);
  const active = view.layouts.find((layout) => layout.id === view.active) ?? view.layouts[0];
  const root = useRef<HTMLDivElement>(null);
  const rows = useRef<HTMLDivElement>(null);
  // With more layouts than fit, half of the next one shows where the list
  // is cut (docs/lists-in-panels.md). Measured as the layouts are drawn,
  // before the look for the active layout below, which then brings it
  // whole into what is left.
  useHalfRow(rows, ".language-row", view.layouts.length);
  // The list is loaded and read after its panel shows, so it takes the
  // focus itself once its layouts are drawn (src/notifications/focus.ts):
  // the active layout, the group's one tab stop.
  useFirstFocus(root, takeFocus, view.layouts.length > 0);
  // Five layouts show and more scroll: the list opens with the active one
  // in sight, wherever it is in Windows' order (KD-104). Once, when the
  // layouts are first drawn; a switch made while the list is open moves
  // the tick, not the list under the pointer.
  const listed = view.layouts.length > 0;
  useEffect(() => {
    if (!listed) return;
    const row = root.current?.querySelector<HTMLElement>('[role="radio"][aria-checked="true"]');
    // `nearest`: a row already in sight stays where it is. (A page
    // without layout, as in the tests' browser, has no such call.)
    if (row && "scrollIntoView" in row) row.scrollIntoView({ block: "nearest" });
  }, [listed]);
  return (
    <div ref={root} className="language-list kd-glass">
      <div className="language-head">
        <span className="language-title" id="language-title">
          Keyboard
        </span>
        <span className="language-shortcut">{SHORTCUT}</span>
      </div>
      <div ref={rows} className="language-rows half-row-list" role="radiogroup" aria-labelledby="language-title" onKeyDown={moveFocus}>
        {view.layouts.map((layout) => {
          const on = layout === active;
          return (
            <button
              key={layout.id}
              type="button"
              className="language-row"
              role="radio"
              aria-checked={on}
              aria-label={layoutLabel(layout)}
              // One stop for the group: the active layout, as in a radio group.
              tabIndex={on ? 0 : -1}
              onClick={() => {
                void core.pick(layout.id);
                onPicked?.();
              }}
            >
              <span className="language-badge" aria-hidden="true">
                {layout.badge}
              </span>
              <span className="language-names" aria-hidden="true">
                <span className="language-name">{layout.name}</span>
                {layout.keyboard ? <span className="language-keyboard">{layout.keyboard}</span> : null}
              </span>
              {on ? <Icon name="check" size={16} className="language-tick" /> : null}
            </button>
          );
        })}
      </div>
      <button
        type="button"
        className="language-settings"
        onClick={() => {
          void core.openSettings();
          onPicked?.();
        }}
      >
        Language settings
      </button>
    </div>
  );
}
