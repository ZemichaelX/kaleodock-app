import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { CalendarView } from "../ipc/bindings";
import { WeekNumber, weekFacts } from "./WeekNumber";

const gb: CalendarView = { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false };
const us: CalendarView = { locale: "en-US", firstDay: 6, firstWeek: 0, hour12: true };
// Saturday 5 December 2026, the Figma frames' day: ISO week 49 of 53.
const day = { year: 2026, month: 11, date: 5 };
const iso = { firstDay: 0, firstWeek: 2 };

describe("Week number", () => {
  it("knows where the week stands in its year", () => {
    expect(weekFacts(day, iso)).toEqual({ week: 49, year: 2026, weeks: 53, left: 4, done: 93, apart: false });
    // 1 January 2027 is in week 53 of 2026: no weeks left, the year is 2026.
    expect(weekFacts({ year: 2027, month: 0, date: 1 }, iso)).toMatchObject({ week: 53, year: 2026, left: 0 });
  });

  it("S: the number over a bar for each week, this one taller", () => {
    const { container, getByText } = render(<WeekNumber size="S" calendar={gb} day={day} />);
    expect(getByText("49")).toBeTruthy();
    expect(getByText("4 weeks left in 2026")).toBeTruthy();
    const bars = [...container.querySelectorAll(".kd-week-bar")].map((bar) => bar.getAttribute("data-state"));
    expect(bars).toHaveLength(53);
    expect(bars.filter((state) => state === "gone")).toHaveLength(48);
    expect(bars[48]).toBe("now");
    expect(bars.filter((state) => state === "ahead")).toHaveLength(4);
    expect(container.querySelector('[data-icon="calendar-week"]')).toBeTruthy();
  });

  it("M: this week's days, the year done and the ends of the bar", () => {
    const { getByText } = render(<WeekNumber size="M" calendar={gb} day={day} />);
    expect(getByText("30 Nov to 6 Dec")).toBeTruthy();
    expect(getByText("93% done")).toBeTruthy();
    expect(getByText("Week 1")).toBeTruthy();
    expect(getByText("Week 53")).toBeTruthy();
  });

  it("L: every week of the year, this one marked", () => {
    const { container, getByText, getAllByRole } = render(<WeekNumber size="L" calendar={gb} day={day} />);
    // Its header is a line of its own, as every widget's (KD-256).
    expect(container.querySelector(".kd-week-head")?.textContent).toBe("Week2026");
    expect(container.querySelector(".kd-w-display-xl")?.textContent).toBe("49");
    expect(getByText("30 November to 6 December")).toBeTruthy();
    expect(getByText("Day 339 of 365")).toBeTruthy();
    expect(getByText("4 weeks left")).toBeTruthy();
    const cells = getAllByRole("listitem");
    expect(cells).toHaveLength(53);
    expect(cells[48]?.getAttribute("data-state")).toBe("now");
  });

  it("follows the regional format's weeks", () => {
    // US weeks start on Sunday and week 1 holds 1 January: 5 December 2026
    // is in week 49 of 2026, which has 53 weeks of that kind.
    const { getByText } = render(<WeekNumber size="M" calendar={us} day={day} />);
    expect(getByText("Nov 29 to Dec 5")).toBeTruthy();
  });

  // The week, then what counts days, on the six days around New Year.
  it.each([
    ["ISO weeks", gb, [
      [2026, 11, 29, "53", "2026", "99% done", "The last week", "Day 363 of 365"],
      [2026, 11, 30, "53", "2026", "100% done", "The last week", "Day 364 of 365"],
      [2026, 11, 31, "53", "2026", "100% done", "The last week", "Day 365 of 365"],
      [2027, 0, 1, "53", "2026", "2027, 0% done", "The last week of 2026", "Day 1 of 365 in 2027"],
      [2027, 0, 2, "53", "2026", "2027, 1% done", "The last week of 2026", "Day 2 of 365 in 2027"],
      [2027, 0, 3, "53", "2026", "2027, 1% done", "The last week of 2026", "Day 3 of 365 in 2027"],
      [2027, 0, 4, "1", "2027", "1% done", "51 weeks left", "Day 4 of 365"],
    ]],
    ["US weeks", us, [
      [2026, 11, 26, "52", "2026", "99% done", "The last week", "Day 360 of 365"],
      [2026, 11, 27, "1", "2027", "2026, 99% done", "51 weeks left in 2027", "Day 361 of 365 in 2026"],
      [2026, 11, 29, "1", "2027", "2026, 99% done", "51 weeks left in 2027", "Day 363 of 365 in 2026"],
      [2026, 11, 30, "1", "2027", "2026, 100% done", "51 weeks left in 2027", "Day 364 of 365 in 2026"],
      [2026, 11, 31, "1", "2027", "2026, 100% done", "51 weeks left in 2027", "Day 365 of 365 in 2026"],
      [2027, 0, 1, "1", "2027", "0% done", "51 weeks left", "Day 1 of 365"],
      [2027, 0, 2, "1", "2027", "1% done", "51 weeks left", "Day 2 of 365"],
      [2027, 0, 3, "2", "2027", "1% done", "50 weeks left", "Day 3 of 365"],
    ]],
  ] as const)("keeps the week's year and the day's apart around New Year: %s", (_, calendar, rows) => {
    for (const [year, month, date, week, weeksOf, done, left, count] of rows) {
      const on = { year, month, date };
      const m = render(<WeekNumber size="M" calendar={calendar} day={on} />);
      expect([...m.container.querySelectorAll(".kd-week-year-head > span")].map((one) => one.textContent), `M, ${String(date)}`).toEqual([weeksOf, done]);
      m.unmount();
      const l = render(<WeekNumber size="L" calendar={calendar} day={on} />);
      const texts = [".kd-w-display-xl", ".kd-chip", ".kd-week-l > .kd-week-ends > :first-child", ".kd-week-l > .kd-week-ends > :last-child"];
      expect(texts.map((one) => l.container.querySelector(one)?.textContent), `L, ${String(date)}`).toEqual([week, weeksOf, left, count]);
      l.unmount();
      const s = render(<WeekNumber size="S" calendar={calendar} day={on} />);
      const foot = left.includes(weeksOf) ? left : left === "The last week" ? `${left} of ${weeksOf}` : `${left} in ${weeksOf}`;
      expect(s.container.querySelector(".kd-week-foot .kd-w-label")?.textContent, `S, ${String(date)}`).toBe(foot);
      s.unmount();
    }
  });

  it("says so in the last week", () => {
    const { getByText } = render(<WeekNumber size="S" calendar={gb} day={{ year: 2027, month: 0, date: 1 }} />);
    expect(getByText("The last week of 2026")).toBeTruthy();
  });
});
