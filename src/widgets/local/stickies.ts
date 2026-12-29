// The Sticky note widget's state (Figma 212:341): up to four notes of its own.
import type { Store } from "./store";
import { dayMonth, daysBetween, fromFields, weekday } from "./when";

export interface Sticky {
  id: number;
  text: string;
  /** A day to do it by, as a date field has it. */
  due: string | null;
}

export type Stickies = readonly Sticky[];

/** L is a board of four. */
export const MOST_STICKIES = 4;

function valid(value: unknown): value is Sticky {
  if (typeof value !== "object" || value === null) return false;
  const { id, text, due } = value as Record<string, unknown>;
  return typeof id === "number" && typeof text === "string" && (due === null || typeof due === "string");
}

export const stickyStore: Store<Stickies> = {
  prefix: "kd.sticky",
  fresh: () => [],
  read: (value) => (Array.isArray(value) ? value.filter(valid).slice(0, MOST_STICKIES) : null),
};

export function stick(list: Stickies, id: number | null, text: string, due: string | null): Stickies {
  const words = text.trim();
  if (words === "") return list;
  if (id !== null) return list.map((one) => (one.id === id ? { ...one, text: words, due } : one));
  return list.length < MOST_STICKIES ? [...list, { id: Math.max(0, ...list.map((one) => one.id)) + 1, text: words, due }] : list;
}

/** "Tomorrow", "Monday", "Due 20 Dec", "Was due 3 Dec"; nothing without a day. */
export function byWhen({ due }: Sticky, locale: string, now: number): string | null {
  const day = due === null ? null : fromFields(due, "00:00");
  if (day === null) return null;
  const days = daysBetween(now, day);
  if (days === 0) return "Today";
  if (days === 1) return "Tomorrow";
  if (days > 1 && days < 7) return weekday(locale, day);
  return `${days < 0 ? "Was due" : "Due"} ${dayMonth(locale, day, now)}`;
}
