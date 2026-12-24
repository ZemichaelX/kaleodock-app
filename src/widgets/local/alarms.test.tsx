// Alarms where the PC flies and where its clocks change: a time on the
// clock, not a moment.
import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { timeWasSet } from "../../zone/zone";
import { AlarmWidget } from "./AlarmWidget";
import type { Alarm, Alarms } from "./alarms";
import { alarmStore, answered, comingRings, inZone, isOn, turn } from "./alarms";
import type { Ring } from "./core";
import { morning } from "./quiet";
import { load, save } from "./store";

const HOUR = 3_600_000;
const HOME = process.env.TZ;
const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
const alarm = (minutes: number, over: Partial<Alarm> = {}): Alarm => ({ id: 1, at: minutes, days: [], name: "", on: false, once: null, ...over });
const only = (one: Alarm, over: Partial<Alarms> = {}): Alarms => ({ list: [one], stopped: 0, snoozed: null, ...over });
/** When the only alarm of `alarms` rings next. */
const next = (alarms: Alarms, now: number) => comingRings(inZone(alarms, now), now)[0]?.at;

/** 21:00 on Tuesday 22 December in Berlin, and 05:00 the next day in Tokyo. */
const EVENING = Date.UTC(2026, 11, 22, 20);
const SEVEN = { berlin: Date.UTC(2026, 11, 23, 6), tokyo: Date.UTC(2026, 11, 22, 22), newYork: Date.UTC(2026, 11, 23, 12) };

const flyTo = (zone: string) => {
  process.env.TZ = zone;
  timeWasSet();
};

beforeEach(() => {
  vi.useFakeTimers({ now: EVENING });
  window.localStorage.clear();
  flyTo("Europe/Berlin");
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
  if (HOME === undefined) delete process.env.TZ;
  else process.env.TZ = HOME;
  timeWasSet();
});

describe("an alarm that rings once", () => {
  it("rings at 07:00 wherever the PC is by then", () => {
    const set = only(turn(alarm(420), true, EVENING));
    expect(next(set, EVENING)).toBe(SEVEN.berlin);
    flyTo("Asia/Tokyo");
    expect(next(set, EVENING)).toBe(SEVEN.tokyo);
    flyTo("America/New_York");
    expect(next(set, EVENING)).toBe(SEVEN.newYork);
    // The same one again while nothing changed, so nothing is saved.
    const there = inZone(set, EVENING);
    expect(inZone(there, EVENING)).toBe(there);
  });

  it("set by an older version is for the time it was set to", () => {
    const old = only(alarm(420, { on: true, once: SEVEN.berlin }));
    expect(next(old, EVENING)).toBe(SEVEN.berlin);
    for (const [zone, at] of [
      ["Asia/Tokyo", SEVEN.tokyo],
      ["America/New_York", SEVEN.newYork],
    ] as const) {
      flyTo(zone);
      expect(next(alarmStore.read(old) ?? only(alarm(0)), EVENING), zone).toBe(at);
    }
  });

  it("is for the next day once the clock went past it", () => {
    const set = only(turn(alarm(420), true, EVENING));
    // 08:00 in Tokyo, midnight in Berlin.
    flyTo("Asia/Tokyo");
    expect(next(set, SEVEN.tokyo + HOUR)).toBe(SEVEN.tokyo + 24 * HOUR);
  });

  it("is over in every zone once it rang", () => {
    const set = only(turn(alarm(420), true, EVENING));
    const rang = answered(set, { widget: 3, at: SEVEN.berlin, ring: SEVEN.berlin, again: null });
    flyTo("America/New_York");
    const later = SEVEN.berlin + HOUR;
    expect(next(rang, later)).toBeUndefined();
    expect(inZone(rang, later).list.some((one) => isOn(one, later))).toBe(false);
    // One the PC slept through still has its seven o'clock ahead of it there.
    expect(next(set, later)).toBe(SEVEN.newYork);
  });

  it("is kept with its day in the new zone", async () => {
    save(alarmStore, 3, only(turn(alarm(420), true, EVENING)));
    const told: Ring[][] = [];
    const setRings = (_: number, rings: Ring[]) => {
      told.push(rings);
      return Promise.resolve();
    };
    // Out of sight, as at night: it plans again all the same.
    vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    render(<AlarmWidget id={3} size="S" calendar={calendar} core={{ takeKeyboard: () => undefined, setRings }} />);
    expect(told.at(-1)?.map((ring) => ring.at)).toEqual([SEVEN.berlin]);
    await act(async () => {
      flyTo("Asia/Tokyo");
      await vi.advanceTimersByTimeAsync(1);
    });
    expect(told.at(-1)).toEqual([{ at: SEVEN.tokyo, wall: Date.UTC(2026, 11, 23, 7), id: 1, alarm: true, name: "" }]);
    expect(load(alarmStore, 3).list[0]?.once).toBe(SEVEN.tokyo);
    expect(screen.getByText("07:00")).toBeTruthy();
  });
});

describe("an alarm for every day", () => {
  it("is planned again in the new zone, a snoozed one stays", () => {
    const every = only(alarm(420, { days: [0, 1, 2, 3, 4, 5, 6], on: true }), { snoozed: { id: 1, at: EVENING + 5 * 60_000 } });
    flyTo("Asia/Tokyo");
    expect(comingRings(every, EVENING).slice(0, 2)).toMatchObject([
      { at: EVENING + 5 * 60_000, wall: null },
      { at: SEVEN.tokyo, wall: Date.UTC(2026, 11, 23, 7) },
    ]);
  });
});

describe("02:30 when the clocks change", () => {
  const daily = only(alarm(150, { days: [0, 1, 2, 3, 4, 5, 6], on: true }));

  it("rings once in March, at 03:00", () => {
    const before = Date.UTC(2026, 2, 28, 20);
    const jump = Date.UTC(2026, 2, 29, 1);
    const day = (rings: { at: number }[]) => rings.map((ring) => ring.at).filter((at) => at < before + 20 * HOUR);
    expect(day(comingRings(daily, before))).toEqual([jump]);
    expect(day(comingRings(only(turn(alarm(150), true, before)), before))).toEqual([jump]);
    expect(new Date(jump).getHours()).toBe(3);
  });

  it("rings once in October", () => {
    const before = Date.UTC(2026, 9, 24, 20);
    const [first, second] = [Date.UTC(2026, 9, 25, 0, 30), Date.UTC(2026, 9, 25, 1, 30)];
    const day = (now: number) => comingRings(daily, now).map((ring) => ring.at).filter((at) => at < before + 20 * HOUR);
    expect(day(before)).toEqual([first]);
    expect(day(first)).toEqual([]);
    const once = only(turn(alarm(150), true, before));
    expect(next(once, before)).toBe(first);
    expect(next(once, first)).toBeUndefined();
    // Set between the two, it is for the one to come, and stays there.
    const late = only(turn(alarm(150), true, first + 60_000));
    expect(next(late, first + 60_000)).toBe(second);
  });
});

describe("Do not disturb until morning", () => {
  it("knows the morning of the zone the PC is in, also when the clocks change", () => {
    expect(morning(EVENING)).toEqual({ at: SEVEN.berlin, wall: Date.UTC(2026, 11, 23, 7) });
    flyTo("Asia/Tokyo");
    expect(morning(EVENING).at).toBe(SEVEN.tokyo);
    flyTo("Europe/Berlin");
    expect(morning(Date.UTC(2026, 2, 28, 20)).at).toBe(Date.UTC(2026, 2, 29, 5));
  });
});
