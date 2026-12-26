import { useLayoutEffect } from "react";
import type { RefObject } from "react";
import { whenAtRest } from "../control/gliding";
import "./halfRow.css";

// A list in the dock's panel that has more rows than there is room for
// (KD-115). It is cut where half of the next row still shows, so people
// see there is more, and it scrolls inside with the More apps list's bar.
// The same for every list that can grow: Hidden icons, the bell's list,
// the File shelf, the language list.

/** A row's place in its list: its top from the list's first pixel, and its height. */
export interface RowBox {
  top: number;
  height: number;
}

/**
 * Where to cut a list `room` px tall whose rows don't all fit: the middle
 * of the last row that still has its upper half in the room, so half a
 * row shows at the cut. `null` when everything fits, and when not even
 * half of a second row does (the list then takes the room there is).
 */
export function halfRowCut(rows: readonly RowBox[], room: number): number | null {
  const end = rows.reduce((most, row) => Math.max(most, row.top + row.height), 0);
  if (rows.length === 0 || end <= room + 0.5) return null;
  const first = rows.reduce((least, row) => Math.min(least, row.top), Infinity);
  let cut: number | null = null;
  for (const row of rows) {
    const middle = row.top + row.height / 2;
    // Not the first row's own middle: a list always shows one whole row.
    if (middle <= room && row.top > first + 0.5 && (cut === null || middle > cut)) cut = middle;
  }
  return cut === null ? null : Math.round(cut);
}

/** Measures `list` without its last cut and cuts it again where half a row shows. */
function fit(list: HTMLElement, rows: string) {
  // Where it is scrolled to: without the cut the list is taller for a
  // moment, and one scrolled to its end would be moved up for good.
  const scrolled = list.scrollTop;
  // The room it gets by itself, without the last cut.
  list.style.maxHeight = "";
  const room = list.clientHeight;
  // As laid out, not as drawn: a panel opens with a short rise and scale,
  // and the boxes on screen are that much smaller meanwhile.
  const drawn = list.getBoundingClientRect();
  const scale = list.offsetHeight > 0 && drawn.height > 0 ? drawn.height / list.offsetHeight : 1;
  const boxes = [...list.querySelectorAll<HTMLElement>(rows)].map((row) => {
    const box = row.getBoundingClientRect();
    return { top: (box.top - drawn.top) / scale + list.scrollTop, height: box.height / scale };
  });
  const cut = halfRowCut(boxes, room);
  if (cut !== null) list.style.maxHeight = `${String(cut)}px`;
  if (list.scrollTop !== scrolled) list.scrollTop = scrolled;
}

function uncut(list: HTMLElement) {
  list.style.maxHeight = "";
}

/**
 * Keeps `list` cut at half a row while it has more than fits. `rows` is a
 * selector for what counts as a row inside it. The list must be able to
 * shrink where it sits (its panel's height limit decides its room) and
 * carry the `half-row-list` class, which makes it scroll. Measured again
 * when the list or its panel changes size and when rows come or go.
 *
 * `drawn` is how many rows the list has, or just whether it is drawn at
 * all, for one that comes and goes with its content. Nothing is measured
 * while it is 0 or `false`. When it changes the list is measured in that
 * same commit, before any effect of the caller's: one that brings a row
 * into view finds the list at the height it keeps.
 */
export function useHalfRow(list: RefObject<HTMLElement | null>, rows: string, drawn: number | boolean = true) {
  useLayoutEffect(() => {
    const element = list.current;
    if (!element || !drawn) return undefined;
    let callOff: (() => void) | undefined;
    // Not while the panel glides to another size: the list then has less
    // room than it will.
    const soon = () => {
      callOff?.();
      callOff = whenAtRest(element, () => {
        fit(element, rows);
      });
    };
    fit(element, rows);
    // The panel's own box: its height limit is what gives the list its room.
    const sizes = new ResizeObserver(soon);
    sizes.observe(element.parentElement ?? element);
    const changes = new MutationObserver(soon);
    changes.observe(element, { childList: true, subtree: true });
    return () => {
      callOff?.();
      sizes.disconnect();
      changes.disconnect();
      uncut(element);
    };
  }, [list, rows, drawn]);
}
