import type { WidgetView } from "../ipc/bindings";

type Size = WidgetView["size"];
type Tile = Pick<WidgetView, "id" | "size" | "x" | "y">;
interface Place {
  x: number;
  y: number;
}

/** A tile's width and height, DIP: the core's `WidgetSize::dip`. */
export const TILE: Readonly<Record<Size, readonly [width: number, height: number]>> = {
  S: [164, 164],
  M: [344, 164],
  L: [344, 344],
};
/** The space between two widgets, DIP: the core's `GAP`. */
export const GAP = 16;
/** How near a widget has to come to be taken the rest of the way, DIP. */
export const REACH = 8;

/** The space between two stretches of a line; less than 0 when they overlap. */
const between = (a: number, aLong: number, b: number, bLong: number) => Math.max(b - (a + aLong), a - (b + bLong));

/** The places along one line that a widget is taken to by the one beside it. */
function lines(at: number, long: number, other: number, otherLong: number): number[] {
  const level = [other, other + otherLong - long].filter((to) => Math.abs(to - at) <= REACH);
  // Beside it: near its edge (over it by no more than the reach) or near a
  // gap away from it.
  const space = between(at, long, other, otherLong);
  if (space < -REACH || space > GAP + REACH) return level;
  return [...level, at < other ? other - long - GAP : other + otherLong + GAP];
}

/**
 * Where a widget dragged to `at` goes (KD-338). Beside another one it stands
 * a gap away and level with its edge once it is within the reach of either.
 * Where nothing takes it, it stays at `at`: far from the others, further
 * over one than the reach (the user puts it there), or in a space too narrow
 * for the gap on both sides.
 */
export function snap(tile: Pick<Tile, "id" | "size">, at: Place, all: readonly Tile[], room: Place): Place {
  const [width, height] = TILE[tile.size];
  // What the drop comes to: the core keeps the whole widget on the screen.
  const x = Math.min(Math.max(at.x, 0), Math.max(room.x - width, 0));
  const y = Math.min(Math.max(at.y, 0), Math.max(room.y - height, 0));
  const spaces = (other: Tile, from: Place) => {
    const [w, h] = TILE[other.size];
    return [between(from.x, width, other.x, w), between(from.y, height, other.y, h)] as const;
  };
  const others = all.filter((other) => other.id !== tile.id && Math.max(...spaces(other, { x, y })) >= -REACH);
  const near = others.filter((other) => Math.max(...spaces(other, { x, y })) <= GAP + REACH);
  const across = near.flatMap((other) => lines(x, width, other.x, TILE[other.size][0])).filter((to) => to >= 0 && to <= room.x - width);
  const down = near.flatMap((other) => lines(y, height, other.y, TILE[other.size][1])).filter((to) => to >= 0 && to <= room.y - height);

  let best: { place: Place; taken: number; far: number } | null = null;
  for (const toX of [...across, null]) {
    for (const toY of [...down, null]) {
      const taken = Number(toX !== null) + Number(toY !== null);
      const place = { x: toX ?? x, y: toY ?? y };
      if (taken === 0 || others.some((other) => Math.max(...spaces(other, place)) < GAP)) continue;
      const far = Math.hypot(place.x - x, place.y - y);
      if (!best || taken > best.taken || (taken === best.taken && far < best.far)) best = { place, taken, far };
    }
  }
  return best?.place ?? at;
}
