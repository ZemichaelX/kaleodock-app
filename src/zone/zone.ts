// The PC's time zone, heard in one place. A page's own `Date` moves to a new
// zone by itself; what was made in the old one doesn't: an
// `Intl.DateTimeFormat`, a timer to midnight, what is on screen. So each time
// Windows says that its clock or its zone was set, one number goes up, and
// everything kept goes by that number: the formatters (dates.ts), the hooks
// that know the time (useNow, useToday, useMinute, useTick) and the page,
// which is drawn again.
import { useSyncExternalStore } from "react";

/** Told in this window when the PC's clock or its time zone was set, or the PC slept. */
export const CLOCK_MOVED = "kaleo-clock";

/** Where Windows' word comes from: the core, or a fake in tests. */
export interface ZoneSource {
  onTimeSet: (listener: () => void) => Promise<() => void>;
  /**
   * Whether this page's clock is in the zone the PC is in, by what it has:
   * minutes since 1970, each with the minutes ahead of UTC then. With
   * `putRight` the core puts a page there that isn't.
   */
  isRight: (seen: [number, number][], putRight: boolean) => Promise<boolean>;
}

/** The zone and what it does with the clocks this year: its name alone stays when Windows stops changing them. */
function read(): string {
  const now = new Date();
  const lead = (month: number) =>
    String(new Date(now.getFullYear(), month, 1).getTimezoneOffset());
  return [
    Intl.DateTimeFormat().resolvedOptions().timeZone,
    lead(0),
    lead(6),
  ].join(" ");
}

let zone = read();
let number = 0;

/** Goes up with every change of the clock or the zone. */
export const zoneNumber = (): number => number;

/** The clock or the zone was set: whatever was kept is made again. */
export function timeWasSet(): void {
  zone = read();
  number += 1;
  window.dispatchEvent(new Event(CLOCK_MOVED));
}

/** Whether the zone is another one than at the last look; then everyone is told. */
export function lookAtZone(): boolean {
  if (read() === zone) return false;
  timeWasSet();
  return true;
}

function listen(hear: () => void): () => void {
  window.addEventListener(CLOCK_MOVED, hear);
  return () => {
    window.removeEventListener(CLOCK_MOVED, hear);
  };
}

/** `zoneNumber`, drawing the component again when it goes up. */
export function useZone(): number {
  return useSyncExternalStore(listen, zoneNumber);
}

/** What this page's clock does all year, for the core to hold beside Windows' own. */
function seen(): [number, number][] {
  const year = new Date().getFullYear();
  return Array.from({ length: 12 }, (_, month) => {
    const at = new Date(Date.UTC(year, month, 1));
    return [at.getTime() / 60_000, Math.round(-at.getTimezoneOffset())];
  });
}

/**
 * The browser hears of a new zone by itself, but not always before the core
 * does. All are set at once, so that a page out of sight, whose timers may
 * wait a minute for one another, looks in time too.
 */
const LOOK_AGAIN = [50, 200, 500, 600, 1000, 2000, 5000];

/**
 * From here on the browser doesn't come to it any more. It notes the zone at
 * its start, a while after the first page is there, and takes a change just
 * before that for the zone it has had all along. It tells no page then, new
 * ones included, until the zone changes once more.
 */
const PUT_RIGHT_AFTER = 500;

/** Follows the clock and the zone for as long as the page is there; `draw` draws the page again. */
export async function followZone(
  source: ZoneSource,
  draw: () => void,
): Promise<void> {
  listen(draw);
  // The page wakes: it may have missed the word.
  document.addEventListener("visibilitychange", lookAtZone);
  let last = 0;
  /** Looks until this page's clock is right; `atOnce` puts it right without waiting for the browser. */
  const look = (atOnce: boolean) => {
    const mine = (last += 1);
    let right = false;
    let put = false;
    const now = (waited: number) => {
      lookAtZone();
      if (right || mine !== last) return;
      // Once: what that didn't change, doing it again won't.
      const putRight = !put && (atOnce || waited >= PUT_RIGHT_AFTER);
      put ||= putRight;
      source.isRight(seen(), putRight).then(
        (is) => {
          right ||= is;
        },
        () => undefined,
      );
    };
    now(0);
    for (const wait of LOOK_AGAIN) window.setTimeout(now, wait, wait);
  };
  await source.onTimeSet(() => {
    timeWasSet();
    look(false);
  });
  // Set before this page listened, or missed by the browser before that.
  look(true);
}
