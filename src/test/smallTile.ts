// Whether a text fits a tile on a dock on the left or right edge, for jsdom,
// which lays nothing out: 42 px wide, two lines at most, in Text/Label (12 px,
// weight 500; DockWidgets.css, side.ts).
import { vi } from "vitest";

/** Funnel Sans at that weight: how wide each character runs, in thousandths of the text's size. */
const WIDTHS: Record<string, number> = {
  " ": 243, "!": 266, '"': 408, "#": 550, $: 550, "%": 840, "&": 649, "'": 204, "(": 298, ")": 298, "*": 516, "+": 550, ",": 233, "-": 316, ".": 233, "/": 381,
  "0": 550, "1": 550, "2": 550, "3": 550, "4": 550, "5": 550, "6": 550, "7": 550, "8": 550, "9": 550, ":": 283, ";": 283, "<": 550, "=": 550, ">": 550, "?": 466, "@": 900,
  A: 648, B: 649, C: 663, D: 687, E: 574, F: 541, G: 708, H: 716, I: 286, J: 386, K: 640, L: 545, M: 870, N: 738, O: 725, P: 616, Q: 726, R: 670, S: 608, T: 575, U: 691, V: 656, W: 916, X: 623, Y: 594, Z: 567,
  a: 524, b: 579, c: 521, d: 579, e: 542, f: 333, g: 583, h: 583, i: 253, j: 250, k: 540, l: 253, m: 883, n: 583, o: 567, p: 579, q: 579, r: 391, s: 483, t: 349, u: 583, v: 514, w: 789, x: 515, y: 514, z: 467,
  "\u00b0": 400, "\u20ac": 550, "\u00a3": 550, "\u2013": 500, "\u2011": 390, "\u2019": 233, "\u2212": 550, "\u200b": 0,
};
/** One of another script or font: the widest of the digits and most letters. */
const OTHER = 700;
const SIZE = 12;
const ROOM = 42;

const widthOf = (text: string) => (Array.from(text).reduce((sum, one) => sum + (WIDTHS[one] ?? OTHER), 0) * SIZE) / 1000;

/** The lines the browser makes of it (`breakable`): it breaks at spaces, and where a zero-width one stands. */
function linesOf(text: string): string[] {
  const lines: string[] = [];
  for (const word of text.replaceAll("-", "\u2011").split(/(?<=[ \u00a0\u202f\u200b])/)) {
    const line = lines.at(-1);
    if (line !== undefined && widthOf((line + word).trimEnd()) <= ROOM) lines[lines.length - 1] = line + word;
    else lines.push(word);
  }
  return lines;
}

const runs = (text: string) => Math.max(...linesOf(text).map((line) => widthOf(line.trimEnd())));

export const fitsSmallTile = (text: string): boolean => runs(text) <= ROOM && linesOf(text).length <= 2;

/** Lays a small tile's text out by that, until the mocks are restored. */
export function layOutSmallTiles(): void {
  vi.spyOn(Range.prototype, "getBoundingClientRect").mockImplementation(function (this: Range) {
    return new DOMRect(0, 0, runs(this.toString()), 0);
  });
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(() => new DOMRect(0, 0, ROOM, 0));
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(function (this: HTMLElement) {
    return linesOf(this.textContent).length * 16;
  });
}

/** One of a value's forms has to fit, or a small tile shows its glyph alone. */
export function oneFits(forms: readonly string[]): void {
  if (!forms.some(fitsSmallTile)) throw new Error(`no form of "${forms.join('", "')}" fits a small tile: give it a shorter one (src/dock/Small.tsx)`);
}
