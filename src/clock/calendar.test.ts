import { describe, expect, it } from "vitest";
import { firstDayOfWeek, isoWeek, monthWeeks, weekdayNames } from "./calendar";

const today = new Date(2026, 11, 5, 21, 27);

describe("monthWeeks", () => {
  it("lays December 2026 out as Figma does, from Monday", () => {
    const weeks = monthWeeks(2026, 11, 1, today);
    expect(weeks).toHaveLength(5);
    expect(weeks[0]?.map((day) => day.date.getDate())).toEqual([30, 1, 2, 3, 4, 5, 6]);
    expect(weeks[0]?.[0]?.inMonth).toBe(false);
    expect(weeks[4]?.map((day) => day.date.getDate())).toEqual([28, 29, 30, 31, 1, 2, 3]);
    expect(weeks[4]?.[4]?.inMonth).toBe(false);
    expect(weeks.flat().filter((day) => day.today).map((day) => day.date.getDate())).toEqual([5]);
  });

  it("starts on Sunday where the locale does", () => {
    const weeks = monthWeeks(2026, 11, 0, today);
    expect(weeks[0]?.map((day) => day.date.getDate())).toEqual([29, 30, 1, 2, 3, 4, 5]);
  });

  it("takes six weeks when the month needs them, and four when it fits", () => {
    expect(monthWeeks(2026, 7, 1, today)).toHaveLength(6);
    expect(monthWeeks(2027, 1, 1, today)).toHaveLength(4);
  });
});

describe("isoWeek", () => {
  it("numbers weeks as ISO 8601 does", () => {
    expect(isoWeek(today)).toBe(49);
    expect(isoWeek(new Date(2026, 0, 1))).toBe(1);
    expect(isoWeek(new Date(2027, 0, 1))).toBe(53);
    expect(isoWeek(new Date(2024, 11, 30))).toBe(1);
  });
});

describe("weekdays", () => {
  it("reads the locale's first day, Monday where it can't", () => {
    expect(firstDayOfWeek(["en-US"])).toBe(0);
    expect(firstDayOfWeek(["en-GB"])).toBe(1);
    expect(firstDayOfWeek([])).toBe(1);
  });

  it("names them from the first day", () => {
    const names = weekdayNames(["en-GB"], 1);
    expect(names.map((name) => name.short)).toEqual(["M", "T", "W", "T", "F", "S", "S"]);
    expect(names[0]?.long).toBe("Monday");
    expect(weekdayNames(["en-US"], 0)[0]?.long).toBe("Sunday");
  });
});
