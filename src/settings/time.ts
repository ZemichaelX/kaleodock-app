// A time of day in Settings, in minutes after midnight: as the PC's own
// clock writes it, and as the user types it.
const DAY = 1440;
const NOON = 720;

/** "22:00" on a 24 hour clock, "10:00 PM" on a 12 hour one (KD-111). */
export function clockWords(minutes: number, hour12: boolean): string {
  const whole = ((Math.round(minutes) % DAY) + DAY) % DAY;
  const hours = Math.floor(whole / 60);
  const rest = String(whole % 60).padStart(2, "0");
  if (!hour12) return `${String(hours).padStart(2, "0")}:${rest}`;
  return `${String(((hours + 11) % 12) + 1)}:${rest} ${whole < NOON ? "AM" : "PM"}`;
}

/**
 * The time in what was typed: "22:30", "7", "730", "7.30", "10 pm". On a
 * 12 hour clock one without AM or PM stays in the half of the day it was in.
 * Null for anything else.
 */
export function readTime(typed: string, was: number, hour12: boolean): number | null {
  // A morning or evening in other letters says no more than the time it was.
  const parts = /^[\s.]*(\d{1,2})(?:\s*[:.h]?\s*(\d{2}))?\s*(?:([ap])\.?\s*(?:m\.?)?)?[\s.]*$/i.exec(typed.replace(/[^ -~\s]/g, ""));
  if (!parts) return null;
  const hours = Number(parts[1]);
  const rest = Number(parts[2] ?? 0);
  const half = parts[3]?.toLowerCase();
  if (hours > 23 || rest > 59) return null;
  if (half && (hours < 1 || hours > 12)) return null;
  if (!half && !(hour12 && hours >= 1 && hours <= 12)) return hours * 60 + rest;
  const late = half ? half === "p" : was >= NOON;
  return (hours % 12) * 60 + rest + (late ? NOON : 0);
}
