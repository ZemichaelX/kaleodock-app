import { beforeEach, describe, expect, it } from "vitest";
import { fresh, start, type Focus } from "../widgets/focus";
import { QUICK_KEY, quickStart } from "./quickTimer";
import { endedSession, runningEntry, type FocusTimers, type IslandTimer } from "./timer";

const NOW = Date.parse("2026-12-22T09:00:00Z");

beforeEach(() => {
  window.localStorage.clear();
});

function timers(focus: Focus | null): FocusTimers {
  return {
    runningEntry: () => (focus && focus.since !== null ? { id: 4, focus } : null),
    entry: () => (focus ? { id: 4, focus } : null),
    addMinute: () => undefined,
    toggle: () => undefined,
    end: () => undefined,
  };
}

function timer(over: Partial<IslandTimer> = {}): IslandTimer {
  return {
    key: "quick",
    left: 1000,
    running: true,
    caption: "of 4 min",
    kind: "timer",
    endsAt: NOW + 1000,
    minutes: 4,
    ...over,
  };
}

describe("a timer as the Island shows it", () => {
  it("the quick timer says what it is, when it ends and how long it runs", () => {
    window.localStorage.setItem(QUICK_KEY, JSON.stringify(quickStart(4, NOW)));
    const found = runningEntry(undefined, NOW + 1000);
    expect(found?.kind).toBe("timer");
    expect(found?.key).toBe("quick");
    expect(found?.endsAt).toBe(NOW + 240_000);
    expect(found?.minutes).toBe(4);
  });

  it("a Focus round does too, by its widget", () => {
    const focus = start(fresh(NOW), NOW);
    const found = runningEntry(timers(focus), NOW + 60_000);
    expect(found?.kind).toBe("focus");
    expect(found?.key).toBe("focus:4");
    expect(found?.endsAt).toBe(NOW + 25 * 60_000);
    expect(found?.minutes).toBe(25);
  });
});

describe("a timer that ran out between two looks", () => {
  it("is told with what it was, how long it ran and when it ended", () => {
    expect(endedSession(timer(), null, NOW + 1020)).toEqual({
      kind: "timer",
      key: "quick",
      minutes: 4,
      endedAt: NOW + 1000,
    });
  });

  it("a Focus round that ran out into its break is told as the round", () => {
    const round = timer({ key: "focus:4", kind: "focus", minutes: 25, endsAt: NOW });
    const rest = timer({ key: "focus:4", kind: "break", minutes: 5, endsAt: NOW + 300_000 });
    expect(endedSession(round, rest, NOW + 500)).toEqual({ kind: "focus", key: "focus:4", minutes: 25, endedAt: NOW });
    // And the break in its turn, into nothing: the next round waits for Start.
    expect(endedSession(rest, null, NOW + 300_010)?.kind).toBe("break");
  });

  it("is not told while it still runs", () => {
    const running = timer();
    expect(endedSession(running, running, NOW)).toBeNull();
    expect(endedSession(running, null, NOW + 999)).toBeNull();
  });

  it("is not told when it was paused, skipped or reset before its time", () => {
    // Paused: nothing runs, and its end was still ahead.
    expect(endedSession(timer(), null, NOW + 500)).toBeNull();
    // Skipped into its break before its time.
    const round = timer({ key: "focus:4", kind: "focus", minutes: 25, endsAt: NOW + 600_000 });
    const rest = timer({ key: "focus:4", kind: "break", minutes: 5, endsAt: NOW + 300_000 });
    expect(endedSession(round, rest, NOW + 100)).toBeNull();
    // A paused timer has no end to be behind.
    expect(endedSession(timer({ endsAt: null, running: false }), null, NOW + 5000)).toBeNull();
  });

  it("is not told when it was given more time, and nothing ran before", () => {
    const more = timer({ endsAt: NOW + 61_000 });
    expect(endedSession(timer(), more, NOW + 900)).toBeNull();
    expect(endedSession(null, timer(), NOW)).toBeNull();
    expect(endedSession(null, null, NOW)).toBeNull();
  });

  it("is told once: the look after it finds the same timer still at its end", () => {
    // Lane 2's entry may still give the round at its end for a moment.
    const atEnd = timer({ key: "focus:4", kind: "focus", minutes: 25, endsAt: NOW });
    expect(endedSession(atEnd, atEnd, NOW + 10)).toBeNull();
  });
});
