import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { BatteryHealthWidget } from "./BatteryHealthWidget";
import type { BatteryLog } from "./capacity";
import { batteryLog, logged, wearOf } from "./capacity";
import { drawn } from "./chart";
import type { Capacity, Disk, Gpu, LocalCore } from "./core";
import { DiskWidget } from "./DiskWidget";
import { fullOf, partsOf } from "./disks";
import { clockText, coolingOf, isHot, memoryText } from "./gpu";
import { GpuHeatWidget } from "./GpuHeatWidget";
import { GpuWidget } from "./GpuWidget";
import { megaText, shareText } from "./sizes";
import { pruneLocal } from "./registry";
import { load, save } from "./store";
import type { LocalKind } from "./tiles";
import { LocalTile } from "./tiles";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
const NOW = new Date(2026, 11, 6, 21, 27).getTime();
const GB = 1024;

const CARD: Gpu = {
  name: "GeForce RTX 3070",
  load: 33,
  mhz: 1900,
  usedMb: 3174,
  memoryMb: 7988,
  shared: false,
  heat: 61,
  limit: 83,
  resting: false,
  power: 34,
  fan: 1450,
  loads: [
    { ago: 30_000, value: 20 },
    { ago: 0, value: 33 },
  ],
  heats: [{ ago: 0, value: 61 }],
  apps: [{ name: "Chrome", icon: null, load: 12 }],
};
const DISKS: Disk[] = [
  { letter: "C:", name: "", freeMb: 212 * GB, sizeMb: 953 * GB },
  { letter: "D:", name: "Data", freeMb: 1331 * GB, sizeMb: 1863 * GB },
];
const BATTERY: Capacity = {
  health: 91,
  cycles: 214,
  sizes: { full: 52_600, designed: 57_800 },
};
const LOG: BatteryLog = [{ at: new Date(2025, 11, 9).getTime(), health: 100 }];

function coreWith(more: Partial<LocalCore> = {}): LocalCore {
  return { takeKeyboard: vi.fn(), searchCities: () => Promise.resolve([]), copyText: () => Promise.resolve(), ...more };
}
const settle = (ms = 5) => act(() => vi.advanceTimersByTimeAsync(ms));

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  window.localStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("a chart", () => {
  it("starts part way across until its time has passed", () => {
    const points = [
      { ago: 90, value: 100 },
      { ago: 50, value: 0 },
      { ago: 0, value: 100 },
    ];
    expect(drawn(points, 60, 0, 100, 42)).toEqual({ line: "M16.67,42.00L100.00,2.00", area: "M16.67,42.00L100.00,2.00L100.00,42L16.67,42Z" });
    expect(drawn([], 60, 0, 100, 42)).toEqual({ line: "", area: "" });
  });

  it("holds a value inside its box", () => {
    expect(drawn([{ ago: 0, value: 250 }], 60, 0, 100, 42).line).toBe("M100.00,2.00");
  });
});

describe("sizes", () => {
  it("are written as Explorer writes them", () => {
    expect([820, 4300, 212 * GB, 1023 * GB, 1863 * GB].map((mega) => megaText("en-GB", mega))).toEqual(["820 MB", "4.2 GB", "212 GB", "0.999 TB", "1.82 TB"]);
  });

  it("name a unit once when both have the same", () => {
    expect(shareText("en-GB", 3174, 8 * GB)).toBe("3.1 of 8 GB");
    expect(shareText("en-GB", 820, 8 * GB)).toBe("820 MB of 8 GB");
  });
});

describe("GPU", () => {
  it("rounds the card's memory to what it was sold with", () => {
    expect(memoryText("en-GB", CARD)).toBe("3.1 of 8 GB");
    expect(clockText("en-GB", 1900)).toBe("1.9 GHz");
    expect(clockText("en-GB", 300)).toBe("300 MHz");
  });

  it("shows load, heat, memory, power and the apps in L", () => {
    render(<GpuWidget size="L" calendar={calendar} core={coreWith()} gpu={{ card: CARD }} />);
    for (const words of ["GeForce RTX 3070", "33%", "Normal", "61°C", "3.1 GB", "34%", "Chrome", "12%"]) expect(screen.getByText(words)).toBeTruthy();
  });

  it("sets the heat smaller beside 100% in S", () => {
    const { rerender } = render(<GpuWidget size="S" calendar={calendar} core={coreWith()} gpu={{ card: { ...CARD, load: 100, heat: 105 } }} />);
    expect(screen.getByText("105°C").className).toBe("kd-w-label");
    rerender(<GpuWidget size="S" calendar={calendar} core={coreWith()} gpu={{ card: CARD }} />);
    expect(screen.getByText("61°C").className).toContain("kd-w-title");
  });

  it("asks for the apps only for the size that lists them", async () => {
    const readGpu = vi.fn(() => Promise.resolve({ card: CARD }));
    const { rerender } = render(<GpuWidget size="S" calendar={calendar} core={coreWith({ readGpu })} />);
    await settle();
    expect(readGpu).toHaveBeenLastCalledWith(false);
    rerender(<GpuWidget size="L" calendar={calendar} core={coreWith({ readGpu })} />);
    await settle();
    expect(readGpu).toHaveBeenLastCalledWith(true);
  });

  it("makes no claim about a card that says little", () => {
    render(<GpuWidget size="L" calendar={calendar} core={coreWith()} gpu={{ card: { ...CARD, heat: null, limit: null, power: null, shared: true, apps: [] } }} />);
    expect(screen.queryByText("Normal")).toBeNull();
    expect(screen.queryByText("VRAM")).toBeNull();
    expect(screen.getByText("No app is using it now.")).toBeTruthy();
  });
});

describe("GPU temperature", () => {
  it("is hot from the point where the card slows down", () => {
    expect(isHot(CARD)).toBe(false);
    expect(isHot({ ...CARD, heat: 83 })).toBe(true);
    render(<GpuHeatWidget size="L" calendar={calendar} core={coreWith()} gpu={{ card: { ...CARD, heat: 84 } }} />);
    expect(screen.getByText("Hot")).toBeTruthy();
    expect(screen.getByText("The card runs slower to cool down.")).toBeTruthy();
  });

  it("sets three figures smaller, clear of the ring", () => {
    for (const [heat, long] of [
      [99, false],
      [105, true],
    ] as const) {
      const { container, unmount } = render(<GpuHeatWidget size="M" calendar={calendar} core={coreWith()} gpu={{ card: { ...CARD, heat } }} />);
      expect(container.querySelector(".kl-ring-value")?.hasAttribute("data-long")).toBe(long);
      unmount();
    }
  });

  it("shows the power where there is no fan to show", () => {
    expect(coolingOf("en-GB", CARD)).toMatchObject({ word: "Fan", figure: "1,450", unit: "rpm" });
    expect(coolingOf("en-GB", { ...CARD, fan: null })).toMatchObject({ word: "Power", figure: "34%" });
    expect(coolingOf("en-GB", { ...CARD, fan: null, power: null })).toMatchObject({ word: "Fan", figure: "–" });
  });

  it.each([
    [{ card: null }, "Windows finds no graphics card in this PC."],
    [{ card: { ...CARD, heat: null, resting: true } }, "The graphics card is off to save power."],
    [{ card: { ...CARD, heat: null } }, "This graphics card doesn’t tell Windows its temperature."],
  ])("says why there is none", (gpu, words) => {
    render(<GpuHeatWidget size="M" calendar={calendar} core={coreWith()} gpu={gpu} />);
    expect(screen.getByText(words)).toBeTruthy();
  });
});

describe("Disk space", () => {
  const [main] = DISKS as [Disk];

  it("calls a drive full only when it is", () => {
    expect(fullOf(main)).toBe(78);
    expect(fullOf({ ...main, freeMb: 10 })).toBe(99);
    expect(fullOf({ ...main, freeMb: 0 })).toBe(100);
  });

  it("splits a drive into parts that add up to it", () => {
    const parts = partsOf(main, { appsMb: 342 * GB, mediaMb: 296 * GB });
    expect(parts.map(({ key, mb }) => [key, Math.round(mb / GB)])).toEqual([
      ["apps", 342],
      ["media", 296],
      ["rest", 103],
      ["free", 212],
    ]);
    // Files that count twice never make more than what is in use.
    const over = partsOf(main, { appsMb: 900 * GB, mediaMb: 100 * GB });
    expect(Math.round(over.reduce((sum, { mb }) => sum + mb, 0) / GB)).toBe(953);
    expect(over.every(({ mb }) => mb >= 0)).toBe(true);
  });

  it("lists the drives in M, and counts those without room", () => {
    const { rerender } = render(<DiskWidget size="M" calendar={calendar} core={coreWith()} disks={DISKS} />);
    expect(screen.getByText("C: 78% full")).toBeTruthy();
    expect(screen.getByText("D: Data")).toBeTruthy();
    // The bar has its chip's colour (Figma 106:2730).
    expect([...document.querySelectorAll(".kl-bar")].map((bar) => bar.getAttribute("data-state"))).toEqual(["warn", "ok"]);
    expect(screen.getByText("1.3 TB free of 1.82 TB")).toBeTruthy();
    const more = ["E:", "F:"].map((letter) => ({ letter, name: "", freeMb: 100 * GB, sizeMb: 500 * GB }));
    rerender(<DiskWidget size="M" calendar={calendar} core={coreWith()} disks={[...DISKS, ...more]} />);
    expect(screen.getByText("2 more, 200 GB free")).toBeTruthy();
  });

  it("opens Windows' own clean up and deletes nothing itself", () => {
    const openSettings = vi.fn();
    render(<DiskWidget size="L" calendar={calendar} core={coreWith({ openSettings })} disks={DISKS} contents={{ binMb: 4300, counted: null }} />);
    expect(screen.getByText("Recycle Bin holds 4.2 GB")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Clean up in Windows settings" }));
    expect(openSettings).toHaveBeenCalledWith("storage");
  });

  it("looks again while the folders are counted, then only each minute", async () => {
    let counted: { appsMb: number; mediaMb: number } | null = null;
    const readContents = vi.fn(() => Promise.resolve({ binMb: 0, counted }));
    render(<DiskWidget size="L" calendar={calendar} core={coreWith({ readContents })} disks={DISKS} />);
    await settle();
    expect(screen.getByText("Adding up what fills it. This takes a minute or two.")).toBeTruthy();
    counted = { appsMb: 1000, mediaMb: 1000 };
    await settle(5_000);
    expect(screen.getByText("Photos and videos")).toBeTruthy();
    const asked = readContents.mock.calls.length;
    await settle(30_000);
    expect(readContents).toHaveBeenCalledTimes(asked);
    await settle(60_000);
    expect(readContents).toHaveBeenCalledTimes(asked + 1);
  });

  it.each<WidgetSize>(["S", "M"])("counts nothing at %s", async (size) => {
    const readContents = vi.fn(() => Promise.resolve(null));
    render(<DiskWidget size={size} calendar={calendar} core={coreWith({ readContents })} disks={DISKS} />);
    await settle(61_000);
    expect(readContents).not.toHaveBeenCalled();
  });
});

describe("Battery health", () => {
  it("has a word for the wear", () => {
    expect([100, 80, 79, 60, 59].map((health) => wearOf(health).word)).toEqual(["Good", "Good", "Worn", "Worn", "Very worn"]);
  });

  it("shows the year and the capacities in L", () => {
    render(<BatteryHealthWidget id={1} size="L" calendar={calendar} core={coreWith()} capacity={{ battery: BATTERY }} log={LOG} now={NOW} />);
    for (const words of ["91%", "Good", "214", "52.6 Wh", "57.8 Wh", "Dec 2025", "Noted once a week since 9 Dec 2025"]) expect(screen.getByText(words)).toBeTruthy();
  });

  it("notes the health once a week, for a year", async () => {
    const week = 7 * 24 * 60 * 60_000;
    const one = logged([], 91, NOW);
    expect(one).toEqual([{ at: NOW, health: 91 }]);
    expect(logged(one, 90, NOW + week - 1)).toBe(one);
    expect(logged(one, 90, NOW + week)).toHaveLength(2);
    expect(logged(one, 80, NOW + 53 * week)).toEqual([{ at: NOW + 53 * week, health: 80 }]);
    render(<BatteryHealthWidget id={1} size="L" calendar={calendar} core={coreWith({ readCapacity: () => Promise.resolve({ battery: BATTERY }) })} />);
    await settle();
    expect(load(batteryLog, 0)).toMatchObject([{ health: 91 }]);
    expect(screen.getByText("A chart of its health starts here after a week.")).toBeTruthy();
  });

  it("keeps its notes until the last Battery health widget goes", () => {
    save(batteryLog, 0, [{ at: NOW, health: 91 }]);
    pruneLocal([
      { id: 3, kind: "gpu" },
      { id: 4, kind: "batteryHealth" },
    ]);
    expect(load(batteryLog, 0)).toHaveLength(1);
    pruneLocal([{ id: 3, kind: "gpu" }]);
    expect(load(batteryLog, 0)).toEqual([]);
  });

  it("notes nothing from the library's made-up battery", async () => {
    render(<BatteryHealthWidget id={0} size="L" calendar={calendar} core={coreWith({ readCapacity: () => Promise.resolve({ battery: BATTERY }) })} />);
    await settle();
    expect(screen.getByText("91%")).toBeTruthy();
    expect(window.localStorage).toHaveLength(0);
  });

  it("says so in a PC without a battery", () => {
    render(<BatteryHealthWidget id={1} size="S" calendar={calendar} core={coreWith()} capacity={{ battery: null }} />);
    expect(screen.getByText("Windows finds no battery in this PC.")).toBeTruthy();
  });
});

describe("the dock tiles", () => {
  it.each<[LocalKind, string]>([
    ["gpu", "Graphics card, load 33%"],
    ["gpuTemperature", "Graphics card, 61°C"],
    ["diskSpace", "Disk C: 212 GB free"],
    ["batteryHealth", "Battery health 91%, good"],
  ])("%s", async (kind, name) => {
    const core = coreWith({ readGpu: () => Promise.resolve({ card: CARD }), readDisks: () => Promise.resolve(DISKS), readCapacity: () => Promise.resolve({ battery: BATTERY }) });
    render(<LocalTile kind={kind} id={1} calendar={calendar} core={core} frame={({ label, children }) => <div aria-label={label}>{children}</div>} />);
    await settle();
    expect(screen.getByLabelText(name)).toBeTruthy();
  });
});
