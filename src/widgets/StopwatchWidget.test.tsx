import { act, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { StopwatchWidget } from "./StopwatchWidget";
import type { Watch } from "./stopwatch";
import {
  ZERO,
  currentLap,
  elapsed,
  formatLap,
  formatTime,
  lap,
  load,
  marks,
  pause,
  prune,
  save,
  shownLaps,
  start,
} from "./stopwatch";

// Figma's stopwatch: 3:41.6 in, laps of 0:47.2, 1:03.9 and 0:58.4, and lap
// 4 at 0:52.1 so far.
const now = 1_766_000_000_000;
const figma: Watch = { since: now - 221_600, banked: 0, laps: [47_200, 63_900, 58_400] };

describe("Stopwatch logic", () => {
  it("counts while running and banks the time on pause", () => {
    let watch = start(ZERO, 1_000);
    expect(elapsed(watch, 4_500)).toBe(3_500);
    watch = pause(watch, 4_500);
    expect(elapsed(watch, 99_000)).toBe(3_500);
    watch = start(watch, 10_000);
    expect(elapsed(watch, 11_000)).toBe(4_500);
  });

  it("laps split the running time, and only while it runs", () => {
    let watch = start(ZERO, 0);
    watch = lap(watch, 30_000);
    watch = lap(watch, 75_000);
    expect(watch.laps).toEqual([30_000, 45_000]);
    expect(currentLap(watch, 80_000)).toBe(5_000);
    expect(lap(pause(watch, 80_000), 90_000).laps).toHaveLength(2);
  });

  it("marks the fastest and slowest once there are two", () => {
    expect(marks([10])).toEqual({ fastest: null, slowest: null });
    expect(marks(figma.laps)).toEqual({ fastest: 0, slowest: 1 });
  });

  it("lists the newest laps, keeping the fastest and slowest", () => {
    expect(shownLaps(figma.laps, 3)).toEqual([2, 1, 0]);
    // Eight laps, the fastest first and the slowest third: both stay.
    const many = [10, 50, 90, 40, 40, 40, 40, 40];
    expect(shownLaps(many, 3)).toEqual([7, 2, 0]);
  });

  it("formats like Figma", () => {
    expect(formatTime(221_600)).toBe("03:41.6");
    expect(formatTime(3_600_000 + 221_600)).toBe("1:03:41.6");
    expect(formatLap(58_400)).toBe("0:58.4");
    expect(formatLap(63_900)).toBe("1:03.9");
    expect(formatTime(0)).toBe("00:00.0");
  });
});

describe("Stopwatch storage", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it("keeps each widget's watch, and forgets removed ones", () => {
    save(3, figma);
    save(4, { ...ZERO, banked: 5 });
    expect(load(3)).toEqual(figma);
    prune([4]);
    expect(load(3)).toEqual(ZERO);
    expect(load(4).banked).toBe(5);
  });

  it("reads a damaged entry as zero", () => {
    window.localStorage.setItem("kd.stopwatch.7", '{"since":"x"}');
    expect(load(7)).toEqual(ZERO);
  });
});

describe("Stopwatch widget", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("S: the time, the lap, pause and lap buttons", () => {
    const { getByText, getByRole } = render(<StopwatchWidget id={1} size="S" watch={figma} now={now} />);
    expect(getByText("03:41.6")).toBeTruthy();
    expect(getByText("Lap 4")).toBeTruthy();
    expect(getByRole("button", { name: "Pause" })).toBeTruthy();
    expect(getByRole("button", { name: "Lap" })).toBeTruthy();
  });

  it("S: from an hour up the time is set smaller, so it stays inside", () => {
    const hours: Watch = { since: null, banked: 359_981_600, laps: [] };
    const { getByText } = render(<StopwatchWidget id={1} size="S" watch={hours} now={now} />);
    expect(getByText("99:59:41.6").className).toContain("kd-w-display-m");
  });

  it("M: Running, and the last lap", () => {
    const { getByText } = render(<StopwatchWidget id={1} size="M" watch={figma} now={now} />);
    expect(getByText("Running")).toBeTruthy();
    expect(getByText("Lap 3")).toBeTruthy();
    expect(getByText("0:58.4")).toBeTruthy();
  });

  it("L: the laps with the fastest and slowest marked", () => {
    const { getByText, getAllByRole } = render(<StopwatchWidget id={1} size="L" watch={figma} now={now} />);
    const rows = getAllByRole("listitem").map((row) => row.textContent);
    expect(rows).toEqual(["Lap 4Running0:52.1", "Lap 30:58.4", "Lap 2Slowest1:03.9", "Lap 1Fastest0:47.2"]);
    const said = getAllByRole("listitem").map((row) => row.getAttribute("aria-label"));
    expect(said).toEqual(["Lap 4, 0:52.1, running", "Lap 3, 0:58.4", "Lap 2, 1:03.9, slowest", "Lap 1, 0:47.2, fastest"]);
    expect(getByText("Reset")).toBeTruthy();
  });

  it("starts, laps, pauses and resets, and saves as it goes", () => {
    vi.useFakeTimers();
    vi.setSystemTime(now);
    const { getByRole, getByText, getAllByText } = render(<StopwatchWidget id={9} size="L" />);
    expect(getByText("00:00.0")).toBeTruthy();
    expect((getByRole("button", { name: "Reset" }) as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(getByRole("button", { name: "Start" }));
    act(() => {
      vi.advanceTimersByTime(12_300);
    });
    expect(getByText("00:12.3")).toBeTruthy();
    fireEvent.click(getByRole("button", { name: "Lap" }));
    expect(load(9).laps).toEqual([12_300]);
    fireEvent.click(getByRole("button", { name: "Pause" }));
    expect(getAllByText("Paused")).toHaveLength(2);
    fireEvent.click(getByRole("button", { name: "Reset" }));
    expect(getByText("00:00.0")).toBeTruthy();
    expect(window.localStorage.getItem("kd.stopwatch.9")).toBeNull();
  });

  it("stopped, S's second button resets instead of taking a lap", () => {
    const paused = { ...figma, since: null, banked: 221_600 };
    const { getByRole, getByText } = render(<StopwatchWidget id={1} size="S" watch={paused} now={now} />);
    expect(getByText("Lap 4, paused")).toBeTruthy();
    expect(getByRole("button", { name: "Start" })).toBeTruthy();
    expect(getByRole("button", { name: "Reset" })).toBeTruthy();
  });
});
