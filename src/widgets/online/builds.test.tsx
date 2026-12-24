import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, GithubChecks_Serialize as Checks, GithubRepo, WidgetSize } from "../../ipc/bindings";
import { story } from "./builds";
import type { Account } from "./Connect";
import type { Reading } from "./core";
import { BUILD_NOW as NOW, failing, passing, repo, running } from "./fixtures/builds";
import { load, save } from "./keep";
import { quietOnlineCore } from "./quiet";
import { OnlineFace } from "./registry";
import { OnlineTile } from "./tiles";

const ID = 6;
const calendar = { locale: "en-GB", hour12: false } as CalendarView;
const SIZES: WidgetSize[] = ["S", "M", "L"];

function reading<T>(value: T | null, health: Reading<T>["health"] = "good", updatedMs = NOW): Reading<T> {
  return { value, health, updatedMs: value === null ? 0 : updatedMs, nextMs: NOW + 3_600_000 };
}

function fake(checks: Reading<Checks> = reading(passing), account: Account = { state: "in" }) {
  const repos: GithubRepo[] = [
    { ...repo, branch: "main" },
    { name: "fieldnote-api", fullName: "mara-builds/fieldnote-api", branch: "trunk" },
  ];
  const github = {
    ...quietOnlineCore.github,
    account: () => Promise.resolve(account),
    connect: vi.fn(),
    open: vi.fn<(url: string) => void>(),
    repos: vi.fn(() => Promise.resolve(reading(repos))),
    branches: vi.fn<(repo: string) => Promise<Reading<string[]>>>(() =>
      Promise.resolve(reading(["feat/search", "main"])),
    ),
    checks: vi.fn<(repo: string, branch: string) => Promise<Reading<Checks>>>(() => Promise.resolve(checks)),
  };
  return { ...quietOnlineCore, github };
}

async function show(size: WidgetSize | "Dock", core = fake()) {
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
  await act(() => Promise.resolve());
  return core;
}

const press = async (name: string | RegExp, role = "button") => {
  await act(async () => {
    fireEvent.click(screen.getByRole(role, { name }));
    await Promise.resolve();
  });
  await act(() => Promise.resolve());
};

beforeEach(() => {
  window.localStorage.clear();
});
afterEach(cleanup);

describe("Build status", () => {
  it.each([...SIZES, "Dock"] as const)("asks to connect at %s, and reads nothing", async (size) => {
    save(ID, repo);
    const core = await show(size, fake(reading(passing), { state: "out", failure: null }));
    await press(/^Connect/u);
    expect(core.github.connect).toHaveBeenCalledTimes(1);
    expect(core.github.checks).not.toHaveBeenCalled();
  });

  it("follows a repo and branch the user picks, the default branch first", async () => {
    const core = await show("L");
    expect(core.github.checks).not.toHaveBeenCalled();
    await press("Pick a repo");
    await press("fieldnote-web", "option");
    expect(core.github.branches).toHaveBeenCalledWith("mara-builds/fieldnote-web");
    expect(screen.getAllByRole("option").map((option) => option.textContent)).toEqual(["main (default)", "feat/search"]);
    await press("feat/search", "option");
    expect(core.github.checks).toHaveBeenCalledWith("mara-builds/fieldnote-web", "feat/search");
    expect(load(ID, (value): value is GithubRepo => value !== null)).toEqual(repo);
    expect(screen.getByText("Build 212")).toBeTruthy();
  });

  it("reads the build as a phrase", async () => {
    save(ID, repo);
    await show("M");
    expect(screen.getByRole("button", { name: /^Build 212 on feat\/search\. Took 1m 48s, started .*\d\. Open it on GitHub$/ })).toBeTruthy();
    cleanup();
    await show("L");
    expect(screen.getByRole("button", { name: /^Build 212 on feat\/search, started .*\d\. Open it on GitHub$/ })).toBeTruthy();
  });

  it("still offers the default branch when the others don't come", async () => {
    const core = fake();
    core.github.branches.mockResolvedValue(reading<string[]>(null, "offline"));
    await show("M", core);
    await press("Pick a repo");
    await press("fieldnote-api", "option");
    await press("trunk (default)", "option");
    expect(core.github.checks).toHaveBeenCalledWith("mara-builds/fieldnote-api", "trunk");
  });

  it("shows Figma's figures", async () => {
    save(ID, repo);
    await show("S");
    expect(screen.getByText("Passing")).toBeTruthy();
    expect(screen.getByText("Build 212, 1m 48s")).toBeTruthy();
    cleanup();
    await show("M");
    expect(screen.getByText("Build 212 on feat/search")).toBeTruthy();
    expect(screen.getByText("Took 1m 48s, started 21:23")).toBeTruthy();
    expect(screen.getByText("Last 10 builds")).toBeTruthy();
    cleanup();
    await show("L");
    expect(screen.getByText("feat/search, started 21:23")).toBeTruthy();
    expect(screen.getByText("Type check")).toBeTruthy();
    expect(screen.getByText("Total 1m 48s")).toBeTruthy();
    expect(screen.getByText("Last failure: build 205, Thursday")).toBeTruthy();
    expect(document.querySelectorAll('.kd-on-recent > [data-check="passed"]')).toHaveLength(9);
  });

  it.each(SIZES)("says what is running and what failed at %s", async (size) => {
    save(ID, repo);
    await show(size, fake(reading(running)));
    expect(screen.getAllByText("Running").length).toBeGreaterThan(0);
    cleanup();
    await show(size, fake(reading(failing)));
    expect(screen.getByText("Failing")).toBeTruthy();
  });

  it("tells the story in one line", () => {
    expect(story(running, "21:26")).toBe("At Lint, started 21:26");
    expect(story(failing, "21:23")).toBe("Tests failed after 1m 48s");
    expect(story({ ...failing, steps: [] }, "21:23")).toBe("It failed after 1m 48s");
    expect(story({ runs: [], steps: [] }, "")).toBe("");
  });

  it("opens the run on GitHub, from the desktop and the dock", async () => {
    save(ID, repo);
    for (const size of [...SIZES, "Dock"] as const) {
      const core = await show(size);
      await press(/build 212/iu);
      expect(core.github.open).toHaveBeenCalledWith(passing.runs[0]?.url);
      cleanup();
    }
  });

  it.each(SIZES)("says when there is nothing to show at %s", async (size) => {
    save(ID, repo);
    await show(size, fake(reading({ runs: [], steps: [] })));
    expect(screen.getByRole("status").textContent).toBe("No builds on feat/search yet.");
    cleanup();
    await show(size, fake(reading<Checks>(null, "offline")));
    expect(screen.getByRole("status").textContent).toBe("Can’t reach GitHub. Trying again soon.");
    cleanup();
    await show(size, fake(reading<Checks>(null, "limited")));
    expect(screen.getByRole("status").textContent).toContain("slow down");
  });

  it("drops the old builds of a repo it may no longer see, and can pick another", async () => {
    save(ID, repo);
    await show("M", fake(reading(passing, "missing")));
    expect(screen.queryByText("Passing")).toBeNull();
    expect(screen.getByRole("status").textContent).toContain("fieldnote-web is gone, or this sign-in can't see it.");
    await press(/^Build status, fieldnote-web/u);
    expect(screen.getAllByRole("option")).toHaveLength(2);
    cleanup();
    const core = await show("Dock", fake(reading(passing, "missing")));
    await press("Build status, fieldnote-web, no access");
    expect(core.github.open).not.toHaveBeenCalled();
  });

  it("keeps the last builds while offline, and says how old they are", async () => {
    save(ID, repo);
    for (const size of SIZES) {
      await show(size, fake(reading(passing, "offline", NOW - 2 * 3_600_000)));
      expect(screen.getByText("No answer, 2 h old")).toBeTruthy();
      cleanup();
    }
  });

  it("follows the desktop's pick in the dock", async () => {
    await show("Dock");
    expect(screen.getByText("Pick a repo")).toBeTruthy();
    await act(async () => {
      save(ID, repo);
      window.dispatchEvent(new StorageEvent("storage", { key: `kaleo.online.${String(ID)}` }));
      await Promise.resolve();
    });
    await act(() => Promise.resolve());
    expect(screen.getByRole("button", { name: "Build status, fieldnote-web, feat/search: Passing, build 212" })).toBeTruthy();
  });
});
