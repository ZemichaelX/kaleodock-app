import { act, fireEvent, render } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { CalendarView, KeepAwakeView } from "../ipc/bindings";
import type { KeepAwakeCore } from "./KeepAwakeWidget";
import { KeepAwakeWidget, clockLeft, minutesLeft, wordsLeft } from "./KeepAwakeWidget";

const gb: CalendarView = { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false };

// Figma's state: started at 21:30 for two hours, 1:40 left, so it ends at
// 23:30 and it is 21:50 now.
const now = new Date(2026, 11, 21, 21, 50).getTime();
const running: KeepAwakeView = {
  on: true,
  minutes: 120,
  startedMs: new Date(2026, 11, 21, 21, 30).getTime(),
  untilMs: new Date(2026, 11, 21, 23, 30).getTime(),
  switches: { screenOn: true, pluggedOnly: false, stopOnLock: true },
  paused: false,
};
const off: KeepAwakeView = { ...running, on: false, startedMs: null, untilMs: null };

function fakeCore() {
  return {
    read: vi.fn(() => Promise.resolve(off)),
    listen: vi.fn<KeepAwakeCore["listen"]>(() => Promise.resolve(() => undefined)),
    start: vi.fn<KeepAwakeCore["start"]>(),
    stop: vi.fn<KeepAwakeCore["stop"]>(),
    setSwitches: vi.fn<KeepAwakeCore["setSwitches"]>(),
  };
}

describe("Keep awake", () => {
  it("counts whole minutes left, rounding up", () => {
    expect(minutesLeft(now + 100 * 60_000, now)).toBe(100);
    expect(minutesLeft(now + 1_000, now)).toBe(1);
    expect(minutesLeft(now - 1_000, now)).toBe(0);
    expect(clockLeft(100)).toBe("1:40");
    expect(clockLeft(5)).toBe("0:05");
    expect(wordsLeft(100)).toBe("1h 40m");
    expect(wordsLeft(40)).toBe("40 min");
    expect(wordsLeft(120)).toBe("2h");
  });

  it("S: the time left and when it ends", () => {
    const { getByText, getByRole } = render(
      <KeepAwakeWidget size="S" calendar={gb} core={fakeCore()} state={running} now={now} />,
    );
    expect(getByText("1:40")).toBeTruthy();
    expect(getByText("left, until 23:30")).toBeTruthy();
    expect(getByText("Screen on")).toBeTruthy();
    expect(getByRole("switch").getAttribute("aria-checked")).toBe("true");
  });

  it("S: the switch stops it, and starts it again for the last duration", () => {
    const core = fakeCore();
    const { getByRole, rerender } = render(
      <KeepAwakeWidget size="S" calendar={gb} core={core} state={running} now={now} />,
    );
    fireEvent.click(getByRole("switch"));
    expect(core.stop).toHaveBeenCalledOnce();
    rerender(<KeepAwakeWidget size="S" calendar={gb} core={core} state={off} now={now} />);
    fireEvent.click(getByRole("switch"));
    expect(core.start).toHaveBeenCalledWith(120);
  });

  it("M: words for the time, and the durations start it", () => {
    const core = fakeCore();
    const { getByText, getByRole } = render(
      <KeepAwakeWidget size="M" calendar={gb} core={core} state={running} now={now} />,
    );
    expect(getByText("1h 40m")).toBeTruthy();
    expect(getByText("Screen stays on until 23:30")).toBeTruthy();
    expect(getByRole("radio", { name: "2h" }).getAttribute("aria-checked")).toBe("true");
    fireEvent.click(getByRole("radio", { name: "Until I stop" }));
    expect(core.start).toHaveBeenCalledWith(null);
  });

  it("until stopped: no time, a full ring", () => {
    const forever = { ...running, minutes: null, untilMs: null };
    const { getByText, container } = render(
      <KeepAwakeWidget size="L" calendar={gb} core={fakeCore()} state={forever} now={now} />,
    );
    expect(getByText("On")).toBeTruthy();
    expect(getByText("Awake until you stop it")).toBeTruthy();
    const left = container.querySelector(".kd-awake-ring-left");
    const length = 2 * Math.PI * 56;
    expect(left?.getAttribute("stroke-dasharray")).toBe(`${String(length)} ${String(length)}`);
  });

  it("L: the ring shows what is left, and the options save", () => {
    const core = fakeCore();
    const { getByText, getByRole, container } = render(
      <KeepAwakeWidget size="L" calendar={gb} core={core} state={running} now={now} />,
    );
    expect(getByText("Awake until 23:30")).toBeTruthy();
    expect(getByText("Started at 21:30. Normal sleep comes back after.")).toBeTruthy();
    const dash = container.querySelector(".kd-awake-ring-left")?.getAttribute("stroke-dasharray") ?? "";
    expect(Number(dash.split(" ")[0])).toBeCloseTo(2 * Math.PI * 56 * (100 / 120));
    fireEvent.click(getByRole("switch", { name: "Only while plugged in" }));
    expect(core.setSwitches).toHaveBeenCalledWith({ screenOn: true, pluggedOnly: true, stopOnLock: true });
  });

  it("paused on battery says so", () => {
    const { getByText } = render(
      <KeepAwakeWidget size="M" calendar={gb} core={fakeCore()} state={{ ...running, paused: true }} now={now} />,
    );
    expect(getByText("Paused until you plug in")).toBeTruthy();
  });

  it("off: no ring, and it says the PC sleeps as usual", () => {
    const { getByText, container } = render(
      <KeepAwakeWidget size="L" calendar={gb} core={fakeCore()} state={off} now={now} />,
    );
    expect(getByText("Off")).toBeTruthy();
    expect(getByText("Sleeping as usual")).toBeTruthy();
    expect(container.querySelector(".kd-awake-ring-left")).toBeNull();
  });

  it("reads the state, then follows the dock's news", async () => {
    let tell: ((view: KeepAwakeView) => void) | null = null;
    const core = fakeCore();
    core.listen.mockImplementation((listener) => {
      tell = listener;
      return Promise.resolve(() => undefined);
    });
    const { findByText } = render(<KeepAwakeWidget size="S" calendar={gb} core={core} />);
    expect(await findByText("Off")).toBeTruthy();
    act(() => {
      tell?.({ ...running, untilMs: Date.now() + 30 * 60_000 });
    });
    expect(await findByText("0:30")).toBeTruthy();
  });
});
