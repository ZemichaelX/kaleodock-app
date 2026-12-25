// Where the keyboard's focus goes when a press changes what is on screen.
// A button that is `disabled` or taken away drops it, and whoever works by
// keyboard or with Narrator starts again from nowhere (KD-185, KD-186).

/**
 * A button that takes no press for now, as it is at work or has done all it
 * can: said to be off, and unlike `disabled` it keeps the focus. A submit
 * button's form has to turn the press down itself.
 */
export function off<E>(when: boolean, onClick?: (event: E) => void) {
  return { "aria-disabled": when || undefined, onClick: when ? undefined : onClick };
}

/** Nothing on the page has the focus: what had it is gone. */
function lost(): boolean {
  const now = document.activeElement;
  return now === null || now === document.body;
}

/** Gives `to` the focus if what had it is gone; the user's own move stays. */
export function takeFocus(to: HTMLElement | null) {
  if (to && lost()) to.focus();
}

const STOPS = "button:not(:disabled), a[href], input:not(:disabled), select, textarea, [tabindex='0']";

/** Moves the focus to the next stop after `part`, which is about to go. */
export function focusPast(part: Element | null) {
  if (!part) return;
  const stops = [...document.querySelectorAll<HTMLElement>(STOPS)].filter((stop) => !part.contains(stop));
  const next = stops.find((stop) => part.compareDocumentPosition(stop) & Node.DOCUMENT_POSITION_FOLLOWING) ?? stops.at(-1);
  // A set of radios is one stop: the one that is chosen.
  const chosen = next instanceof HTMLInputElement && next.type === "radio" ? stops.find((stop) => stop instanceof HTMLInputElement && stop.name === next.name && stop.checked) : undefined;
  (chosen ?? next)?.focus();
}
