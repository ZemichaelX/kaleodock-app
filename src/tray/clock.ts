import type { TrayView } from "../ipc/core";

type ClockView = TrayView["clock"];

/** The clock tile's two lines (Figma "Dock tile/Clock" 425:22900). */
export interface ClockText {
  /** "21:27", "21:27:08" with seconds, "9:27 PM" in a 12-hour format. */
  time: string;
  /** `time` cut around the seconds and the separator before them ("21:27",
   * ":08", ""; "9:27", ":08", " PM"), so a narrow tile can put the seconds
   * on a line of their own. Without seconds, all of it is in `head`. */
  head: string;
  seconds: string;
  tail: string;
  /** "Sat 5 Dec", in the user's regional format. */
  day: string;
  /** The day line on its own: "Sat". */
  weekday: string;
  /** The date line on its own: "5 Dec" ("Dec 5" in en-US). */
  date: string;
  /** The weekday and the day of the month, for a dock on a side: "Sat 5",
   * then ever shorter ones for a language it is too wide in: without what
   * stands with the number ("周四 24"), the weekday in a letter or two
   * ("پ ۲۴"), the number alone. */
  short: readonly string[];
}

/** The locale as Intl takes it, or none when Windows gave a name it can't parse. */
function validLocale(locale: string): string[] {
  try {
    return Intl.getCanonicalLocales(locale);
  } catch {
    return [];
  }
}

/** Windows' regional format for Intl, with en-GB after it for a name Intl can't read. */
export function localesOf(locale: string): string[] {
  return [...validLocale(locale), "en-GB"];
}

/** Formats the clock reads with: made once per format, not per tick. */
export function clockFormatter(view: ClockView): (date: Date) => ClockText {
  const locales = localesOf(view.locale);
  const time = new Intl.DateTimeFormat(locales, {
    hour: view.hour12 ? "numeric" : "2-digit",
    minute: "2-digit",
    second: view.seconds ? "2-digit" : undefined,
    hour12: view.hour12,
  });
  const day = new Intl.DateTimeFormat(locales, { weekday: "short", day: "numeric", month: "short" });
  const weekday = new Intl.DateTimeFormat(locales, { weekday: "short" });
  const dayMonth = new Intl.DateTimeFormat(locales, { day: "numeric", month: "short" });
  const narrow = new Intl.DateTimeFormat(locales, { weekday: "narrow" });
  const dayNumber = new Intl.DateTimeFormat(locales, { day: "numeric" });
  return (date) => {
    const parts = time.formatToParts(date);
    const at = parts.findIndex((part) => part.type === "second");
    const join = (from: number, to?: number) =>
      parts
        .slice(from, to)
        .map((part) => part.value)
        .join("");
    const cut = at > 0 ? at - 1 : parts.length;
    const end = at > 0 ? at + 1 : parts.length;
    const bare = dayNumber.formatToParts(date).find((part) => part.type === "day")?.value ?? "";
    const short = [
      `${weekday.format(date)} ${dayNumber.format(date)}`,
      `${weekday.format(date)} ${bare}`,
      `${narrow.format(date)} ${bare}`,
      bare,
    ];
    return {
      time: join(0),
      head: join(0, cut),
      seconds: join(cut, end),
      tail: join(end),
      day: day.format(date),
      weekday: weekday.format(date),
      date: dayMonth.format(date),
      short,
    };
  };
}

/**
 * How long until the clock next changes: the next whole second with
 * seconds on, else the next whole minute, plus a few milliseconds so the
 * tick lands after the boundary rather than just before it.
 */
export function untilNextTick(now: Date, seconds: boolean): number {
  const late = 15;
  const msIntoSecond = now.getMilliseconds();
  if (seconds) return 1000 - msIntoSecond + late;
  const msIntoMinute = now.getSeconds() * 1000 + msIntoSecond;
  return 60_000 - msIntoMinute + late;
}

/** A time of day without seconds in the user's format ("21:40", "9:40 PM"), for the next event. */
export function shortTimeFormatter(view: ClockView): (date: Date) => string {
  const format = new Intl.DateTimeFormat(localesOf(view.locale), {
    hour: view.hour12 ? "numeric" : "2-digit",
    minute: "2-digit",
    hour12: view.hour12,
  });
  return (date) => format.format(date);
}
