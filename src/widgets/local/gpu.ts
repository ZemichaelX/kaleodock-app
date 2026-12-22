// The graphics card's readings, as the GPU and GPU temperature widgets write them.
import { localesOf } from "../../tray/clock";
import { useReading } from "../useReading";
import type { Gpu, LocalCore } from "./core";
import { shareText } from "./sizes";

const nothing = () => Promise.resolve(null);
const either = (a: boolean, b: boolean) => a || b;

/** Null until it is read; `card` is null in a PC without a graphics card. */
export function useGpu(core: Pick<LocalCore, "readGpu">, apps: boolean, fixed: { card: Gpu | null } | undefined): { card: Gpu | null } | null {
  return useReading(core.readGpu ?? nothing, apps, either, fixed);
}

export const heatText = (heat: number | null): string => (heat === null ? "–" : `${String(heat)}°C`);

/** Cards are sold by whole gigabytes, and report a little less. */
const wholeGiga = (mega: number) => (mega >= 2048 ? Math.round(mega / 1024) * 1024 : mega);

/** "3.1 of 8 GB" */
export const memoryText = (locale: string, card: Gpu): string => shareText(locale, card.usedMb, wholeGiga(card.memoryMb));

/** A card without memory of its own uses the PC's, which isn't video memory. */
export const memoryWord = (card: Gpu): string => (card.shared ? "Memory" : "VRAM");

/** "1.9 GHz", "300 MHz" */
export function clockText(locale: string, mhz: number | null): string {
  if (mhz === null) return "–";
  if (mhz < 1000) return `${String(mhz)} MHz`;
  return `${new Intl.NumberFormat(localesOf(locale), { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(mhz / 1000)} GHz`;
}

/** The fan or, on a card that doesn't tell or has none, the power. */
export function coolingOf(locale: string, card: Gpu): { word: string; figure: string; unit: string; hint?: string } {
  if (card.fan !== null || card.power === null) return { word: "Fan", figure: card.fan === null ? "–" : new Intl.NumberFormat(localesOf(locale)).format(card.fan), unit: card.fan === null ? "" : "rpm" };
  return { word: "Power", figure: `${String(card.power)}%`, unit: "", hint: POWER_HINT };
}

export const POWER_HINT = "Of the most the card may draw";

/** As hot as the card lets itself get: it runs slower to cool down. */
export const isHot = ({ heat, limit }: Gpu): boolean => heat !== null && limit !== null && heat >= limit;
