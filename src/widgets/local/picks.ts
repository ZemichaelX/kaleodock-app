// The colours picked from the screen, one list for every widget: Colour
// picker and Colour codes show the same one (Figma 103:3517, 272:27729).
import type { Hex } from "./colour";
import { readColour } from "./colour";
import type { Store } from "./store";

export interface Picks {
  /** The one shown first, then the ones before it. */
  picks: readonly { hex: Hex; at: number }[];
  /** The page the contrast is measured on. */
  page: Hex;
}

/** The one shown and eight more, as Figma's L has. */
const MOST = 9;
export const PAPER = "#F4EFE6";

export const isHex = (value: unknown): value is Hex => typeof value === "string" && /^#[0-9A-F]{6}$/.test(value);

export const pickStore: Store<Picks> = {
  prefix: "kd.picks",
  fresh: () => ({ picks: [], page: PAPER }),
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { picks, page } = value as Record<string, unknown>;
    const list = (Array.isArray(picks) ? picks : []) as Partial<Picks["picks"][number]>[];
    return {
      picks: list.flatMap((one) => (isHex(one.hex) && typeof one.at === "number" ? [{ hex: one.hex, at: one.at }] : [])).slice(0, MOST),
      page: isHex(page) ? page : PAPER,
    };
  },
};

/** `hex` shown first, once. */
export const picked = (was: Picks, hex: Hex, at: number): Picks => ({
  ...was,
  picks: [{ hex, at }, ...was.picks.filter((one) => one.hex !== hex)].slice(0, MOST),
});

/** An earlier one shown again, with the time it was picked. */
export const shown = (was: Picks, hex: Hex): Picks => picked(was, hex, was.picks.find((one) => one.hex === hex)?.at ?? Date.now());

interface Dropper {
  open: () => Promise<{ sRGBHex: string }>;
}

/** The page's own eyedropper: it picks from anywhere on the screen. */
const dropper = (): (new () => Dropper) | undefined => (window as { EyeDropper?: new () => Dropper }).EyeDropper;

export const canPick = (): boolean => dropper() !== undefined;

/** The colour under the next click, or null if Escape was pressed. */
export async function pickColour(): Promise<Hex | null> {
  const Made = dropper();
  if (!Made) return null;
  try {
    return readColour((await new Made().open()).sRGBHex)?.hex ?? null;
  } catch {
    return null;
  }
}
