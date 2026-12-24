import { act, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../ipc/bindings";
import { timeWasSet } from "../zone/zone";
import { AnalogClock, FACE, handAngles } from "./AnalogClock";
import { zoneCity } from "./zoneCity";

const gb: CalendarView = { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false };
const us: CalendarView = { locale: "en-US", firstDay: 6, firstWeek: 0, hour12: true };
// Saturday 5 December 2026, 21:27:08 (the Figma frames' moment).
const at = new Date(2026, 11, 5, 21, 27, 8);

function rotation(line: Element | null | undefined): number {
  const match = /rotate\(([-\d.]+)\)/.exec(line?.getAttribute("transform") ?? "");
  return Number(match?.[1]);
}

describe("Analog clock", () => {
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it("turns the hands with the time", () => {
    expect(handAngles(new Date(2026, 0, 1, 0, 0, 0))).toEqual({ hour: 0, minute: 0, second: 0 });
    expect(handAngles(new Date(2026, 0, 1, 15, 0, 0))).toEqual({ hour: 90, minute: 0, second: 0 });
    const late = handAngles(new Date(2026, 0, 1, 21, 30, 30));
    expect(late.second).toBe(180);
    expect(late.minute).toBeCloseTo(183);
    expect(late.hour).toBeCloseTo(285.25);
  });

  it("names the place from the time zone", () => {
    expect(zoneCity("Africa/Nairobi")).toBe("Nairobi");
    // A time and no place.
    expect(zoneCity("Etc/UTC")).toBeNull();
    expect(zoneCity("America/New_York")).toBe("New York");
    expect(zoneCity("America/Argentina/Buenos_Aires")).toBe("Buenos Aires");
    expect(zoneCity("UTC")).toBeNull();
    expect(zoneCity(undefined)).toBeNull();
  });

  it("S is the dial and the place", () => {
    const { container, getByText } = render(<AnalogClock size="S" calendar={gb} at={at} zone="America/New_York" />);
    const face = container.querySelector("svg.kd-clock-face");
    expect(face?.getAttribute("width")).toBe("108");
    expect(container.querySelectorAll(".kd-clock-cardinal")).toHaveLength(4);
    expect(container.querySelectorAll(".kd-clock-hour")).toHaveLength(8);
    expect(container.querySelectorAll(".kd-clock-minute")).toHaveLength(48);
    expect(rotation(container.querySelector(".kd-clock-second"))).toBe(48);
    expect(getByText("New York")).toBeTruthy();
  });

  it("draws the face to the Figma measures at each size", () => {
    const { container } = render(<AnalogClock size="M" calendar={gb} at={at} zone="UTC" />);
    const second = container.querySelector(".kd-clock-second");
    // M's dial is 132: the second hand reaches 0.4 of it and is 0.01 wide.
    expect(Number(second?.getAttribute("y2"))).toBeCloseTo(-FACE.secondHand.tip * 132);
    expect(Number(second?.getAttribute("stroke-width"))).toBeCloseTo(1.32);
    const minute = container.querySelector(".kd-clock-minute");
    expect(Number(minute?.getAttribute("stroke-width"))).toBe(1);
    const hour = container.querySelector(".kd-clock-hour");
    expect(Number(hour?.getAttribute("stroke-width"))).toBeCloseTo(1.584);
  });

  it("M writes the time and date in the regional format", () => {
    const { getByText, rerender } = render(<AnalogClock size="M" calendar={gb} at={at} zone="America/New_York" />);
    expect(getByText("21:27")).toBeTruthy();
    expect(getByText("Saturday 5 December")).toBeTruthy();
    rerender(<AnalogClock size="M" calendar={us} at={at} zone="America/New_York" />);
    // Apart: in one piece at the figures' size, "12:38 PM" lost part of its M.
    expect(getByText("9:27").className).toBe("kd-w-display-xl");
    expect(getByText("PM").className).toBe("kd-w-title");
    rerender(<AnalogClock size="M" calendar={{ ...us, locale: "ko-KR" }} at={at} zone="America/New_York" />);
    expect(getByText("9:27")).toBeTruthy();
    expect(getByText("오후")).toBeTruthy();
  });

  it("L puts the place after the date, and leaves it out for a zone with no city", () => {
    const { getByText, rerender } = render(<AnalogClock size="L" calendar={gb} at={at} zone="America/New_York" />);
    expect(getByText("Saturday 5 December, New York")).toBeTruthy();
    rerender(<AnalogClock size="L" calendar={gb} at={at} zone="UTC" />);
    expect(getByText("Saturday 5 December")).toBeTruthy();
  });

  it("three clocks share one timer, and a tick moves only the second hand", () => {
    vi.useFakeTimers({ now: new Date(2026, 11, 5, 21, 27, 10) });
    const { container } = render(
      <>
        <AnalogClock size="S" calendar={gb} />
        <AnalogClock size="M" calendar={gb} />
        <AnalogClock size="L" calendar={gb} />
      </>,
    );
    act(() => {
      vi.advanceTimersByTime(0);
    });
    expect(vi.getTimerCount()).toBe(1);
    const made = vi.spyOn(Intl, "DateTimeFormat");
    const hands = () => [...container.querySelectorAll(".kd-clock-hand")].map(rotation);
    const before = hands();
    act(() => {
      vi.advanceTimersByTime(2_100);
    });
    expect([...container.querySelectorAll(".kd-clock-second")].map(rotation)).toEqual([72, 72, 72]);
    expect(hands()).toEqual(before);
    expect(made).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(3_000);
    });
    // The minute hand moves on half a degree every five seconds.
    expect(hands()[1]).toBeCloseTo((before[1] ?? 0) + 0.5);
  });

  it("follows a change of time zone in Windows, the written time with the place", () => {
    const home = process.env.TZ;
    vi.useFakeTimers({ now: new Date(2026, 11, 5, 21, 27, 10) });
    try {
      const { getByText } = render(<AnalogClock size="M" calendar={gb} />);
      process.env.TZ = "Asia/Tokyo";
      act(() => {
        timeWasSet();
      });
      expect(getByText("Tokyo")).toBeTruthy();
      const there = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit", timeZone: "Asia/Tokyo" });
      expect(getByText(there.format(new Date()))).toBeTruthy();
      // Without a word of it, within the minute.
      process.env.TZ = "America/New_York";
      act(() => {
        vi.advanceTimersByTime(60_000);
      });
      expect(getByText("New York")).toBeTruthy();
    } finally {
      if (home === undefined) delete process.env.TZ;
      else process.env.TZ = home;
      timeWasSet();
    }
  });
});
