import { act, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// KD-051: a Focus round's end gave two toasts. The Island named it
// "focus" and the Focus widget "focus:4", because the app's own core
// (src/ipc/core.ts) never handed the Island the Focus timers. So this
// runs the Island on that real core, with only the commands and events
// under it replaced: nothing here hands the Island its timers.

const { sessionEnded } = vi.hoisted(() => ({
  sessionEnded: vi.fn<(kind: string, key: string, minutes: number, endedAt: number) => Promise<null>>(() =>
    Promise.resolve(null),
  ),
}));

vi.mock("../ipc/bindings", () => {
  const nothing = () => Promise.resolve(null);
  const none = () => Promise.resolve([]);
  const event = { listen: () => Promise.resolve(() => undefined) };
  // What a quiet PC answers: no apps open, nothing playing, no calendar.
  const answers: Record<string, unknown> = { sessionEnded, getApps: none, getAppIcons: none };
  return {
    commands: new Proxy({}, { get: (_all, name) => answers[String(name)] ?? nothing }),
    events: new Proxy({}, { get: () => event }),
  };
});

import { tauriIslandCore } from "../ipc/core";
import { fresh, keyOf, start } from "../widgets/focus";
import { Island } from "./Island";
import { focusKey } from "./timer";

const NOW = 1_800_000_000_000;
const ROUND = 25 * 60_000;

describe("a Focus round that runs out, on the app's own core", () => {
  beforeEach(() => {
    window.localStorage.clear();
    sessionEnded.mockClear();
    vi.useFakeTimers({ now: NOW });
  });
  afterEach(() => {
    vi.useRealTimers();
    window.localStorage.clear();
  });

  it("is told once, under its widget's name", async () => {
    // Focus widget 4's first round, with two seconds left.
    window.localStorage.setItem(keyOf(4), JSON.stringify(start(fresh(NOW - ROUND), NOW - (ROUND - 2000))));
    render(<Island core={tauriIslandCore} fixedMusic={null} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });
    expect(sessionEnded).not.toHaveBeenCalled();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1500);
    });
    // The name the Focus widget tells the same end under ("focus:4"), so
    // the core, which posts one toast for one name and one end, posts one.
    expect(sessionEnded.mock.calls).toEqual([["focus", "focus:4", 25, NOW + 2000]]);
    expect(focusKey(4)).toBe("focus:4");
    // The break that follows runs on: nothing more is told for the round.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10_000);
    });
    expect(sessionEnded).toHaveBeenCalledTimes(1);
  });

  it("the app's core hands the Island the Focus timers, so it can act on them", () => {
    const timers = tauriIslandCore.controls?.timers;
    window.localStorage.setItem(keyOf(4), JSON.stringify(start(fresh(NOW), NOW)));
    expect(timers?.runningEntry(NOW)?.id).toBe(4);
    timers?.toggle(4, NOW + 1000);
    expect(timers?.runningEntry(NOW + 1000)).toBeNull();
    expect(timers?.entry(4, NOW + 1000)?.focus.since).toBeNull();
  });
});
