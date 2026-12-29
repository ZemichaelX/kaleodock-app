// Prism glows in from the lower right. In a label as low as the tooltip the
// glow has to end below its last line: light letters on it can't be read.
import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

const read = (path: string) => readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const rule = (sheet: string, selector: string) => sheet.split("}").find((one) => one.split("{")[0]?.trim() === selector) ?? "";
const number = (text: string, pattern: RegExp) => Number(pattern.exec(text)?.[1] ?? NaN);

/** How far up from the lower edge half of the glow's strength reaches, and the soft half above it. */
function reach(edge: string): number {
  const [, down, blur] = /inset -?\d+px -(\d+)px (\d+)px var\(--kd-accent-glow\)/.exec(edge) ?? [];
  return Number(down ?? NaN) + Number(blur ?? NaN) / 2;
}

it("Prism's glow ends below the tooltip's last line", () => {
  const sheet = read("src/flyout/Flyout.css");
  const own = rule(sheet, '[data-glass="prism"] .tooltip.kd-glass');
  const edge = own || rule(read("src/styles/glass.css"), '[data-glass="prism"] .kd-glass');
  // The rim, and the room under the text.
  const room = 1 + number(rule(sheet, ".tooltip"), /padding: (\d+)px/);
  expect(room).toBe(8);
  expect(reach(edge)).toBeLessThanOrEqual(room);
});
