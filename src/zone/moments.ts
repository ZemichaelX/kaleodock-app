// When the clock on the wall shows a time: the moments, in Date.now()
// milliseconds, worked out as they are needed, since the PC's zone may be
// another one tomorrow. The core does the same (crates/core/src/wall.rs).
const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;

/** A local day and a time on it, as if the clock were UTC's: how the core is told of one. */
export function wallOf(
  year: number,
  month: number,
  date: number,
  minutes: number,
): number {
  return Date.UTC(year, month, date, 0, minutes);
}

/** What the clock on the wall shows at `at`, the same way. */
export function wallAt(at: number): number {
  return at - new Date(at).getTimezoneOffset() * MINUTE;
}

/**
 * The moments at which the clock shows `wall`: one, or two on the day the
 * clocks go back. On the day they go forward past it, the moment they do:
 * 02:30 is 03:00 then.
 */
export function momentsOf(
  wall: number,
  shown: (at: number) => number = wallAt,
): number[] {
  // A day either side of it, whatever the zone does then has not begun or is over.
  const [before, after] = [wall - DAY, wall + DAY].map(
    (at) => shown(at) - at,
  ) as [number, number];
  const found = [...new Set([wall - before, wall - after])]
    .filter((at) => shown(at) === wall)
    .sort((a, b) => a - b);
  if (found.length > 0) return found;
  // Passed over: the first minute that shows later.
  let [early, late] = [
    wall - Math.max(before, after),
    wall - Math.min(before, after),
  ];
  while (late - early > MINUTE) {
    const middle = early + Math.floor((late - early) / MINUTE / 2) * MINUTE;
    if (shown(middle) > wall) late = middle;
    else early = middle;
  }
  return [late];
}
