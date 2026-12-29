// KD-232: in light Settings the tracks, the chosen page and the pictures of
// the dock's positions were 1.01:1 on the window, so nobody saw them.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const css = readFileSync("src/styles/wells.css", "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const tokens = readFileSync("src/styles/tokens.css", "utf8");

type Rgb = readonly number[];
const hex = (value: string): Rgb => [1, 3, 5].map((at) => parseInt(value.slice(at, at + 2), 16));

/** A token as `[data-tone]` sets it. */
function token(tone: "light" | "dark", name: string): Rgb {
  const block = new RegExp(`^\\[data-tone="${tone}"\\] \\{([^}]*)\\}`, "m").exec(tokens)?.[1] ?? "";
  return hex(new RegExp(`${name}: (#[0-9a-f]{6})`).exec(block)?.[1] ?? "");
}

/** What a well leaves of what is under it: its tint of the ink over it. */
function well(name: string, ink: Rgb, under: Rgb): Rgb {
  const share = Number(new RegExp(`${name}: rgb\\(from var\\(--kd-ink-primary\\) r g b / (\\d+)%\\)`).exec(css)?.[1]) / 100;
  return under.map((c, at) => (ink[at] ?? 0) * share + c * (1 - share));
}

const luminance = (colour: Rgb) => {
  const [r = 0, g = 0, b = 0] = colour.map((c) => (c / 255 <= 0.03928 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const ratio = (a: Rgb, b: Rgb) => {
  const [low = 0, high = 0] = [luminance(a), luminance(b)].sort((x, y) => x - y);
  return (high + 0.05) / (low + 0.05);
};

describe("wells on paper", () => {
  it.each([".kd-set[data-tone]", ".kd-lic", '[data-surface="solid"] [data-tone]', '[data-glass="solid"] [data-tone]'])("%s has them", (selector) => {
    expect(css).toContain(selector);
  });

  it.each(["light", "dark"] as const)("can be seen in %s, and read on", (tone) => {
    const ink = token(tone, "--kd-ink-primary");
    // Settings over a white and over a black window (62 % and 70 % of the guard), and the two Solids.
    const guard = token(tone, "--kd-glass-guard");
    const share = tone === "light" ? 0.62 : 0.7;
    const behind = tone === "light" ? 255 : 0;
    const grounds = [guard.map((c) => c * share + behind * (1 - share)), token(tone, "--kd-page-raised"), token(tone, "--kd-glass-solid")];
    for (const ground of grounds) {
      const calm = well("--kd-fill-well", ink, ground);
      const strong = well("--kd-fill-well-strong", ink, ground);
      expect(ratio(calm, ground)).toBeGreaterThan(1.15);
      expect(ratio(strong, calm)).toBeGreaterThan(1.1);
      expect(ratio(token(tone, "--kd-ink-tertiary"), strong)).toBeGreaterThan(4.5);
    }
  });

  it("the start page loads them after the glass", () => {
    const main = readFileSync("src/main.tsx", "utf8");
    expect(main.indexOf("styles/wells.css")).toBeGreaterThan(main.indexOf("styles/glass.css"));
  });
});
