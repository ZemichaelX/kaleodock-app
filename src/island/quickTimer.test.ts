import { beforeEach, describe, expect, it } from "vitest";
import {
  DONE_MS,
  loadQuick,
  QUICK_KEY,
  quickAddMinute,
  quickDone,
  quickLeft,
  quickOver,
  quickPause,
  quickResume,
  quickRunning,
  quickStart,
  saveQuick,
} from "./quickTimer";

const NOW = Date.parse("2026-12-22T09:00:00Z");

beforeEach(() => {
  window.localStorage.clear();
});

describe("the Island's quick timer", () => {
  it("counts down from its length", () => {
    const quick = quickStart(10, NOW);
    expect(quickRunning(quick)).toBe(true);
    expect(quickLeft(quick, NOW)).toBe(600_000);
    expect(quickLeft(quick, NOW + 90_000)).toBe(510_000);
    expect(quickLeft(quick, NOW + 700_000)).toBe(0);
  });

  it("pauses where it is and goes on from there", () => {
    const paused = quickPause(quickStart(5, NOW), NOW + 60_000);
    expect(quickRunning(paused)).toBe(false);
    expect(quickLeft(paused, NOW + 500_000)).toBe(240_000);
    const again = quickResume(paused, NOW + 500_000);
    expect(quickLeft(again, NOW + 560_000)).toBe(180_000);
    // Pausing a paused one, or resuming a running one, changes nothing.
    expect(quickPause(paused, NOW + 999_000)).toBe(paused);
    expect(quickResume(again, NOW)).toBe(again);
  });

  it("takes one more minute, running or paused", () => {
    expect(quickLeft(quickAddMinute(quickStart(5, NOW)), NOW)).toBe(360_000);
    const paused = quickPause(quickStart(5, NOW), NOW + 60_000);
    expect(quickLeft(quickAddMinute(paused), NOW + 60_000)).toBe(300_000);
  });

  it("is done for 10 seconds after it ends, then over", () => {
    const quick = quickStart(5, NOW);
    const end = NOW + 300_000;
    expect(quickDone(quick, end - 1)).toBe(false);
    expect(quickDone(quick, end)).toBe(true);
    expect(quickDone(quick, end + DONE_MS - 1)).toBe(true);
    expect(quickDone(quick, end + DONE_MS)).toBe(false);
    expect(quickOver(quick, end + DONE_MS)).toBe(true);
    // A paused one never ends.
    expect(quickDone(quickPause(quick, NOW), end + 1)).toBe(false);
  });

  it("is kept in storage, and one that ended a while ago is forgotten", () => {
    expect(loadQuick(NOW)).toBeNull();
    saveQuick(quickStart(25, NOW));
    expect(loadQuick(NOW + 1000)?.minutes).toBe(25);
    expect(loadQuick(NOW + 25 * 60_000 + DONE_MS)).toBeNull();
    saveQuick(null);
    expect(window.localStorage.getItem(QUICK_KEY)).toBeNull();
  });

  it("a value that is not a timer is no timer", () => {
    for (const value of ["nonsense", "{}", '{"minutes":0,"since":null,"left":5}', '{"minutes":5,"since":"x","left":5}']) {
      window.localStorage.setItem(QUICK_KEY, value);
      expect(loadQuick(NOW)).toBeNull();
    }
  });
});
