import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

/** The rules of one class stand together. Farther apart, two widgets have picked the same name. */
const NEAR = 100;

it("gives a class name to one widget only", () => {
  const css = readFileSync("src/widgets/online/online.css", "utf8").replace(/\/\*[\s\S]*?\*\//gu, (comment) =>
    comment.replace(/[^\n]/gu, ""),
  );
  const seen = new Map<string, number>();
  const twice: string[] = [];
  for (const rule of css.matchAll(/(?<=^|\})([^{}@]+)\{/gu)) {
    const line = css.slice(0, rule.index).split("\n").length;
    for (const selector of (rule[1] ?? "").split(",").map((one) => one.trim())) {
      if (!/^\.kd-on-[\w-]+$/u.test(selector)) continue;
      const before = seen.get(selector);
      if (before !== undefined && line - before > NEAR) twice.push(`${selector}, lines ${String(before)} and ${String(line)}`);
      seen.set(selector, line);
    }
  }
  expect(seen.size).toBeGreaterThan(50);
  expect(twice).toEqual([]);
});
