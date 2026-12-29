import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { focusKey } from "../island/timer";
import type { CalendarView } from "../ipc/bindings";
import { FocusWidget, status } from "./FocusWidget";
import type { Focus } from "./focus";
import {
  addMinute,
  BREAK_MS,
  entry,
  FOCUS_MS,
  LONG_BREAK_MS,
  choose,
  dayKey,
  endsOf,
  fresh,
  hoursMinutes,
  left,
  load,
  minutesSeconds,
  pause,
  prune,
  runningEntry,
  runningTimer,
  save,
  settle,
  skip,
  start,
  todayMs,
  toggle,
} from "./focus";

const gb: CalendarView = {
  locale: "en-GB",
  firstDay: 0,
  firstWeek: 2,
  hour12: false,
};
// 21:20 local on a weekday, far from midnight.
const now = new Date(2026, 11, 21, 21, 20, 0).getTime();
const time = (date: Date) =>
  `${String(date.getHours()).padStart(2, "0")}:${String(date.getMinutes()).padStart(2, "0")}`;

// Figma 63:486: round 2, 18:24 left of 25 min, 1h 15m today.
const figma: Focus = {
  phase: "focus",
  round: 2,
  since: now - (FOCUS_MS - (18 * 60_000 + 24_000)),
  left: FOCUS_MS,
  day: dayKey(now),
  today: 75 * 60_000 - (FOCUS_MS - (18 * 60_000 + 24_000)),
};

afterEach(() => {
  window.localStorage.clear();
});

describe("Focus timer rounds", () => {
  it("counts down while it runs and holds while paused", () => {
    const on = start(fresh(now), now);
    expect(left(on, now + 60_000)).toBe(FOCUS_MS - 60_000);
    const held = pause(on, now + 60_000);
    expect(left(held, now + 600_000)).toBe(FOCUS_MS - 60_000);
    expect(todayMs(held, now + 600_000)).toBe(60_000);
  });

  it("starts the break on its own, then waits for the next round", () => {
    const on = start(fresh(now), now);
    const inBreak = settle(on, now + FOCUS_MS + 60_000);
    expect(inBreak.phase).toBe("break");
    expect(left(inBreak, now + FOCUS_MS + 60_000)).toBe(BREAK_MS - 60_000);
    expect(todayMs(inBreak, now + FOCUS_MS + 60_000)).toBe(FOCUS_MS);
    const waiting = settle(on, now + FOCUS_MS + BREAK_MS + 3_600_000);
    expect(waiting).toMatchObject({
      phase: "focus",
      round: 2,
      since: null,
      left: FOCUS_MS,
      today: FOCUS_MS,
    });
  });

  it("gives a long break after the fourth round, then starts again at round 1", () => {
    const fourth: Focus = { ...fresh(now), round: 4 };
    const inBreak = settle(start(fourth, now), now + FOCUS_MS);
    expect(inBreak.left).toBe(LONG_BREAK_MS);
    expect(settle(inBreak, now + FOCUS_MS + LONG_BREAK_MS)).toMatchObject({
      phase: "focus",
      round: 1,
    });
  });

  it("skips to the break and keeps a paused timer paused", () => {
    const skipped = skip(start(fresh(now), now), now + 60_000);
    expect(skipped).toMatchObject({
      phase: "break",
      since: now + 60_000,
      left: BREAK_MS,
      today: 60_000,
    });
    expect(skip(fresh(now), now)).toMatchObject({
      phase: "break",
      since: null,
    });
    expect(skip(skipped, now + 120_000)).toMatchObject({
      phase: "focus",
      round: 2,
      since: null,
    });
  });

  it("switches between focus and break from the tabs, paused and whole", () => {
    const onBreak = choose(start(fresh(now), now), "break", now + 60_000);
    expect(onBreak).toMatchObject({
      phase: "break",
      since: null,
      left: BREAK_MS,
      today: 60_000,
    });
    expect(choose(onBreak, "break", now)).toBe(onBreak);
  });

  it("counts only today's focus", () => {
    const yesterday: Focus = {
      ...fresh(now),
      day: "2026-12-20",
      today: 3_600_000,
    };
    expect(todayMs(yesterday, now)).toBe(0);
    const late = new Date(2026, 11, 21, 23, 50, 0).getTime();
    const overMidnight = start(fresh(late), late);
    expect(todayMs(overMidnight, late + 20 * 60_000)).toBe(10 * 60_000);
  });

  it("writes times as the widget shows them", () => {
    expect(minutesSeconds(18 * 60_000 + 24_000)).toBe("18:24");
    expect(minutesSeconds(18 * 60_000 + 23_100)).toBe("18:24");
    expect(minutesSeconds(0)).toBe("0:00");
    expect(hoursMinutes(75 * 60_000)).toBe("1h 15m");
    expect(hoursMinutes(25 * 60_000 + 59_000)).toBe("25 min");
  });

  it("is kept per widget, and forgotten when the widget goes", () => {
    const on = start(fresh(now), now);
    save(7, on);
    expect(load(7, now)).toEqual(on);
    expect(load(8, now)).toEqual(fresh(now));
    window.localStorage.setItem("kaleo.focus.9", '{"phase":"nap"}');
    expect(load(9, now)).toEqual(fresh(now));
    prune([8]);
    expect(load(7, now)).toEqual(fresh(now));
  });

  it("hands the Island the one that ends first, and any by its widget", () => {
    prune([]);
    expect(runningEntry(now)).toBeNull();
    save(3, start(fresh(now), now));
    save(4, figma);
    save(5, pause(figma, now));
    window.localStorage.setItem("kaleo.focus.x", JSON.stringify(figma));
    expect(runningEntry(now)).toEqual({ id: 4, focus: figma });
    expect(runningTimer(now)).toEqual(figma);
    expect(entry(5, now)?.focus.since).toBeNull();
    expect(entry(6, now)).toBeNull();
    // Settled: 4's focus is over by then, and its break runs.
    expect(entry(4, now + 20 * 60_000)?.focus.phase).toBe("break");
  });

  it("takes a minute more, a pause and a start from the Island", () => {
    prune([]);
    save(3, start(fresh(now), now));
    addMinute(3, now + 20_000);
    const more = load(3, now);
    expect(left(more, now + 20_000)).toBe(FOCUS_MS + 40_000);
    render(<FocusWidget id={3} size="S" calendar={gb} focus={more} now={now + 20_000} />);
    expect(document.body.textContent).toContain("25:40of 26 min");
    toggle(3, now + 80_000);
    expect(load(3, now)).toMatchObject({ since: null, left: FOCUS_MS - 20_000, today: 80_000 });
    toggle(3, now + 90_000);
    expect(load(3, now).since).toBe(now + 90_000);
    // Gone: nothing is made up for it.
    addMinute(9, now);
    toggle(9, now);
    expect(entry(9, now)).toBeNull();
  });

  it("says when the next phase starts", () => {
    expect(status(figma, now, time)).toBe("Break at 21:38");
    expect(status(fresh(now), now, time)).toBe("Not started");
    expect(status(pause(figma, now), now, time)).toBe("Paused");
    const onBreak = settle(figma, now + 18 * 60_000 + 24_000);
    expect(status(onBreak, now + 18 * 60_000 + 24_000, time)).toBe(
      "Focus at 21:43",
    );
  });
});

describe("Focus timer widget", () => {
  it("S: the time left of 25 min", () => {
    const { getByText } = render(
      <FocusWidget id={1} size="S" calendar={gb} focus={figma} now={now} />,
    );
    expect(getByText("18:24")).toBeTruthy();
    expect(getByText("of 25 min")).toBeTruthy();
  });

  it("M: the round, the next break and Pause", () => {
    const { getByText, getByRole } = render(
      <FocusWidget id={1} size="M" calendar={gb} focus={figma} now={now} />,
    );
    expect(getByText("Round 2 of 4")).toBeTruthy();
    expect(getByText("Break at 21:38")).toBeTruthy();
    expect(getByRole("button", { name: "Pause" })).toBeTruthy();
    expect(getByRole("button", { name: "Skip to the break" })).toBeTruthy();
    expect(
      getByRole("img", { name: "Round 2 of 4" }).querySelectorAll(
        '[data-at="done"]',
      ).length,
    ).toBe(1);
  });

  it("L: the tabs and today's focus time", () => {
    const { getByText, getByRole } = render(
      <FocusWidget id={1} size="L" calendar={gb} focus={figma} now={now} />,
    );
    expect(getByText("1h 15m")).toBeTruthy();
    expect(
      getByRole("tab", { name: "Focus" }).getAttribute("aria-selected"),
    ).toBe("true");
    expect(
      getByRole("tab", { name: "Break" }).getAttribute("aria-selected"),
    ).toBe("false");
  });

  it("Start runs it and saves it; Pause holds it", () => {
    vi.useFakeTimers();
    vi.setSystemTime(now);
    const { getByRole, getByText } = render(
      <FocusWidget id={3} size="M" calendar={gb} />,
    );
    expect(getByText("Not started")).toBeTruthy();
    fireEvent.click(getByRole("button", { name: "Start" }));
    expect(load(3, now).since).toBe(now);
    expect(getByRole("button", { name: "Pause" })).toBeTruthy();
    vi.setSystemTime(now + 5_000);
    fireEvent.click(getByRole("button", { name: "Pause" }));
    expect(load(3, now)).toMatchObject({ since: null, left: FOCUS_MS - 5_000 });
    expect(getByText("Paused")).toBeTruthy();
    vi.useRealTimers();
  });
});

describe("a round or a break that runs out by itself", () => {
  const MIN = 60_000;
  const open = (id: number, focus: Focus | null) => {
    if (focus) save(id, focus);
    const onEnded = vi.fn();
    const view = render(<FocusWidget id={id} size="M" calendar={gb} onEnded={onEnded} />);
    const press = (name: RegExp) => {
      fireEvent.click(view.getByRole("button", { name }));
    };
    const pass = (ms: number) => {
      act(() => {
        vi.advanceTimersByTime(ms);
      });
    };
    return { onEnded, press, pass, view };
  };
  const at = (ms: number) => {
    vi.useFakeTimers();
    vi.setSystemTime(ms);
  };
  afterEach(() => {
    cleanup();
    vi.useRealTimers();
  });

  it("has a round's end and its break's ahead of it, and none while paused", () => {
    const on = start(fresh(now), now);
    expect(endsOf(on)).toEqual([
      { phase: "focus", minutes: 25, at: now + FOCUS_MS },
      { phase: "break", minutes: 5, at: now + FOCUS_MS + BREAK_MS },
    ]);
    expect(endsOf(pause(on, now + MIN))).toEqual([]);
    expect(endsOf({ ...on, round: 4 })[1]).toMatchObject({ minutes: 15 });
  });

  it("is told once, at its time, with its own key", () => {
    at(now);
    const { onEnded, pass } = open(4, start(fresh(now), now));
    pass(FOCUS_MS - 1);
    expect(onEnded).not.toHaveBeenCalled();
    pass(1);
    expect(onEnded.mock.calls).toEqual([[{ kind: "focus", key: "focus:4", minutes: 25, endedAt: now + FOCUS_MS }]]);
    // The Island tells the same end by the same name, so the core posts one toast.
    expect(focusKey(4)).toBe("focus:4");
    pass(BREAK_MS);
    expect(onEnded).toHaveBeenLastCalledWith({
      kind: "break",
      key: "focus:4",
      minutes: 5,
      endedAt: now + FOCUS_MS + BREAK_MS,
    });
    // The next round waits for Start.
    pass(60 * MIN);
    expect(onEnded).toHaveBeenCalledTimes(2);
  });

  it("is not told when it was paused before its time", () => {
    at(now);
    const { onEnded, press, pass } = open(4, start(fresh(now), now));
    pass(FOCUS_MS - 1000);
    press(/pause/i);
    pass(60 * MIN);
    expect(onEnded).not.toHaveBeenCalled();
  });

  it("is told at the later time when a minute was added", () => {
    at(now);
    const { onEnded, pass } = open(4, start(fresh(now), now));
    pass(MIN);
    act(() => {
      addMinute(4, Date.now());
      window.dispatchEvent(new StorageEvent("storage", { key: "kaleo.focus.4" }));
    });
    pass(FOCUS_MS - MIN);
    expect(onEnded).not.toHaveBeenCalled();
    pass(MIN);
    expect(onEnded.mock.calls[0]?.[0]).toMatchObject({ kind: "focus", minutes: 26 });
  });

  it("is not told when it ended before the page was there, or once the widget is gone", () => {
    at(now + FOCUS_MS + 1000);
    const late = open(4, start(fresh(now), now));
    late.pass(1000);
    expect(late.onEnded).not.toHaveBeenCalled();
    late.view.unmount();
    late.pass(BREAK_MS);
    expect(late.onEnded).not.toHaveBeenCalled();
  });
});
