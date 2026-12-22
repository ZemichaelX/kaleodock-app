import { describe, expect, it } from "vitest";
import { addDays, dayOfYear, daysInYear, monthGrid, untilMidnight, weekNumber, weekOf, weekday } from "./calendar";
import type { Day, WeekRule } from "./calendar";

const iso: WeekRule = { firstDay: 0, firstWeek: 2 };
const us: WeekRule = { firstDay: 6, firstWeek: 0 };
const day = (year: number, month: number, date: number): Day => ({ year, month: month - 1, date });

describe("calendar", () => {
  it("names the weekday, Monday first", () => {
    expect(weekday(day(2026, 12, 5))).toBe(5); // Saturday
    expect(weekday(day(2026, 12, 7))).toBe(0); // Monday
  });

  it("counts ISO weeks (Figma: 5 December 2026 is week 49)", () => {
    expect(weekNumber(day(2026, 12, 5), iso)).toBe(49);
    expect(weekNumber(day(2026, 12, 28), iso)).toBe(53);
    // 2027 starts on a Friday: 1 January is still week 53 of 2026.
    expect(weekNumber(day(2027, 1, 1), iso)).toBe(53);
    expect(weekNumber(day(2027, 1, 4), iso)).toBe(1);
    // 2024-12-30 (a Monday) is week 1 of 2025.
    expect(weekNumber(day(2024, 12, 30), iso)).toBe(1);
  });

  it("counts US weeks: from Sunday, week 1 holds 1 January", () => {
    expect(weekNumber(day(2026, 1, 1), us)).toBe(1);
    expect(weekNumber(day(2026, 1, 4), us)).toBe(2);
    expect(weekNumber(day(2026, 12, 26), us)).toBe(52);
    // 27 December starts the week that holds 1 January 2027: week 1.
    expect(weekNumber(day(2026, 12, 31), us)).toBe(1);
  });

  it("counts from the first full week", () => {
    const full: WeekRule = { firstDay: 0, firstWeek: 1 };
    // 1 January 2026 is a Thursday: the first full week starts on 5 January.
    // 4 January sits in the week from 29 December, week 52 of 2025 (whose
    // first full week began on 6 January 2025).
    expect(weekNumber(day(2026, 1, 4), full)).toBe(52);
    expect(weekNumber(day(2026, 1, 5), full)).toBe(1);
  });

  it("knows the day of the year (Figma: day 339 of 365, 26 left)", () => {
    expect(dayOfYear(day(2026, 12, 5))).toBe(339);
    expect(daysInYear(2026)).toBe(365);
    expect(daysInYear(2028)).toBe(366);
  });

  it("lays out this week and the month from the first day of the week", () => {
    expect(weekOf(day(2026, 12, 5), iso).map((d) => d.date)).toEqual([30, 1, 2, 3, 4, 5, 6]);
    const grid = monthGrid(day(2026, 12, 5), iso);
    expect(grid.length).toBe(5);
    expect(grid[0]?.[0]).toEqual(day(2026, 11, 30));
    expect(grid[4]?.[6]).toEqual(day(2027, 1, 3));
    expect(monthGrid(day(2026, 12, 5), us)[0]?.[0]).toEqual(day(2026, 11, 29));
  });

  it("moves across a daylight-saving change by whole days", () => {
    expect(addDays(day(2026, 3, 28), 2)).toEqual(day(2026, 3, 30));
    expect(addDays(day(2026, 10, 24), 2)).toEqual(day(2026, 10, 26));
  });

  it("waits until just after midnight", () => {
    const ms = untilMidnight(new Date(2026, 11, 5, 23, 59, 0));
    expect(ms).toBe(61_000);
  });
});
