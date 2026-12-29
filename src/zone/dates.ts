import { zoneNumber } from "./zone";

/** What a page writes dates with: an `Intl.DateTimeFormat` that is never of an old time zone. */
export interface Dates {
  format: (date?: Date | number) => string;
  formatToParts: (date?: Date | number) => Intl.DateTimeFormatPart[];
}

/**
 * An `Intl.DateTimeFormat` to keep. A formatter stays in the time zone it was
 * made in, so this one is made anew once the PC is in another. The app makes
 * all of its formatters here (zone.test.tsx looks).
 */
export function dates(
  locales: string | string[] | undefined,
  options: Intl.DateTimeFormatOptions,
): Dates {
  let made = new Intl.DateTimeFormat(locales, options);
  let of = zoneNumber();
  const now = () => {
    if (of !== zoneNumber()) {
      of = zoneNumber();
      made = new Intl.DateTimeFormat(locales, options);
    }
    return made;
  };
  return {
    format: (date) => now().format(date),
    formatToParts: (date) => now().formatToParts(date),
  };
}

/** The PC's time zone: "Europe/Berlin". */
export function homeZone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone;
}
