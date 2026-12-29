import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

const sheet = (path: string) => readFileSync(`src/${path}`, "utf8");

/** What the rule of `selector` alone says of `property`. */
function says(css: string, selector: string, property: string): string {
  const [, body] = new RegExp(`\\n${selector.replace(".", "\\.")} \\{([^}]*)\\}`).exec(css) ?? [];
  const [, value] = new RegExp(`\\n\\s*${property}: ([^;]+);`).exec(body ?? "") ?? [];
  if (!value) throw new Error(`${selector} ${property}`);
  return value;
}

// Test Windows, 27 December, Light over a dark wallpaper: the weekday had 5.2
// to 1 on the same tile, and "ENG", a weight step thinner, 4.4 (KD-577).
it("both lines of the language are as heavy as the date", () => {
  const tile = sheet("language/languageTile.css");
  const date = says(sheet("tray/Tray.css"), ".clock-date", "font-weight");
  expect(date).toBe("600");
  expect(says(tile, ".language-short", "font-weight")).toBe(date);
  expect(says(tile, ".language-region", "font-weight")).toBe(date);
});
