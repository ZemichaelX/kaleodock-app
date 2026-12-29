// The places World clock and Time zones keep.
import type { Store } from "./store";
import type { ZonePlace } from "./zones";
import { known } from "./zones";

function valid(value: unknown): value is ZonePlace {
  if (typeof value !== "object" || value === null) return false;
  const place = value as Record<string, unknown>;
  return typeof place.name === "string" && typeof place.zone === "string" && known(place.zone);
}

function read(value: unknown, most: number): readonly ZonePlace[] | null {
  if (!Array.isArray(value)) return null;
  const places = value.filter(valid).slice(0, most);
  return places.length > 0 ? places : null;
}

/** Figma's cities, in L's order. */
const FIRST: readonly ZonePlace[] = [
  { name: "London", zone: "Europe/London" },
  { name: "Tokyo", zone: "Asia/Tokyo" },
  { name: "Los Angeles", zone: "America/Los_Angeles" },
  { name: "Sydney", zone: "Australia/Sydney" },
];
export const MOST_CITIES = 4;

export const worldStore: Store<readonly ZonePlace[]> = {
  prefix: "kd.world",
  fresh: () => FIRST,
  read: (value) => read(value, MOST_CITIES),
};

/** Beside home; the first is S's and the dock's. */
export const MOST_ZONES = 2;

export const zonesStore: Store<readonly ZonePlace[]> = {
  prefix: "kd.zones",
  fresh: () => [
    { name: "Lisbon", zone: "Europe/Lisbon" },
    { name: "Tokyo", zone: "Asia/Tokyo" },
  ],
  read: (value) => read(value, MOST_ZONES),
};
