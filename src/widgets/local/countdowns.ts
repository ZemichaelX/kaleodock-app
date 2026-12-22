// The Time until widget's state (Figma 199:1552): dates the user counts to.
import type { Store } from "./store";
import { MINUTE, untilMinute } from "./when";

export interface Countdown {
  id: number;
  name: string;
  at: number;
  /** When it was set, for how much of the wait is done. */
  since: number;
}

/** The first is the one shown big. */
export type Countdowns = readonly Countdown[];

/** The big one and the two rows L has room for. */
export const MOST_COUNTDOWNS = 3;

function valid(value: unknown): value is Countdown {
  if (typeof value !== "object" || value === null) return false;
  const one = value as Record<string, unknown>;
  return typeof one.id === "number" && typeof one.name === "string" && typeof one.at === "number" && typeof one.since === "number";
}

export const countdownStore: Store<Countdowns> = {
  prefix: "kd.until",
  // Until the user sets one: the next New Year's Day.
  fresh: () => {
    const year = new Date().getFullYear();
    return [{ id: 1, name: "New year", at: new Date(year + 1, 0, 1).getTime(), since: new Date(year, 0, 1).getTime() }];
  },
  read: (value) => (Array.isArray(value) && value.length > 0 && value.every(valid) ? value.slice(0, MOST_COUNTDOWNS) : null),
};

export interface Left {
  days: number;
  hours: number;
  minutes: number;
}

/** Whole days, hours and minutes to go; all 0 once it is here. */
export function leftUntil(at: number, now: number): Left {
  const minutes = Math.max(0, untilMinute(at, now) / MINUTE);
  return { days: Math.floor(minutes / 1440), hours: Math.floor(minutes / 60) % 24, minutes: minutes % 60 };
}

/** How much of the wait is done, 0 to 1. */
export function waited({ at, since }: Countdown, now: number): number {
  return at <= since ? 1 : Math.min(1, Math.max(0, (now - since) / (at - since)));
}

export function put(list: Countdowns, one: Countdown): Countdowns {
  return list.some(({ id }) => id === one.id) ? list.map((was) => (was.id === one.id ? one : was)) : [...list, one].slice(0, MOST_COUNTDOWNS);
}

/** Shows `id` big. */
export function first(list: Countdowns, id: number): Countdowns {
  const picked = list.find((one) => one.id === id);
  return picked ? [picked, ...list.filter((one) => one !== picked)] : list;
}
