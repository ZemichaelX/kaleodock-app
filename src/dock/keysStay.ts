import { useEffect, useEffectEvent } from "react";

/** What a key press needs to say, from React or from the page itself. */
export type Press = Pick<KeyboardEvent, "key" | "shiftKey" | "ctrlKey" | "altKey" | "preventDefault"> & { target: EventTarget | null };

const CONTROLS = "button, a[href], input, select, textarea, [tabindex]";

/** What Tab stops at in `root`, in order. */
export function tabStops(root: Element): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(CONTROLS)].filter(
    (one) =>
      !one.matches(':disabled, [tabindex="-1"]') &&
      !one.closest('[hidden], [aria-hidden="true"], [inert]') &&
      // Not in a page without layout (the tests).
      (typeof one.checkVisibility !== "function" || one.checkVisibility({ visibilityProperty: true })),
  );
}

/** The page has the keyboard, but nothing on it does. */
export const isNothing = (target: EventTarget | null): boolean =>
  target === document.body || target === document.documentElement;

/**
 * Tab within `root`, one of the parts F6 goes to. Between its stops the
 * browser's own does. At either end Tab stays where it is: the browser's
 * would put the focus on nothing, where no key is heard, and leaving is
 * F6's, or `end`'s while there is one. From nothing it comes back in.
 */
export function tabStays(event: Press, root: HTMLElement, end?: () => void): void {
  const stops = tabStops(root);
  const target = event.target;
  if (isNothing(target) || !(target instanceof Node)) {
    event.preventDefault();
    (stops.at(event.shiftKey ? -1 : 0) ?? root).focus();
    return;
  }
  const way = event.shiftKey ? Node.DOCUMENT_POSITION_PRECEDING : Node.DOCUMENT_POSITION_FOLLOWING;
  if (stops.some((stop) => target.compareDocumentPosition(stop) & way)) return;
  event.preventDefault();
  end?.();
}

/**
 * Hears the keys pressed while the focus is on nothing (what had it went
 * away, was disabled, or Windows gave the page the keyboard without a
 * place): the elements' own handlers never do.
 */
export function useKeysOnNothing(press: (event: Press) => void): void {
  const heard = useEffectEvent((event: KeyboardEvent) => {
    if (isNothing(event.target)) press(event);
  });
  useEffect(() => {
    const listen = (event: KeyboardEvent) => {
      heard(event);
    };
    window.addEventListener("keydown", listen);
    return () => {
      window.removeEventListener("keydown", listen);
    };
  }, []);
}
