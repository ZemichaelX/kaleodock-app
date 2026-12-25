// What the online widgets and their tiles do with no network, a slow one, a
// service in trouble and a wrong clock: say what is wrong, and never show an
// old figure as a new one.
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { useOnline } from "./core";
import type { OnlineCore, Reading } from "./core";
import type { OnlineKind } from "./kinds";
import { sampleOnlineCore } from "./sample";
import { NEW_YORK, savePlace } from "../weather";
import { OnlineTile } from "./tiles";
import { missing, stale, told } from "./words";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const NOW = new Date(2026, 11, 21, 15, 0).getTime();
const calendar = { locale: "en-GB", hour12: false } as CalendarView;

const read = (change: Partial<Reading<string>> = {}): Reading<string> => ({
  value: "x",
  updatedMs: NOW,
  health: "good",
  nextMs: NOW + 5 * MINUTE,
  ...change,
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.useRealTimers();
  window.localStorage.clear();
});

beforeEach(() => {
  savePlace(30, NEW_YORK);
});

describe("the words", () => {
  it("say why and how old", () => {
    const old = { updatedMs: NOW - 2 * HOUR };
    expect(stale(read(), NOW)).toBeNull();
    expect(stale(read({ ...old, health: "offline" }), NOW)).toBe("No answer, 2 h old");
    expect(stale(read({ ...old, health: "limited" }), NOW)).toBe("On hold, 2 h old");
    expect(stale(read({ ...old, health: "refused" }), NOW)).toBe("No answer, 2 h old");
    expect(stale(read({ ...old, health: "changed" }), NOW)).toBe("Update due, 2 h old");
    expect(stale(read({ updatedMs: NOW - 73 * HOUR, health: "old" }), NOW)).toBe("3 d old");
    expect(missing("GitHub", read({ value: null, health: "changed" }))).toBe(
      "GitHub changed its answers. Kaleo Dock needs an update.",
    );
  });

  it("say that the PC is offline only when it is, and else who doesn't answer", () => {
    const never = read({ value: null, updatedMs: 0, health: "offline" });
    const old = read({ updatedMs: NOW - 2 * HOUR, health: "offline" });
    expect(missing("MET Norway", never)).toBe("Can’t reach MET Norway. Trying again soon.");
    expect(missing("The ECB", never)).toBe("Can’t reach the ECB. Trying again soon.");
    expect(told(never, NOW)?.short).toBe("No answer");
    vi.spyOn(navigator, "onLine", "get").mockReturnValue(false);
    expect(missing("MET Norway", never)).toBe("This PC is offline. It updates once you’re back online.");
    expect(told(never, NOW)?.short).toBe("Offline");
    expect(stale(old, NOW)).toBe("Offline, 2 h old");
    // A service that had a problem did so before the PC went offline.
    expect(missing("GitHub", { ...never, health: "refused" })).toBe("GitHub had a problem. Trying again soon.");
  });

  it("call a good reading old once its time is long past", () => {
    const slept = read({ updatedMs: NOW - 8 * HOUR, nextMs: NOW - 7 * HOUR });
    expect(stale(slept, NOW)).toBe("8 h old");
    expect(told(slept, NOW)).toEqual({ short: "8 h old", long: "8 h old" });
    // Due this minute is no news.
    expect(stale(read({ nextMs: NOW - MINUTE }), NOW)).toBeNull();
  });

  it("never call a reading from the future a fresh one", () => {
    const ahead = read({ updatedMs: NOW + 3 * HOUR, health: "offline" });
    expect(stale(ahead, NOW)).toBe("No answer, old reading");
    expect(told(ahead, NOW)).toEqual({ short: "old reading", long: "no answer, old reading" });
    // The page's minute runs a little behind the core's clock.
    expect(stale(read({ updatedMs: NOW + 40_000, health: "offline" }), NOW)).toBe("No answer, under 1 min old");
  });

  it("tell of a wrong clock", () => {
    expect(stale(read({ clockWrong: true }), NOW)).toBe("PC clock is wrong");
    expect(told(read({ clockWrong: true }), NOW)).toEqual({ short: "Check clock", long: "this PC's clock is wrong" });
    const none = read({ value: null, updatedMs: 0, clockWrong: true });
    expect(missing("GitHub", { ...none, health: "offline" })).toBe("Set this PC's clock right to reach GitHub.");
    expect(missing("GitHub", { ...none, health: "refused" })).toBe("GitHub had a problem. Trying again soon.");
  });

  it("leave a tile alone through a short miss", () => {
    expect(told(read({ health: "offline", updatedMs: NOW - 3 * MINUTE }), NOW)).toBeNull();
    expect(told(read({ health: "offline", updatedMs: NOW - 6 * MINUTE }), NOW)?.short).toBe("6 min old");
    expect(told(read({ health: "waiting", value: null }), NOW)).toBeNull();
    expect(told(null, NOW)).toBeNull();
  });
});

const TILES: readonly OnlineKind[] = [
  "githubStreak",
  "githubPulls",
  "githubChecks",
  "githubStars",
  "buildStatus",
  "vercelDeploys",
  "netlifyDeploys",
  "exchangeRates",
  "currencyConverter",
  "headlines",
  "rssFeed",
  "hourlyForecast",
  "fiveDayForecast",
  "uvIndex",
  "wind",
];

/** The library's made-up readings, each of them changed in the same way. */
function troubled(change: (reading: Reading<unknown>) => Partial<Reading<unknown>>): OnlineCore {
  const wrap = (value: unknown): unknown => {
    if (typeof value === "function") {
      return (...asked: unknown[]) => {
        const answer = (value as (...asked: unknown[]) => unknown)(...asked);
        return answer instanceof Promise ? answer.then(changed) : answer;
      };
    }
    return value;
  };
  const changed = (answer: unknown) =>
    typeof answer === "object" && answer !== null && "nextMs" in answer
      ? { ...answer, ...change(answer as Reading<unknown>) }
      : answer;
  return Object.fromEntries(
    Object.entries(sampleOnlineCore).map(([name, part]: [string, unknown]) => [
      name,
      name === "picked" || typeof part !== "object" || part === null
        ? part
        : Object.fromEntries(Object.entries(part).map(([key, value]) => [key, wrap(value)])),
    ]),
  ) as unknown as OnlineCore;
}

async function tile(kind: OnlineKind, core: OnlineCore) {
  await act(async () => {
    render(
      <OnlineTile
        kind={kind}
        id={0}
        calendar={calendar}
        core={core}
        frame={({ label, children }) => (
          <div role="group" aria-label={label}>
            {children}
          </div>
        )}
      />,
    );
    for (let at = 0; at < 6; at += 1) await Promise.resolve();
  });
  const found = screen.getByRole("group");
  return { label: found.getAttribute("aria-label") ?? "", text: found.textContent };
}

describe.each(TILES)("the %s tile", (kind) => {
  const old = () => ({ updatedMs: Date.now() - 2.5 * HOUR });

  it("shows its figure with nothing beside it while all is well", async () => {
    const { label, text } = await tile(kind, troubled(() => ({})));
    expect(label).not.toMatch(/ old|offline|clock/u);
    expect(text).not.toMatch(/ old|Offline|clock/u);
    expect(text).not.toBe("");
  });

  it.each([
    ["offline", "no answer, 2 h old"],
    ["refused", "no answer, 2 h old"],
    ["limited", "on hold, 2 h old"],
    ["changed", "update due, 2 h old"],
  ] as const)("says that its figure is old: %s", async (health, words) => {
    const { label, text } = await tile(kind, troubled(() => ({ ...old(), health })));
    expect(label.endsWith(`, ${words}`), label).toBe(true);
    expect(text).toContain("2 h old");
  });

  it("says why it has none", async () => {
    const { label, text } = await tile(kind, troubled(() => ({ value: null, updatedMs: 0, health: "offline" })));
    expect(label.endsWith(", no answer"), label).toBe(true);
    expect(text).toContain("No answer");
  });

  it("says that the clock is wrong", async () => {
    const { label, text } = await tile(kind, troubled(() => ({ clockWrong: true })));
    expect(label.endsWith(", this PC's clock is wrong"), label).toBe(true);
    expect(text).toContain("Check clock");
  });
});

describe("a clock that is put right", () => {
  beforeEach(() => {
    vi.useFakeTimers({ now: NOW });
  });

  function Two({ ask }: { ask: () => Promise<Reading<string>> }) {
    const reading = useOnline(ask, nothing);
    return <p>{reading?.value}</p>;
  }
  const nothing = () => Promise.resolve();

  it("has everything asked for again within the minute", async () => {
    // Read with the clock a day ahead: due tomorrow, by that clock.
    const ask = vi.fn(() => Promise.resolve(read({ nextMs: Date.now() + 30 * MINUTE })));
    render(<Two ask={ask} />);
    await act(() => vi.advanceTimersByTimeAsync(5 * MINUTE));
    expect(ask).toHaveBeenCalledOnce();
    vi.setSystemTime(NOW - 24 * HOUR);
    await act(() => vi.advanceTimersByTimeAsync(MINUTE));
    expect(ask).toHaveBeenCalledTimes(2);
    // Once for the jump, not each minute after it.
    await act(() => vi.advanceTimersByTimeAsync(5 * MINUTE));
    expect(ask).toHaveBeenCalledTimes(2);
  });
});
