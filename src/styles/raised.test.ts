// KD-246: on a solid surface a card in the surface's own colour is gone.
import { readFileSync, readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";

const read = (path: string) => readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const tokens = read("src/styles/tokens.css");

type Rgb = readonly number[];
function token(tone: string, name: string): Rgb {
  const block = new RegExp(`^\\[data-tone="${tone}"\\] \\{([^}]*)\\}`, "m").exec(tokens)?.[1] ?? "";
  const hex = new RegExp(`${name}: (#[0-9a-f]{6})`).exec(block)?.[1] ?? "";
  return [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
}
const luminance = (colour: Rgb) => {
  const [r = 0, g = 0, b = 0] = colour.map((c) => (c / 255 <= 0.03928 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const ratio = (a: Rgb, b: Rgb) => {
  const [low = 0, high = 0] = [luminance(a), luminance(b)].sort((x, y) => x - y);
  return (high + 0.05) / (low + 0.05);
};

describe("what is raised on a solid surface", () => {
  it.each(["light", "dark"])("can be seen in %s, and read on", (tone) => {
    const share = Number(/--kd-ink-primary\) (\d+)%, var\(--kd-page-raised\)/.exec(read("src/styles/raised.css"))?.[1]) / 100;
    const [ink, paper] = [token(tone, "--kd-ink-primary"), token(tone, "--kd-page-raised")];
    const card = paper.map((c, at) => (ink[at] ?? 0) * share + c * (1 - share));
    // Windows' transparency off or energy saver on, and the user's own Solid.
    for (const ground of [paper, token(tone, "--kd-glass-solid")]) expect(ratio(card, ground)).toBeGreaterThan(1.1);
    expect(ratio(token(tone, "--kd-ink-tertiary"), card)).toBeGreaterThan(4.5);
  });

  it("nothing on the Island, the shelf, the search or Alt+Tab is in the surface's own colour", () => {
    const sheets = ["island", "shelf", "search", "switcher"].flatMap((folder) =>
      readdirSync(`src/${folder}`).filter((name) => name.endsWith(".css")).map((name) => `src/${folder}/${name}`),
    );
    expect(sheets.length).toBeGreaterThan(3);
    expect(sheets.filter((path) => read(path).includes("background: var(--kd-page-raised)"))).toEqual([]);
  });
});
