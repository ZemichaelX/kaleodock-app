import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { BreakWidget } from "./BreakWidget";
import { BreathWidget } from "./BreathWidget";
import { EyeWidget, farAway } from "./EyeWidget";
import { StandWidget } from "./StandWidget";
import { WaterWidget } from "./WaterWidget";
import type { Use } from "./activity";
import { began, dueAt, gaps, runs, standingHours, useStoreOfDay, wholeDay } from "./activity";
import type { Breaks } from "./breaks";
import { BREAK, STAND, breakDay, breakNudge, breakStore, endBreak, later, takeBreak } from "./breaks";
import { begin, breathStore, phase } from "./breath";
import type { Stretch } from "./core";
import type { Eyes } from "./eyes";
import { eyeDay, eyeNudge, restNow, skipRest } from "./eyes";
import { pruneLocal } from "./registry";
import { load, save } from "./store";
import type { Water } from "./water";
import { addGlass, fromOunces, glassText, nextGlass, poured, takeBack, today, toOunces, waterNudge, waterStore } from "./water";
import { DAY, HOUR, MINUTE } from "./when";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
/** Saturday 5 December 2026, wherever the tests run. */
const at = (hour: number, minute = 0, second = 0) => new Date(2026, 11, 5, hour, minute, second).getTime();
const NOW = at(21, 27);
const from = (...times: [number, number][]): Stretch[] => times.map(([a, b]) => ({ from: a, to: b }));
const both = (...times: [number, number][]): Use => ({ live: from(...times), day: from(...times) });
const breaks = (over: Partial<Breaks> = {}): Breaks => ({ every: 50, sound: true, taken: [], snoozed: null, ...over });
const water = (glasses: number, over: Partial<Water> = {}): Water => ({
  glass: 250,
  goal: 8,
  sound: true,
  drunk: Array.from({ length: glasses }, (_, step) => at(12 + step, 45)),
  ...over,
});
const eyes = (...marks: Eyes["marks"][number][]): Eyes => ({ sound: true, marks });

const core = () => ({
  takeKeyboard: vi.fn(),
  setRings: vi.fn(() => Promise.resolve()),
  setNudge: vi.fn(() => Promise.resolve()),
  readUse: vi.fn(() => Promise.resolve(from([at(20), NOW]))),
});
const settle = () => act(() => vi.advanceTimersByTimeAsync(20));

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  window.localStorage.clear();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("the PC's use", () => {
  it("runs on through short gaps", () => {
    const day = from([0, 10], [12, 20], [30, 40]);
    expect(runs(day, 5)).toEqual(from([0, 20], [30, 40]));
    expect(runs(day, 20)).toEqual(from([0, 40]));
    expect(day).toEqual(from([0, 10], [12, 20], [30, 40]));
  });

  it("began after the last time away, or now with nothing seen", () => {
    expect(began(both([at(19), at(20)], [at(20, 30), NOW]), BREAK, NOW)).toBe(at(20, 30));
    expect(began(both(), BREAK, NOW)).toBe(NOW);
    expect(began(both([at(19), at(20)]), BREAK, NOW)).toBe(NOW);
  });

  it("keeps the morning over a restart, and lets yesterday go", () => {
    const kept = from([NOW - 2 * DAY, NOW - 2 * DAY + HOUR], [at(9), at(12)], [at(20), at(21)]);
    expect(wholeDay(kept, from([at(20), NOW]), NOW)).toEqual(from([at(9), at(12)], [at(20), NOW]));
    expect(wholeDay(kept.slice(0, 2), [], NOW)).toEqual(from([at(9), at(12)]));
  });

  it("counts the time away that began today", () => {
    const day = from([at(0) - 2 * HOUR, at(0) - HOUR], [at(9), at(10)], [at(10, 3), at(12)], [at(13), at(14)]);
    expect(gaps(day, BREAK, NOW)).toEqual(from([at(12), at(13)]));
    expect(gaps(day, STAND, NOW)).toHaveLength(2);
  });

  it("a snooze from before the last time away is over", () => {
    expect(dueAt(100, 50, null)).toBe(150);
    expect(dueAt(100, 50, [140, 190])).toBe(190);
    expect(dueAt(200, 50, [140, 190])).toBe(250);
    expect(later(150, 140, 1)).toEqual([140, 150 + MINUTE]);
    expect(later(150, 170, 1)).toEqual([170, 170 + MINUTE]);
  });
});

describe("Break reminder", () => {
  it("counts breaks away and by hand once, and the longest stretch", () => {
    const use = both([at(9), at(10, 5)], [at(10, 20), at(11)], [at(11, 10), at(11, 40)]);
    const day = breakDay(breaks({ taken: from([at(10, 5), at(10, 10)], [at(11, 20), at(11, 25)]) }), use, at(11, 40));
    expect(day).toMatchObject({ today: 3, longest: 65 * MINUTE, since: at(11, 25), due: at(12, 15), on: null });
  });

  it("takes a break, and ends it early", () => {
    const taken = takeBreak(breaks({ snoozed: [1, 2] }), NOW);
    expect(taken).toMatchObject({ snoozed: null, taken: from([NOW, NOW + BREAK]) });
    const back = endBreak(taken, NOW + 2 * MINUTE);
    expect(back.taken).toEqual(from([NOW, NOW + 2 * MINUTE]));
    expect(breakNudge(back)).toEqual({ every: 50, rest: 5, again: false, lasts: 0, from: NOW + 2 * MINUTE, snoozed: null, sound: true });
  });

  it("shows the time left, and tells the core", async () => {
    const ask = core();
    ask.readUse.mockResolvedValue(from([at(21, 20), NOW]));
    const { unmount } = render(<BreakWidget id={4} size="M" calendar={calendar} core={ask} />);
    await settle();
    expect(screen.getByText("43")).toBeTruthy();
    expect(screen.getByText("7 of 50 min since your last break, next at 22:10")).toBeTruthy();
    expect(ask.setNudge).toHaveBeenLastCalledWith(4, expect.objectContaining({ every: 50, rest: 5, sound: true }));
    unmount();
    expect(ask.setNudge).toHaveBeenLastCalledWith(4, null);
  });

  it("takes it now, rings at its end, and snoozes", async () => {
    const ask = core();
    render(<BreakWidget id={4} size="L" calendar={calendar} core={ask} />);
    await settle();
    // An hour and 27 minutes in: due.
    expect(screen.getByText("take a break")).toBeTruthy();
    fireEvent.click(screen.getByText("Snooze 10 min"));
    expect(screen.getByText("21:37")).toBeTruthy();
    fireEvent.click(screen.getByText("Take it now"));
    expect(screen.getByText("min left")).toBeTruthy();
    expect(ask.setRings).toHaveBeenLastCalledWith(4, [{ at: Date.now() + BREAK, alarm: false }]);
    fireEvent.click(screen.getByText("Back to it"));
    expect(screen.getByText("Take it now")).toBeTruthy();
    expect(ask.setRings).toHaveBeenLastCalledWith(4, []);
  });

  it("changes how often and the sound", () => {
    render(<BreakWidget id={4} size="S" calendar={calendar} core={core()} />);
    fireEvent.click(screen.getByRole("button", { name: /Change/ }));
    fireEvent.change(screen.getByLabelText("Every, min"), { target: { value: "3" } });
    expect(screen.getByText<HTMLButtonElement>("Save").disabled).toBe(true);
    fireEvent.change(screen.getByLabelText("Every, min"), { target: { value: "25" } });
    fireEvent.click(screen.getByRole("switch"));
    fireEvent.click(screen.getByText("Save"));
    expect(load(breakStore, 4)).toMatchObject({ every: 25, sound: false });
    expect(screen.getByText("25")).toBeTruthy();
  });
});

describe("Stand up", () => {
  it("counts the hours with a stand, from the first of the day", () => {
    const use = both([at(10), at(10, 40)], [at(10, 45), at(12, 59)], [at(14, 1), NOW]);
    const hours = standingHours(use, STAND, NOW);
    expect(hours.map((hour) => new Date(hour.at).getHours())).toEqual([10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21]);
    expect(hours.flatMap((hour, step) => (hour.stood ? [step] : []))).toEqual([0, 3]);
  });

  it("ends the strip at midnight, and moves it on past twelve hours", () => {
    expect(new Date(standingHours(both([at(20), NOW]), STAND, NOW)[0]?.at ?? 0).getHours()).toBe(12);
    expect(new Date(standingHours(both([at(6), NOW]), STAND, NOW)[0]?.at ?? 0).getHours()).toBe(10);
  });

  it("says how long, when next, and snoozes", async () => {
    const ask = core();
    ask.readUse.mockResolvedValue(from([at(10), at(20, 55)], [at(21), NOW]));
    render(<StandWidget id={5} size="L" calendar={calendar} core={ask} />);
    await settle();
    expect(screen.getByText("Sitting 27 min")).toBeTruthy();
    expect(screen.getByText("22:00")).toBeTruthy();
    fireEvent.click(screen.getByText("Snooze 15 min"));
    expect(screen.getByText("22:15")).toBeTruthy();
    expect(ask.setNudge).toHaveBeenLastCalledWith(5, expect.objectContaining({ every: 60, rest: 2, snoozed: [Date.now(), at(22, 15)] }));
  });
});

describe("Eye rest", () => {
  it("comes every 20 minutes and counts itself", () => {
    const use = (now: number) => both([at(9), at(10, 5)], [at(10, 10), now]);
    expect(eyeDay(eyes(), use(at(10, 25)), at(10, 25))).toMatchObject({ rests: 3, skipped: 0, due: at(10, 30), until: null });
    expect(eyeDay(eyes(), use(at(10, 30, 5)), at(10, 30, 5))).toMatchObject({ rests: 4, until: at(10, 30, 20), due: at(10, 50) });
    expect(eyeDay(eyes(), use(at(10, 30, 20)), at(10, 30, 20)).until).toBeNull();
  });

  it("is taken by hand", () => {
    const use = both([at(10), at(10, 7)]);
    const taken = restNow(eyes(), at(10, 7));
    expect(eyeDay(taken, use, at(10, 7, 3))).toMatchObject({ rests: 1, until: at(10, 7, 20), due: at(10, 27) });
    expect(eyeNudge(taken)).toMatchObject({ every: 20, rest: 1, lasts: 20, from: at(10, 7) });
  });

  it("is skipped: the next one, the one going on, or one by hand", () => {
    const use = both([at(10), at(10, 21)]);
    const ahead = skipRest(eyes(), eyeDay(eyes(), both([at(10), at(10, 7)]), at(10, 7)), at(10, 7));
    expect(eyeDay(ahead, both([at(10), at(10, 7)]), at(10, 7))).toMatchObject({ rests: 0, skipped: 1, due: at(10, 40), until: null });
    expect(eyeDay(ahead, both([at(10), at(10, 41)]), at(10, 41))).toMatchObject({ rests: 1, skipped: 1 });

    const now = at(10, 20, 4);
    const during = skipRest(eyes(), eyeDay(eyes(), use, now), now);
    expect(eyeDay(during, use, now)).toMatchObject({ rests: 0, skipped: 1, until: null, due: at(10, 40) });

    const hand = restNow(eyes(), now);
    expect(eyeDay(skipRest(hand, eyeDay(hand, use, now), now), use, now)).toMatchObject({ skipped: 1, until: null });
  });

  it("counts the seconds down when it is due", async () => {
    const ask = core();
    ask.readUse.mockResolvedValue(from([at(21, 7, 40), NOW]));
    render(<EyeWidget id={6} size="M" calendar={calendar} core={ask} />);
    await settle();
    expect(screen.getByText("min to your next rest")).toBeTruthy();
    await act(() => vi.advanceTimersByTimeAsync(45_000));
    expect(screen.getByText("s, look 20 ft away")).toBeTruthy();
    await act(() => vi.advanceTimersByTimeAsync(20_000));
    expect(screen.getByText("min to your next rest")).toBeTruthy();
  });

  it("starts at once when it is asked for between two ticks", async () => {
    vi.setSystemTime(NOW + 10_000);
    const ask = core();
    ask.readUse.mockResolvedValue(from([at(21, 20), NOW]));
    render(<EyeWidget id={6} size="L" calendar={calendar} core={ask} />);
    await settle();
    await act(() => vi.advanceTimersByTimeAsync(7_000));
    fireEvent.click(screen.getByText("Rest now"));
    expect(screen.getByText("seconds")).toBeTruthy();
    await act(() => vi.advanceTimersByTimeAsync(5_000));
    expect(screen.getByText("16")).toBeTruthy();
    fireEvent.click(screen.getByText("Skip"));
    expect(screen.getByText("min to rest")).toBeTruthy();
  });

  it("speaks metres where feet aren't used", () => {
    expect([farAway("en-US"), farAway("en-GB"), farAway("de-DE")]).toEqual(["20 ft", "20 ft", "6 m"]);
  });
});

describe("Water", () => {
  it("counts today's glasses and takes one back", () => {
    const list = addGlass({ ...water(2), drunk: [at(12) - DAY, at(12)] }, NOW);
    expect(list.drunk).toEqual([at(12), NOW]);
    expect(takeBack(list, NOW).drunk).toEqual([at(12)]);
    expect(today(list, NOW + DAY)).toEqual([]);
  });

  it("asks an hour and a quarter after the last one, until the goal", () => {
    const use = both([at(20), NOW]);
    expect(nextGlass(water(5), both([at(10), NOW]), NOW)).toBe(at(18));
    expect(nextGlass(water(0), use, NOW)).toBe(at(21, 15));
    expect(nextGlass(water(8), use, NOW)).toBeNull();
    expect(waterNudge(water(5), NOW)).toMatchObject({ every: 75, from: at(16, 45) });
    // Met: tomorrow's is told now, as the page may rest when the day turns.
    expect(waterNudge(water(8), NOW)).toMatchObject({ every: 75, from: at(24) });
  });

  it("writes litres, and ounces in the United States", () => {
    expect(poured(5, 250, "en-GB")).toEqual({ figure: "1.25", unit: "L" });
    expect(poured(5, 250, "de-DE").figure).toBe("1,25");
    expect(poured(5, 250, "en-US")).toEqual({ figure: "40", unit: "fl oz" });
    expect([glassText(250, "en-GB"), glassText(250, "en-US")]).toEqual(["250 ml", "8 fl oz"]);
    expect(toOunces(fromOunces(12))).toBe(12);
  });

  it("logs with one click, on every Water widget", async () => {
    render(
      <>
        <WaterWidget id={1} size="S" calendar={calendar} core={core()} />
        <WaterWidget id={2} size="M" calendar={calendar} core={core()} />
      </>,
    );
    fireEvent.click(screen.getByRole("button", { name: "0 L of 2 L today. Add a glass" }));
    await settle();
    expect(screen.getByText("1 of 8 glasses, 250 ml each")).toBeTruthy();
    fireEvent.click(screen.getByText("Add a glass"));
    await settle();
    expect(screen.getAllByText("0.5")).toHaveLength(2);
    fireEvent.click(screen.getByText("Last glass 21:27"));
    fireEvent.click(screen.getByRole("button", { name: "Take back a glass" }));
    expect(load(waterStore, 0).drunk).toHaveLength(1);
  });
});

describe("Breathing", () => {
  it("is four seconds in and six out, from a whole second", () => {
    const session = begin(1, NOW + 300);
    expect(session).toEqual({ from: NOW + 2000, to: NOW + 2000 + MINUTE });
    const steps = [0, 3999, 4000, 9999, 10_000].map((ms) => phase(session, session.from + ms));
    expect(steps).toEqual(["in", "in", "out", "out", "in"]);
    expect(phase(session, NOW + 500)).toBe("ready");
  });

  it("counts a session seen through, and not one stopped", async () => {
    render(<BreathWidget size="L" />);
    expect(screen.getByText("No sessions yet today")).toBeTruthy();
    fireEvent.click(screen.getByText("Start"));
    await act(() => vi.advanceTimersByTimeAsync(3000));
    expect(screen.getByRole("status").textContent).toBe("Breathe in");
    fireEvent.click(screen.getByText("Stop"));
    fireEvent.click(screen.getByText("3 min"));
    fireEvent.click(screen.getByText("Start"));
    await act(() => vi.advanceTimersByTimeAsync(3 * MINUTE + 3000));
    expect(screen.getByText("Today: 1 session, 3 min")).toBeTruthy();
    expect(screen.getByText("Start")).toBeTruthy();
    expect(load(breathStore, 0).minutes).toBe(3);
  });
});

it("keeps the day's water when a widget goes, and not its reminder's settings", () => {
  save(waterStore, 0, water(3));
  save(breakStore, 4, breaks({ every: 30 }));
  save(useStoreOfDay, 0, from([at(9), at(10)]));
  pruneLocal([]);
  expect(load(waterStore, 0).drunk).toHaveLength(3);
  expect(load(useStoreOfDay, 0)).toHaveLength(1);
  expect(load(breakStore, 4).every).toBe(50);
});
