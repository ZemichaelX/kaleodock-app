// Build status: how the widget reaches the user's own build command, and
// what it says about a run.
import { useEffect, useState } from "react";
import type {
  BuildFound,
  BuildRun_Serialize as BuildRun,
  BuildStep_Serialize as BuildStep,
  BuildView_Serialize as BuildView,
} from "../../ipc/bindings";
import { useKept } from "./keep";
import { took } from "./words";

export type { BuildRun, BuildStep, BuildView };

/** The way to the runs (src-tauri/src/online/build.rs). */
export interface BuildCore {
  /** Looks at what the user typed; runs nothing. */
  find: (folder: string, command: string) => Promise<BuildFound>;
  view: (folder: string, command: string) => Promise<BuildView>;
  onChange: (listener: () => void) => Promise<() => void>;
  run: (folder: string, command: string) => void;
  stop: (folder: string, command: string) => void;
}

/** The project a widget follows; both are "" before there is one. */
export interface Project {
  folder: string;
  command: string;
}

export const NO_PROJECT: Project = { folder: "", command: "" };

export const isProject = (value: unknown): value is Project => {
  const project = value as Partial<Project> | null;
  return typeof project?.folder === "string" && typeof project.command === "string";
};

/** Read once, and again whenever the core says a run went on. */
export function useBuild(id: number, core: BuildCore) {
  const [{ folder, command }, change] = useKept(id, isProject, NO_PROJECT);
  const [got, setGot] = useState<(Project & { view: BuildView }) | null>(null);
  useEffect(() => {
    if (folder === "") return undefined;
    let live = true;
    let asked = 0;
    let stop: (() => void) | undefined;
    const read = () => {
      asked += 1;
      const mine = asked;
      void core
        .view(folder, command)
        .then((view) => {
          // Answers can overtake each other; the last question's wins.
          if (live && mine === asked) setGot({ folder, command, view });
        })
        .catch(() => undefined);
    };
    void core.onChange(read).then((unlisten) => {
      if (live) stop = unlisten;
      else unlisten();
    });
    read();
    return () => {
      live = false;
      stop?.();
    };
  }, [core, folder, command]);
  const view = got?.folder === folder && got.command === command ? got.view : null;
  return { folder, command, change, view };
}

/** The folder's own name: "fieldnote-web". */
export const nameOf = (folder: string): string => folder.split(/[\\/]/u).filter(Boolean).at(-1) ?? folder;

/** A step under a second took one: "0s" reads as if it was left out. */
export const tookMs = (ms: number): string => took(Math.max(1, Math.round(ms / 1000)));

export type BuildTone = "up" | "down" | undefined;

export function result(view: BuildView): { word: string; tone: BuildTone } {
  if (view.running) return { word: "Running", tone: undefined };
  if (!view.last) return { word: "Not run yet", tone: undefined };
  return view.last.passed ? { word: "Passing", tone: "up" } : { word: "Failing", tone: "down" };
}

/** The step the run is on, or failed at. */
export const stepAt = (run: BuildRun): number =>
  run.steps.findIndex((step) => step.state === "running" || step.state === "failed");

/** At most `most` steps, with the one that matters among them, and how many are left out. */
export function shownSteps(run: BuildRun, most: number): { steps: BuildStep[]; more: number } {
  if (run.steps.length <= most) return { steps: run.steps, more: 0 };
  const room = most - 1;
  const from = Math.max(0, stepAt(run) - room + 1);
  return { steps: run.steps.slice(from, from + room), more: run.steps.length - room };
}

/** What happened, for M: "3 steps in 1m 48s", "pnpm test failed after 12s". */
export function story(run: BuildRun, running: boolean): string {
  const at = run.steps[stepAt(run)];
  if (running) return run.steps.length > 1 && at ? `Step ${String(stepAt(run) + 1)} of ${String(run.steps.length)}: ${at.command}` : (at?.command ?? "");
  const time = tookMs(run.tookMs);
  if (!run.passed) return at ? `${at.command} failed after ${time}` : `Failed after ${time}`;
  return run.steps.length > 1 ? `${String(run.steps.length)} steps in ${time}` : `${run.steps[0]?.command ?? ""} in ${time}`;
}
