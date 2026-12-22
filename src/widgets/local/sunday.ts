// The sun over the PC's own day, for Clock and Sunrise and sunset.
import type { Spot } from "./spots";
import type { Sun } from "./sun";
import { TWILIGHT, sunOn } from "./sun";
import { HOUR, MINUTE, midnight, spanText, untilMinute } from "./when";

export interface DayLight {
  sun: Sun;
  /** Civil dawn and dusk, when the day has them. */
  first: number | null;
  last: number | null;
}

/** To the nearest minute, as almanacs print it. */
const nearest = (ms: number) => Math.round(ms / MINUTE) * MINUTE;

/** The sun at `spot` on the day `now` is in, `days` later. */
export function lightOn(now: number, { latitude, longitude }: Spot, days = 0): DayLight {
  const noon = midnight(now, days) + 12 * HOUR;
  const sun = sunOn(noon, latitude, longitude);
  const twilight = sunOn(noon, latitude, longitude, TWILIGHT);
  return {
    sun: sun.kind === "day" ? { kind: "day", rise: nearest(sun.rise), set: nearest(sun.set) } : sun,
    first: twilight.kind === "day" ? nearest(twilight.rise) : null,
    last: twilight.kind === "day" ? nearest(twilight.set) : null,
  };
}

/** How long the sun is up that day: "9h 24m". */
export function dayLength({ sun }: DayLight): string {
  return sun.kind === "day" ? spanText(sun.set - sun.rise) : sun.kind === "up" ? "24h" : "0h";
}

/** "Sunrise in 2h 5m", "Sunset in 3h", "4h 58m since sunset"; nothing near the poles. */
export function sinceSun({ sun }: DayLight, now: number): string {
  if (sun.kind !== "day") return "";
  if (now < sun.rise) return `Sunrise in ${spanText(untilMinute(sun.rise, now))}`;
  if (now < sun.set) return `Sunset in ${spanText(untilMinute(sun.set, now))}`;
  return `${spanText(untilMinute(now, sun.set))} since sunset`;
}

/** The next sunrise or sunset after `now`, looking up to two days on; null near the poles. */
export function nextSun(now: number, spot: Spot): { kind: "rise" | "set"; at: number } | null {
  for (let day = 0; day < 3; day += 1) {
    const { sun } = lightOn(now, spot, day);
    if (sun.kind !== "day") continue;
    if (sun.rise > now) return { kind: "rise", at: sun.rise };
    if (sun.set > now) return { kind: "set", at: sun.set };
  }
  return null;
}
