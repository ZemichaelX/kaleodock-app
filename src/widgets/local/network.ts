// Speeds, signal and the last minute, as the Network speed and Wi-Fi
// widgets write and draw them.
import type { IconName } from "../../design/icons";
import { wifiBars } from "../../design/iconState";
import { localesOf } from "../../tray/clock";
import { useReading } from "../useReading";
import type { Link, LocalCore, Radios, Speed } from "./core";
import { useAsked } from "./useAsked";
import { MINUTE } from "./when";

const nothing = () => Promise.resolve(null);
const earliest = (a: number | null, b: number | null) => (a === null ? b : b === null ? a : Math.min(a, b));
const same = () => null;

/** The connections in use. `since` asks for the bytes used from then on too. */
export function useLinks(core: Pick<LocalCore, "readNetwork">, since: number | null, fixed: readonly Link[] | undefined): readonly Link[] | null {
  return useReading(core.readNetwork ?? nothing, since, earliest, fixed);
}

/** "2 ms" to the router, or a dash; nothing is asked unless `wanted`. */
export function useRouter(core: Pick<LocalCore, "readRouter">, wanted: boolean, fixed: { ms: number | null } | undefined): string {
  const answer = useReading(wanted ? (core.readRouter ?? nothing) : nothing, null, same, fixed);
  const ms = answer?.ms ?? null;
  if (ms === null) return "–";
  return ms < 1 ? "<1 ms" : `${String(ms)} ms`;
}

/** The PC's radios, and a switch that shows at once. */
export function useRadios(core: Pick<LocalCore, "readRadios" | "setRadio">, fixed: Radios | undefined): [Radios | null, (radio: "wifi" | "bluetooth", on: boolean) => void] {
  const [radios, ask] = useAsked(useReading(core.readRadios ?? nothing, null, same, fixed));
  return [
    radios,
    (radio, on) => {
      if (!radios) return;
      core.setRadio?.(radio, on);
      ask({ ...radios, [radio]: on ? "on" : "off" });
    },
  ];
}

export function speedNow({ trace }: Link): Speed {
  return trace.at(-1) ?? { at: 0, down: 0, up: 0 };
}

function written(locale: string, value: number, digits: number): string {
  return new Intl.NumberFormat(localesOf(locale), { minimumFractionDigits: digits, maximumFractionDigits: digits }).format(value);
}

/** 84,200,000 is {"84.2", "Mb/s"}; `whole` leaves out the tenths. */
export function speedParts(locale: string, bits: number, whole = false): { figure: string; unit: string } {
  const mega = bits / 1_000_000;
  if (mega >= 999.5) return { figure: written(locale, mega / 1000, 1), unit: "Gb/s" };
  if (mega < 0.05) return { figure: "0", unit: "Mb/s" };
  // Below 10 the tenths are most of what changes.
  return { figure: written(locale, mega, mega >= 99.95 || (whole && mega >= 9.95) ? 0 : 1), unit: "Mb/s" };
}

export function speedText(locale: string, bits: number): string {
  const { figure, unit } = speedParts(locale, bits);
  return `${figure} ${unit}`;
}

/** What an adapter agreed on: "1 Gb/s", "2.5 Gb/s", "100 Mb/s". */
export function agreedText(locale: string, bits: number): string {
  const text = (value: number) => new Intl.NumberFormat(localesOf(locale), { maximumFractionDigits: 1 }).format(value);
  if (bits <= 0) return "–";
  return bits >= 1_000_000_000 ? `${text(bits / 1_000_000_000)} Gb/s` : `${text(bits / 1_000_000)} Mb/s`;
}

/** Bytes as Windows writes them: "3.4 GB", "820 MB". */
export function usedText(locale: string, bytes: number | null): string {
  if (bytes === null) return "–";
  const mega = bytes / 1024 ** 2;
  if (mega < 999.5) return `${written(locale, mega, 0)} MB`;
  const giga = mega / 1024;
  return `${written(locale, giga, giga >= 99.95 ? 0 : 1)} GB`;
}

/** Windows gives an app bars, not the percentage: 0 to 5 in a word. */
export function signalWord(bars: number | null): string {
  if (bars === null) return "–";
  if (bars >= 4) return "Strong";
  if (bars === 3) return "Good";
  return bars === 2 ? "Fair" : "Weak";
}

/** The icon for 0 to 5 bars; the tray draws the same four (crates/core tray.rs `Signal`). */
export function signalIcon(bars: number | null): IconName {
  return wifiBars(bars === null ? 3 : bars >= 4 ? 4 : bars);
}

/** The icon for a signal of 0 to 100. */
export const percentIcon = (signal: number): IconName => wifiBars(signal >= 75 ? 4 : signal >= 50 ? 3 : signal >= 25 ? 2 : 1);

/** Quieter than this fills only part of the chart: a line that jumps for a kilobit says nothing. */
const LEAST = 1_000_000;
/** Readings further apart than this have a gap between them, not a line. */
const NEAR = 10_000;

/**
 * The last minute as paths in a box 100 wide and `height` tall, now on the
 * right. Before a minute has passed they start part way across.
 */
export function traced(trace: readonly Speed[], height: number, both: boolean): { down: string; area: string; up: string } {
  const now = trace.at(-1);
  if (!now) return { down: "", area: "", up: "" };
  const shown = trace.filter(({ at }) => now.at - at <= MINUTE);
  // The reading just before the minute carries the line to the edge, or it
  // would begin a little further in with every one.
  const first = shown[0] ?? now;
  const before = trace[trace.length - shown.length - 1];
  if (before && first.at > now.at - MINUTE && first.at - before.at <= NEAR) {
    const start = now.at - MINUTE;
    const along = (start - before.at) / (first.at - before.at);
    const between = (was: number, is: number) => was + (is - was) * along;
    shown.unshift({ at: start, down: between(before.down, first.down), up: between(before.up, first.up) });
  }
  const most = Math.max(LEAST, ...shown.map(({ down, up }) => (both ? Math.max(down, up) : down)));
  const x = ({ at }: Speed) => (100 - ((now.at - at) / MINUTE) * 100).toFixed(2);
  // 2 px at the top keep the highest point's line inside the box.
  const y = (bits: number) => (height - (bits / most) * (height - 2)).toFixed(2);
  const line = (bits: (speed: Speed) => number) => `M${shown.map((speed) => `${x(speed)},${y(bits(speed))}`).join("L")}`;
  const down = line((speed) => speed.down);
  const start = shown[0] ? x(shown[0]) : "100";
  return { down, area: `${down}L100,${String(height)}L${start},${String(height)}Z`, up: both ? line((speed) => speed.up) : "" };
}

/** What a widget and its tile say of Wi-Fi in one line. */
export function wifiWords(radios: Radios | null, link: Link | undefined): string {
  const state = radios?.wifi ?? null;
  if (state === null) return "No Wi-Fi";
  if (state !== "on") return "Off";
  return link ? link.name || "Connected" : "Not connected";
}
