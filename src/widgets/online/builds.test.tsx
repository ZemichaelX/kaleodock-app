import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { BuildFound, CalendarView, WidgetSize } from "../../ipc/bindings";
import { isProject, nameOf, shownSteps, story } from "./builds";
import type { BuildView } from "./builds";
import { BUILD_NOW as NOW, build, failing, passed, project, running } from "./fixtures/builds";
import { load, save } from "./keep";
import { quietOnlineCore } from "./quiet";
import { OnlineFace, OnlineTile } from "./registry";

const ID = 6;
const calendar = { locale: "en-GB", hour12: false } as CalendarView;
const NEW: BuildView = { found: true, running: null, last: null, recent: [], failure: null };

function fake(first: BuildView = build, found: BuildFound = { result: "noFolder" }) {
  const listeners = new Set<() => void>();
  let view = first;
  return {
    core: {
      ...quietOnlineCore,
      takeKeyboard: vi.fn(),
      builds: {
        find: vi.fn<(folder: string, command: string) => Promise<BuildFound>>(() => Promise.resolve(found)),
        view: vi.fn<(folder: string, command: string) => Promise<BuildView>>(() => Promise.resolve(view)),
        onChange: vi.fn<(listener: () => void) => Promise<() => void>>((listener) => {
          listeners.add(listener);
          return Promise.resolve(() => listeners.delete(listener));
        }),
        run: vi.fn<(folder: string, command: string) => void>(),
        stop: vi.fn<(folder: string, command: string) => void>(),
      },
    },
    listeners,
    change: (next: BuildView) =>
      act(async () => {
        view = next;
        for (const listener of listeners) listener();
        await Promise.resolve();
      }),
  };
}

async function show(size: WidgetSize | "Dock", { core } = fake()) {
  await act(async () => {
    render(
      size === "Dock" ? (
        <OnlineTile
          id={ID}
          kind="buildStatus"
          calendar={calendar}
          core={core}
          now={NOW}
          frame={({ label, onPress, children }) => (
            <button aria-label={label} onClick={onPress}>
              {children}
            </button>
          )}
        />
      ) : (
        <OnlineFace id={ID} kind="buildStatus" size={size} calendar={calendar} core={core} now={NOW} />
      ),
    );
    await Promise.resolve();
  });
  return core;
}

const type = (name: string, value: string) => {
  fireEvent.change(screen.getByRole("textbox", { name }), { target: { value } });
};
const press = async (name: string) => {
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name }));
    await Promise.resolve();
  });
};

beforeEach(() => {
  window.localStorage.clear();
});
afterEach(cleanup);

describe("a run in words", () => {
  it("names the project by its folder", () => {
    expect(["C:\\code\\fieldnote-web\\", "D:/x/api", "C:\\"].map(nameOf)).toEqual(["fieldnote-web", "api", "C:"]);
  });

  it("says what happened", () => {
    expect(story(passed, false)).toBe("4 steps in 1m 48s");
    expect(failing.last && story(failing.last, false)).toBe("pnpm test failed after 1m 48s");
    expect(running.running && story(running.running, true)).toBe("Step 2 of 4: pnpm lint");
    expect(story({ ...passed, tookMs: 90, steps: passed.steps.slice(0, 1) }, false)).toBe("pnpm install in 1s");
  });

  it("keeps the step that failed among those it shows", () => {
    const steps = Array.from({ length: 9 }, (_, at) => ({
      command: String(at),
      tookMs: null,
      state: at < 6 ? ("passed" as const) : at === 6 ? ("failed" as const) : ("waiting" as const),
    }));
    const { steps: shown, more } = shownSteps({ ...passed, steps }, 5);
    expect(shown.map((step) => step.command)).toEqual(["3", "4", "5", "6"]);
    expect(more).toBe(5);
    expect(shownSteps(passed, 5)).toEqual({ steps: passed.steps, more: 0 });
  });
});

describe("Build status", () => {
  it("runs nothing until it is told to", async () => {
    const { core } = fake(NEW, { result: "project", ...project });
    await show("M", { core } as ReturnType<typeof fake>);
    expect(core.builds.view).not.toHaveBeenCalled();
    await press("Add a build");
    type("The project's folder", `"${project.folder}"`);
    type("Its build or test command", project.command);
    await press("Save");
    expect(core.builds.find).toHaveBeenCalledWith(`"${project.folder}"`, project.command);
    expect(load(ID, isProject)).toEqual(project);
    expect(screen.getByText("Not run yet. Press play to run it.")).toBeTruthy();
    expect(core.builds.run).not.toHaveBeenCalled();
    await press(`Run ${project.command}`);
    expect(core.builds.run).toHaveBeenCalledWith(project.folder, project.command);
  });

  it("says what is wrong with a folder or a command, and keeps nothing", async () => {
    for (const [result, words] of [
      ["noFolder", "No such folder on this PC."],
      ["noCommand", "That is not a one-line command."],
    ] as const) {
      await show("L", fake(NEW, { result }));
      await press("Add a build");
      type("The project's folder", "C:\\nowhere");
      type("Its build or test command", "x");
      await press("Save");
      expect(screen.getByText(words)).toBeTruthy();
      expect(load(ID, isProject)).toBeNull();
      cleanup();
    }
  });

  it("follows a run from start to end", async () => {
    save(ID, project);
    const it = fake(build);
    await show("L", it);
    expect(screen.getByText("Build 212")).toBeTruthy();
    expect(screen.getByText("feat/search, started 21:23")).toBeTruthy();
    expect(screen.getByText("Last failure: build 205, Thursday")).toBeTruthy();
    await it.change(running);
    expect(screen.getByText("Build 213")).toBeTruthy();
    await press(`Stop ${project.command}`);
    expect(it.core.builds.stop).toHaveBeenCalledWith(project.folder, project.command);
    expect(it.core.builds.run).not.toHaveBeenCalled();
    await it.change(failing);
    expect(screen.getByText("Failing")).toBeTruthy();
    expect(screen.getByText("Last failure: build 212, today")).toBeTruthy();
    cleanup();
    expect(it.listeners.size).toBe(0);
  });

  it("can't run a project that is gone", async () => {
    save(ID, project);
    await show("S", fake({ ...build, found: false }));
    expect(screen.getByText("Folder missing")).toBeTruthy();
    expect(screen.queryByRole("button", { name: /^Run/ })).toBeNull();
  });

  it("runs from the dock, but not twice", async () => {
    save(ID, project);
    const it = fake(build);
    const core = await show("Dock", it);
    fireEvent.click(screen.getByRole("button", { name: `Build status, fieldnote-web, Passing, build 212. Run ${project.command}` }));
    expect(core.builds.run).toHaveBeenCalledTimes(1);
    await it.change(running);
    fireEvent.click(screen.getByRole("button", { name: "Build status, fieldnote-web, Running, build 213" }));
    expect(core.builds.run).toHaveBeenCalledTimes(1);
  });
});
