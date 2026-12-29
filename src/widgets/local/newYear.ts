import type { Countdown, Countdowns } from "./countdowns";
import { DAY } from "./when";

const NAME = "New year";
const firstOf = (year: number) => new Date(year, 0, 1).getTime();

/** What Time until counts to before the user sets a date: the New Year after `now`, over the year before it. */
export function newYear(now: number): Countdown {
  const year = new Date(now).getFullYear();
  return { id: 1, name: NAME, at: firstOf(year + 1), since: firstOf(year) };
}

/**
 * Whether `one` is that date and not the user's own, whose wait begins when
 * they set it: this one is a whole year long. By days as well, for one saved
 * in another time zone.
 */
function isNewYear({ name, at, since }: Countdown): boolean {
  if (name !== NAME) return false;
  const days = (at - since) / DAY;
  const year = new Date(since).getFullYear();
  return days === 365 || days === 366 || (since === firstOf(year) && at === firstOf(year + 1));
}

/** `list` as it is at `now`: the date it came with goes on to the next New Year once one is here. */
export function asOf(list: Countdowns, now: number): Countdowns {
  return list.map((one) => (isNewYear(one) ? { ...newYear(now), id: one.id } : one));
}
