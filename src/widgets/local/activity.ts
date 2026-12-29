// When the PC was in use today, from the core's record of keyboard and
// mouse times (src-tauri/src/local/activity.rs), and what follows from it
// for Break reminder, Stand up, Eye rest and Water.
import { useWaits } from "../FirstWords";
import { useEffect, useMemo, useState } from "react";
import type { LocalCore, Nudge, Stretch } from "./core";
import type { Store } from "./store";
import { load, save } from "./store";
import { DAY, HOUR, MINUTE, midnight } from "./when";

export interface Use {
  /** Since Kaleo Dock started: what the core counts the next nudge from. */
  live: readonly Stretch[];
  /** The whole day, with what was read before a restart. */
  day: readonly Stretch[];
}

const NONE: Use = { live: [], day: [] };

const isStretch = (value: unknown): value is Stretch => {
  const { from, to } = (value ?? {}) as Partial<Stretch>;
  return typeof from === "number" && typeof to === "number" && to >= from;
};

/** The day as last read, so a restart in the middle of it doesn't lose the morning. One for every widget: id 0. */
export const useStoreOfDay: Store<Stretch[]> = {
  prefix: "kd.use",
  fresh: () => [],
  read: (value) => (Array.isArray(value) ? value.filter(isStretch) : null),
};

/** What was kept, up to where `live` begins, and `live`. */
export function wholeDay(kept: readonly Stretch[], live: readonly Stretch[], now: number): Stretch[] {
  const first = live[0]?.from ?? Infinity;
  return [...kept.filter(({ to }) => to < first && to > now - DAY && to <= now), ...live];
}

let shared: { read: unknown; minute: number; use: Promise<Use> } | null = null;

/** One read a minute for every widget on the page. */
function readOnce(read: NonNullable<LocalCore["readUse"]>, now: number): Promise<Use> {
  const minute = Math.floor(now / MINUTE);
  if (shared?.read === read && shared.minute === minute) return shared.use;
  const use = read().then((live) => {
    const day = wholeDay(load(useStoreOfDay, 0), live, now);
    if (live.length > 0) save(useStoreOfDay, 0, day);
    return { live, day };
  });
  shared = { read, minute, use };
  return use;
}

/** The PC's use up to the last minute; nothing until the core has seen any. */
export function useUse(read: LocalCore["readUse"], now: number, fixed: readonly Stretch[] | undefined): Use {
  const [use, setUse] = useState(NONE);
  const waits = useWaits();
  const minute = Math.floor(now / MINUTE);
  useEffect(() => {
    if (fixed !== undefined || !read) return undefined;
    let gone = false;
    waits(readOnce(read, minute * MINUTE)).then(
      (value) => {
        if (!gone) setUse(value);
      },
      () => undefined,
    );
    return () => {
      gone = true;
    };
  }, [read, minute, fixed, waits]);
  return useMemo(() => (fixed === undefined ? use : { live: fixed, day: fixed }), [fixed, use]);
}

/** Tells the core of the nudge widget `id` wants, or none; and none once it is taken off the desktop. */
export function useNudge(id: number, nudge: Nudge | null, setNudge: LocalCore["setNudge"] | undefined): void {
  const told = JSON.stringify(nudge);
  useEffect(() => {
    if (setNudge) void setNudge(id, JSON.parse(told) as Nudge | null);
  }, [id, told, setNudge]);
  // A page that is let go doesn't get here, so its nudge stays.
  useEffect(() => {
    if (!setNudge) return undefined;
    return () => {
      void setNudge(id, null);
    };
  }, [id, setNudge]);
}

/** The time now, which a press just after the last tick is ahead of. */
export function caughtUp(now: number, pressed: number): number {
  return pressed > now && pressed - now <= MINUTE ? pressed : now;
}

/** `stretches` with the gaps shorter than `rest` left out. */
export function runs(stretches: readonly Stretch[], rest: number): Stretch[] {
  const out: Stretch[] = [];
  for (const { from, to } of stretches) {
    const last = out.at(-1);
    if (last && from - last.to < rest) last.to = Math.max(last.to, to);
    else out.push({ from, to });
  }
  return out;
}

/** When the use going on now began; now itself if nobody was there for `rest`, or nothing has been seen yet. */
export function began({ live }: Use, rest: number, now: number): number {
  const last = runs(live, rest).at(-1);
  return last && now - last.to < rest + MINUTE ? Math.min(last.from, now) : now;
}

/** A nudge's snooze: pressed at the first time, until the second. */
export type Snoozed = readonly [number, number] | null;

export function dueAt(since: number, every: number, snoozed: Snoozed): number {
  return snoozed && snoozed[0] >= since ? snoozed[1] : since + every;
}

export function readSnoozed(value: unknown): Snoozed {
  if (!Array.isArray(value)) return null;
  const [at, until] = value as unknown[];
  return typeof at === "number" && typeof until === "number" ? [at, until] : null;
}

/** The time away of `rest` or more between two uses, begun today. */
export function gaps(day: readonly Stretch[], rest: number, now: number): Stretch[] {
  const today = midnight(now);
  const all = runs(day, rest);
  return all.slice(1).flatMap(({ from }, at) => {
    const left = all[at]?.to ?? from;
    return left >= today ? [{ from: left, to: from }] : [];
  });
}

/** How many hours Stand up asks for. */
export const HOURS = 12;

/**
 * The twelve hours of today that count for Stand up, from the first with
 * the PC in use (noon at the latest), and which had `rest` away in them.
 */
export function standingHours({ day }: Use, rest: number, now: number): { at: number; stood: boolean }[] {
  const today = midnight(now);
  const first = day.find(({ to }) => to >= today);
  const hourOf = (ms: number) => new Date(Math.max(ms, today)).getHours();
  const start = Math.min(Math.max(hourOf(first?.from ?? now), hourOf(now) - HOURS + 1), 24 - HOURS);
  const away = gaps(day, rest, now);
  const date = new Date(today);
  return Array.from({ length: HOURS }, (_, step) => {
    const at = new Date(date.getFullYear(), date.getMonth(), date.getDate(), start + step).getTime();
    const stood = away.some(({ from, to }) => Math.min(to, at + HOUR) - Math.max(from, at) >= rest);
    return { at, stood };
  });
}
