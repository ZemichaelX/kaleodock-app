// Drag to reorder, as the Windows 11 taskbar does it: the pure geometry.
// Positions are along the dock (x on a bottom or top dock, y on a side
// dock), in CSS px from the start of the app list, at rest (layout, not the
// transforms magnify and the drag add).

/** An app's slot at rest. */
export interface Slot {
  key: string;
  start: number;
  size: number;
}

const centre = (slot: Slot) => slot.start + slot.size / 2;

/**
 * Where the dragged app lands if dropped with its icon's centre at
 * `at`: the number of other apps whose centre comes before it.
 */
export function dropIndex(slots: readonly Slot[], dragged: string, at: number): number {
  return slots.filter((slot) => slot.key !== dragged && centre(slot) < at).length;
}

/**
 * How far each other app slides to open the drop slot at `to`: apps between
 * the dragged one's place and `to` move one place toward its old place.
 */
export function gaps(slots: readonly Slot[], dragged: string, to: number, pitch: number): Map<string, number> {
  const from = slots.findIndex((slot) => slot.key === dragged);
  const shifts = new Map<string, number>();
  if (from < 0) return shifts;
  for (const [index, slot] of slots.entries()) {
    if (index === from) continue;
    if (from < index && index <= to) shifts.set(slot.key, -pitch);
    else if (to <= index && index < from) shifts.set(slot.key, pitch);
  }
  return shifts;
}

/**
 * Where a widget's tile lands with its near end at `start`. They are not
 * equally long, so it takes a neighbour's place once its own end is past
 * that one's middle: a long tile reaches the end of the row as well.
 */
export function dropAmong(slots: readonly Slot[], dragged: string, start: number): number {
  const from = slots.findIndex((slot) => slot.key === dragged);
  const own = slots[from];
  if (!own) return -1;
  const behind = slots.slice(from + 1).filter((slot) => centre(slot) < start + own.size).length;
  const before = slots.slice(0, from).filter((slot) => centre(slot) > start).length;
  return from + (behind > 0 ? behind : -before);
}

/** The place for a tile that comes in from the panel, the pointer at `at`: behind those whose middle it is past. */
export function landing(slots: readonly Slot[], at: number): number {
  return slots.filter((slot) => centre(slot) < at).length;
}

/** The dragged icon's centre, kept between the first and last apps' places. */
export function clampCentre(slots: readonly Slot[], at: number): number {
  const first = slots[0];
  const last = slots[slots.length - 1];
  if (!first || !last) return at;
  return Math.min(centre(last), Math.max(centre(first), at));
}

/** `list` with the item `key` moved to place `to`. */
export function reorder<T extends { key: string }>(list: readonly T[], key: string, to: number): T[] {
  const from = list.findIndex((item) => item.key === key);
  if (from < 0) return [...list];
  const next = list.filter((item) => item.key !== key);
  const moved = list[from];
  if (moved) next.splice(Math.min(Math.max(0, to), next.length), 0, moved);
  return next;
}

/** A press moved past Windows' drag threshold (CSS px each way). */
export function pastThreshold(dx: number, dy: number, threshold: number): boolean {
  return Math.abs(dx) > threshold || Math.abs(dy) > threshold;
}

/**
 * Released on the dock: along the glass, and within the dock window across
 * it. Anywhere else cancels the drag.
 */
export function onDock(
  point: { x: number; y: number },
  glass: { left: number; top: number; right: number; bottom: number },
  view: { width: number; height: number },
  vertical: boolean,
): boolean {
  return vertical
    ? point.y >= glass.top && point.y <= glass.bottom && point.x >= 0 && point.x <= view.width
    : point.x >= glass.left && point.x <= glass.right && point.y >= 0 && point.y <= view.height;
}

/** What Narrator says after a keyboard move. */
export function movedLabel(name: string, to: number, count: number): string {
  return `${name}, moved to position ${String(to + 1)} of ${String(count)}`;
}
