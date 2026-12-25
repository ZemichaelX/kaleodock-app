// KD-371: Settings kept its own cover in Surface mode Solid. Its stylesheet
// is loaded with the window, after the tokens, so at the same weight it won.
import { globSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const GLASS_ONLY = 'html:not([data-surface="solid"])';

/** The selectors in `css` that set the cover themselves. */
function covers(css: string): string[] {
  const rules = css
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .matchAll(/([^{}]+)\{([^{}]*)\}/g);
  return [...rules]
    .filter(([, , body = ""]) => body.includes("--kd-surface-cover:"))
    .flatMap(([, selectors = ""]) =>
      selectors.split(",").map((one) => one.trim()),
    );
}

describe("a surface's own cover", () => {
  const files = globSync("src/**/*.css").filter(
    (file) => !/[\\/]styles[\\/]/.test(file),
  );
  const own = files.flatMap((file) =>
    covers(readFileSync(file, "utf8")).map(
      (selector) => [selector, file] as const,
    ),
  );

  it("is set by Settings and the license window, in both tones", () => {
    expect(own).toHaveLength(4);
  });

  it.each(own)("%s (%s) leaves Solid alone", (selector) => {
    expect(selector.startsWith(GLASS_ONLY)).toBe(true);
  });
});
