import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { LOOK_MS, useNextEvent, type IslandAgendaCore } from "./sources";

// The Island's Next event when the PC's clock does not run evenly: put
// right by Windows, set by hand, or stopped while the PC slept. A timer
// counts steady time, so one long wait would end that much late.

const NOON = Date.UTC(2026, 4, 12, 12, 0, 0);
const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

const agenda = (startMs: number | null): IslandAgendaCore => ({
  read: () =>
    Promise.resolve({
      connected: true,
      name: "Work",
      updatedMs: NOON,
      failed: false,
      events:
        startMs === null
          ? []
          : [{ title: "Design review", startMs, endMs: startMs + HOUR, allDay: false, location: null, notes: null }],
    }),
  listen: () => Promise.resolve(() => undefined),
});

async function mounted(core: IslandAgendaCore) {
  let draws = 0;
  const hook = renderHook(() => {
    draws += 1;
    return useNextEvent(core);
  });
  // The agenda answers, then the first look.
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
  act(() => {
    vi.advanceTimersByTime(1);
  });
  return { ...hook, draws: () => draws };
}

describe("the Island's Next event and a clock that jumps", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
    vi.setSystemTime(NOON);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("shows within a minute when the clock is put forward to just before the event", async () => {
    // Three hours ahead: nothing to show yet.
    const { result } = await mounted(agenda(NOON + 3 * HOUR));
    expect(result.current.event).toBeNull();
    // Windows puts the clock right: it is 14:45, the event is in 15 minutes.
    // No steady time has passed, so no long timer would have ended.
    vi.setSystemTime(NOON + 2 * HOUR + 45 * MINUTE);
    act(() => {
      vi.advanceTimersByTime(LOOK_MS);
    });
    expect(result.current.event?.title).toBe("Design review");
  });

  it("shows within a minute after the PC slept through the wait", async () => {
    const { result } = await mounted(agenda(NOON + 8 * HOUR));
    // Ten minutes awake, then asleep until two minutes before the event:
    // the clock went on, the timers did not.
    act(() => {
      vi.advanceTimersByTime(10 * MINUTE);
    });
    expect(result.current.event).toBeNull();
    vi.setSystemTime(NOON + 8 * HOUR - 2 * MINUTE);
    act(() => {
      vi.advanceTimersByTime(LOOK_MS);
    });
    expect(result.current.event?.title).toBe("Design review");
  });

  it("stops showing within a minute when the clock is put back to long before the event", async () => {
    const { result } = await mounted(agenda(NOON + 10 * MINUTE));
    expect(result.current.event?.title).toBe("Design review");
    vi.setSystemTime(NOON - 4 * HOUR);
    act(() => {
      vi.advanceTimersByTime(LOOK_MS);
    });
    expect(result.current.event).toBeNull();
  });

  it("still shows on time when the clock runs evenly", async () => {
    const { result } = await mounted(agenda(NOON + 3 * HOUR));
    act(() => {
      vi.advanceTimersByTime(2 * HOUR + 29 * MINUTE);
    });
    expect(result.current.event).toBeNull();
    act(() => {
      vi.advanceTimersByTime(MINUTE + 100);
    });
    expect(result.current.event?.title).toBe("Design review");
  });

  it("draws nothing while it waits: a look that finds nothing due changes nothing", async () => {
    const { draws } = await mounted(agenda(NOON + 6 * HOUR));
    const before = draws();
    act(() => {
      vi.advanceTimersByTime(5 * HOUR);
    });
    expect(draws()).toBe(before);
  });

  it("waits with one timer, and with none when no event is ahead or the calendar is not connected", async () => {
    const ahead = await mounted(agenda(NOON + 6 * HOUR));
    expect(vi.getTimerCount()).toBe(1);
    ahead.unmount();
    expect(vi.getTimerCount()).toBe(0);

    await mounted(agenda(null));
    expect(vi.getTimerCount()).toBe(0);

    await mounted({ read: () => Promise.resolve(null), listen: () => Promise.resolve(() => undefined) });
    expect(vi.getTimerCount()).toBe(0);

    // Only an event that is over: nothing to wait for.
    await mounted(agenda(NOON - 2 * HOUR));
    expect(vi.getTimerCount()).toBe(0);
  });

  it("runs no timer with Next event on the Island switched off", async () => {
    const core = agenda(NOON + 6 * HOUR);
    core.shown = { read: () => Promise.resolve(false), listen: () => Promise.resolve(() => undefined) };
    await mounted(core);
    expect(vi.getTimerCount()).toBe(0);
  });
});
