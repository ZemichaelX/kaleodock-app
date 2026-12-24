import { act, fireEvent, render } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../ipc/bindings";
import type { BatteryReading } from "./BatteryWidget";
import { BatteryWidget, chart, duration, healthLine, marks, modeLine, timeLine, wavePath } from "./BatteryWidget";

const gb: CalendarView = { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false };
const us: CalendarView = { locale: "en-US", firstDay: 6, firstWeek: 0, hour12: true };

// Figma's reading: 82% on battery, 5h 10m left, Balanced, unplugged at
// 17:05, health 91% over 214 cycles.
const reading: BatteryReading = {
  percent: 82,
  charging: false,
  plugged: false,
  minutesLeft: 310,
  minutesToFull: null,
  mode: "balanced",
  saver: false,
  unpluggedMinutesAgo: 262,
  history: [
    { minutesAgo: 1440, percent: 60 },
    { minutesAgo: 1000, percent: 40 },
    { minutesAgo: 600, percent: 100 },
    { minutesAgo: 262, percent: 100 },
    { minutesAgo: 0, percent: 82 },
  ],
  health: 91,
  cycles: 214,
};
const now = new Date(2026, 11, 21, 21, 27);
const never = () => Promise.resolve(null);

describe("Battery", () => {
  it("S: the charge, the time left and the gauge", () => {
    const { container, getByText } = render(
      <BatteryWidget size="S" calendar={gb} read={never} openSaver={vi.fn()} reading={reading} />,
    );
    expect(getByText("82%")).toBeTruthy();
    expect(getByText("5h 10m left")).toBeTruthy();
    const gauge = container.querySelector(".kd-batt-gauge");
    expect(gauge?.getAttribute("width")).toBe("36");
    expect(gauge?.getAttribute("data-level")).toBe("charge");
    expect(gauge?.hasAttribute("data-moving")).toBe(false);
  });

  it("S: the gauge makes room for 100%", () => {
    const { container } = render(<BatteryWidget size="S" calendar={gb} read={never} openSaver={vi.fn()} reading={{ ...reading, percent: 100 }} />);
    expect(container.querySelector(".kd-batt-gauge")?.getAttribute("width")).toBe("28");
  });

  it("M: the source chip and the power mode", () => {
    const { getByText } = render(
      <BatteryWidget size="M" calendar={gb} read={never} openSaver={vi.fn()} reading={reading} />,
    );
    expect(getByText("On battery")).toBeTruthy();
    expect(getByText("Balanced")).toBeTruthy();
  });

  it("L: when it came off the charger, the last day, saver and health", () => {
    const openSaver = vi.fn();
    const { container, getByText, getByRole } = render(
      <BatteryWidget size="L" calendar={gb} read={never} openSaver={openSaver} reading={reading} now={now} />,
    );
    expect(getByText("Unplugged at 17:05")).toBeTruthy();
    expect(getByText("91%, 214 cycles")).toBeTruthy();
    expect(getByText("Now")).toBeTruthy();
    expect(container.querySelector(".kd-spark-line")?.getAttribute("d")).toMatch(/^M0\.00,/);
    const saver = getByRole("switch");
    expect(saver.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(saver);
    expect(openSaver).toHaveBeenCalledOnce();
  });

  it("charging: the bolt, the time to full, and the liquid moves", () => {
    const charging = { ...reading, charging: true, plugged: true, minutesLeft: null, minutesToFull: 103, percent: 15 };
    const { container, getByText } = render(
      <BatteryWidget size="M" calendar={gb} read={never} openSaver={vi.fn()} reading={charging} />,
    );
    expect(getByText("Charging")).toBeTruthy();
    expect(getByText("Full in 1h 43m")).toBeTruthy();
    const gauge = container.querySelector(".kd-batt-gauge");
    expect(gauge?.hasAttribute("data-moving")).toBe(true);
    expect(gauge?.getAttribute("data-level")).toBe("low");
  });

  it("a PC without a battery says so", async () => {
    const { findByText } = render(<BatteryWidget size="M" calendar={gb} read={never} openSaver={vi.fn()} />);
    expect(await findByText("This PC has no battery.")).toBeTruthy();
  });

  it("waits quietly before the first reading", () => {
    const pending = () => new Promise<null>(() => undefined);
    const { container } = render(<BatteryWidget size="S" calendar={gb} read={pending} openSaver={vi.fn()} />);
    expect(container.querySelector("[data-waiting]")).toBeTruthy();
    expect(container.textContent).not.toContain("no battery");
  });

  it("words each state as Windows would", () => {
    expect(duration(45)).toBe("45m");
    expect(duration(120)).toBe("2h");
    expect(timeLine({ ...reading, minutesLeft: null })).toBe("Working it out");
    expect(timeLine({ ...reading, plugged: true, percent: 100 })).toBe("Fully charged");
    expect(timeLine({ ...reading, plugged: true })).toBe("Plugged in");
    expect(modeLine({ ...reading, saver: true })).toBe("Battery saver on");
    expect(modeLine({ ...reading, mode: null })).toBe("");
    expect(healthLine({ ...reading, cycles: null })).toBe("91%");
    expect(healthLine({ ...reading, health: null })).toBe("Not reported");
  });

  it("marks the chart at the clock's six-hour marks, 12-hour where the region says", () => {
    const at = (date: Date) =>
      new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit", hour12: false }).format(date);
    // 21:27: 00:00, 06:00, 12:00, 18:00; the mark at 18:00 is 3h27m from
    // now, clear of "Now".
    expect(marks(now, at).map((mark) => mark.label)).toEqual(["00:00", "06:00", "12:00", "18:00"]);
    // 19:10: 18:00 is too near "Now" and is left out.
    expect(marks(new Date(2026, 11, 21, 19, 10), at).map((mark) => mark.label)).toEqual(["00:00", "06:00", "12:00"]);
    // "6:00 PM" is wider, and would touch "Now" here.
    const half = (date: Date) => new Intl.DateTimeFormat("en-US", { hour: "numeric", minute: "2-digit" }).format(date);
    expect(marks(now, half).map((mark) => mark.label.replace(/\s/g, " "))).toEqual(["12:00 AM", "6:00 AM", "12:00 PM"]);
    expect(marks(new Date(2026, 11, 21, 22, 40), half).at(-1)?.at).toBeCloseTo(0.806, 2);
    const { getByText } = render(
      <BatteryWidget size="L" calendar={us} read={never} openSaver={vi.fn()} reading={reading} now={now} />,
    );
    expect(getByText("Unplugged at 5:05 PM")).toBeTruthy();
  });

  it("draws the last day left to right and the wave across the gauge", () => {
    const { line, area } = chart(
      [
        { minutesAgo: 720, percent: 0 },
        { minutesAgo: 0, percent: 100 },
      ],
      64,
    );
    expect(line).toBe("M50.00,63.00L100.00,1.00");
    expect(area).toBe("M50.00,63.00L100.00,1.00L100,64L50.00,64Z");
    const wave = wavePath(36, 102, 20);
    expect(wave.startsWith("M0,20.00Q")).toBe(true);
    expect(wave.endsWith("L0,102Z")).toBe(true);
  });

  it("shares one reading every ten seconds between the Battery widgets", async () => {
    vi.useFakeTimers();
    const read = vi.fn(() => Promise.resolve(reading));
    render(
      <>
        <BatteryWidget size="S" calendar={gb} read={read} openSaver={vi.fn()} />
        <BatteryWidget size="M" calendar={gb} read={read} openSaver={vi.fn()} />
      </>,
    );
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(read).toHaveBeenCalledTimes(1);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10_000);
    });
    expect(read).toHaveBeenCalledTimes(2);
    vi.useRealTimers();
  });

  it("reads at once when the charger goes in or out, and stops listening with the widget", async () => {
    const battery = new EventTarget();
    Object.defineProperty(navigator, "getBattery", { configurable: true, value: () => Promise.resolve(battery) });
    try {
      const read = vi.fn(() => Promise.resolve(reading));
      const { unmount } = render(<BatteryWidget size="S" calendar={gb} read={read} openSaver={vi.fn()} />);
      await act(async () => {
        await Promise.resolve();
      });
      expect(read).toHaveBeenCalledTimes(1);
      await act(async () => {
        battery.dispatchEvent(new Event("chargingchange"));
        await Promise.resolve();
      });
      expect(read).toHaveBeenCalledTimes(2);
      unmount();
      battery.dispatchEvent(new Event("chargingchange"));
      expect(read).toHaveBeenCalledTimes(2);
    } finally {
      Reflect.deleteProperty(navigator, "getBattery");
    }
  });
});
