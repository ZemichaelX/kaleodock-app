// What a tile needs to know of a dock on the left or right edge, where it
// is small (DockWidgets.css). On its own, so the widgets' tiles can import
// it without the dock.
import { createContext, use, useLayoutEffect, useRef } from "react";
import type { RefObject } from "react";

/** The dock stands on the left or right edge, so its tiles are the small ones. */
export const Side = createContext(false);

/** The spaces Intl puts inside a time or a number with its unit, which never break a line. */
const NO_BREAK = /[\u00a0\u202f]/g;

/** The same text, to break between words only: "9:41 PM" may, "to-dos" may not. */
export function breakable(text: string): string {
  return text.replace(NO_BREAK, " ").replaceAll("-", "\u2011");
}

/**
 * A tile's figure as its dock writes it: breakable on a small tile.
 */
export function useFigure(text: string): string {
  return use(Side) ? breakable(text) : text;
}

/** How wide the text in `element` runs, in CSS px on the screen, past its box too. */
function runs(element: Element): number {
  const range = document.createRange();
  range.selectNodeContents(element);
  return range.getBoundingClientRect().width;
}

/** A small tile's figure takes two lines at most, of Text/Label's 16 px. */
const FIGURE_LINES = 2 * 16;

/** The text runs past the element's box, to either side, or takes a third line. */
export function spills(element: Element): boolean {
  return runs(element) > element.getBoundingClientRect().width + 0.3 || element.clientHeight > FIGURE_LINES;
}

/**
 * Of `forms`, longest first, the first that fits the element's box; the
 * last if none does. Measured when they change and when the element's size
 * does (a font that arrives late), so no language needs a rule of its own.
 * The element draws `forms[0]`, with a `max-width`.
 */
export function useFirstThatFits(forms: readonly string[]): RefObject<HTMLSpanElement | null> {
  const ref = useRef<HTMLSpanElement>(null);
  const all = forms.join("\n");
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return undefined;
    const look = () => {
      for (const form of all.split("\n")) {
        element.textContent = form;
        if (!spills(element)) return;
      }
    };
    look();
    const observer = new ResizeObserver(look);
    observer.observe(element);
    return () => {
      observer.disconnect();
    };
  }, [all]);
  return ref;
}
