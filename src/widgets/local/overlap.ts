// Working hours across time zones (Figma 303:33614): 09:00 to 18:00 on
// weekdays, there.
import { HOUR, MINUTE } from "./when";
import { offset } from "./zones";

const STARTS = 9;
const ENDS = 18;

/** The hour of the day in `zone` at `ms`, and its weekday from 0, Monday. */
export function hourThere(zone: string, ms: number): { hour: number; weekday: number } {
  const there = new Date(ms + offset(zone, ms) * MINUTE);
  return { hour: there.getUTCHours(), weekday: (there.getUTCDay() + 6) % 7 };
}

/** Whether it is between 09:00 and 18:00 there, whatever the day. */
export function daytime(zone: string, ms: number): boolean {
  const { hour } = hourThere(zone, ms);
  return hour >= STARTS && hour < ENDS;
}

const atWork = (zone: string, ms: number) => daytime(zone, ms) && hourThere(zone, ms).weekday < 5;

export interface Best {
  at: number;
  /** The zones at work then. */
  zones: string[];
}

/**
 * The soonest hour in the next week when the most of `zones` are at work,
 * `home` among them. The hour under way counts from now on: "Now" is the
 * time it is, not the full hour before it (KD-247).
 */
export function bestHour(home: string, zones: readonly string[], now: number): Best | null {
  // Hours as the home clock counts them: some zones are 30 minutes off.
  const shift = ((offset(home, now) % 60) + 60) % 60;
  const start = Math.floor((now + shift * MINUTE) / HOUR) * HOUR - shift * MINUTE;
  let best: Best | null = null;
  for (let step = 0; step < 7 * 24; step += 1) {
    const at = step === 0 ? now : start + step * HOUR;
    if (!atWork(home, at)) continue;
    const working = zones.filter((zone) => atWork(zone, at));
    if (!best || working.length > best.zones.length) best = { at, zones: working };
  }
  return best;
}
