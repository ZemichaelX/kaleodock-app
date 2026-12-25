// What the dock has room for: how large the app slots are, and how many apps
// and other programs' tray icons show.

/**
 * The S dock beside the M one (48 / 62 px), Apps.css's --app-k: no slot and
 * no app icon gets smaller than on an S dock, whatever has to fit (KD-336).
 */
export const SMALL_DOCK = 48 / 62;

/** The smallest a tile of the tray shrinks to, in CSS px: a target that can still be hit (WCAG 2.5.8). */
export const LEAST_TILE_PX = 24;

/** Tray icons that stay until only the last few apps are left. */
export const KEPT_ICONS = 4;

/** Apps that stay until every tray icon has gone behind the Hidden icons arrow. */
export const KEPT_APPS = 3;

/** Start, Search and "More apps" take a slot each. */
const OWN_SLOTS = 2;
const MORE_SLOT = 1;

export interface Room {
  /** The room for the apps along the dock with every tray icon in it, in CSS px. */
  free: number;
  /** A slot and the gap between two at full size, in CSS px. */
  slot: number;
  gap: number;
  /** What an S dock's slot is of this one's: 1 on an S dock, which shrinks nothing. */
  least: number;
  /** Every app, one whose icon is still to show too: its place is held. */
  apps: number;
  /** Other programs' tray icons in the dock, and what each takes with its gap. */
  icons: number;
  icon: number;
  /** The whole tray with those icons in it, and one of its tiles, in CSS px. */
  tray: number;
  tile: number;
}

export interface Fit {
  /** What the slots and their gaps shrink to, 1 at full size. */
  scale: number;
  /** How many apps show; the ones after them are behind "More apps". */
  shown: number;
  /** How many tray icons show; the ones after them are behind the Hidden icons arrow. */
  icons: number;
  /** What the tray shrinks to, 1 at full size: only when it has no room alone. */
  tray: number;
}

/** `slots` slots and the gaps between them at full size. */
const length = (slots: number, { slot, gap }: Room) => slots * slot + (slots - 1) * gap;

/**
 * More than the dock has room for: the slots shrink to an S dock's; then the
 * tray icons over four go behind the Hidden icons arrow, last first; then
 * the last apps go behind "More apps" until three are left; then the last
 * four tray icons; and only then the last three apps.
 * The arrow, the tray and the clock keep their room, and so do the dots of
 * a sensor in use, the input language and the bell. Where they alone are
 * longer than the dock (a side of a small screen, or one at 200%), the
 * whole tray shrinks until they are on it.
 */
export function fitApps(room: Room): Fit {
  const { slot, gap, apps, icon } = room;
  let { free, icons } = room;
  if (slot <= 0) return { scale: 1, shown: apps, icons, tray: 1 };
  const least = Math.min(1, room.least);
  /** Gives icons' room to the apps until `slots` slots fit, `kept` icons at least. */
  const makeRoom = (slots: number, kept: number) => {
    const need = least * length(slots, room);
    while (icons > kept && free < need) {
      icons -= 1;
      free += icon;
    }
    return free >= need;
  };
  const scaled = (slots: number) => Math.min(1, Math.max(least, free / length(slots, room)));
  if (makeRoom(OWN_SLOTS + apps, KEPT_ICONS)) return { scale: scaled(OWN_SLOTS + apps), shown: apps, icons, tray: 1 };
  // Not all of them: three and the button, or all if there are no more.
  makeRoom(OWN_SLOTS + (apps > KEPT_APPS ? KEPT_APPS + MORE_SLOT : apps), 0);
  const slots = Math.floor((free / least + gap) / (slot + gap) + 1e-9);
  const shown = OWN_SLOTS + apps <= slots ? apps : Math.max(0, slots - OWN_SLOTS - MORE_SLOT);
  const left = OWN_SLOTS + shown + (shown < apps ? MORE_SLOT : 0);
  const short = least * length(left, room) - free;
  // The tray as long as it is with the icons that are left.
  const long = room.tray - (room.icons - icons) * icon;
  const tray = short > 0 && long > 0 ? Math.max(Math.min(1, LEAST_TILE_PX / room.tile), 1 - short / long) : 1;
  // The slots that are left take the room there is.
  return { scale: scaled(left), shown, icons, tray };
}
