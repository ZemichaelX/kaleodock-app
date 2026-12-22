import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { KeepAwakeView, WidgetKind } from "../ipc/bindings";
import { LOCAL, worksUnseen } from "../widgets/local/registry";
import type { LocalKind } from "../widgets/local/registry";
import type { LibraryCore, LibraryView } from "./core";
import { goesOn } from "./live";
import { Waiting } from "./Waiting";

const NOW = new Date(2026, 11, 22, 13, 0, 0).getTime();
const MINUTE = 60_000;

const NAMES: Partial<Record<WidgetKind, string>> = {
  keepAwake: "Keep awake",
  timer: "Timer",
  stopwatch: "Stopwatch",
  focus: "Focus timer",
  alarm: "Alarm",
  warmScreen: "Warm screen",
  breakReminder: "Break reminder",
  standUp: "Stand up",
  eyeRest: "Eye rest",
  water: "Water",
  cpu: "CPU",
};

const awake = (on: boolean, more: Partial<KeepAwakeView> = {}): KeepAwakeView => ({
  on,
  minutes: null,
  startedMs: null,
  untilMs: null,
  switches: { screenOn: true, pluggedOnly: false, stopOnLock: false },
  paused: false,
  ...more,
});

function viewOf(kind: WidgetKind): LibraryView {
  return {
    widgets: [{ kind, name: NAMES[kind] ?? kind, docks: true }],
    out: {
      items: [],
      dock: [],
      held: [],
      waiting: [{ id: 7, kind, size: "M" }],
      calendar: { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false },
    },
  };
}

async function show(kind: WidgetKind, keepAwake = awake(false), warm = { on: false, offAt: null }) {
  const heard: { tell?: (view: KeepAwakeView) => void } = {};
  const core = {
    place: vi.fn<LibraryCore["place"]>(() => Promise.resolve({ kind: "placed" })),
    remove: vi.fn(),
    doing: {
      keepAwake: {
        read: () => Promise.resolve(keepAwake),
        listen: (next: (view: KeepAwakeView) => void) => {
          heard.tell = next;
          return Promise.resolve(() => undefined);
        },
      },
      readWarm: () => Promise.resolve(warm),
      hush: vi.fn(),
    },
  };
  render(<Waiting view={viewOf(kind)} core={core} onEmptied={() => undefined} />);
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0);
  });
  return { core, heard };
}

const title = () => document.querySelector(".kd-set-row .kd-set-row-title")?.textContent;
const keep = (key: string, value: unknown) => {
  window.localStorage.setItem(key, JSON.stringify(value));
};
/** As another page saves it. */
const saved = (key: string, value: unknown) => {
  keep(key, value);
  act(() => {
    window.dispatchEvent(new StorageEvent("storage", { key }));
  });
};
const later = async (ms: number) => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
};
const timer = (id: number, since: number | null, left: number) => ({ id, name: "", length: 20 * MINUTE, since, left });

beforeEach(() => {
  vi.useFakeTimers({ now: NOW });
});
afterEach(() => {
  vi.useRealTimers();
  window.localStorage.clear();
});

describe("What a waiting widget goes on doing", () => {
  it("says Keep awake is on, and stops saying so when it is off", async () => {
    const { heard } = await show("keepAwake", awake(true));
    expect(title()).toBe("Keep awake: on");
    act(() => {
      heard.tell?.(awake(true, { untilMs: NOW + 90 * MINUTE }));
    });
    expect(title()).toBe("Keep awake: on until 14:30");
    act(() => {
      heard.tell?.(awake(true, { paused: true }));
    });
    expect(title()).toBe("Keep awake: paused until you plug in");
    act(() => {
      heard.tell?.(awake(false));
    });
    expect(title()).toBe("Keep awake");
  });

  it("counts a timer down, and says nothing once it is done", async () => {
    keep("kd.timer.7", [timer(1, NOW, 12 * MINUTE + 40_000)]);
    await show("timer");
    expect(title()).toBe("Timer: 12:40 left");
    await later(5_100);
    expect(title()).toBe("Timer: 12:35 left");
    // Narrator isn't told every second.
    expect(screen.getByRole("status").textContent).toBe("Size M");
    await later(12 * MINUTE + 36_000);
    expect(title()).toBe("Timer");
  });

  it("shows the timer that ends first, and follows a change made elsewhere", async () => {
    keep("kd.timer.7", [timer(1, NOW, 10 * MINUTE), timer(2, NOW, 3 * MINUTE), timer(3, null, MINUTE)]);
    await show("timer");
    expect(title()).toBe("Timer: 03:00 left, +1 more");
    saved("kd.timer.7", [timer(1, null, 10 * MINUTE)]);
    expect(title()).toBe("Timer");
  });

  it("counts the stopwatch and the focus timer", async () => {
    keep("kd.stopwatch.7", { since: NOW - 61_500, banked: 0, laps: [] });

    await show("stopwatch");
    expect(title()).toBe("Stopwatch: 01:01");
    saved("kd.stopwatch.7", { since: null, banked: 61_500, laps: [] });
    expect(title()).toBe("Stopwatch");
    cleanup();

    const focus = { phase: "focus", round: 1, since: NOW, left: MINUTE, day: "2026-12-22", today: 0 };
    keep("kaleo.focus.7", focus);
    await show("focus");
    expect(title()).toBe("Focus timer: 01:00 left");
    await later(62_100);
    expect(title()).toBe("Focus timer: break, 04:58 left");
  });

  it("names the next alarm, and Remove stops one that rings", async () => {
    const list = [{ id: 1, at: 13 * 60 + 1, days: [0, 1, 2, 3, 4, 5, 6], name: "", on: true, once: null }];
    keep("kd.alarms.7", { list, stopped: 0, snoozed: null });
    const { core } = await show("alarm");
    expect(title()).toBe("Alarm: next at 13:01");
    fireEvent.click(screen.getByRole("button", { name: "Remove Alarm" }));
    expect(core.doing.hush).not.toHaveBeenCalled();
    await later(MINUTE + 100);
    expect(title()).toBe("Alarm: ringing");
    fireEvent.click(screen.getByRole("button", { name: "Remove Alarm" }));
    expect(core.remove).toHaveBeenLastCalledWith(7);
    expect(core.doing.hush).toHaveBeenCalledTimes(1);
  });

  it("says when Warm screen is on, or comes on", async () => {
    await show("warmScreen");
    expect(title()).toBe("Warm screen: turns on at 21:00");
    cleanup();
    keep("kd.evening.0", { mode: "hand", from: 0, to: 0, strength: 40 });
    await show("warmScreen", awake(false), { on: true, offAt: null });
    expect(title()).toBe("Warm screen: on");
  });

  it.each([
    ["breakReminder", "Break reminder: every 50 min"],
    ["standUp", "Stand up: every 60 min"],
    ["eyeRest", "Eye rest: every 20 min"],
    ["water", "Water: reminders on"],
    ["cpu", "CPU"],
  ] as const)("says what %s does", async (kind, words) => {
    await show(kind);
    expect(title()).toBe(words);
  });

  it("asks for no more water once the day's glasses are in", async () => {
    keep("kd.water.0", { glass: 250, goal: 1, sound: true, drunk: [NOW - MINUTE] });
    await show("water");
    expect(title()).toBe("Water");
  });

  it("has words for every local widget that works unseen", () => {
    const kinds = Object.keys(LOCAL) as LocalKind[];
    expect(kinds.filter((kind) => worksUnseen(kind) && !goesOn(kind))).toEqual([]);
  });
});
