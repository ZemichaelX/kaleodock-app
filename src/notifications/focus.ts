import { useEffect, useRef } from "react";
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
    const control = firstControl(root.current);
    if (!control) return;
    given.current = true;
    control.focus();
  }, [root, wanted, there]);
}
