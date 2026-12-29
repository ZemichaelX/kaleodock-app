import { describe, expect, it } from "vitest";
import { monthWeeks, weekdayNames } from "./calendar";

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

describe("weekdays", () => {
  it("names them from the first day", () => {
    const names = weekdayNames(["en-GB"], 1);
    expect(names.map((name) => name.short)).toEqual(["M", "T", "W", "T", "F", "S", "S"]);
    expect(names[0]?.long).toBe("Monday");
    expect(weekdayNames(["en-US"], 0)[0]?.long).toBe("Sunday");
  });
});
