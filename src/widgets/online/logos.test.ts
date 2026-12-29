import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

/** WCAG's relative light of "#rrggbb". */
function light(hex: string): number {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((at) => {
    const c = parseInt(hex.slice(at, at + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
const contrast = (one: string, other: string) => {
  const [low = 0, high = 0] = [light(one), light(other)].sort((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
};

/** Netlify's n was dark green on a dark dock, and couldn't be seen. */
it("draws no logo in a dark colour of its own, but for one that has another on a dark ground", () => {
  const fixed = [...readFileSync("src/widgets/online/logos.tsx", "utf8").matchAll(/fill="(#[0-9a-f]{6})"/gi)].map(([, hex = ""]) => hex);
  expect(fixed.length).toBeGreaterThan(0);
  for (const hex of fixed) expect(contrast(hex, "#1b1d22"), hex).toBeGreaterThanOrEqual(3);
  expect(readFileSync("src/widgets/online/tiles.css", "utf8")).toContain('[data-tone="dark"] .kd-on-netlify-n {\n  fill: var(--kd-ink-primary);');
});
