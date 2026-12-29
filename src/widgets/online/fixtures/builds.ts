// A repository's builds, for the tests and the design shots: Figma's figures.
import type { GithubChecks_Serialize as Checks, GithubRepo } from "../../../ipc/bindings";

/** 5 December 2026, 21:27 on this PC's clock, a Saturday. */
export const BUILD_NOW = new Date(2026, 11, 5, 21, 27).getTime();

export const repo: GithubRepo = {
  name: "fieldnote-web",
  fullName: "mara-builds/fieldnote-web",
  branch: "feat/search",
};

const run = (number: number, startedMs: number, seconds: number | null, check: Checks["runs"][number]["check"]) => ({
  number,
  title: "Add saved searches",
  url: `https://github.com/mara-builds/fieldnote-web/actions/runs/9${String(number)}`,
  check,
  startedMs,
  seconds,
});

const steps: Checks["steps"] = [
  { name: "Install", check: "passed", seconds: 22 },
  { name: "Lint", check: "passed", seconds: 9 },
  { name: "Type check", check: "passed", seconds: 31 },
  { name: "Tests", check: "passed", seconds: 46 },
];

/** Build 212 passed; 205 failed on Thursday. */
export const passing: Checks = {
  runs: Array.from({ length: 12 }, (_, at) =>
    run(
      212 - at,
      at === 0 ? new Date(2026, 11, 5, 21, 23).getTime() : new Date(2026, 11, 5 - Math.ceil(at / 4), 16, 5).getTime(),
      108,
      at === 7 ? "failed" : "passed",
    ),
  ),
  steps,
};

/** Its tests failed. */
export const failing: Checks = {
  runs: passing.runs.map((one, at) => (at === 0 ? { ...one, check: "failed" } : one)),
  steps: steps.map((step) => (step.name === "Tests" ? { ...step, check: "failed" } : step)),
};

/** Build 213 is at its second step. */
export const running: Checks = {
  runs: [run(213, new Date(2026, 11, 5, 21, 26).getTime(), null, "running"), ...passing.runs],
  steps: steps.map((step, at) =>
    at === 0 ? step : at === 1 ? { ...step, check: "running", seconds: 4 } : { ...step, check: "none", seconds: null },
  ),
};
