// What a tile needs to know of a dock on the left or right edge, where it
// is small (DockWidgets.css). On its own, so the widgets' tiles can import
// it without the dock.
import { createContext, use } from "react";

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
