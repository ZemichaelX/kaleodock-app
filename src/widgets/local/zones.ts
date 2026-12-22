// Time zones for World clock and the widgets that name a place: everything
// comes from the time zones the page already knows, so nothing goes online.
import { zoneCity } from "../AnalogClock";
import { localesOf } from "../../tray/clock";

const MINUTE = 60_000;

export interface ZoneTime {
  /** Minutes since midnight there. */
  minutes: number;
  /** Minutes ahead of the PC's own clock. */
  ahead: number;
}

const parts = new Map<string, Intl.DateTimeFormat>();

function partsOf(zone: string): Intl.DateTimeFormat {
  let format = parts.get(zone);
  if (!format) {
    format = new Intl.DateTimeFormat("en-GB", {
      timeZone: zone,
      hourCycle: "h23",
      year: "numeric",
      month: "numeric",
      day: "numeric",
      hour: "numeric",
      minute: "numeric",
      second: "numeric",
    });
    parts.set(zone, format);
  }
  return format;
}

/** How far `zone` is ahead of UTC at `now`, in minutes. */
export function offset(zone: string, now: number): number {
  const read = Object.fromEntries(partsOf(zone).formatToParts(now).map((part) => [part.type, Number(part.value)]));
  const there = Date.UTC(read.year ?? 0, (read.month ?? 1) - 1, read.day, read.hour, read.minute, read.second);
  return Math.round((there - Math.floor(now / 1000) * 1000) / MINUTE);
}

export function zoneTime(zone: string, home: string, now: number): ZoneTime {
  const there = offset(zone, now);
  const minutes = Math.floor(now / MINUTE) + there;
  return { minutes: ((minutes % 1440) + 1440) % 1440, ahead: there - offset(home, now) };
}

/** "+5h", "-3h", "+5h 30m", "Same time". */
export function aheadText(minutes: number): string {
  if (minutes === 0) return "Same time";
  const size = Math.abs(minutes);
  const rest = size % 60;
  const hours = Math.floor(size / 60);
  const text = [hours > 0 ? `${String(hours)}h` : "", rest > 0 ? `${String(rest)}m` : ""].filter((part) => part !== "").join(" ");
  return `${minutes > 0 ? "+" : "-"}${text}`;
}

export function homeZone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone;
}

/** Whether the page knows `zone`. */
export function known(zone: string): boolean {
  try {
    partsOf(zone);
    return true;
  } catch {
    return false;
  }
}

/** Names people look for that the zone list writes another way. */
const NAMES: Readonly<Record<string, string>> = {
  "Asia/Calcutta": "Kolkata",
  "Asia/Katmandu": "Kathmandu",
  "Asia/Rangoon": "Yangon",
  "Asia/Saigon": "Ho Chi Minh City",
  "Europe/Kiev": "Kyiv",
  "America/Buenos_Aires": "Buenos Aires",
  "Atlantic/Faeroe": "Faroe",
  "America/Godthab": "Nuuk",
};

/** Big cities that share another city's zone, so a search for them finds it. */
const ALSO: readonly (readonly [name: string, zone: string])[] = [
  ["San Francisco", "America/Los_Angeles"],
  ["Seattle", "America/Los_Angeles"],
  ["Las Vegas", "America/Los_Angeles"],
  ["San Diego", "America/Los_Angeles"],
  ["Washington", "America/New_York"],
  ["Boston", "America/New_York"],
  ["Miami", "America/New_York"],
  ["Atlanta", "America/New_York"],
  ["Philadelphia", "America/New_York"],
  ["Austin", "America/Chicago"],
  ["Dallas", "America/Chicago"],
  ["Houston", "America/Chicago"],
  ["Montreal", "America/Toronto"],
  ["Ottawa", "America/Toronto"],
  ["Rio de Janeiro", "America/Sao_Paulo"],
  ["Barcelona", "Europe/Madrid"],
  ["Milan", "Europe/Rome"],
  ["Munich", "Europe/Berlin"],
  ["Hamburg", "Europe/Berlin"],
  ["Frankfurt", "Europe/Berlin"],
  ["Geneva", "Europe/Zurich"],
  ["Edinburgh", "Europe/London"],
  ["Manchester", "Europe/London"],
  ["Saint Petersburg", "Europe/Moscow"],
  ["Ankara", "Europe/Istanbul"],
  ["Abu Dhabi", "Asia/Dubai"],
  ["Mumbai", "Asia/Kolkata"],
  ["Delhi", "Asia/Kolkata"],
  ["Bengaluru", "Asia/Kolkata"],
  ["Beijing", "Asia/Shanghai"],
  ["Shenzhen", "Asia/Shanghai"],
  ["Osaka", "Asia/Tokyo"],
  ["Hanoi", "Asia/Bangkok"],
  ["Canberra", "Australia/Sydney"],
  ["Wellington", "Pacific/Auckland"],
  ["Cape Town", "Africa/Johannesburg"],
  ["Abuja", "Africa/Lagos"],
  ["Mombasa", "Africa/Nairobi"],
];

export interface ZonePlace {
  name: string;
  zone: string;
}

let places: readonly ZonePlace[] | undefined;

/** Every city there is a time zone for, by name. */
export function allPlaces(): readonly ZonePlace[] {
  if (places) return places;
  const made: ZonePlace[] = ALSO.filter(([, zone]) => known(zone)).map(([name, zone]) => ({ name, zone }));
  for (const zone of Intl.supportedValuesOf("timeZone")) {
    const city = NAMES[zone] ?? zoneCity(zone);
    if (city !== null && !zone.startsWith("Etc/")) made.push({ name: city, zone });
  }
  places = made.sort((a, b) => a.name.localeCompare(b.name, "en"));
  return places;
}

const fold = (text: string) => text.normalize("NFKD").replace(/\p{Mn}/gu, "").toLowerCase();

/** Up to `most` cities whose name, or a word in it, starts with `query`. */
export function searchPlaces(query: string, most: number): ZonePlace[] {
  const asked = fold(query.trim());
  if (asked === "") return [];
  const first: ZonePlace[] = [];
  const later: ZonePlace[] = [];
  for (const place of allPlaces()) {
    const name = fold(place.name);
    if (name.startsWith(asked)) first.push(place);
    else if (name.includes(` ${asked}`)) later.push(place);
  }
  return [...first, ...later].slice(0, most);
}

/** The place the PC's own clock is set for, or null in a zone with no city. */
export function homePlace(): ZonePlace | null {
  const zone = homeZone();
  const name = NAMES[zone] ?? zoneCity(zone);
  return name === null ? null : { name, zone };
}

/** The weekday there: "Sun". */
export function weekdayFormatter(locale: string, zone: string): (now: number) => string {
  const format = new Intl.DateTimeFormat(localesOf(locale), { weekday: "short", timeZone: zone });
  return (now) => format.format(now);
}

/** The time there, in the user's format. */
export function timeFormatter(locale: string, hour12: boolean, zone: string): (now: number) => string {
  const format = new Intl.DateTimeFormat(localesOf(locale), {
    hour: hour12 ? "numeric" : "2-digit",
    minute: "2-digit",
    hour12,
    timeZone: zone,
  });
  return (now) => format.format(now);
}
