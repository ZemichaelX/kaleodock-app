// When Warm screen is on: hours the user sets, sunset to sunrise, or by
// hand. The core switches it (src-tauri/src/local/evening.rs), told of the
// next two weeks, so it works while nobody can see the page.
import { useEffect } from "react";
import type { LocalCore, Stretch } from "./core";
import type { Spot } from "./spots";
import type { Store } from "./store";
import { lightOn } from "./sunday";
import { midnight } from "./when";

export type EveningMode = "hours" | "sun" | "hand";

export interface Evening {
  mode: EveningMode;
  /** Minutes after midnight. */
  from: number;
  to: number;
  /** 0 to 100. */
  strength: number;
}

const between = (value: unknown, most: number): value is number => typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= most;

/** One for every widget, as there is one tint: id 0. */
export const eveningStore: Store<Evening> = {
  prefix: "kd.evening",
  // 40 is the tint the Control Center has turned on all along.
  fresh: () => ({ mode: "hours", from: 21 * 60, to: 7 * 60, strength: 40 }),
  read: (value) => {
    const { mode, from, to, strength } = (value ?? {}) as Partial<Evening>;
    if (mode !== "hours" && mode !== "sun" && mode !== "hand") return null;
    return between(from, 1439) && between(to, 1439) && between(strength, 100) ? { mode, from, to, strength } : null;
  },
};

/** How many evenings ahead the core is told of. */
const AHEAD = 14;

/** `minutes` after midnight on the day `now` is in, `days` later, as a clock on the wall reads it. */
export function clockAt(now: number, minutes: number, days = 0): number {
  const date = new Date(now);
  return new Date(date.getFullYear(), date.getMonth(), date.getDate() + days, 0, minutes).getTime();
}

/** The dark between one day's sun and the next, from yesterday on. */
function darkness(spot: Spot, now: number): Stretch[] {
  const nights: Stretch[] = [];
  let from = midnight(now, -1);
  for (let day = -1; day < AHEAD; day += 1) {
    const { sun } = lightOn(now, spot, day);
    // The sun stays down: the night goes on.
    if (sun.kind === "down") continue;
    const [rise, set] = sun.kind === "day" ? [sun.rise, sun.set] : [midnight(now, day), midnight(now, day + 1)];
    if (rise > from) nights.push({ from, to: rise });
    from = Math.max(from, set);
  }
  const end = midnight(now, AHEAD);
  if (end > from) nights.push({ from, to: end });
  return nights;
}

/** When the tint is on, oldest first; null when only the user turns it on and off. */
export function nightsOf({ mode, from, to }: Evening, spot: Spot | null, now: number): Stretch[] | null {
  if (mode === "hand" || (mode === "sun" && spot === null)) return null;
  if (mode === "sun" && spot !== null) return darkness(spot, now);
  return Array.from({ length: AHEAD + 1 }, (_, at) => ({
    from: clockAt(now, from, at - 1),
    to: clockAt(now, to, to > from ? at - 1 : at),
  }));
}

/** The night it is, or the next one. */
export function nightNow(nights: readonly Stretch[] | null, now: number): Stretch | undefined {
  return nights?.find(({ to }) => to > now);
}

/** When it next turns on by itself. */
export function nextOn(nights: readonly Stretch[] | null, now: number): number | undefined {
  return nights?.find(({ from }) => from > now)?.from;
}

/** Tells the core of the nights and the strength; and of none once widget `id` is taken off the desktop. */
export function useEveningKept(id: number, nights: readonly Stretch[] | null, strength: number, core: Pick<LocalCore, "setEvening" | "setWarmStrength"> | undefined): void {
  const setEvening = core?.setEvening;
  const setWarmStrength = core?.setWarmStrength;
  const told = JSON.stringify(nights);
  useEffect(() => {
    if (setEvening) void setEvening(id, JSON.parse(told) as Stretch[] | null);
  }, [id, told, setEvening]);
  useEffect(() => {
    setWarmStrength?.(strength);
  }, [strength, setWarmStrength]);
  // A page that is let go doesn't get here, so its hours stay.
  useEffect(() => {
    if (!setEvening) return undefined;
    return () => {
      void setEvening(id, null);
    };
  }, [id, setEvening]);
}
