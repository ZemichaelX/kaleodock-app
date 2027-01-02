// What the Island's own sheet keeps clear: words end well inside its round
// end, and Prism's glow has no line where its copies meet.
import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

const sheet = readFileSync("src/island/Island.css", "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const rule = (selector: string) => sheet.split("}").find((one) => one.split("{")[0]?.trim() === selector)?.split("{")[1] ?? "";

it("whatever ends in words on the hover level keeps 22 px after them (KD-684)", () => {
  expect(rule('.island-content[data-level="hover"]:not(:has(button))')).toContain("padding-right: 22px");
});

it("Prism's glow is the same on both sides of the middle, and the bottom's own is gone by there (KD-685)", () => {
  const glass = readFileSync("src/styles/glass.css", "utf8");
  const [, x, y, blur] = /inset (-?\d+px) -(\d+px) (\d+px) var\(--kd-accent-glow\)/.exec(glass) ?? [];
  expect(rule('[data-glass="prism"] .island-body[data-edge="bottom"]')).toContain(`inset ${String(x)} ${String(y)} ${String(blur)} var(--kd-accent-glow)`);
  const own = rule('[data-glass="prism"] .island-body[data-edge="bottom"]::after');
  expect(own).toContain(`inset 0 -${String(y)} ${String(blur)} var(--kd-accent-glow)`);
  expect(own).toMatch(/transparent min\(\d+px, var\(--island-height, 44px\) \* 0\.5\)/);
});
