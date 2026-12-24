// KD-239: Kaleo's own words are never cut. What a well has room for, in px.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const read = (path: string) => readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const tokens = read("src/styles/tokens.css");
const line = (style: string) => Number(new RegExp(`--kd-type-${style}-line: (\\d+)px`).exec(tokens)?.[1]);
/** What `css` says of `selector`, all its rules together. */
const rules = (css: string, selector: string) =>
  [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter((rule) => rule[1]?.trim() === selector).map((rule) => rule[2]).join("");
const px = (rule: string, name: string) => Number(new RegExp(`(?:^|\\s)${name}: (\\d+)px`).exec(rule)?.[1]);

describe("our own words fit", () => {
  it("Base64 M: the line typed on and the result's, both whole", () => {
    const css = read("src/widgets/local/local.css");
    const well = rules(css, '.kl[data-size="M"] > .kl-code');
    // The card is 164 high: 16 at each edge, the head's 28, the foot's 24, 12 between them.
    const room = 164 - 32 - 28 - 24 - 24 - 2 * px(well, "padding-block");
    expect(line("code-s") + px(rules(css, ".kl-code"), "gap") + line("code-l")).toBeLessThanOrEqual(room);
    expect(rules(css, '.kl[data-size="M"] .kl-code-input')).toMatch(/flex: none;\s*height: 1lh;/);
  });

  it("Currency M: a currency's name has a line of its own under the amount", () => {
    const css = read("src/widgets/online/online.css");
    const well = rules(css, ".kd-on-convert-m > .kd-on-sum");
    const name = rules(css, ".kd-on-convert-m .kd-on-currency-name");
    expect(name).toMatch(/position: absolute;\s*inset: 0;/);
    expect(line("text-title") + px(name, "gap") + line("text-caption")).toBeLessThanOrEqual(px(well, "height") - 2 * px(well, "padding-block"));
  });

  it("Quick launcher L: an app's name has two lines", () => {
    expect(rules(read("src/widgets/local/local.css"), ".kl-launch-name")).toContain("-webkit-line-clamp: 2");
  });
});
