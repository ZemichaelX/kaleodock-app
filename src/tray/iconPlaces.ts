// Where other apps' icons go when dragged or moved from the keyboard:
// in the dock's tray or in Hidden icons (Figma 462:27334), each in the
// user's order. The core keeps the lists; this is the arithmetic.
import type { IconSlot, MirroredIcon } from "../ipc/core";

/** Hidden icons' grid (Figma 462:27334): three 40 px wells, 8 px apart. */
export const GRID = { columns: 3, cell: 40, gap: 8 } as const;

/** One cell or place in a row of icons: an icon, or the dashed place a dragged one would take. */
export type Cell = { kind: "icon"; icon: MirroredIcon } | { kind: "place"; id: number };

/**
 * The icons as drawn while one is dragged: `dragged` (here, or coming in
 * from the other window) shows as a dashed place at `at`, among the rest
 * in order. `at` null: no place here.
 */
export function cells(icons: readonly MirroredIcon[], dragged: number | null, at: number | null): Cell[] {
  const rest: Cell[] = icons.filter((icon) => icon.id !== dragged).map((icon) => ({ kind: "icon", icon }));
  if (dragged === null || at === null) return rest;
  rest.splice(Math.max(0, Math.min(at, rest.length)), 0, { kind: "place", id: dragged });
  return rest;
}

/**
 * The place along a row for a pointer at `along`: how many of the other
 * icons (their centres, measured before the drag moved anything) lie
 * before it.
 */
export function lineIndex(centres: readonly number[], along: number): number {
  return centres.filter((centre) => centre < along).length;
}

/**
 * The place in Hidden icons' grid for a pointer at `x`, `y` from the
 * grid's top left, among `count` other icons. Rows fill left to right.
 */
export function gridIndex(x: number, y: number, count: number): number {
  const pitch = GRID.cell + GRID.gap;
  const column = Math.max(0, Math.min(GRID.columns - 1, Math.floor((x + GRID.gap / 2) / pitch)));
  const row = Math.max(0, Math.floor((y + GRID.gap / 2) / pitch));
  return Math.min(count, row * GRID.columns + column);
}

/**
 * One step from the keyboard (Alt+Shift and an arrow) for icon `id`:
 * along its list, and past the ends into the other one, as if the dock's
 * icons followed the hidden ones round a ring. Back from the dock's first
 * place hides it (last in Hidden icons); on from Hidden icons' last place
 * shows it first in the dock.
 */
export function step(icons: readonly MirroredIcon[], id: number, ahead: boolean): IconSlot | null {
  const icon = icons.find((candidate) => candidate.id === id);
  if (!icon) return null;
  const list = icons.filter((candidate) => candidate.hidden === icon.hidden);
  const from = list.findIndex((candidate) => candidate.id === id);
  const to = from + (ahead ? 1 : -1);
  if (to >= 0 && to < list.length) return { hidden: icon.hidden, index: to };
  if (icon.hidden && ahead) return { hidden: false, index: 0 };
  if (!icon.hidden && !ahead) return { hidden: true, index: icons.filter((candidate) => candidate.hidden).length };
  return null;
}

/** An icon's name for the words around it: the tooltip's first line. */
export function shortName(icon: MirroredIcon | undefined): string {
  const first = icon?.name.split(/\r?\n/).find((line) => line.trim() !== "");
  return first?.trim() ?? "this icon";
}

/** What Narrator hears after a move from the keyboard. */
export function placedLabel(name: string, slot: IconSlot, count: number): string {
  const where = slot.hidden ? "in Hidden icons" : "in the dock";
  return `${name} ${where}, ${String(Math.min(slot.index, count - 1) + 1)} of ${String(count)}`;
}
