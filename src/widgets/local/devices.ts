// The paired Bluetooth devices, as the Bluetooth, Headphone battery and
// Controller battery widgets name them.
import type { CalendarView } from "../../ipc/bindings";
import { useReading } from "../useReading";
import type { Device, DeviceKind, Devices, LocalCore } from "./core";
import type { GlyphName } from "./Glyph";
import { DAY, dayMonth, midnight, weekday } from "./when";

const nothing = () => Promise.resolve(null);
const same = () => null;

export function useDevices(core: Pick<LocalCore, "readDevices">, fixed: Devices | undefined): Devices | null {
  return useReading(core.readDevices ?? nothing, null, same, fixed);
}

/** At this much and under it is time to charge. */
export const LOW = 20;

const ICONS: Record<DeviceKind, GlyphName> = {
  headphones: "headphones",
  speaker: "volume-high",
  keyboard: "keyboard",
  mouse: "devices",
  controller: "gamepad",
  phone: "devices",
  computer: "laptop",
  other: "bluetooth",
};

export const deviceIcon = ({ kind }: Device): GlyphName => ICONS[kind];

/** Windows can only be asked to connect devices that play sound; the rest connect by themselves. */
export const linkable = ({ kind }: Device) => kind === "headphones" || kind === "speaker";

/** "Connected, 66%", "Connected", "Paired". */
export function deviceState({ connected, battery }: Device): string {
  if (!connected) return "Paired";
  return battery === null ? "Connected" : `Connected, ${String(battery)}%`;
}

const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** What is connected, in few words: "Headphones and keyboard", or a single one's own name. */
export function connectedWords(devices: readonly Device[]): string {
  const [first, ...rest] = devices;
  if (!first) return "Nothing connected";
  if (rest.length === 0) return first.name;
  const kinds = new Map<string, number>();
  for (const { kind } of devices) {
    const word = kind === "other" ? "device" : kind;
    kinds.set(word, (kinds.get(word) ?? 0) + 1);
  }
  const words = [...kinds].map(([word, count]) => (count === 1 ? word : `${String(count)} ${word === "mouse" ? "mice" : word.replace(/s?$/, "s")}`));
  const [one = "", two] = words;
  const [ofIt = 0] = kinds.values();
  if (words.length > 2) return capital(`${one} and ${String(devices.length - ofIt)} more`);
  return capital(two === undefined ? one : `${one} and ${two}`);
}

/** The connected device with the least battery. */
export function lowest(devices: readonly Device[]): (Device & { battery: number }) | null {
  let found: (Device & { battery: number }) | null = null;
  for (const device of devices) {
    const { battery } = device;
    if (device.connected && battery !== null && (!found || battery < found.battery)) found = { ...device, battery };
  }
  return found;
}

/** "today", "yesterday", "on Thursday", "on 3 Dec". */
export function lastWords(calendar: Pick<CalendarView, "locale">, last: number, now: number): string {
  const days = Math.round((midnight(now) - midnight(last)) / DAY);
  if (days <= 0) return "today";
  if (days === 1) return "yesterday";
  return `on ${days < 7 ? weekday(calendar.locale, last) : dayMonth(calendar.locale, last)}`;
}

/** "4h", or "40 min": an estimate, so no more than that. */
export function leftWords(minutes: number): string {
  if (minutes >= 60) return `${String(Math.round(minutes / 60))}h`;
  return `${String(Math.max(5, Math.round(minutes / 10) * 10))} min`;
}

/** A controller, whichever way it is connected. */
export interface Pad {
  key: string;
  name: string;
  /** "Bluetooth", "Wireless", "On a cable". */
  by: string;
  /** 0 to 1, or null when it doesn't say. */
  share: number | null;
  /** "72%", or a word where Windows only knows that. */
  figure: string;
  low: boolean;
  minutes: number | null;
}

const LEVELS = [
  { share: 0.05, figure: "Empty" },
  { share: 0.3, figure: "Low" },
  { share: 0.6, figure: "Half" },
  { share: 1, figure: "Full" },
];

/** The controllers in use. An Xbox one on Bluetooth is in both lists, and counts once. */
export function padsOf({ devices, pads }: Devices): Pad[] {
  const paired = devices.filter((device) => device.kind === "controller" && device.connected);
  const twice = paired.filter(({ name }) => /xbox/i.test(name)).length;
  return [
    ...paired.map(({ id, name, battery, minutes }) => ({
      key: `b${String(id)}`,
      name,
      by: "Bluetooth",
      share: battery === null ? null : battery / 100,
      figure: battery === null ? "–" : `${String(battery)}%`,
      low: battery !== null && battery <= LOW,
      minutes,
    })),
    ...pads.slice(twice).map((level, at) => {
      const known = level === null ? undefined : LEVELS[level];
      return {
        key: `x${String(at)}`,
        name: pads.length - twice > 1 ? `Xbox controller ${String(at + 1)}` : "Xbox controller",
        by: level === null ? "On a cable" : "Wireless",
        share: known?.share ?? null,
        figure: known?.figure ?? "–",
        low: level !== null && level <= 1,
        minutes: null,
      };
    }),
  ];
}

/** The headphones in use, or the last ones, then the others. */
export const headphonesOf = (devices: Devices | null): readonly Device[] | undefined => devices?.devices.filter(({ kind }) => kind === "headphones");
