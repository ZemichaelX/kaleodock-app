import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const css = ["tiles.css", "local.css"].map((file) => readFileSync(`src/widgets/local/${file}`, "utf8").replace(/\/\*[\s\S]*?\*\//g, "")).join("");

/** The selectors of the two sheets' rules, without the ones inside @media. */
function selectors(): string[] {
  const found: string[] = [];
  let depth = 0;
  let text = "";
  for (const char of css) {
    if (char === "{") {
      if (depth === 0) found.push(text.trim());
      depth += 1;
    } else if (char === "}") {
      depth -= 1;
      text = "";
      continue;
    }
    text = depth === 0 ? text + char : "";
  }
  return found.filter((selector) => !selector.startsWith("@"));
}

describe("tiles.css and local.css", () => {
  it("gives a class one rule of its own, so one widget's can't change another's", () => {
    const all = selectors();
    expect(all.length).toBeGreaterThan(100);
    expect(all.filter((selector, at) => all.indexOf(selector) !== at)).toEqual([]);
  });

  it("leaves a well its own room when it scrolls", () => {
    const lists = selectors().find((selector) => selector.includes(".kl .kl-scroll"));
    expect(lists).toContain(".kl-scroll:not(.kl-well)");
  });
});
