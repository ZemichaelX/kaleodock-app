// The Alarm widget's state (Figma 171:718): alarms by the PC's clock. The
// core rings them (LocalCore.setRings), so they ring while the page sleeps.
// An alarm is for a time on the clock on the wall, wherever the PC is then:
// the moment is worked out from it (zone/moments.ts).
import { useEffect } from "react";
import { momentsOf, wallAt, wallOf } from "../../zone/moments";
import type { AlarmAnswer } from "./core";
import type { Store } from "./store";
import { load, save, useStore } from "./store";
import { DAY, HOUR, MINUTE } from "./when";

export interface Alarm {
  id: number;
  /** Minutes since midnight. */
  at: number;
  /** The weekdays it rings on, 0 is Monday. None: it rings once. */
  days: readonly number[];
  name: string;
  on: boolean;
  /** When one that rings once does: the moment of `wall` in the zone the PC was in last. */
  once: number | null;
  /** The local day and time it is for (zone/moments.ts). One turned on by an older version has none until it is read. */
  wall?: number;
}

export interface Alarms {
  list: readonly Alarm[];
  /** The ring that was stopped last. */
  stopped: number;
  /** When a snoozed alarm rings again. */
  snoozed: { id: number; at: number } | null;
}

export const MOST_ALARMS = 4;
/** How long an alarm rings if nobody stops it; the core stops there too (ring.rs). */
export const RINGS_FOR = MINUTE;
export const EVERY_DAY: readonly number[] = [0, 1, 2, 3, 4, 5, 6];

export const alarmStore: Store<Alarms> = {
  prefix: "kd.alarms",
  // Off: a new widget never rings by itself.
  fresh: () => ({ list: [{ id: 1, at: 7 * 60, days: [0, 1, 2, 3, 4], name: "", on: false, once: null }], stopped: 0, snoozed: null }),
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { list, stopped, snoozed } = value as Record<string, unknown>;
    if (!Array.isArray(list) || !list.every(valid)) return null;
    return {
      list: list.slice(0, MOST_ALARMS),
      stopped: typeof stopped === "number" ? stopped : 0,
      snoozed: snooze(snoozed),
    };
  },
};

function valid(value: unknown): value is Alarm {
  if (typeof value !== "object" || value === null) return false;
  const alarm = value as Record<string, unknown>;
  return (
    typeof alarm.id === "number" &&
    typeof alarm.at === "number" &&
    alarm.at >= 0 &&
    alarm.at < 1440 &&
    Array.isArray(alarm.days) &&
    alarm.days.every((day) => typeof day === "number" && day >= 0 && day < 7) &&
    typeof alarm.name === "string" &&
    typeof alarm.on === "boolean" &&
    (alarm.once === null || typeof alarm.once === "number") &&
    (alarm.wall === undefined || typeof alarm.wall === "number")
  );
}

function snooze(value: unknown): Alarms["snoozed"] {
  if (typeof value !== "object" || value === null) return null;
  const { id, at } = value as Record<string, unknown>;
  return typeof id === "number" && typeof at === "number" ? { id, at } : null;
}

/** `minutes` past midnight on the clock, `days` days after the one `now` is in. */
function on(now: number, days: number, minutes: number): number {
  const date = new Date(now);
  return wallOf(date.getFullYear(), date.getMonth(), date.getDate() + days, minutes);
}

const weekdayOf = (wall: number) => (new Date(wall).getUTCDay() + 6) % 7;

/** When `alarm` rings within a week of `after`, soonest first. */
function ringsOf(alarm: Alarm, after: number): Ringing[] {
  if (!alarm.on) return [];
  if (alarm.days.length === 0) return alarm.once !== null && alarm.once > after ? [{ alarm, at: alarm.once, wall: alarm.wall ?? null }] : [];
  const rings: Ringing[] = [];
  for (let day = 0; day <= 7; day += 1) {
    const wall = on(after, day, alarm.at);
    // Once, also on the day the clock shows it twice.
    const [at] = momentsOf(wall);
    if (at !== undefined && at > after && alarm.days.includes(weekdayOf(wall))) rings.push({ alarm, at, wall });
  }
  return rings;
}

export interface Ringing {
  alarm: Alarm;
  at: number;
  /** What the clock shows then; null for a snoozed one, which is ten minutes wherever the PC is. */
  wall: number | null;
}

/** Every ring in the week after `now`, soonest first. */
export function comingRings(alarms: Alarms, now: number): Ringing[] {
  const rings = alarms.list.flatMap((alarm) => ringsOf(alarm, now));
  const snoozed = alarms.list.find((alarm) => alarm.id === alarms.snoozed?.id);
  if (snoozed && alarms.snoozed && alarms.snoozed.at > now) rings.push({ alarm: snoozed, at: alarms.snoozed.at, wall: null });
  return rings.sort((a, b) => a.at - b.at);
}

/** The alarm ringing at `now`, unless it was stopped. */
export function ringingNow(alarms: Alarms, now: number): Ringing | null {
  const ring = comingRings(alarms, now - RINGS_FOR).find(({ at }) => at <= now);
  return ring && ring.at > alarms.stopped ? ring : null;
}

/** Whether `alarm` still has a ring to come: one that rang once is off. */
export function isOn(alarm: Alarm, now: number): boolean {
  return alarm.on && (alarm.days.length > 0 || (alarm.once !== null && alarm.once + RINGS_FOR > now));
}

/** Turned on, one that rings once is for the next time the clock shows its time. */
export function turn({ id, at: minutes, days, name }: Alarm, wanted: boolean, now: number): Alarm {
  const alarm = { id, at: minutes, days, name };
  if (wanted && alarm.days.length === 0) {
    for (const day of [0, 1, 2]) {
      const wall = on(now, day, alarm.at);
      const once = momentsOf(wall).find((at) => at > now);
      if (once !== undefined) return { ...alarm, on: true, once, wall };
    }
  }
  return { ...alarm, on: wanted, once: null };
}

/** The local day and time of one an older version kept as a moment: the day nearest to it, should the PC have moved since. */
function wallOfOnce(once: number, minutes: number): number {
  const day = wallAt(once);
  const away = (wall: number) => Math.abs((momentsOf(wall)[0] ?? wall) - once);
  return [-1, 0, 1].map((days) => {
    const date = new Date(day);
    return wallOf(date.getUTCFullYear(), date.getUTCMonth(), date.getUTCDate() + days, minutes);
  }).reduce((best, wall) => (away(wall) < away(best) ? wall : best));
}

/** One that rings once, at its local day and time in the zone the PC is in now. */
function here(alarm: Alarm, stopped: number, now: number): Alarm {
  const { once } = alarm;
  if (!alarm.on || alarm.days.length > 0 || once === null || once <= stopped) return alarm;
  if (alarm.wall === undefined && once <= now) return alarm;
  const wall = alarm.wall ?? wallOfOnce(once, alarm.at);
  const moments = momentsOf(wall);
  if (moments.includes(once)) return alarm.wall === undefined ? { ...alarm, wall } : alarm;
  const at = moments.find((moment) => moment > now);
  if (at !== undefined) return { ...alarm, wall, once: at };
  // The clock went past it without a ring: it is for the next time it shows it.
  return once > now ? turn(alarm, true, now) : alarm;
}

/** `alarms` in the time zone the PC is in now; the same ones if it is still in theirs. */
export function inZone(alarms: Alarms, now: number): Alarms {
  const list = alarms.list.map((alarm) => here(alarm, alarms.stopped, now));
  return list.every((alarm, at) => alarm === alarms.list[at]) ? alarms : { ...alarms, list };
}

/** Widget `id`'s alarms where the PC is now. */
export function useAlarms(id: number, now: number, fixed?: Alarms): [Alarms, (change: (was: Alarms, at: number) => Alarms) => void] {
  const [saved, set] = useStore(alarmStore, id, fixed);
  const alarms = fixed ?? inZone(saved, now);
  // Kept, so that what is over stays over in the next zone.
  const moved = fixed === undefined && alarms !== saved;
  useEffect(() => {
    if (moved) save(alarmStore, id, inZone(load(alarmStore, id), Date.now()));
  }, [moved, id]);
  return [alarms, set];
}

export function replace(alarms: Alarms, alarm: Alarm): Alarms {
  const had = alarms.list.some((one) => one.id === alarm.id);
  // A full list keeps what it has.
  if (!had && alarms.list.length >= MOST_ALARMS) return alarms;
  const list = had ? alarms.list.map((one) => (one.id === alarm.id ? alarm : one)) : [...alarms.list, alarm];
  return { ...alarms, list: [...list].sort((a, b) => a.at - b.at) };
}

export function remove(alarms: Alarms, id: number): Alarms {
  return { ...alarms, list: alarms.list.filter((alarm) => alarm.id !== id), snoozed: alarms.snoozed?.id === id ? null : alarms.snoozed };
}

export function toggleDay(alarm: Alarm, day: number, now: number): Alarm {
  const days = alarm.days.includes(day) ? alarm.days.filter((one) => one !== day) : [...alarm.days, day].sort();
  return turn({ ...alarm, days }, alarm.on, now);
}

/** `alarms` once the ring was stopped or snoozed; as they are if they knew. */
export function answered(alarms: Alarms, { at, ring, again }: AlarmAnswer): Alarms {
  if (at <= alarms.stopped) return alarms;
  // Without a ring in the core, the one the widget showed then.
  const rang = ring === null ? ringingNow(alarms, at) : comingRings(alarms, ring - 1).find((one) => one.at === ring);
  // Another alarm's snooze goes on.
  const waits = alarms.snoozed && alarms.snoozed.at > at ? alarms.snoozed : null;
  return { ...alarms, stopped: at, snoozed: again !== null && rang ? { id: rang.alarm.id, at: again } : waits };
}

/** The first ring of all the Alarm widgets' alarms. */
export function nextOfAll(all: readonly Alarms[], now: number): number | null {
  const first = all.flatMap((alarms) => comingRings(inZone(alarms, now), now).slice(0, 1)).map((ring) => ring.at);
  return first.length > 0 ? Math.min(...first) : null;
}

/** "Every day", "Weekdays", "Monday to Friday", "Mon, Wed and Fri", "Once". `names` are the weekdays from Monday. */
export function daysText(days: readonly number[], long: readonly string[], short: readonly string[], firstDay: number): string {
  if (days.length === 0) return "Once";
  if (days.length === 7) return "Every day";
  const one = days[0];
  if (days.length === 1 && one !== undefined) return long[one] ?? "";
  // A run of three or more, across the end of the week too.
  const start = days.find((day) => !days.includes((day + 6) % 7)) ?? 0;
  if (days.length > 2 && days.every((_, step) => days.includes((start + step) % 7))) {
    return `${long[start] ?? ""} to ${long[(start + days.length - 1) % 7] ?? ""}`;
  }
  const order = [...days].sort((a, b) => ((a - firstDay + 7) % 7) - ((b - firstDay + 7) % 7));
  return order.map((day) => short[day] ?? "").join(", ");
}

/** The weekdays' names from Monday, in the user's language. */
export function weekdays(name: (ms: number) => string): string[] {
  // 5 January 1970 was a Monday; noon, so no time zone moves it.
  const monday = new Date(1970, 0, 5, 12).getTime();
  return EVERY_DAY.map((day) => name(monday + day * DAY + HOUR));
}
