import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { WeekNumber } from "../widgets/WeekNumber";
import { ClockFlyout } from "./ClockFlyout";

const gb = { locale: "en-GB", hour12: false, seconds: true };
// Monday first, and week 1 has four days: Windows for the United Kingdom.
const iso = { firstDay: 0, firstWeek: 2 };

describe("ClockFlyout", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["Date", "setTimeout", "clearTimeout"] });
    vi.setSystemTime(new Date(2026, 11, 5, 21, 27, 8));
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("shows the time, the date and the month as Figma does (882:43448)", () => {
    const { container } = render(<ClockFlyout clock={gb} week={iso} />);
    expect(container.querySelector(".cf-time")?.textContent).toBe("21:27");
    expect(screen.getByText("Saturday 5 December")).toBeTruthy();
    expect(screen.getByText("December 2026")).toBeTruthy();
    expect(screen.getByText("Week 49")).toBeTruthy();
    const heads = [...container.querySelectorAll("th")].map((th) => th.textContent);
    expect(heads).toEqual(["M", "T", "W", "T", "F", "S", "S"]);
    expect(container.querySelectorAll("tbody tr")).toHaveLength(5);
    const today = container.querySelector('[aria-current="date"]');
    expect(today?.getAttribute("aria-label")).toBe("Saturday, 5 December 2026");
    expect(container.querySelector("tbody td")?.hasAttribute("data-outside")).toBe(true);
  });

  it("goes a month on and back by button and key, and Home comes back", () => {
    const { container } = render(<ClockFlyout clock={gb} week={iso} />);
    fireEvent.click(screen.getByRole("button", { name: "Next month" }));
    expect(screen.getByText("January 2027")).toBeTruthy();
    expect(screen.getByText("Week 53")).toBeTruthy();
    expect(container.querySelector('[aria-current="date"]')).toBeNull();
    const main = container.querySelector(".cf-main");
    if (!main) throw new Error("no flyout");
    fireEvent.keyDown(main, { key: "PageUp" });
    fireEvent.keyDown(main, { key: "PageUp" });
    expect(screen.getByText("November 2026")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Previous month" }));
    expect(screen.getByText("October 2026")).toBeTruthy();
    fireEvent.keyDown(main, { key: "Home" });
    expect(screen.getByText("December 2026")).toBeTruthy();
  });

  it("follows the regional format: a 12-hour clock and weeks from Sunday", () => {
    const { container } = render(<ClockFlyout clock={{ locale: "en-US", hour12: true, seconds: false }} week={{ firstDay: 6, firstWeek: 0 }} />);
    expect(container.querySelector(".cf-time")?.textContent).toMatch(/^9:27\sPM$/);
    expect(container.querySelector("th")?.getAttribute("abbr")).toBe("Sunday");
  });

  it("numbers a week as the Week number widget does, by the region's rule", () => {
    // 1 January 2027 is a Friday.
    vi.setSystemTime(new Date(2027, 0, 1, 12));
    for (const [rule, week] of [
      [iso, 53],
      [{ firstDay: 6, firstWeek: 0 }, 1],
      [{ firstDay: 0, firstWeek: 1 }, 52],
    ] as const) {
      const flyout = render(<ClockFlyout clock={gb} week={rule} />);
      const widget = render(<WeekNumber size="S" calendar={{ locale: "en-GB", hour12: false, ...rule }} />);
      expect(flyout.container.querySelector(".cf-week")?.textContent).toBe(`Week ${String(week)}`);
      expect(widget.container.textContent).toContain(String(week));
      flyout.unmount();
      widget.unmount();
    }
  });

  it("starts the week on the region's day, also where the language would start on another", () => {
    // Windows' "First day of week" can be set by hand.
    const { container } = render(<ClockFlyout clock={gb} week={{ firstDay: 5, firstWeek: 2 }} />);
    expect(container.querySelector("th")?.getAttribute("abbr")).toBe("Saturday");
  });
});
