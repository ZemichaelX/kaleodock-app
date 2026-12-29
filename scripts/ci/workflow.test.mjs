// A job of ci.yml that has nothing to measure is skipped, never green. The
// four 5.5-hour memory runs once asked in a step of their own whether to
// run: without long_memory they ended in seconds, as successes.
// Run: node --test scripts/ci/workflow.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const text = readFileSync(join(import.meta.dirname, "../../.github/workflows/ci.yml"), "utf8").replaceAll("\r\n", "\n");
/** Each job's name in the file and its lines. */
const jobs = text
  .slice(text.indexOf("\njobs:\n") + "\njobs:\n".length)
  .split(/^(?= {2}[\w-]+:$)/m)
  .filter((part) => part.startsWith("  "))
  .map((part) => ({ id: part.slice(2, part.indexOf(":")), lines: part.split("\n") }));

test("the jobs are read", () => {
  assert.ok(jobs.length > 25, `${jobs.length} jobs`);
  assert.ok(jobs.some(({ id }) => id === "memory-soak-long"));
});

test("no job switches its own steps off by a step's answer: that belongs in the job's if", () => {
  const off = jobs.flatMap(({ id, lines }) =>
    lines.filter((line) => /^\s+(- )?if:.*\bsteps\.[\w-]+\.outputs\./.test(line)).map((line) => `${id}: ${line.trim()}`),
  );
  assert.deepEqual(off, []);
});

test("the 5.5-hour runs are only in jobs that start with long_memory", () => {
  const long = jobs.filter(({ lines }) => lines.some((line) => line.includes("minutes: 330")));
  assert.ok(long.length > 0);
  for (const { id, lines } of long) {
    const when = lines.find((line) => line.startsWith("    if:")) ?? "";
    assert.match(when, /&& inputs\.long_memory \}\}$/, id);
  }
});

test("every job on a Windows desktop first closes Windows' own messages on the desk", () => {
  // The build jobs, the file compare and Explorer's tray facts look at no desktop.
  const without = new Set(["windows", "license-sandbox", "suspend-compare", "windows11-tray-facts"]);
  const desktop = jobs.filter(({ id, lines }) => !without.has(id) && lines.some((line) => /^ {4}runs-on: windows/.test(line)));
  assert.ok(desktop.length > 25, `${desktop.length} jobs`);
  for (const { id, lines } of desktop) {
    // A job that takes another job's steps (steps: *name) gets the step there.
    if (lines.some((line) => /^ {4}steps: \*/.test(line))) continue;
    const checkout = lines.findIndex((line) => line === "      - uses: actions/checkout@v4");
    const step = lines.findIndex((line) => line === "      - name: Nothing of Windows' own on the desk");
    assert.ok(checkout >= 0 && step > checkout, `${id}: the step right after the checkout`);
    assert.ok(
      lines.slice(checkout + 1, step).every((line) => line.startsWith("        ") || line.startsWith("      #")),
      `${id}: nothing between the checkout and the step`,
    );
  }
});
