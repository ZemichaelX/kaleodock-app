import { act, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// A Scene's timer (Focus and Create). The rule is tested by itself, and
// then through the app's own core (src/ipc/core.ts) and the Island's
// page, with only the commands and events under them replaced: the event
// the core sends is what starts the timer.

const { heard } = vi.hoisted(() => ({
  heard: { startTimer: undefined as ((event: { payload: unknown }) => void) | undefined },
}));

vi.mock("../ipc/bindings", () => {
  const nothing = () => Promise.resolve(null);
  const none = () => Promise.resolve([]);
  const event = { listen: () => Promise.resolve(() => undefined) };
  const startTimer = {
    listen: (listener: (event: { payload: unknown }) => void) => {
      heard.startTimer = listener;
      return Promise.resolve(() => {
        heard.startTimer = undefined;
      });
    },
  };
  const answers: Record<string, unknown> = { getApps: none, getAppIcons: none };
  return {
    commands: new Proxy({}, { get: (_all, name) => answers[String(name)] ?? nothing }),
    events: new Proxy({}, { get: (_all, name) => (name === "islandStartTimer" ? startTimer : event) }),
  };
});

import { tauriIslandCore } from "../ipc/core";
import {
  addMinute,
  BREAK_MS,
  entry,
  FOCUS_MS,
  fresh,
  keyOf,
  left,
  load,
  pause,
  running,
  runningEntry,
  save,
  skip,
  start,
  toggle,
} from "../widgets/focus";
import { Island } from "./Island";
import { loadQuick, QUICK_KEY, quickLeft, quickPause, quickRunning, quickStart, saveQuick } from "./quickTimer";
import { startSceneTimer } from "./startTimer";

const NOW = 1_800_000_000_000;
const MIN = 60_000;
// Lane 2's own functions, as the app's core hands them to the Island.
const timers = { runningEntry, entry, addMinute, toggle };

describe("a Scene's timer", () => {
  let told: string[] = [];
  const onStorage = (event: StorageEvent) => {
    if (event.key) told.push(event.key);
  };
  beforeEach(() => {
    window.localStorage.clear();
    told = [];
    window.addEventListener("storage", onStorage);
  });
  afterEach(() => {
    window.removeEventListener("storage", onStorage);
    window.localStorage.clear();
  });

  it("starts the Scene's Focus widget at its first round, though nothing was kept for it yet", () => {
    expect(window.localStorage.getItem(keyOf(4))).toBeNull();
    expect(startSceneTimer({ minutes: 25, focusWidget: 4 }, timers, NOW)).toBe("focus");
    const focus = load(4, NOW);
    expect(running(focus)).toBe(true);
    expect(focus.phase).toBe("focus");
    expect(left(focus, NOW)).toBe(FOCUS_MS);
    // This window is told too: the browser tells only the others.
    expect(told).toEqual([keyOf(4)]);
    // The Island's own timer is not used: the desk and the Island count one.
    expect(loadQuick(NOW)).toBeNull();
  });

  it("goes on with a round the user had paused, with the time it had left", () => {
    save(4, pause(start(fresh(NOW - 15 * MIN), NOW - 15 * MIN), NOW - 5 * MIN));
    expect(startSceneTimer({ minutes: 25, focusWidget: 4 }, timers, NOW)).toBe("focus");
    const focus = load(4, NOW);
    expect(running(focus)).toBe(true);
    expect(left(focus, NOW)).toBe(FOCUS_MS - 10 * MIN);
  });

  it("ends a break that was waiting, so what starts is focus", () => {
    // Round 1 was skipped to its break ten minutes in, and the break paused two minutes later.
    const atBreak = pause(skip(start(fresh(NOW - 30 * MIN), NOW - 30 * MIN), NOW - 20 * MIN), NOW - 18 * MIN);
    expect(atBreak.phase).toBe("break");
    expect(left(atBreak, NOW)).toBeLessThan(BREAK_MS);
    save(4, atBreak);
    expect(startSceneTimer({ minutes: 25, focusWidget: 4 }, timers, NOW)).toBe("focus");
    const focus = load(4, NOW);
    expect(focus.phase).toBe("focus");
    expect(focus.round).toBe(2);
    expect(running(focus)).toBe(true);
    expect(left(focus, NOW)).toBe(FOCUS_MS);
  });

  it("leaves a timer that already runs alone, whichever it is", () => {
    // Another Focus widget's round runs.
    save(7, start(fresh(NOW - 3 * MIN), NOW - 3 * MIN));
    const before = window.localStorage.getItem(keyOf(7));
    expect(startSceneTimer({ minutes: 25, focusWidget: 4 }, timers, NOW)).toBe("already");
    expect(startSceneTimer({ minutes: 25, focusWidget: null }, timers, NOW)).toBe("already");
    expect(window.localStorage.getItem(keyOf(7))).toBe(before);
    expect(window.localStorage.getItem(keyOf(4))).toBeNull();
    expect(loadQuick(NOW)).toBeNull();
    expect(told).toEqual([]);
    // And the Island's own timer, running, likewise.
    window.localStorage.clear();
    saveQuick(quickStart(10, NOW - 2 * MIN));
    expect(startSceneTimer({ minutes: 25, focusWidget: 4 }, timers, NOW)).toBe("already");
    expect(window.localStorage.getItem(keyOf(4))).toBeNull();
    expect(quickLeft(loadQuick(NOW) ?? quickStart(0, NOW), NOW)).toBe(8 * MIN);
  });

  it("with the widget taken off, starts the Island's own timer for as long as the Scene asks", () => {
    expect(startSceneTimer({ minutes: 25, focusWidget: null }, timers, NOW)).toBe("quick");
    const quick = loadQuick(NOW);
    expect(quick?.minutes).toBe(25);
    expect(quick && quickRunning(quick)).toBe(true);
    expect(quick && quickLeft(quick, NOW)).toBe(25 * MIN);
    expect(told).toEqual([QUICK_KEY]);
  });

  it("goes on with a timer of the Island's own that the user had paused, and throws none away", () => {
    saveQuick(quickPause(quickStart(10, NOW - 4 * MIN), NOW - MIN));
    expect(startSceneTimer({ minutes: 25, focusWidget: null }, timers, NOW)).toBe("quick");
    const quick = loadQuick(NOW);
    expect(quick?.minutes).toBe(10);
    expect(quick && quickRunning(quick)).toBe(true);
    expect(quick && quickLeft(quick, NOW)).toBe(7 * MIN);
  });

  it("starts a new one over a timer that has ended", () => {
    saveQuick(quickStart(1, NOW - 61_000));
    expect(startSceneTimer({ minutes: 25, focusWidget: null }, timers, NOW)).toBe("quick");
    expect(loadQuick(NOW)?.minutes).toBe(25);
  });
});

describe("the Scene's ask, on the app's own core and the Island's page", () => {
  beforeEach(() => {
    window.localStorage.clear();
    heard.startTimer = undefined;
    vi.useFakeTimers({ now: NOW });
  });
  afterEach(() => {
    vi.useRealTimers();
    window.localStorage.clear();
  });

  it("starts the Focus widget's timer when the core's event names it", async () => {
    render(<Island core={tauriIslandCore} fixedMusic={null} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(50);
    });
    expect(heard.startTimer).toBeDefined();
    act(() => {
      heard.startTimer?.({ payload: { minutes: 25, focusWidget: 4 } });
    });
    expect(running(load(4, NOW + 50))).toBe(true);
  });

  it("starts the Island's own when the event names no widget, as the core sends a missing one", async () => {
    render(<Island core={tauriIslandCore} fixedMusic={null} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(50);
    });
    act(() => {
      // An Option that is None may arrive as null or not at all.
      heard.startTimer?.({ payload: { minutes: 25 } });
    });
    expect(loadQuick(NOW + 50)?.minutes).toBe(25);
  });

  it("stops hearing when the page goes", async () => {
    const { unmount } = render(<Island core={tauriIslandCore} fixedMusic={null} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(50);
    });
    unmount();
    expect(heard.startTimer).toBeUndefined();
  });
});
