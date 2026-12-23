import { useCallback, useEffect, useLayoutEffect, useRef } from "react";
import type { RefObject } from "react";

// Where the keyboard goes in a list that sits in the dock's panel. The
// panel's page looks for a control as soon as the panel shows, but these
// lists are loaded and filled after that, so each takes the focus itself
// once it is really there, and never lets it fall back to the page.

/** What a keyboard user can land on: an enabled button or a tab stop, not one taken out of the tab order. */
const CONTROLS = 'button:not(:disabled):not([tabindex="-1"]), [tabindex="0"]';

/** The first control in `root`, in the order it is read. */
export function firstControl(root: ParentNode | null): HTMLElement | null {
  return root?.querySelector<HTMLElement>(CONTROLS) ?? null;
}

/**
 * Gives the first control in `root` the focus once: when `wanted` (the
 * panel was opened from the keyboard and is on screen) and `there` (the
 * content has been drawn). Whichever comes last sets it off. Once given,
 * it is not taken again while the panel stays open, so what fills in
 * later never moves the focus.
 */
export function useFirstFocus(root: RefObject<HTMLElement | null>, wanted: boolean, there: boolean) {
  const given = useRef(false);
  useEffect(() => {
    if (!wanted) {
      given.current = false;
      return;
    }
    if (!there || given.current) return;
    // With no control to take it (an empty list), the list itself does:
    // the keyboard is then in the panel, where Esc and Tab work.
    const control = firstControl(root.current) ?? root.current;
    if (!control) return;
    given.current = true;
    control.focus();
  }, [root, wanted, there]);
}

/**
 * Keeps the focus in a list when the user takes a row out of it. The
 * row's own button had the focus and goes with the row; the focus then
 * goes to the same button (`buttons`, a selector) of the row that takes
 * its place: the next one, or the one before if it was the last. With no
 * row left it goes to the first control, and with no control left to
 * `root` itself (give it `tabIndex={-1}`). Never to the page, where the
 * keyboard is lost.
 *
 * `keys` names the rows now listed, in order. Call `taken(key)` when the
 * user takes row `key` out, or `taken(null)` when they clear all. Nothing
 * moves until the row is really gone (the core may take a moment), and
 * nothing moves when rows go without the user having taken them out here.
 */
export function useFocusAfterRemoval(
  root: RefObject<HTMLElement | null>,
  keys: readonly string[],
  buttons: string,
): (key: string | null) => void {
  // What the user took out and has not gone yet: a row's key, or null
  // for all of them. `undefined`: nothing.
  const left = useRef<string | null | undefined>(undefined);
  // The rows as they were drawn last, to find where the one taken stood.
  const drawn = useRef<readonly string[]>(keys);
  const named = keys.join("\n");
  useLayoutEffect(() => {
    const before = drawn.current;
    const now = named === "" ? [] : named.split("\n");
    drawn.current = now;
    const gone = left.current;
    const list = root.current;
    if (gone === undefined || !list) return;
    // Still listed: the core has not answered yet.
    if (gone === null ? now.length > 0 : now.includes(gone)) return;
    left.current = undefined;
    const at = gone === null ? 0 : Math.max(0, before.indexOf(gone));
    const rows = list.querySelectorAll<HTMLElement>(buttons);
    const next = rows[Math.min(at, rows.length - 1)] ?? firstControl(list) ?? list;
    next.focus();
  }, [root, named, buttons]);
  return useCallback((key: string | null) => {
    left.current = key;
  }, []);
}
