// One switch and one wide button in the whole app (KD-228, KD-233): four
// switches had grown, one of them without an outline, and a stretched button
// had its words stuck to the left on 27 cards.
import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const files = (end: string) =>
  readdirSync("src", { recursive: true, encoding: "utf8" })
    .map((name) => `src/${name.replaceAll("\\", "/")}`)
    .filter((name) => name.endsWith(end) && !name.includes(".test.") && !name.startsWith("src/bench/"));

/** Each rule of a stylesheet: its selector and what it says, without comments. */
const rules = (path: string) =>
  [...readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(
    ([, selector = "", body = ""]) => ({ path, selector: selector.trim(), body }),
  );

const all = files(".css").flatMap(rules);
const of = (selector: string) => all.filter((rule) => rule.selector === selector).map(({ body }) => body).join("\n");

describe("one switch", () => {
  it("nothing else in the app draws one", () => {
    const own = files(".tsx").filter((path) => readFileSync(path, "utf8").includes('role="switch"'));
    expect(own).toEqual(["src/design/Switch.tsx"]);
  });

  it("is 36 by 22, has an outline while it is off, and no page changes that", () => {
    expect(of(".kd-toggle")).toMatch(/width: 36px;\s+height: 22px;/);
    expect(of('.kd-toggle[aria-checked="false"]')).toMatch(/box-shadow: inset 0 0 0 1px var\(--kd-ink-tertiary\)/);
    const changed = all.filter(({ path, selector, body }) => path !== "src/design/switch.css" && selector.includes("kd-toggle") && /width|height|padding|border/.test(body));
    expect(changed.map(({ path, selector }) => `${path} ${selector}`)).toEqual([]);
  });
});

describe("the wide button", () => {
  it.each([".kd-wbtn", ".kd-set-button"])("%s has its icon and words in the middle, on one line", (button) => {
    expect(of(button)).toMatch(/justify-content: center;/);
    expect(of(button)).toMatch(/white-space: nowrap;/);
  });

  it("and nothing puts them elsewhere", () => {
    const moved = all.filter(({ selector, body }) => /\.(kd-wbtn|kl-button|kd-set-button)\b[^ >+~]*$/m.test(selector) && /justify-content: (?!center)|text-align: (?!center)|white-space: (?!nowrap)/.test(body));
    expect(moved.map(({ path, selector }) => `${path} ${selector}`)).toEqual([]);
  });
});
