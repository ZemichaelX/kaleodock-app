import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { HolidaysWidget } from "./HolidaysWidget";
import { WorldClockWidget } from "./WorldClockWidget";
import { linesIn } from "./figure";
import type { HolidayTable } from "./holidays";
import { lineOf } from "./notes";

const calendar = (locale: string) => ({ locale, hour12: true }) as CalendarView;

const table = (first: string, second: string): HolidayTable => ({
  first: 2026,
  last: 2026,
  regions: { TR: [[first, "0423"], [second, "0519"]] },
});

const holidays = (size: "S" | "M" | "L", first: string, second: string) =>
  render(
    <HolidaysWidget id={1} size={size} calendar={calendar("en-US")} takeKeyboard={vi.fn()} region="TR" table={table(first, second)} now={new Date(2026, 3, 1).getTime()} />,
  ).container;

const CHILDREN = "National Sovereignty and Children's Day";

describe("a holiday with a long name", () => {
  it("has the lines it needs at every size", () => {
    expect(linesIn("Labour Day", 128)).toBe(1);
    expect(linesIn(CHILDREN, 196)).toBe(2);
    for (const size of ["S", "M", "L"] as const) {
      const name = holidays(size, CHILDREN, "Labour Day").querySelector(`[title="${CHILDREN}"]`);
      expect(name?.className).toContain("kl-two");
    }
  });

  it("is large while it fits on one line", () => {
    expect(holidays("S", "Labour Day", "Victory Day").querySelector("[title='Labour Day']")?.className).toBe("kd-w-display-s");
    // 13 letters, and three wide ones among them.
    expect(holidays("S", "Midsummer Eve", "Victory Day").querySelector("[title='Midsummer Eve']")?.className).toContain("kd-w-title");
  });

  it("never pushes out the date of the one after", () => {
    const after = (size: "S" | "M", first: string, second: string) => holidays(size, first, second).querySelector(`[title="${second}"]`)?.textContent.replaceAll("\u00a0", " ");
    expect(after("S", "Labour Day", "Victory Day")).toBe("Then Victory Day, May 19");
    expect(after("M", "Labour Day", `${CHILDREN} (observed)`)).toBe(`Next: ${CHILDREN} (observed), May 19`);
    expect(after("S", "Labour Day", `${CHILDREN} (observed)`)).toBe(`Then May 19, ${CHILDREN} (observed)`);
    expect(after("S", "Prophet Muhammad's Birthday", "National Day")).toBe("May 19, National Day");
    // Four lines of a name leave none at S.
    expect(after("S", "Struggle for Freedom and Democracy Day and International Students' Day", "Christmas Eve")).toBeUndefined();
  });
});

describe("World clock at S", () => {
  const draw = (locale: string) =>
    render(
      <WorldClockWidget
        id={2}
        size="S"
        calendar={calendar(locale)}
        search={vi.fn(() => Promise.resolve([]))}
        takeKeyboard={vi.fn()}
        places={[{ name: "Los Angeles", zone: "America/Los_Angeles" }]}
        home={{ name: "New York", zone: "America/New_York" }}
        now={Date.UTC(2026, 8, 24, 2, 58)}
      />,
    ).container.querySelector(".kl-time");

  it("makes the figures smaller beside a word wider than PM", () => {
    const figures = (locale: string) => draw(locale)?.querySelector(".kd-w-display-s");
    expect(figures("en-US")?.className).toBe("kd-w-display-s");
    expect(figures("zh-TW")?.className).toContain("kl-city-small");
    expect(figures("am-ET")?.className).toContain("kl-city-small");
    expect(figures("bg-BG")?.textContent).toBe("7:58");
  });
});

describe("a note with a mark that turns text", () => {
  it("is named without it", () => {
    render(<span>{lineOf({ id: 1, text: "Invoice\u202e gpj", items: [], edited: null })}</span>);
    expect(screen.getByText("Invoice gpj")).toBeTruthy();
  });
});
