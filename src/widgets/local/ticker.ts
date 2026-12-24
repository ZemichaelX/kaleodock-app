import { useEffect, useState } from "react";
import { CLOCK_MOVED, lookAtZone, useZone } from "../../zone/zone";

/**
 * One timer for every local widget that shows the time: it wakes at the
 * next whole second while anything counts in seconds, else at the next
 * whole minute, and not at all while nothing listens. Widgets that tick
 * together change in the same frame. While the page is hidden it wakes
 * twice a day: the core is told of rings a week ahead, and an app may cover
 * the desktop for longer.
 */
export type Every = "second" | "minute";

const listeners = new Map<number, { every: Every; hear: (now: number) => void }>();
let nextId = 0;
let timer: number | undefined;
let lastMinute = 0;
/** Lands just after the boundary rather than just before it. */
const LATE_MS = 15;
/** Between two wakes while hidden. */
const HIDDEN_MS = 12 * 60 * 60_000;

function wait(now: number): number {
  const seconds = [...listeners.values()].some((listener) => listener.every === "second");
  const step = seconds ? 1000 : 60_000;
  return step - (now % step) + LATE_MS;
}

function plan(): void {
  window.clearTimeout(timer);
  timer = undefined;
  if (listeners.size === 0) return;
  const hidden = document.visibilityState !== "visible";
  timer = window.setTimeout(
    () => {
      tell(false);
      plan();
    },
    hidden ? HIDDEN_MS : wait(Date.now()),
  );
}

function tell(all: boolean): void {
  const now = Date.now();
  const minute = Math.floor(now / 60_000);
  const turned = minute !== lastMinute;
  // Should Windows' word of a new time zone have been missed. It tells all.
  if (turned && lookAtZone()) return;
  lastMinute = minute;
  for (const listener of [...listeners.values()]) {
    if (all || turned || listener.every === "second") listener.hear(now);
  }
}

/** The clock or the time zone was set: also a page out of sight tells the core its rings anew. */
function moved(): void {
  tell(true);
  plan();
}

function wake(): void {
  if (document.visibilityState === "visible") tell(true);
  plan();
}

export function listen(every: Every, hear: (now: number) => void): () => void {
  const id = nextId++;
  if (listeners.size === 0) {
    lastMinute = Math.floor(Date.now() / 60_000);
    document.addEventListener("visibilitychange", wake);
    window.addEventListener(CLOCK_MOVED, moved);
  }
  listeners.set(id, { every, hear });
  plan();
  // The last frame may be older than the listener: it catches up at once.
  const first = window.setTimeout(() => {
    hear(Date.now());
  }, 0);
  return () => {
    window.clearTimeout(first);
    listeners.delete(id);
    if (listeners.size === 0) {
      document.removeEventListener("visibilitychange", wake);
      window.removeEventListener(CLOCK_MOVED, moved);
    }
    plan();
  };
}

/**
 * The time now, moving on every whole second or minute, or still for null.
 * `every` may depend on the time itself: a countdown stops the clock when
 * it reaches zero.
 */
export function useTick(every: Every | null | ((now: number) => Every | null), fixed: number | undefined): number {
  const [now, setNow] = useState(() => fixed ?? Date.now());
  // One that stands still writes its times in the new zone too.
  useZone();
  const wanted = typeof every === "function" ? every(now) : every;
  useEffect(() => {
    if (fixed !== undefined || wanted === null) return undefined;
    return listen(wanted, setNow);
  }, [wanted, fixed]);
  return fixed ?? now;
}
