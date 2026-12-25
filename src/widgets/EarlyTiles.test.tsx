import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { BatteryWidgetView_Serialize, CalendarView, KeepAwakeView, RecycleBinView } from "../ipc/bindings";
import { EarlyTile } from "./EarlyTiles";
import type { EarlyKind } from "./EarlyTiles";

const gb: CalendarView = { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false };
const us: CalendarView = { locale: "en-US", firstDay: 6, firstWeek: 0, hour12: true };
// Figma's moment: Saturday 5 December 2026, 21:27, week 49.
const now = new Date(2026, 11, 5, 21, 27).getTime();
const GB = 1024 ** 3;

const battery = (more: Partial<BatteryWidgetView_Serialize> = {}): BatteryWidgetView_Serialize => ({
  percent: 82,
  charging: false,
  plugged: false,
  minutesLeft: 340,
  minutesToFull: null,
  mode: "balanced",
  saver: false,
  unpluggedMinutesAgo: null,
  history: [],
  health: null,
  cycles: null,
  ...more,
});

const awake = (more: Partial<KeepAwakeView> = {}): KeepAwakeView => ({
  on: false,
  minutes: 120,
  startedMs: null,
  untilMs: null,
  switches: { screenOn: true, pluggedOnly: false, stopOnLock: true },
  paused: false,
  ...more,
});

interface Given {
  calendar?: CalendarView;
  battery?: BatteryWidgetView_Serialize | null;
  awake?: KeepAwakeView;
  bin?: RecycleBinView | null;
}

async function show(kind: EarlyKind, given: Given = {}) {
  const heard: { awake?: (view: KeepAwakeView) => void } = {};
  const core = {
    readBattery: vi.fn(() => Promise.resolve(given.battery ?? null)),
    keepAwake: {
      read: () => Promise.resolve(given.awake ?? awake()),
      listen: (next: (view: KeepAwakeView) => void) => {
        heard.awake = next;
        return Promise.resolve(() => undefined);
      },
      start: vi.fn(),
      stop: vi.fn(),
    },
    recycleBin: { read: () => Promise.resolve(given.bin ?? null), open: vi.fn() },
  };
  const view = render(
    <EarlyTile
      kind={kind}
      calendar={given.calendar ?? gb}
      core={core}
      now={now}
      frame={({ label, onPress, children }) => (
        <button type="button" aria-label={label} data-press={onPress ? "" : undefined} onClick={onPress}>
          {children}
        </button>
      )}
    />,
  );
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
  });
  const tile = () => view.getByRole("button");
  return {
    core,
    heard,
    tile,
    view,
    label: () => tile().getAttribute("aria-label"),
    figure: () => view.container.querySelector(".dock-w-figure")?.textContent,
    unit: () => view.container.querySelector(".dock-w-unit")?.textContent,
    icon: () => view.container.querySelector("[data-icon]")?.getAttribute("data-icon"),
  };
}

afterEach(cleanup);

describe("the first widgets' dock tiles", () => {
  it("Date and Week number, as Figma writes them", async () => {
    const date = await show("date");
    expect([date.icon(), date.figure(), date.label()]).toEqual(["calendar", "Sat 5 Dec", "Saturday 5 December"]);
    cleanup();
    const week = await show("weekNumber");
    expect([week.icon(), week.figure(), week.label()]).toEqual(["calendar-week", "Week 49", "Week 49"]);
  });

  it("writes them the region's way", async () => {
    expect((await show("date", { calendar: us })).figure()).toBe("Sat Dec 5");
    cleanup();
    const clock = await show("analogClock", { calendar: us });
    expect([clock.figure(), clock.unit()]).toEqual(["9:27 PM", " PM"]);
  });

  it("Analog clock: four hours, two hands at the time, and the time in figures", async () => {
    const { view, figure, label } = await show("analogClock");
    expect([figure(), label()]).toEqual(["21:27", "Analog clock, 21:27"]);
    const turns = [...view.container.querySelectorAll("line")].map((line) => line.getAttribute("transform"));
    expect(turns).toEqual(["rotate(0.00)", "rotate(90.00)", "rotate(180.00)", "rotate(270.00)", "rotate(283.50)", "rotate(162.00)"]);
  });

  it("Battery: the charge and the time left; it says so on a PC without one", async () => {
    const full = await show("battery", { battery: battery() });
    expect([full.icon(), full.figure(), full.unit(), full.label()]).toEqual(["battery-high", "82%", "%", "Battery 82%, 5h 40m left"]);
    cleanup();
    expect((await show("battery", { battery: battery({ charging: true, plugged: true }) })).icon()).toBe("battery-charging");
    cleanup();
    const none = await show("battery", { battery: null });
    expect([none.figure(), none.label()]).toEqual(["No battery", "This PC has no battery"]);
  });

  it("Keep awake: the time left, and a press starts or stops it", async () => {
    const off = await show("keepAwake", { awake: awake({ paused: true }) });
    expect([off.figure(), off.label()]).toEqual(["Off", "Keep awake, off. Start"]);
    expect(off.view.container.querySelector("[data-on]")).toBeNull();
    fireEvent.click(off.tile());
    expect(off.core.keepAwake.start).toHaveBeenCalledWith(120);
    act(() => {
      off.heard.awake?.(awake({ on: true, untilMs: now + 100 * 60_000 }));
    });
    expect([off.figure(), off.label()]).toEqual(["1h 40m", "Keep awake, 1h 40m left. Stop"]);
    expect(off.view.container.querySelector("[data-on]")).not.toBeNull();
    fireEvent.click(off.tile());
    expect(off.core.keepAwake.stop).toHaveBeenCalledTimes(1);
  });

  it("Keep awake with no end, and paused on battery", async () => {
    const { heard, figure, label, view } = await show("keepAwake", { awake: awake({ on: true, minutes: null }) });
    expect([figure(), label()]).toEqual(["On", "Keep awake, on until you stop it. Stop"]);
    act(() => {
      heard.awake?.(awake({ on: true, untilMs: now + 60_000, paused: true }));
    });
    expect(label()).toBe("Keep awake, 1 min left, paused on battery. Stop");
    expect(view.container.querySelector("[data-on]")).toBeNull();
    expect(view.container.querySelector(".dock-w-label")?.textContent).toBe("Paused");
  });

  it("Recycle Bin: its size, and a press opens it, never empties it", async () => {
    const some = await show("recycleBin", { bin: { bytes: 4.2 * GB, items: 38, oldestMs: null, latest: [] } });
    expect([some.icon(), some.figure(), some.unit()]).toEqual(["trash", "4.2 GB", " GB"]);
    expect(some.label()).toBe("Recycle Bin, 4.2 GB, 38 items. Open");
    fireEvent.click(some.tile());
    expect(some.core.recycleBin.open).toHaveBeenCalledTimes(1);
    cleanup();
    const none = await show("recycleBin", { bin: { bytes: 0, items: 0, oldestMs: null, latest: [] } });
    expect([none.figure(), none.label()]).toEqual(["Empty", "Recycle Bin, empty. Open"]);
    cleanup();
    expect((await show("recycleBin")).figure()).toBe("–");
  });

  it("only Keep awake and the bin answer a press", async () => {
    const answers: EarlyKind[] = [];
    for (const kind of ["date", "weekNumber", "analogClock", "battery", "keepAwake", "recycleBin"] as const) {
      if ((await show(kind)).tile().hasAttribute("data-press")) answers.push(kind);
      cleanup();
    }
    expect(answers).toEqual(["keepAwake", "recycleBin"]);
  });
});
