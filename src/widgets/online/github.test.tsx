import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type {
  CalendarView,
  GithubChecks_Serialize as GithubChecks,
  GithubPulls,
  GithubRepo,
  GithubStars_Serialize as GithubStars,
  GithubStreak,
  OnlineHealth,
  WidgetSize,
} from "../../ipc/bindings";
import type { Account, Failure } from "./Connect";
import type { OnlineCore, Reading } from "./core";
// Written by the commands' own test (src-tauri/src/online/github.rs), so
// these are the shapes they really send.
import fixture from "./fixtures/github.json";
import { firstToSee } from "./ChecksWidget";
import { checksLine, inOrder } from "./PullsWidget";
import { curvePath } from "./StarsWidget";
import { months } from "./StreakWidget";
import type { GithubCore } from "./github";
import { quietOnlineCore } from "./quiet";
import { OnlineFace, pruneOnline } from "./registry";
import { OnlineTile } from "./tiles";
import type { OnlineKind } from "./kinds";

const NOW = fixture.checks.updatedMs;
const calendar = { locale: "en-US", hour12: true } as CalendarView;
const KINDS = ["githubStreak", "githubPulls", "githubChecks", "githubStars"] as const;
const SIZES: WidgetSize[] = ["S", "M", "L"];

const GOOD = {
  account: fixture.account as Account,
  streak: fixture.streak as Reading<GithubStreak>,
  pulls: fixture.pulls as Reading<GithubPulls>,
  repos: fixture.repos as Reading<GithubRepo[]>,
  checks: fixture.checks as Reading<GithubChecks>,
  branches: fixture.branches as Reading<string[]>,
  stars: fixture.stars as Reading<GithubStars>,
};

/** A core that answers from `answers`, which a test may change as it goes. */
function fake(start: Partial<typeof GOOD> = {}) {
  const answers = { ...GOOD, ...start };
  const listeners = new Set<(account: Account) => void>();
  const github = {
    account: vi.fn(() => Promise.resolve(answers.account)),
    onAccount: (listener: (account: Account) => void) => {
      listeners.add(listener);
      return Promise.resolve(() => {
        listeners.delete(listener);
      });
    },
    connect: vi.fn(),
    disconnect: vi.fn(),
    openCode: vi.fn(),
    open: vi.fn(),
    backOnline: vi.fn(() => Promise.resolve()),
    streak: vi.fn(() => Promise.resolve(answers.streak)),
    pulls: vi.fn(() => Promise.resolve(answers.pulls)),
    repos: vi.fn(() => Promise.resolve(answers.repos)),
    checks: vi.fn<GithubCore["checks"]>(() => Promise.resolve(answers.checks)),
    branches: vi.fn(() => Promise.resolve(answers.branches)),
    stars: vi.fn(() => Promise.resolve(answers.stars)),
  };
  const changed = (account: Account) => {
    for (const listener of listeners) listener(account);
  };
  return { core: { ...quietOnlineCore, github }, github, answers, changed };
}

const draw = (kind: OnlineKind, size: WidgetSize, core: OnlineCore, id = 7) =>
  render(<OnlineFace id={id} kind={kind} size={size} calendar={calendar} core={core} now={NOW} />);

/** The fixture's reading with other health, or without a value. */
const bad = <T,>(reading: Reading<T>, health: OnlineHealth, empty = false): Reading<T> => ({
  ...reading,
  health,
  updatedMs: empty ? 0 : NOW - 2 * 3_600_000,
  value: empty ? null : reading.value,
});

beforeEach(() => {
  window.localStorage.clear();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("before GitHub is connected", () => {
  it.each(KINDS)("%s asks to connect at every size, and reads nothing", async (kind) => {
    for (const size of SIZES) {
      const { core, github } = fake({ account: { state: "out", failure: null } });
      draw(kind, size, core);
      fireEvent.click(await screen.findByRole("button", { name: size === "S" ? "Connect" : "Connect GitHub" }));
      expect(github.connect).toHaveBeenCalledTimes(1);
      for (const read of [github.streak, github.pulls, github.repos, github.checks, github.stars]) {
        expect(read).not.toHaveBeenCalled();
      }
      cleanup();
    }
  });

  it("shows the code, opens the page again and can stop", async () => {
    const { core, github } = fake({
      account: { state: "code", code: "WDJB-MJHT", page: "https://github.com/login/device", untilMs: NOW },
    });
    draw("githubPulls", "M", core);
    expect(await screen.findByText("WDJB-MJHT")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Open the page again" }));
    fireEvent.click(screen.getByRole("button", { name: "Stop connecting GitHub" }));
    expect(github.openCode).toHaveBeenCalledTimes(1);
    expect(github.disconnect).toHaveBeenCalledTimes(1);
  });

  it("goes from connecting to the widget as the core says so", async () => {
    const { core, changed } = fake({ account: { state: "asking" } });
    draw("githubStreak", "S", core);
    const button = await screen.findByRole("button", { name: "Connecting" });
    expect(button.getAttribute("aria-disabled")).toBe("true");
    expect((button as HTMLButtonElement).disabled).toBe(false);
    act(() => {
      changed({ state: "in" });
    });
    expect(await screen.findByText("day streak")).toBeTruthy();
  });

  it.each([
    ["denied", "Cancelled in the browser. Nothing was connected."],
    ["expired", "The sign-in ran out of time. Try again."],
    ["offline", "Can’t reach GitHub. Check your connection."],
    ["refused", "GitHub did not finish the sign-in."],
  ] as [Failure, string][])("says why a try failed: %s", async (failure, words) => {
    const { core } = fake({ account: { state: "out", failure } });
    draw("githubStars", "M", core);
    expect((await screen.findByRole("status")).textContent).toBe(words);
    expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
  });

  it("has nothing to press in a build without the app's ID", async () => {
    const { core } = fake({ account: { state: "out", failure: "notSetUp" } });
    draw("githubStars", "L", core);
    expect(await screen.findByText("GitHub sign-in is not set up in this build.")).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("asks to connect again when the sign-in ended", async () => {
    const { core, github } = fake({ account: { state: "ended" } });
    draw("githubChecks", "M", core);
    expect(await screen.findByText("Your GitHub sign-in ended. Connect again.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Connect GitHub" }));
    expect(github.connect).toHaveBeenCalledTimes(1);
  });
});

/** What Narrator reads of the buttons, in order. */
const names = () => screen.getAllByRole("button").map((button) => button.getAttribute("aria-label"));

describe("the readings", () => {
  it("reads each row as a phrase", async () => {
    const { core } = fake();
    draw("githubPulls", "L", core);
    await screen.findByText("Saved searches");
    expect(names().slice(1)).toEqual([
      "Saved searches, #142, fieldnote-site, 4 comments, Passing",
      "Pricing page copy, #137, fieldnote-site, 1 comment, Running",
    ]);
    cleanup();
    draw("githubPulls", "M", core);
    await screen.findByText("Saved searches");
    expect(names().slice(1)).toEqual([
      "Saved searches, #142, fieldnote-site, Passing",
      "Pricing page copy, #137, fieldnote-site, Running",
    ]);
    cleanup();
    draw("githubChecks", "L", core);
    await screen.findByText(/^Run \d+ on main$/);
    expect(names().slice(1)).toEqual(["Run 419 on main: Add saved searches, started 3 min ago. Open it on GitHub"]);
    cleanup();
    draw("githubStars", "L", core);
    await screen.findAllByText("2,431");
    expect(names().slice(1)).toEqual([
      "fieldnote-site, 2,431 stars, 2 this week",
      "fieldnote-icons, 612 stars, 1 this week",
      "note-scripts, 208 stars, none this week",
    ]);
  });

  it("counts one comment as one", async () => {
    const [first] = fixture.pulls.value.review;
    if (!first) throw new Error("the fixture has no pull request");
    const review = [{ ...first, comments: 1 }] as GithubPulls["review"];
    const { core } = fake({ pulls: { ...GOOD.pulls, value: { ...(fixture.pulls.value as GithubPulls), review } } });
    draw("githubPulls", "L", core);
    expect(await screen.findByRole("button", { name: /, 1 comment, / })).toBeTruthy();
  });

  it("streak: days in a row, the best and the squares", async () => {
    const { core } = fake();
    draw("githubStreak", "L", core);
    expect(await screen.findByText("mara-builds")).toBeTruthy();
    expect(screen.getByText("3 days")).toBeTruthy();
    expect(screen.getByText("4 days")).toBeTruthy();
    expect(screen.getByText("1,284")).toBeTruthy();
    const grid = screen.getByRole("img", { name: /Contributions in the last 24 weeks/ });
    expect(grid.querySelectorAll("rect")).toHaveLength(fixture.streak.value.days.length);
  });

  it("pull requests: leaves the drafts out where the numbers are long", async () => {
    const { core, answers } = fake();
    draw("githubPulls", "S", core);
    expect(await screen.findByText(/open, \d+ drafts?$/)).toBeTruthy();
    cleanup();
    answers.pulls = { ...fixture.pulls, value: { ...fixture.pulls.value, reviewCount: 1000, mineCount: 1000, drafts: 1000 } } as typeof answers.pulls;
    draw("githubPulls", "S", core);
    expect(await screen.findByText("1,000 open")).toBeTruthy();
  });

  it("pull requests: a row opens its page", async () => {
    const { core, github } = fake();
    draw("githubPulls", "M", core);
    fireEvent.click(await screen.findByRole("button", { name: /Saved searches/ }));
    expect(github.open).toHaveBeenCalledWith(fixture.pulls.value.review[0]?.url);
    expect(screen.getByText("2 to review")).toBeTruthy();
    expect(screen.getByText("4 more: Fix filter chip spacing")).toBeTruthy();
  });

  it("pull requests: the tabs swap the lists, by arrow keys too", async () => {
    const { core } = fake();
    draw("githubPulls", "L", core);
    expect(await screen.findByText("Saved searches")).toBeTruthy();
    expect(screen.getByText("Checks: 1 passing, 1 running")).toBeTruthy();
    fireEvent.keyDown(screen.getByRole("radiogroup"), { key: "ArrowRight" });
    expect(screen.queryByText("Saved searches")).toBeNull();
    expect(screen.getByText("Dark mode timing")).toBeTruthy();
    expect(screen.getByRole("radio", { name: "Mine" }).getAttribute("aria-checked")).toBe("true");
    expect(document.activeElement?.textContent).toBe("Mine");
  });

  it("CI: watches the last pushed repository until one is picked", async () => {
    const { core, github, answers } = fake();
    answers.repos = {
      ...GOOD.repos,
      value: [...fixture.repos.value, { name: "note-scripts", fullName: "mara-builds/note-scripts", branch: "trunk" }],
    };
    draw("githubChecks", "S", core, 12);
    expect(await screen.findByText("Running")).toBeTruthy();
    expect(github.checks).toHaveBeenCalledWith("mara-builds/fieldnote-site", "main");
    fireEvent.click(screen.getByRole("button", { name: "CI, main. Choose another repository" }));
    fireEvent.click(await screen.findByRole("option", { name: "note-scripts" }));
    expect(await screen.findByText("CI, trunk")).toBeTruthy();
    expect(github.checks).toHaveBeenCalledWith("mara-builds/note-scripts", "trunk");
    // Kept for the next start, and for the dock's tile.
    cleanup();
    draw("githubChecks", "S", core, 12);
    expect(await screen.findByText("CI, trunk")).toBeTruthy();
    // Forgotten with the widget.
    pruneOnline([], []);
    expect(window.localStorage.length).toBe(0);
  });

  it("CI: a branch where nothing ran says so", async () => {
    const { core } = fake({ checks: { ...GOOD.checks, value: { runs: [], steps: [] } } });
    draw("githubChecks", "M", core);
    expect(await screen.findByText("Nothing has run on main yet")).toBeTruthy();
  });

  it("stars: the count, the week and the curve", async () => {
    const { core } = fake();
    draw("githubStars", "L", core);
    expect(await screen.findAllByText("2,431")).toHaveLength(2);
    expect(screen.getByText("3 this month")).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: "1Y" }));
    // A curve shorter than its year says how far back it goes.
    expect(screen.getByText("3 in 10 days")).toBeTruthy();
  });

  it("signs out from the card behind the heading", async () => {
    const { core, github } = fake();
    draw("githubStars", "M", core);
    await screen.findByText("2,431");
    fireEvent.click(screen.getByRole("button", { name: "Stars. Your GitHub account" }));
    fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
    await waitFor(() => {
      expect(github.disconnect).toHaveBeenCalledTimes(1);
    });
  });
});

describe("when GitHub doesn't answer", () => {
  /** Every reading in the same trouble, but for the list a repository is picked from. */
  const trouble = (health: OnlineHealth, empty = false): Partial<typeof GOOD> => ({
    streak: bad(GOOD.streak, health, empty),
    pulls: bad(GOOD.pulls, health, empty),
    checks: bad(GOOD.checks, health, empty),
    stars: bad(GOOD.stars, health, empty),
  });

  it.each(KINDS)("%s keeps the last reading and says how old it is", async (kind) => {
    for (const [health, words] of [
      ["offline", "No answer, 2 h old"],
      ["limited", "On hold, 2 h old"],
      ["refused", "No answer, 2 h old"],
    ] as const) {
      for (const size of SIZES) {
        const { core } = fake(trouble(health));
        draw(kind, size, core);
        expect(await screen.findByText(words)).toBeTruthy();
        cleanup();
      }
    }
  });

  it.each(KINDS)("%s without a reading says what is wrong", async (kind) => {
    for (const [health, words] of [
      ["waiting", "Reading GitHub"],
      ["offline", "Can’t reach GitHub. Trying again soon."],
      ["limited", "GitHub asked us to slow down. Trying again later."],
      ["refused", "GitHub had a problem. Trying again soon."],
    ] as const) {
      const { core } = fake(trouble(health, true));
      draw(kind, "S", core);
      expect(await screen.findByText(words)).toBeTruthy();
      cleanup();
    }
  });
});

describe("asking gently", () => {
  const settle = () => act(() => vi.advanceTimersByTimeAsync(0));

  it("asks again when the core says, and not while hidden", async () => {
    vi.useFakeTimers({ now: NOW });
    const { core, github, answers } = fake();
    answers.pulls = { ...GOOD.pulls, nextMs: NOW + 180_000 };
    draw("githubPulls", "S", core);
    await settle();
    await settle();
    expect(github.pulls).toHaveBeenCalledTimes(1);
    await act(() => vi.advanceTimersByTimeAsync(179_000));
    expect(github.pulls).toHaveBeenCalledTimes(1);
    answers.pulls = { ...GOOD.pulls, nextMs: NOW + 360_000 };
    await act(() => vi.advanceTimersByTimeAsync(2_000));
    expect(github.pulls).toHaveBeenCalledTimes(2);

    const visible = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    await act(() => vi.advanceTimersByTimeAsync(3_600_000));
    expect(github.pulls).toHaveBeenCalledTimes(2);
    visible.mockReturnValue("visible");
    act(() => {
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await settle();
    expect(github.pulls).toHaveBeenCalledTimes(3);
    visible.mockRestore();
  });

  it("never asks in a tight loop, whatever the core answers", async () => {
    vi.useFakeTimers({ now: NOW });
    const { core, github } = fake({ streak: { ...GOOD.streak, nextMs: 0 } });
    draw("githubStreak", "S", core);
    await settle();
    await settle();
    await act(() => vi.advanceTimersByTimeAsync(60_000));
    expect(github.streak.mock.calls.length).toBeLessThanOrEqual(13);
  });

  it("asks at once when Windows is back online", async () => {
    const { core, github } = fake();
    draw("githubStreak", "S", core);
    await screen.findByText("day streak");
    act(() => {
      window.dispatchEvent(new Event("online"));
    });
    await waitFor(() => {
      expect(github.streak).toHaveBeenCalledTimes(2);
    });
    expect(github.backOnline).toHaveBeenCalledTimes(1);
  });

  it("stops when the widget goes", async () => {
    vi.useFakeTimers({ now: NOW });
    const { core, github } = fake();
    const { unmount } = draw("githubStreak", "S", core);
    await settle();
    await settle();
    unmount();
    await act(() => vi.advanceTimersByTimeAsync(24 * 3_600_000));
    expect(github.streak).toHaveBeenCalledTimes(1);
  });
});

describe("the dock's tiles", () => {
  const tile = (kind: OnlineKind, core: OnlineCore) =>
    render(
      <OnlineTile
        calendar={calendar}
        kind={kind}
        id={7}
        now={NOW}
        core={core}
        frame={({ label, onPress, children }) => (
          <button type="button" aria-label={label} onClick={onPress}>
            {children}
          </button>
        )}
      />,
    );

  it.each([
    ["githubStreak", "GitHub streak, 3 days"],
    ["githubPulls", "Pull requests, 2 to review"],
    ["githubChecks", "fieldnote-site, main: Running"],
    ["githubStars", "fieldnote-site, 2,431 stars"],
  ] as const)("%s reads as %s", async (kind, label) => {
    tile(kind, fake().core);
    expect(await screen.findByRole("button", { name: label })).toBeTruthy();
  });

  it("offers to connect, then shows the code", async () => {
    const { core, github, changed } = fake({ account: { state: "out", failure: null } });
    tile("githubStreak", core);
    fireEvent.click(await screen.findByRole("button", { name: "Connect GitHub" }));
    expect(github.connect).toHaveBeenCalledTimes(1);
    act(() => {
      changed({ state: "code", code: "WDJB-MJHT", page: "", untilMs: NOW });
    });
    fireEvent.click(screen.getByRole("button", { name: "Type WDJB-MJHT on GitHub's page in your browser" }));
    expect(github.openCode).toHaveBeenCalledTimes(1);
  });
});

describe("the small sums", () => {
  it("drops passed steps first when there is no room", () => {
    const step = (name: string, check: "passed" | "failed" | "running") => ({ name, check, seconds: 1 });
    const steps = [step("a", "passed"), step("b", "passed"), step("c", "failed"), step("d", "running"), step("e", "passed")];
    expect(firstToSee(steps, 3).map(({ name }) => name)).toEqual(["c", "d", "e"]);
    expect(firstToSee(steps, 9)).toHaveLength(5);
  });

  it("lists a pull request once when it is in both lists", () => {
    const pulls = fixture.pulls.value as GithubPulls;
    expect(inOrder({ ...pulls, mine: [...pulls.review, ...pulls.mine] })).toHaveLength(4);
    expect(checksLine([])).toBe("No checks on these");
  });

  it("names a month over the first week that starts in it, with room for the name", () => {
    const days = Array.from({ length: 24 * 7 }, (_, at) => ({
      date: new Date(Date.UTC(2026, 6, 12) + at * 86_400_000).toISOString().slice(0, 10),
      count: 0,
      level: 0,
    }));
    const found = months(days, "en-US");
    expect(found.map(({ name }) => name)).toEqual(["Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]);
    found.slice(1).forEach(({ column }, at) => {
      expect(column - (found[at]?.column ?? 0)).toBeGreaterThanOrEqual(3);
    });
  });

  it("keeps the curve inside its box, flat or not", () => {
    expect(curvePath([5, 5, 5], 100, 40).line).toBe("M0.0,39.0L50.0,39.0L100.0,39.0");
    expect(curvePath([0, 10], 100, 40).line).toBe("M0.0,39.0L100.0,2.0");
    expect(curvePath([3], 100, 40).line).toBe("");
  });
});
