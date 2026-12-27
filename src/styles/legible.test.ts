// The help right behind a text (KD-443): what has a colour of its own under
// its text gets none, and a new rule for one can't be forgotten.
import { globSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const legible = readFileSync("src/styles/legible.css", "utf8");
/** Every selector in the list of what needs no help. */
const listed = (/ {2}:is\(\n([\s\S]*?)\n {2}\) \{/.exec(legible)?.[1] ?? "").split(",").map((one) => one.trim());

/** What the dock, the widgets and the Island draw on themselves. */
const SHEETS = globSync("src/{dock,widgets,island,notifications,shelf,tray}/**/*.css");
/** A toast is a popup, with the glass its texts need. */
const ELSEWHERE = new Set([".note-action"]);

describe("the help behind a text", () => {
  it("leaves out every text on a colour of its own", () => {
    const own = SHEETS.flatMap((path) => {
      const css = readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
      return [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
        .filter(([, , body = ""]) => /(?<![-\w])color:\s*var\(--kd-(accent-on-|action-on|badge-text|page-raised)/.test(body))
        .flatMap(([, selectors = ""]) => selectors.split(/,(?![^()]*\))/).map((one) => one.trim().replace(/\s+/g, " ")));
    });
    expect(own.length).toBeGreaterThan(20);
    const last = (selector: string) => selector.replace(/^:is\([^)]*\)\s+/, "");
    const spread = own.flatMap((one) => {
      const parts = /^:is\(([^)]*)\)(\[.*)$/.exec(one);
      return parts ? (parts[1] ?? "").split(",").map((name) => name.trim() + (parts[2] ?? "")) : [last(one)];
    });
    expect(spread.filter((one) => !listed.includes(one) && !ELSEWHERE.has(one))).toEqual([]);
  });

  it("gives a button's text the help too, which a browser takes off", () => {
    expect(legible).toMatch(/\[data-help\] :is\(button, input, textarea, select\) \{\s*text-shadow: var\(--kd-halo\)/);
  });
});

/** What Windows leaves of a thin letter's contrast, read from its screen (KD-533). */
const KEPT = { light: 0.81, dark: 0.89 };
const COLOURS = {
  light: { ink: [22, 24, 27], guard: [251, 250, 247] },
  dark: { ink: [244, 241, 234], guard: [14, 16, 20] },
};

const luminance = (colour: number[]) =>
  colour
    .map((c) => (c / 255 <= 0.04045 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4))
    .reduce((sum, c, i) => sum + c * ([0.2126, 0.7152, 0.0722][i] ?? 0), 0);

const contrast = (a: number[], b: number[]) => {
  const [one, two] = [luminance(a), luminance(b)];
  return (Math.max(one, two) + 0.05) / (Math.min(one, two) + 0.05);
};

/** Each `--kd-fainter` in the sheet: at 125% and more, then at 100%. */
const more = [...legible.matchAll(/\[data-tone="(light|dark)"\] \{\s*--kd-fainter: ([\d.]+);/g)];

describe("a panel in a tone picked by hand", () => {
  it("leaves a thin letter 4.5 to 1 as Windows draws it, on any wallpaper (KD-484)", () => {
    expect(more.map(([, tone]) => tone)).toEqual(["light", "dark", "light", "dark"]);
    more.forEach(([, name, value], at) => {
      const tone = name as keyof typeof KEPT;
      const { ink, guard } = COLOURS[tone];
      // At 100% a letter is thinner still (readable/patch.rs, `fainter`).
      const kept = KEPT[tone] / (at < 2 ? 1 : 1.135);
      const lay = (part: number, on: number[]) => on.map((c, i) => c + ((guard[i] ?? 0) - c) * part);
      for (let grey = 0; grey <= 255; grey += 1) {
        const glass = lay(0.3, [grey, grey, grey]);
        let help = 0;
        while (contrast(ink, lay(help / 100, glass)) < 4.5) help += 1;
        if (help === 0) continue;
        const drawn = help / 100 + (1 - help / 100) * Number(value);
        expect(contrast(ink, lay(drawn, glass)) * kept, `${tone} on ${String(grey)}`).toBeGreaterThanOrEqual(4.5);
      }
    });
  });
});
