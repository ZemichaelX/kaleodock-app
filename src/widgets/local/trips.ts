// The Trip countdown widget's state (Figma 303:34141): one trip the user adds.
import type { Store } from "./store";

export interface Trip {
  place: string;
  /** "Holiday trip". */
  name: string;
  at: number;
  /** The day back. */
  back: number | null;
  /** A line of the user's own: a flight and seat. */
  note: string;
  packed: number;
  toPack: number;
}

const NUMBER = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value);

export const tripStore: Store<Trip | null> = {
  prefix: "kd.trip",
  fresh: () => null,
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { place, name, at, back, note, packed, toPack } = value as Record<string, unknown>;
    if (typeof place !== "string" || !NUMBER(at)) return null;
    const things = NUMBER(toPack) ? Math.min(99, Math.max(0, Math.round(toPack))) : 0;
    return {
      place,
      name: typeof name === "string" ? name : "",
      at,
      back: NUMBER(back) ? back : null,
      note: typeof note === "string" ? note : "",
      packed: NUMBER(packed) ? Math.min(things, Math.max(0, Math.round(packed))) : 0,
      toPack: things,
    };
  },
};

export function pack(trip: Trip | null, by: 1 | -1): Trip | null {
  return trip && { ...trip, packed: Math.min(trip.toPack, Math.max(0, trip.packed + by)) };
}
