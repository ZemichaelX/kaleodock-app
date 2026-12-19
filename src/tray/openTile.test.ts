import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

// An open tile keeps its page/raised backing and accent ring whatever else
// applies (Figma Panel = Open). A hover backing that reached an open tile
// once hid its glyph (docs/windows.md, glitch 4).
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
