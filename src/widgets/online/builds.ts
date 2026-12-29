// Build status: the repository and branch it follows, and what it says
// about their latest run on GitHub Actions.
import { useMemo } from "react";
import type { GithubChecks_Serialize as Checks, GithubCheck, GithubRepo as Repo, GithubRun_Serialize as Run } from "../../ipc/bindings";
import { useOnline } from "./core";
import type { GithubCore } from "./github";
import { load, useKept } from "./keep";
import { took } from "./words";

/** Before the user has picked one. */
const NONE: Repo = { name: "", fullName: "", branch: "" };

export const isRepo = (value: unknown): value is Repo => {
  const repo = value as Partial<Repo> | null;
  return typeof repo?.name === "string" && typeof repo.fullName === "string" && typeof repo.branch === "string";
};

/** The repository a CI widget had picked. */
export const loadRepo = (id: number): Repo | null => load(id, isRepo);

/** What a widget follows, picked on the desktop, and its runs. */
export function useBuild(id: number, core: GithubCore, on: boolean) {
  const [kept, change] = useKept(id, isRepo, NONE);
  const { fullName, branch } = kept;
  const read = useMemo(
    () => (on && fullName !== "" ? () => core.checks(fullName, branch) : null),
    [core, on, fullName, branch],
  );
  const reading = useOnline(read, core.backOnline);
  return { repo: fullName === "" ? null : kept, change, reading };
}

/** A check on a small tile, for the words that have no room there. */
export const CHECK_SHORT: Record<GithubCheck, string> = {
  none: "None",
  running: "Going",
  passed: "Pass",
  failed: "Fail",
  stopped: "Ended",
};

export const BUILD_WORDS: Record<GithubCheck, string> = {
  none: "No result",
  running: "Running",
  passed: "Passing",
  failed: "Failing",
  stopped: "Stopped",
};

/** The builds that ended, newest first. */
export const ended = (runs: readonly Run[]): Run[] => runs.filter((run) => run.check !== "running");

/** A step under a second took one: "0s" reads as if it was left out. */
export const tookSeconds = (seconds: number): string => took(Math.max(1, seconds));

/** What happened, for M: "Took 1m 48s", "Tests failed after 1m 48s". `started` is a time of day. */
export function story({ runs, steps }: Checks, started: string): string {
  const run = runs[0];
  if (!run) return "";
  if (run.check === "running") {
    const step = steps.find((one) => one.check === "running");
    return step ? `At ${step.name}, started ${started}` : `Started ${started}`;
  }
  const time = run.seconds === null ? "" : tookSeconds(run.seconds);
  if (time === "") return `Started ${started}`;
  if (run.check === "failed") {
    const step = steps.find((one) => one.check === "failed");
    return `${step?.name ?? "It"} failed after ${time}`;
  }
  return run.check === "stopped" ? `Stopped after ${time}` : `Took ${time}, started ${started}`;
}
