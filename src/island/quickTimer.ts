// The Island's own quick timer (Figma "Island 2.0" Level=Panel 729:74058:
// the Timer tile, "5, 10 or 25 min"; Level=Compact, State=Timer done
// 742:32866). One at a time, kept in the page's storage as Date.now()
// times, so it keeps going while the page is hidden and across a restart
// of the dock. Every page hears a change as a storage event.

/** The lengths the panel's Timer tile offers, in minutes. */
export const QUICK_MINUTES = [5, 10, 25] as const;
/** "Timer done" stays this long, unless dismissed (docs/island-2.md, section 2). */
export const DONE_MS = 10_000;

export const QUICK_KEY = "kaleo.island.timer";

export interface Quick {
  /** The length it was started with, in minutes. */
  minutes: number;
  /** When it was last started; null while paused. */
  since: number | null;
  /** Time left at `since`, or now while paused (ms). */
  left: number;
}

export function quickStart(minutes: number, now: number): Quick {
  return { minutes, since: now, left: minutes * 60_000 };
}

export function quickRunning(quick: Quick): boolean {
  return quick.since !== null;
}

/** Time left at `now`, never under zero. */
export function quickLeft(quick: Quick, now: number): number {
  return quick.since === null ? quick.left : Math.max(0, quick.left - (now - quick.since));
}

/** When it ends (ms since 1970), or null while paused. */
export function quickEnd(quick: Quick): number | null {
  return quick.since === null ? null : quick.since + quick.left;
}

/** Ended, and still within the time "Timer done" shows. */
export function quickDone(quick: Quick, now: number): boolean {
  const end = quickEnd(quick);
  return end !== null && end <= now && now < end + DONE_MS;
}

/** Ended long enough ago to be forgotten. */
export function quickOver(quick: Quick, now: number): boolean {
  const end = quickEnd(quick);
  return end !== null && now >= end + DONE_MS;
}

export function quickPause(quick: Quick, now: number): Quick {
  return quick.since === null ? quick : { ...quick, since: null, left: quickLeft(quick, now) };
}

export function quickResume(quick: Quick, now: number): Quick {
  return quick.since === null ? { ...quick, since: now } : quick;
}

export function quickAddMinute(quick: Quick): Quick {
  return { ...quick, left: quick.left + 60_000 };
}

function valid(value: unknown): value is Quick {
  if (typeof value !== "object" || value === null) return false;
  const quick = value as Record<string, unknown>;
  return (
    typeof quick.minutes === "number" &&
    quick.minutes > 0 &&
    (quick.since === null || typeof quick.since === "number") &&
    typeof quick.left === "number" &&
    quick.left >= 0
  );
}

/** The quick timer, or null when there is none (or it ended a while ago). */
export function loadQuick(now: number): Quick | null {
  try {
    const parsed: unknown = JSON.parse(window.localStorage.getItem(QUICK_KEY) ?? "null");
    return valid(parsed) && !quickOver(parsed, now) ? parsed : null;
  } catch {
    return null;
  }
}

/** Keeps `quick`, or forgets the timer (null). */
export function saveQuick(quick: Quick | null): void {
  try {
    if (quick === null) window.localStorage.removeItem(QUICK_KEY);
    else window.localStorage.setItem(QUICK_KEY, JSON.stringify(quick));
  } catch {
    // Storage full or off: no quick timer.
  }
}
