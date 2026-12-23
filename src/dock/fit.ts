// How many apps the dock has room for, and how large their slots are.

/**
 * The smallest a slot shrinks to, in CSS px: a target that can still be hit
 * (WCAG 2.5.8). Never under half its own size either.
 */
export const LEAST_SLOT_PX = 24;

/** Start, Search and "More apps" take a slot each. */
const OWN_SLOTS = 2;
const MORE_SLOT = 1;

export interface Room {
  /** The room for the apps along the dock, in CSS px. */
  free: number;
  /** A slot and the gap between two at full size, in CSS px. */
  slot: number;
  gap: number;
  apps: number;
  /** Of those, the ones whose slot is still opening: they take room only once the glass has grown. */
  opening: number;
}

export interface Fit {
  /** What the slots and their gaps shrink to, 1 at full size. */
  scale: number;
  /** How many apps show; the ones after them are behind "More apps". */
  shown: number;
}

/** `slots` slots and the gaps between them at full size. */
const length = (slots: number, { slot, gap }: Room) => slots * slot + (slots - 1) * gap;

/**
 * Many apps on a small screen: the slots shrink, and at their smallest the
 * last apps go behind "More apps", as many as it takes. What comes after
 * the apps in the dock, the tray and the clock, keeps its room.
 */
export function fitApps(room: Room): Fit {
  const { free, slot, gap, apps, opening } = room;
  if (slot <= 0) return { scale: 1, shown: apps };
  const least = Math.min(1, Math.max(0.5, LEAST_SLOT_PX / slot));
  const scale = Math.min(1, Math.max(0, free) / length(OWN_SLOTS + apps - opening, room));
  if (scale >= least) return { scale, shown: apps };
  const slots = Math.floor((Math.max(0, free) / least + gap) / (slot + gap));
  const shown = Math.min(apps, Math.max(0, slots - OWN_SLOTS - MORE_SLOT));
  // The slots that are left take the room there is.
  const left = free / length(OWN_SLOTS + shown + MORE_SLOT, room);
  return { scale: Math.min(1, Math.max(least, left)), shown };
}
