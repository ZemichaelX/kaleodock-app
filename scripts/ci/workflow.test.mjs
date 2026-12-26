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
