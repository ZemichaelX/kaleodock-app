// Palette (Figma 261:25707) and Contrast checker (261:28119): what each keeps.
import { apart } from "../apart";
import type { Named } from "./colour";
import { contrast, gradeOf, ratioText } from "./colour";
import { isHex } from "./picks";
import type { Store } from "./store";

export interface Palette {
  name: string;
  colours: readonly Named[];
}

export interface Pair {
  text: Named;
  back: Named;
}

/** What fits L. */
export const MOST_COLOURS = 5;
export const MOST_PAIRS = 4;

const INK: Named = { hex: "#1F3A5F", name: "Ink" };
const RUST: Named = { hex: "#C2562A", name: "Rust" };
const SAND: Named = { hex: "#E9B872", name: "Sand" };
const SAGE: Named = { hex: "#8FB3A5", name: "Sage" };
const PAPER: Named = { hex: "#F4EFE6", name: "Paper" };

function readNamed(value: unknown): Named | null {
  if (typeof value !== "object" || value === null) return null;
  const { hex, name } = value as Record<string, unknown>;
  return isHex(hex) && typeof name === "string" ? { hex, name: name.slice(0, 24) } : null;
}

export const paletteStore: Store<Palette> = {
  prefix: "kd.palette",
  fresh: () => ({ name: "My palette", colours: [INK, RUST, SAND, SAGE, PAPER] }),
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { name, colours } = value as Record<string, unknown>;
    const list = (Array.isArray(colours) ? (colours as unknown[]) : []).flatMap((one) => readNamed(one) ?? []);
    return typeof name === "string" && list.length > 0 ? { name: name.slice(0, 40), colours: list.slice(0, MOST_COLOURS) } : null;
  },
};

export const pairStore: Store<readonly Pair[]> = {
  prefix: "kd.pairs",
  fresh: () => [
    { text: INK, back: PAPER },
    { text: RUST, back: PAPER },
    { text: SAND, back: INK },
    { text: SAGE, back: INK },
  ],
  read: (value) => {
    if (!Array.isArray(value)) return null;
    const pairs = (value as unknown[]).flatMap((one) => {
      if (typeof one !== "object" || one === null) return [];
      const { text, back } = one as Record<string, unknown>;
      const [front, behind] = [readNamed(text), readNamed(back)];
      return front && behind ? [{ text: front, back: behind }] : [];
    });
    return pairs.length > 0 ? pairs.slice(0, MOST_PAIRS) : null;
  },
};

export const samePair = (one: Pair, two: Pair): boolean => one.text.hex === two.text.hex && one.back.hex === two.back.hex;

/** `pair` first, and the ones checked before it after. */
export const checked = (was: readonly Pair[], pair: Pair): readonly Pair[] => [pair, ...was.filter((one) => !samePair(one, pair))].slice(0, MOST_PAIRS);

export function swapped(was: readonly Pair[]): readonly Pair[] {
  const [first, ...rest] = was;
  if (!first) return was;
  const pair = { text: first.back, back: first.text };
  return [pair, ...rest.filter((one) => !samePair(one, pair))];
}

export const ratioOf = ({ text, back }: Pair): number => contrast(text.hex, back.hex);

export const pairName = ({ text, back }: Pair): string => `${apart(text.name)} on ${apart(back.name)}`;

/** "Rust on Paper 3.9:1, large text only". */
export function pairLine(pair: Pair): string {
  const ratio = ratioOf(pair);
  return `${pairName(pair)} ${ratioText(ratio)}:1, ${gradeOf(ratio).words}`;
}

/** The two colours of a palette that read best together, and the next best on the same background. */
export function bestPairs(colours: readonly Named[]): Pair[] {
  const on = (back: Named): Pair[] =>
    colours
      .filter(({ hex }) => hex !== back.hex)
      .map((text) => ({ text, back }))
      .sort((one, two) => ratioOf(two) - ratioOf(one));
  // Dark on light where it can be either.
  const best = colours
    .flatMap((back) => on(back).slice(0, 1))
    .sort((one, two) => ratioOf(two) - ratioOf(one) || contrast(two.back.hex, "#000000") - contrast(one.back.hex, "#000000"))[0];
  return best ? on(best.back).slice(0, 2) : [];
}
