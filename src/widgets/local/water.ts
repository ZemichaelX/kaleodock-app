// Water (Figma 274:29485): glasses logged with one click, one log for every
// Water widget.
import { localesOf } from "../../tray/clock";
import type { Use } from "./activity";
import { began } from "./activity";
import type { Nudge } from "./core";
import type { Store } from "./store";
import { MINUTE, midnight } from "./when";

export interface Water {
  /** Millilitres in a glass. */
  glass: number;
  /** Glasses a day. */
  goal: number;
  sound: boolean;
  /** When each of today's glasses was logged. */
  drunk: readonly number[];
}

export const GLASS = { least: 50, most: 1000 };
export const GOAL = { least: 1, most: 16 };
/** Minutes after the last glass that the next is asked for. */
const EVERY = 75;
/** Hours away that end the day, so the morning starts it again. */
const NIGHT = 6 * 60;
const MOST = 99;

const within = (value: unknown, { least, most }: { least: number; most: number }): value is number =>
  typeof value === "number" && Number.isInteger(value) && value >= least && value <= most;

export const waterStore: Store<Water> = {
  prefix: "kd.water",
  fresh: () => ({ glass: 250, goal: 8, sound: true, drunk: [] }),
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { glass, goal, sound, drunk } = value as Record<string, unknown>;
    if (!within(glass, GLASS) || !within(goal, GOAL)) return null;
    return { glass, goal, sound: sound !== false, drunk: Array.isArray(drunk) ? drunk.filter((at): at is number => typeof at === "number") : [] };
  },
};

export function today({ drunk }: Water, now: number): readonly number[] {
  const from = midnight(now);
  return drunk.filter((at) => at >= from && at <= now + MINUTE);
}

export function addGlass(was: Water, at: number): Water {
  return { ...was, drunk: [...today(was, at), at].slice(-MOST) };
}

export function takeBack(was: Water, at: number): Water {
  return { ...was, drunk: today(was, at).slice(0, -1) };
}

/** When the next glass is asked for; null once the goal is met. */
export function nextGlass(water: Water, use: Use, now: number): number | null {
  const glasses = today(water, now);
  if (glasses.length >= water.goal) return null;
  return Math.max(began(use, NIGHT * MINUTE, now), glasses.at(-1) ?? 0) + EVERY * MINUTE;
}

/** Once the goal is met it is tomorrow's: the page may not be seen, or run, when the day turns. */
export function waterNudge(water: Water, now: number): Nudge {
  const glasses = today(water, now);
  const from = glasses.length >= water.goal ? midnight(now, 1) : (glasses.at(-1) ?? 0);
  return { every: EVERY, rest: NIGHT, again: false, lasts: 0, from, snoozed: null, sound: water.sound };
}

const OUNCE = 29.5735;

/** The United States drinks in fluid ounces; everyone else in litres. */
export function inOunces(locale: string): boolean {
  try {
    return new Intl.Locale(localesOf(locale)[0] ?? "en").region === "US";
  } catch {
    return false;
  }
}

/** So many glasses as the widget writes them: "1.25" and "L", or "40" and "fl oz". */
export function poured(glasses: number, glass: number, locale: string): { figure: string; unit: string } {
  const ounces = inOunces(locale);
  const figure = new Intl.NumberFormat(localesOf(locale), { maximumFractionDigits: ounces ? 0 : 2 }).format(glasses * (ounces ? toOunces(glass) : glass / 1000));
  return { figure, unit: ounces ? "fl oz" : "L" };
}

export function glassText(ml: number, locale: string): string {
  return inOunces(locale) ? `${String(toOunces(ml))} fl oz` : `${String(ml)} ml`;
}

export const toOunces = (ml: number): number => Math.round(ml / OUNCE);
export const fromOunces = (ounces: number): number => Math.round(ounces * OUNCE);
