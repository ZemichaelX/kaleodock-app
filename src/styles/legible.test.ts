// The help right behind a text (KD-443): what has a colour of its own under
// its text gets none, and a new rule for one can't be forgotten.
import { globSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const legible = readFileSync("src/styles/legible.css", "utf8");
/** Every selector in the list of what needs no help. */
const listed = (/ {2}:is\(\n([\s\S]*?)\n {2}\) \{/.exec(legible)?.[1] ?? "").split(",").map((one) => one.trim());

/** What the dock, the widgets and the Island draw on themselves. */
const SHEETS = globSync("src/{dock,widgets,island,notifications,shelf,tray}/**/*.css");
/** A toast is a popup, with the glass its texts need. */
const ELSEWHERE = new Set([".note-action"]);

describe("the help behind a text", () => {
  it("leaves out every text on a colour of its own", () => {
    const own = SHEETS.flatMap((path) => {
      const css = readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
      return [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
        .filter(([, , body = ""]) => /(?<![-\w])color:\s*var\(--kd-(accent-on-|action-on|badge-text|page-raised)/.test(body))
        .flatMap(([, selectors = ""]) => selectors.split(/,(?![^()]*\))/).map((one) => one.trim().replace(/\s+/g, " ")));
    });
    expect(own.length).toBeGreaterThan(20);
    const last = (selector: string) => selector.replace(/^:is\([^)]*\)\s+/, "");
    const spread = own.flatMap((one) => {
      const parts = /^:is\(([^)]*)\)(\[.*)$/.exec(one);
      return parts ? (parts[1] ?? "").split(",").map((name) => name.trim() + (parts[2] ?? "")) : [last(one)];
    });
    expect(spread.filter((one) => !listed.includes(one) && !ELSEWHERE.has(one))).toEqual([]);
  });

  it("gives a button's text the help too, which a browser takes off", () => {
    expect(legible).toMatch(/\[data-help\] :is\(button, input, textarea, select\) \{\s*text-shadow: var\(--kd-halo\)/);
  });
});
