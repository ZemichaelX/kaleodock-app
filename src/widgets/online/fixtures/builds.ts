// A project's builds, for the tests and the design shots: Figma's figures.
import type { BuildRun, BuildView, Project } from "../builds";

/** 5 December 2026, 21:27 on this PC's clock, a Saturday. */
export const BUILD_NOW = new Date(2026, 11, 5, 21, 27).getTime();

export const project: Project = {
  folder: "C:\\code\\fieldnote-web",
  command: "pnpm install && pnpm lint && pnpm typecheck && pnpm test",
};

export const passed: BuildRun = {
  number: 212,
  branch: "feat/search",
  started: new Date(2026, 11, 5, 21, 23).getTime(),
  tookMs: 108_000,
  passed: true,
  steps: [
    { command: "pnpm install", tookMs: 22_000, state: "passed" },
    { command: "pnpm lint", tookMs: 9_000, state: "passed" },
    { command: "pnpm typecheck", tookMs: 31_000, state: "passed" },
    { command: "pnpm test", tookMs: 46_000, state: "passed" },
  ],
};

export const build: BuildView = {
  found: true,
  running: null,
  last: passed,
  recent: [true, true, false, true, true, true, true, true, true, true],
  failure: { number: 205, at: new Date(2026, 11, 3, 16, 5).getTime() },
};

/** The fourth step failed, at 21:25. */
export const failing: BuildView = {
  ...build,
  last: {
    ...passed,
    passed: false,
    steps: passed.steps.map((step, at) => (at === 3 ? { ...step, state: "failed" } : step)),
  },
  recent: [...build.recent.slice(1), false],
  failure: { number: 212, at: new Date(2026, 11, 5, 21, 25).getTime() },
};

/** The next run is at its second step. */
export const running: BuildView = {
  ...build,
  running: {
    ...passed,
    number: 213,
    tookMs: 0,
    passed: false,
    steps: passed.steps.map((step, at) =>
      at === 0 ? step : { ...step, tookMs: null, state: at === 1 ? "running" : "waiting" },
    ),
  },
};
