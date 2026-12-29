import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { KeepAwakeView, WidgetKind } from "../ipc/bindings";
import { LOCAL, worksUnseen } from "../widgets/local/registry";
import type { AlarmAnswer } from "../widgets/local/core";
import type { LocalKind } from "../widgets/local/registry";
import type { Doing, LibraryCore, LibraryView } from "./core";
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
      away: [], takenOut: [],
      forget: true,
      calendar: { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false },
    },
  };
}

async function show(kind: WidgetKind, keepAwake = awake(false), warm = { on: false, offAt: null }, more: Partial<Pick<Doing, "readSleep" | "readQuietUntil" | "clips">> = {}) {
  const heard: { tell?: (view: KeepAwakeView) => void; answer?: (answer: AlarmAnswer) => void } = {};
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
      readSleep: undefined,
      readQuietUntil: undefined,
      clips: undefined,
      alarm: {
        stop: vi.fn(() => Promise.resolve()),
        snooze: vi.fn(() => Promise.resolve()),
        answer: () => Promise.resolve(null),
        onAnswer: (listener: (answer: AlarmAnswer) => void) => {
          heard.answer = listener;
          return Promise.resolve(() => undefined);
        },
      },
      ...more,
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

  it("names the next alarm, and stops one that rings", async () => {
    const list = [{ id: 1, at: 13 * 60 + 1, days: [0, 1, 2, 3, 4, 5, 6], name: "", on: true, once: null }];
    keep("kd.alarms.7", { list, stopped: 0, snoozed: null });
    const { core, heard } = await show("alarm");
    expect(title()).toBe("Alarm: next at 13:01");
    expect(screen.queryByRole("button", { name: "Stop Alarm" })).toBeNull();
    await later(MINUTE + 100);
    expect(title()).toBe("Alarm: ringing");
    const stop = screen.getByRole("button", { name: "Stop Alarm" });
    stop.focus();
    fireEvent.click(stop);
    expect(core.doing.alarm.stop.mock.calls).toEqual([[7]]);
    // The core ends the sound, and tells every page.
    act(() => {
      heard.answer?.({ widget: 7, at: Date.now(), ring: NOW + MINUTE, again: null });
    });
    await later(0);
    expect(title()).toBe("Alarm: next at 13:01");
    expect(screen.queryByRole("button", { name: "Stop Alarm" })).toBeNull();
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Place Alarm" }));
    expect(JSON.parse(window.localStorage.getItem("kd.alarms.7") ?? "")).toMatchObject({ stopped: Date.now() });
  });

  it("goes quiet when the alarm is snoozed elsewhere", async () => {
    const list = [{ id: 1, at: 13 * 60, days: [0, 1, 2, 3, 4, 5, 6], name: "", on: true, once: null }];
    keep("kd.alarms.7", { list, stopped: 0, snoozed: null });
    const { heard } = await show("alarm");
    expect(title()).toBe("Alarm: ringing");
    act(() => {
      heard.answer?.({ widget: 7, at: NOW + 1, ring: NOW, again: NOW + 10 * MINUTE });
    });
    await later(0);
    expect(title()).toBe("Alarm: next at 13:10");
    expect(document.activeElement).toBe(document.body);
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

  it("says when the sleep timer pauses the music, until it has", async () => {
    const on = { from: NOW, to: NOW + 30 * MINUTE };
    await show("sleepTimer", undefined, undefined, { readSleep: () => Promise.resolve({ on, minutes: 30, fade: true, keptOn: null }) });
    expect(title()).toBe("sleepTimer: pauses the music at 13:30");
    await later(30 * MINUTE + 100);
    expect(title()).toBe("sleepTimer");
  });

  it("says when Do not disturb ends, and nothing for one without an end", async () => {
    await show("doNotDisturb", undefined, undefined, { readQuietUntil: () => Promise.resolve({ until: { from: NOW, to: NOW + 60 * MINUTE } }) });
    expect(title()).toBe("doNotDisturb: on until 14:00");
    cleanup();
    await show("doNotDisturb", undefined, undefined, { readQuietUntil: () => Promise.resolve({ until: null }) });
    expect(title()).toBe("doNotDisturb");
  });

  it("says whether what is copied is kept", async () => {
    let paused = false;
    let tell = () => undefined as unknown;
    const clips: Doing["clips"] = {
      paused: () => Promise.resolve(paused),
      listen: (hear) => {
        tell = hear;
        return Promise.resolve(() => undefined);
      },
    };
    await show("clipboardHistory", undefined, undefined, { clips });
    expect(title()).toBe("clipboardHistory: keeps what you copy");
    paused = true;
    tell();
    await later(0);
    expect(title()).toBe("clipboardHistory: paused");
  });

  it.each(["recentlyPlayed", "sessionTimer", "gameLibrary", "screenTime", "quickLauncher", "exportProgress", "liveTimer"] as const)("says that the core goes on with %s", async (kind) => {
    await show(kind);
    expect(title()).toMatch(/: (?:notes|counts|watches) /);
  });

  it("has words for every local widget that works unseen", () => {
    const kinds = Object.keys(LOCAL) as LocalKind[];
    expect(kinds.filter((kind) => worksUnseen(kind) && !goesOn(kind))).toEqual([]);
  });
});
