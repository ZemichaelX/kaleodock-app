import { act, cleanup, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, WidgetKind, WidgetSize } from "../../ipc/bindings";
import type { OnlineCore } from "./core";
// Written by the core's own test, so these are the shapes it really sends.
import fixture from "./fixtures/github.json";
import { firstToSee } from "./GithubChecks";
import { checksLine, inOrder } from "./GithubPulls";
import type { Pulls } from "./github";
import { curvePath } from "./GithubStars";
import { months } from "./GithubStreak";
import { onlineTile } from "./OnlineTile";
import { OnlineWidget, pruneOnline } from "./OnlineWidget";

const NOW = fixture.checks.updatedMs;
const calendar = { locale: "en-US" } as CalendarView;
const KINDS = ["githubStreak", "githubPulls", "githubChecks", "githubStars"] as const;
const SIZES: WidgetSize[] = ["S", "M", "L"];

type Answers = Record<string, unknown>;

const GOOD: Answers = {
  account: fixture.account,
  githubStreak: fixture.streak,
  githubPulls: fixture.pulls,
  githubRepos: fixture.repos,
  githubChecks: fixture.checks,
  githubStars: fixture.stars,
};

/** A core that answers from `answers`, which a test may change as it goes. */
function fake(answers: Answers = { ...GOOD }) {
  const listeners = new Set<(service: string) => void>();
  const asked: { what: string; [key: string]: unknown }[] = [];
  const core: OnlineCore = {
    ask: vi.fn((text: string) => {
      const question = JSON.parse(text) as { what: string };
      asked.push(question);
      return Promise.resolve(JSON.stringify(answers[question.what] ?? null));
    }),
    listen: (listener) => {
      listeners.add(listener);
      return Promise.resolve(() => {
        listeners.delete(listener);
      });
    },
    takeKeyboard: vi.fn(),
  };
  const changed = () => {
    for (const listener of listeners) listener("github");
  };
  const count = (what: string) => asked.filter((question) => question.what === what).length;
  return { core, asked, answers, changed, count };
}

const draw = (kind: WidgetKind, size: WidgetSize, core: OnlineCore, id = 7) =>
  render(<OnlineWidget id={id} kind={kind} size={size} calendar={calendar} core={core} now={NOW} />);

/** The fixture's reading with other health, or without a value. */
const bad = (reading: { value: unknown }, health: string, empty = false) => ({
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
      const { core, asked, count } = fake({ account: { state: "out", failure: null } });
      draw(kind, size, core);
      fireEvent.click(await screen.findByRole("button", { name: size === "S" ? "Connect" : "Connect GitHub" }));
      expect(count("connect")).toBe(1);
      expect(asked.every(({ what }) => what === "account" || what === "connect")).toBe(true);
      cleanup();
    }
  });

  it("shows the code, opens the page again and can stop", async () => {
    const { core, count } = fake({
      account: { state: "code", code: "WDJB-MJHT", page: "https://github.com/login/device", untilMs: NOW },
    });
    draw("githubPulls", "M", core);
    expect(await screen.findByText("WDJB-MJHT")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Open the page again" }));
    fireEvent.click(screen.getByRole("button", { name: "Stop connecting GitHub" }));
    expect(count("openCode")).toBe(1);
    expect(count("leave")).toBe(1);
  });

  it("goes from connecting to the widget as the core says so", async () => {
    const { core, answers, changed } = fake({ ...GOOD, account: { state: "asking" } });
    draw("githubStreak", "S", core);
    const button = await screen.findByRole("button", { name: "Connecting" });
    expect((button as HTMLButtonElement).disabled).toBe(true);
    answers.account = { state: "in" };
    act(changed);
    expect(await screen.findByText("day streak")).toBeTruthy();
  });

  it.each([
    ["denied", "Cancelled in the browser. Nothing was connected."],
    ["expired", "The code ran out. Get a new one."],
    ["offline", "GitHub not reached. Check your connection."],
    ["refused", "GitHub did not finish the sign-in."],
  ])("says why a try failed: %s", async (failure, words) => {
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
    const { core, count } = fake({ account: { state: "ended" } });
    draw("githubChecks", "M", core);
    expect(await screen.findByText("Your GitHub sign-in ended. Connect again.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Connect GitHub" }));
    expect(count("connect")).toBe(1);
  });
});

describe("the readings", () => {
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

  it("pull requests: a row opens its page", async () => {
    const { core, asked } = fake();
    draw("githubPulls", "M", core);
    fireEvent.click(await screen.findByRole("button", { name: /Saved searches/ }));
    expect(asked).toContainEqual({ what: "open", url: fixture.pulls.value.review[0]?.url });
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
    const { core, asked, answers } = fake();
    answers.githubRepos = {
      ...fixture.repos,
      value: [...fixture.repos.value, { name: "note-scripts", fullName: "mara-builds/note-scripts", branch: "trunk" }],
    };
    draw("githubChecks", "S", core, 12);
    expect(await screen.findByText("Running")).toBeTruthy();
    expect(asked).toContainEqual({ what: "githubChecks", repo: "mara-builds/fieldnote-site", branch: "main" });
    fireEvent.click(screen.getByRole("button", { name: "CI, main. Choose another repository" }));
    fireEvent.click(await screen.findByRole("option", { name: "note-scripts" }));
    expect(await screen.findByText("CI, trunk")).toBeTruthy();
    expect(asked).toContainEqual({ what: "githubChecks", repo: "mara-builds/note-scripts", branch: "trunk" });
    // Kept for the next start, and for the dock's tile.
    cleanup();
    draw("githubChecks", "S", core, 12);
    expect(await screen.findByText("CI, trunk")).toBeTruthy();
    // Forgotten with the widget.
    pruneOnline([]);
    expect(window.localStorage.length).toBe(0);
  });

  it("CI: a branch where nothing ran says so", async () => {
    const { core } = fake({ ...GOOD, githubChecks: { ...fixture.checks, value: { runs: [], steps: [] } } });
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
    const { core, count } = fake();
    draw("githubStars", "M", core);
    await screen.findByText("2,431");
    fireEvent.click(screen.getByRole("button", { name: "Stars. Your GitHub account" }));
    fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
    await waitFor(() => {
      expect(count("leave")).toBe(1);
    });
  });
});

describe("when GitHub doesn't answer", () => {
  const OF: Record<(typeof KINDS)[number], { value: unknown }> = {
    githubStreak: fixture.streak,
    githubPulls: fixture.pulls,
    githubChecks: fixture.checks,
    githubStars: fixture.stars,
  };

  it.each(KINDS)("%s keeps the last reading and says how old it is", async (kind) => {
    for (const [health, words] of [
      ["offline", "Offline, 2 h old"],
      ["limited", "On hold, 2 h old"],
      ["refused", "No answer, 2 h old"],
    ] as const) {
      for (const size of SIZES) {
        const { core } = fake({ ...GOOD, [kind]: bad(OF[kind], health) });
        draw(kind, size, core);
        expect(await screen.findByText(words)).toBeTruthy();
        cleanup();
      }
    }
  });

  it.each(KINDS)("%s without a reading says what is wrong", async (kind) => {
    for (const [health, words] of [
      ["waiting", "Reading GitHub"],
      ["offline", "GitHub not reached. Trying again soon."],
      ["limited", "GitHub asked us to slow down. Trying again later."],
      ["refused", "GitHub had a problem. Trying again soon."],
    ] as const) {
      const { core } = fake({ ...GOOD, [kind]: bad(OF[kind], health, true) });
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
    const { core, count, answers } = fake();
    answers.githubPulls = { ...fixture.pulls, nextMs: NOW + 180_000 };
    draw("githubPulls", "S", core);
    await settle();
    await settle();
    expect(count("githubPulls")).toBe(1);
    await act(() => vi.advanceTimersByTimeAsync(179_000));
    expect(count("githubPulls")).toBe(1);
    answers.githubPulls = { ...fixture.pulls, nextMs: NOW + 360_000 };
    await act(() => vi.advanceTimersByTimeAsync(2_000));
    expect(count("githubPulls")).toBe(2);

    const visible = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    await act(() => vi.advanceTimersByTimeAsync(3_600_000));
    expect(count("githubPulls")).toBe(2);
    visible.mockReturnValue("visible");
    act(() => {
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await settle();
    expect(count("githubPulls")).toBe(3);
    visible.mockRestore();
  });

  it("never asks in a tight loop, whatever the core answers", async () => {
    vi.useFakeTimers({ now: NOW });
    const { core, count } = fake({ ...GOOD, githubStreak: { ...fixture.streak, nextMs: 0 } });
    draw("githubStreak", "S", core);
    await settle();
    await settle();
    await act(() => vi.advanceTimersByTimeAsync(60_000));
    expect(count("githubStreak")).toBeLessThanOrEqual(13);
  });

  it("asks at once when Windows is back online", async () => {
    const { core, count } = fake();
    draw("githubStreak", "S", core);
    await screen.findByText("day streak");
    act(() => {
      window.dispatchEvent(new Event("online"));
    });
    await waitFor(() => {
      expect(count("githubStreak")).toBe(2);
    });
    expect(count("backOnline")).toBe(1);
  });

  it("stops when the widget goes", async () => {
    vi.useFakeTimers({ now: NOW });
    const { core, count } = fake();
    const { unmount } = draw("githubStreak", "S", core);
    await settle();
    await settle();
    unmount();
    await act(() => vi.advanceTimersByTimeAsync(24 * 3_600_000));
    expect(count("githubStreak")).toBe(1);
  });
});

describe("the dock's tiles", () => {
  const tile = (kind: WidgetKind, core: OnlineCore) => {
    const use = onlineTile(kind);
    if (!use) throw new Error(`${kind} has no tile`);
    return renderHook(() => use({ id: 7, core }));
  };

  it.each([
    ["githubStreak", "GitHub streak, 3 days"],
    ["githubPulls", "Pull requests, 2 to review"],
    ["githubChecks", "fieldnote-site, main: Running"],
    ["githubStars", "fieldnote-site, 2,431 stars"],
  ] as const)("%s reads as %s", async (kind, label) => {
    const { result } = tile(kind, fake().core);
    await waitFor(() => {
      expect(result.current.label).toBe(label);
    });
  });

  it("offers to connect, then shows the code", async () => {
    const { core, answers, changed, count } = fake({ account: { state: "out", failure: null } });
    const { result } = tile("githubStreak", core);
    await waitFor(() => {
      expect(result.current.label).toBe("Connect GitHub");
    });
    result.current.press?.();
    expect(count("connect")).toBe(1);
    answers.account = { state: "code", code: "WDJB-MJHT", page: "", untilMs: NOW };
    act(changed);
    await waitFor(() => {
      expect(result.current.label).toBe("Type WDJB-MJHT on GitHub's page in your browser");
    });
  });

  it("has none for a kind that isn't drawn", () => {
    expect(onlineTile("date")).toBeNull();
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
    const pulls = fixture.pulls.value as Pulls;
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
