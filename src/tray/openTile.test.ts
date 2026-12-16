import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

// An open tile keeps its accent/tile backing whatever else applies (Figma
// 996:62241, "Measured": accent/on-tile on accent/tile). A hover backing
// that reached an open tile hid its glyph (docs/windows.md, glitch 4).
describe("an open tray tile", () => {
  it("is never given a hover backing", () => {
    const css = readFileSync(join(import.meta.dirname, "Tray.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    const hoverSelectors = [...css.matchAll(/([^{}]+)\{/g)]
      .flatMap((match) => (match[1] ?? "").split(/,(?![^(]*\))/))
      .map((selector) => selector.trim())
      .filter((selector) => selector.includes(".tile") && selector.includes(":hover"));
    expect(hoverSelectors.length).toBeGreaterThan(0);
    for (const selector of hoverSelectors) {
      expect(selector).toContain('[data-panel="open"]');
    }
  });
});
