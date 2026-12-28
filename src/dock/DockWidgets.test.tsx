import { act, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { NEW_YORK, savePlace } from "../widgets/weather";
import type {
  CpuView,
  MemoryView,
  NowPlayingView,
  WeatherView,
  WidgetsView,
} from "../ipc/bindings";
import type { DockWidgetsCore } from "../ipc/core";
import { load as loadFocus, save as saveFocus } from "../widgets/focus";
import { load as loadWatch } from "../widgets/stopwatch";
import { DockWidgets, dockClock, dockCountdown, pinned } from "./DockWidgets";
import { iconOf, valueOf } from "./MoreWidgets";
import { minutesSeconds } from "../widgets/focus";
import { quietOnlineCore } from "../widgets/online/quiet";

const cpu: CpuView = {
  percent: 24,
  cores: [42, 18],
  coresPerBar: 1,
  coreCount: 2,
  peak: { percent: 42, core: 0 },
  mhz: 3600,
  gpu: null,
  top: null,
  memoryInUseMb: 10035,
  memoryInstalledMb: 16384,
  memoryPercent: 61,
  history: [10, 20, 15, 30, 24],
};
const memory: MemoryView = {
  installedMb: 16384,
  totalMb: 16384,
  inUseMb: 10035,
  cachedMb: 3277,
  freeMb: 3072,
  percent: 61,
  apps: [],
};
const track: NowPlayingView = {
  title: "Low Tide Study",
  artist: "Mara Ilse",
  app: "Spotify",
  appIcon: null,
  art: "data:image/png;base64,AA==",
  playing: true,
  controls: { previous: true, next: true, toggle: true },
  positionMs: 71_000,
  durationMs: 214_000,
  sampledMs: 0,
  song: 1,
  changing: false,
};

function weatherNow(): WeatherView {
  const hour = Math.floor(Date.now() / 3_600_000) * 3_600_000;
  return {
    fahrenheit: true,
    mph: true,
    hours: [0, 1, 2].map((at) => ({
      timeMs: hour + at * 3_600_000,
      temperature: 17.8,
      feels: 16,
      symbol: "partlycloudy_night",
      rainMm: 0,
      chance: 5,
      wind: null,
      gust: null,
      windFrom: null,
      uv: null,
    })),
    blocks: [],
  };
}

function layout(dock: number[]): WidgetsView {
  return {
    items: [
      { id: 1, kind: "cpu", size: "S", x: 0, y: 0 },
      { id: 2, kind: "memory", size: "S", x: 0, y: 0 },
      { id: 3, kind: "weather", size: "M", x: 0, y: 0 },
      { id: 4, kind: "nowPlaying", size: "M", x: 0, y: 0 },
      { id: 5, kind: "focus", size: "S", x: 0, y: 0 },
      { id: 6, kind: "stopwatch", size: "S", x: 0, y: 0 },
      { id: 7, kind: "date", size: "S", x: 0, y: 0 },
    ],
    calendar: { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false },
    dock,
    held: [],
    waiting: [],
    away: [], takenOut: [],
    forget: true,
  };
}

function fakeCore(dock: number[]) {
  let tell: (view: WidgetsView | null) => void = () => undefined;
  const core = {
    getWidgets: vi.fn(() => Promise.resolve(layout(dock))),
    onWidgets: vi.fn((listener: (view: WidgetsView | null) => void) => {
      tell = listener;
      return Promise.resolve(() => undefined);
    }),
    openMenu: vi.fn(() => Promise.resolve()),
    openMoreWidgets: vi.fn<DockWidgetsCore["openMoreWidgets"]>(() => Promise.resolve(null)),
    reportMoreWidgets: vi.fn<DockWidgetsCore["reportMoreWidgets"]>(() => Promise.resolve()),
    readCpu: vi.fn(() => Promise.resolve(cpu)),
    readMemory: vi.fn(() => Promise.resolve(memory)),
    readBattery: vi.fn(() => Promise.resolve(null)),
    keepAwake: {
      read: vi.fn(() =>
        Promise.resolve({
          on: false,
          minutes: 60,
          startedMs: null,
          untilMs: null,
          switches: { screenOn: true, pluggedOnly: false, stopOnLock: true },
          paused: false,
        }),
      ),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      start: vi.fn(),
      stop: vi.fn(),
    },
    recycleBin: { read: vi.fn(() => Promise.resolve(null)), open: vi.fn() },
    nowPlaying: {
      read: vi.fn(() => Promise.resolve(track)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      press: vi.fn(),
    },
    weather: {
      read: vi.fn(() =>
        Promise.resolve({ value: weatherNow(), updatedMs: Date.now(), health: "good" as const, nextMs: 0 }),
      ),
      backOnline: vi.fn(() => Promise.resolve()),
    },
    online: quietOnlineCore,
    local: {
      takeKeyboard: vi.fn(),
      searchCities: vi.fn(() => Promise.resolve([])),
      copyText: vi.fn(() => Promise.resolve()),
    },
  } satisfies DockWidgetsCore;
  return {
    core,
    tell: (view: WidgetsView | null) => {
      tell(view);
    },
  };
}

async function settled() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

beforeEach(() => {
  // The city of a weather widget on the desktop.
  savePlace(30, NEW_YORK);
});

afterEach(() => {
  window.localStorage.clear();
});

describe("dock widget tiles", () => {
  it("keeps pin order and skips ids that are gone", () => {
    expect(pinned(layout([3, 9, 1])).map((widget) => widget.id)).toEqual([
      3, 1,
    ]);
    expect(pinned(null)).toEqual([]);
  });

  it("keeps the tile of a widget waiting for room on the desktop", () => {
    const view = layout([3, 12, 1]);
    const waiting: WidgetsView["waiting"] = [{ id: 12, kind: "timer", size: "L" }];
    expect(pinned({ ...view, waiting }).map((widget) => widget.id)).toEqual([3, 12, 1]);
  });

  it("has the tile of a widget that is only in the dock", () => {
    const view = layout([3, 12, 1]);
    const away: WidgetsView["away"] = [
      { id: 12, kind: "timer", size: "M" },
      { id: 13, kind: "timer", size: "M" },
    ];
    expect(pinned({ ...view, away }).map((widget) => widget.id)).toEqual([3, 12, 1]);
  });

  it("writes timers as the dock shows them", () => {
    expect(dockClock(1_104_000)).toBe("18:24");
    expect(dockClock(221_400)).toBe("03:41");
    expect(dockClock(3_725_000)).toBe("1:02:05");
    expect(dockClock(-5)).toBe("00:00");
  });

  it("shows a countdown's second as the desktop widget and the Island do", () => {
    for (const ms of [1_500_000, 1_499_999, 1_495_001, 1_494_400, 600_000]) {
      expect(dockCountdown(ms)).toBe(minutesSeconds(ms));
    }
    expect(dockCountdown(1_494_400)).toBe("24:55");
    expect(dockCountdown(0)).toBe("00:00");
    expect(dockCountdown(-5)).toBe("00:00");
  });

  it("one tile that can't be drawn tries again on a press, and the others stay", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const { core } = fakeCore([1, 2]);
    core.readCpu.mockResolvedValue({ ...cpu, percent: Object.create(null) as number });
    const { findByRole, getByRole } = render(<DockWidgets core={core} />);
    const tile = await findByRole("button", { name: "CPU couldn’t be shown. Try again" });
    expect(getByRole("group", { name: "Memory 61% in use" })).toBeTruthy();
    fireEvent.contextMenu(tile);
    expect(core.openMenu).toHaveBeenCalled();
    core.readCpu.mockResolvedValue(cpu);
    fireEvent.click(tile);
    expect(await findByRole("group", { name: "CPU 24%" })).toBeTruthy();
    error.mockRestore();
  });

  it("shows nothing until a widget is pinned, then follows the layout", async () => {
    const { core, tell } = fakeCore([]);
    const { container, getByRole } = render(<DockWidgets core={core} />);
    await settled();
    expect(container.querySelector(".dock-widgets")).toBeNull();
    act(() => {
      tell(layout([1, 2]));
    });
    await settled();
    expect(getByRole("group", { name: "Widgets" })).toBeTruthy();
    expect(getByRole("group", { name: "CPU 24%" })).toBeTruthy();
    expect(getByRole("group", { name: "Memory 61% in use" })).toBeTruthy();
  });

  it("CPU and Memory: the load in Display/Dock with its unit apart", async () => {
    const { core } = fakeCore([1, 2]);
    const { container } = render(<DockWidgets core={core} />);
    await settled();
    const figures = [...container.querySelectorAll(".dock-w-figure")].map(
      (figure) => figure.textContent,
    );
    expect(figures).toEqual(["24%", "61%"]);
    expect(container.querySelectorAll(".dock-w-unit")).toHaveLength(2);
    expect(core.readCpu).toHaveBeenCalledWith(false);
    expect(
      container.querySelector(".dock-w-spark path")?.getAttribute("d"),
    ).toMatch(/^M/);
    expect(container.querySelector(".dock-w-label")?.textContent).toBe("RAM");
  });

  it("Weather: the widget's city, read the same way", async () => {
    const { core } = fakeCore([3]);
    const { getByRole } = render(<DockWidgets core={core} />);
    await settled();
    expect(core.weather.read).toHaveBeenCalledWith(40.7143, -74.006);
    expect(
      getByRole("group", { name: "New York 64°, Partly cloudy" }),
    ).toBeTruthy();
  });

  it("Now playing: the track, and pause without pressing the tile", async () => {
    const { core } = fakeCore([4]);
    const { getByRole, getByText } = render(<DockWidgets core={core} />);
    await settled();
    expect(getByText("Low Tide Study")).toBeTruthy();
    expect(getByText("Mara Ilse")).toBeTruthy();
    fireEvent.click(getByRole("button", { name: "Pause" }));
    expect(core.nowPlaying.press).toHaveBeenCalledWith("playPause");
  });

  it("Now playing: while the next song comes the old one steps back, cover and words (KD-420)", async () => {
    const { core } = fakeCore([4]);
    core.nowPlaying.read.mockResolvedValue({ ...track, changing: true });
    const { container } = render(<DockWidgets core={core} />);
    await settled();
    expect(container.querySelector(".dock-w-art + .dock-w-track[data-changing] .dock-w-title")?.textContent).toBe("Low Tide Study");
  });

  it("Focus timer and Stopwatch start and pause from the tile, in the widget's own storage", async () => {
    const { core } = fakeCore([5, 6]);
    saveFocus(5, loadFocus(5, Date.now()));
    const { getByRole } = render(<DockWidgets core={core} />);
    await settled();
    fireEvent.click(getByRole("button", { name: "Focus 25:00 left. Start" }));
    expect(loadFocus(5, Date.now()).since).not.toBeNull();
    fireEvent.click(getByRole("button", { name: "Stopwatch 00:00. Start" }));
    expect(loadWatch(6).since).not.toBeNull();
  });

  it("hears the desktop widget change the same timer", async () => {
    const { core } = fakeCore([6]);
    const { getByRole } = render(<DockWidgets core={core} />);
    await settled();
    const key = "kd.stopwatch.6";
    act(() => {
      window.localStorage.setItem(
        key,
        JSON.stringify({
          since: null,
          banked: 221_400,
          laps: [60_000, 50_000, 40_000],
        }),
      );
      window.dispatchEvent(new StorageEvent("storage", { key }));
    });
    expect(
      getByRole("button", { name: "Stopwatch 03:41, Lap 4. Start" }),
    ).toBeTruthy();
  });

  it("on a side edge says in its tooltip what the small tile leaves out", async () => {
    const { core } = fakeCore([1]);
    const { getByRole, rerender } = render(<DockWidgets core={core} side />);
    await settled();
    expect(getByRole("group", { name: "CPU 24%" }).title).toBe("CPU 24%");
    rerender(<DockWidgets core={core} />);
    expect(getByRole("group", { name: "CPU 24%" }).hasAttribute("title")).toBe(false);
  });

  it("on a side edge shows every widget it shows elsewhere", async () => {
    const { core } = fakeCore([4, 5, 6, 3, 1]);
    const { container, rerender } = render(<DockWidgets core={core} side />);
    await settled();
    const ids = () => [...container.querySelectorAll<HTMLElement>(".dock-w:not([hidden])")].map((tile) => tile.dataset.widgetId);
    expect(ids()).toEqual(["4", "5", "6", "3", "1"]);
    rerender(<DockWidgets core={core} />);
    await settled();
    expect(ids()).toEqual(["4", "5", "6", "3", "1"]);
  });

  it("on a side edge gives up a figure that doesn't fit, until one does", async () => {
    let wide = true;
    const run = vi.spyOn(Range.prototype, "getBoundingClientRect").mockImplementation(() => new DOMRect(0, 0, wide ? 61 : 24, 14));
    const box = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(() => new DOMRect(0, 0, wide ? 42 : 24, 14));
    const { core } = fakeCore([1]);
    const { getByRole, rerender } = render(<DockWidgets core={core} side />);
    await settled();
    const tile = getByRole("group", { name: "CPU 24%" });
    expect(tile.dataset.tight).toBe("");
    wide = false;
    rerender(<DockWidgets core={{ ...core }} side />);
    await settled();
    expect(getByRole("group", { name: "CPU 24%" }).dataset.tight).toBeUndefined();
    // A top or bottom dock has room for it: nothing is looked at.
    wide = true;
    rerender(<DockWidgets core={{ ...core }} />);
    await settled();
    expect(getByRole("group", { name: "CPU 24%" }).dataset.tight).toBeUndefined();
    run.mockRestore();
    box.mockRestore();
  });

  it("draws the first widgets' tiles too, loaded with the first of them", async () => {
    const { core } = fakeCore([7]);
    const { findByRole } = render(<DockWidgets core={core} now={new Date(2026, 11, 5, 21, 27).getTime()} />);
    const tile = await findByRole("group", { name: "Saturday 5 December" });
    expect(tile.querySelector(".dock-w-figure")?.textContent).toBe("Sat 5 Dec");
  });

  it("a right-click or the menu key opens the tile's menu, not the dock's", async () => {
    const { core } = fakeCore([1]);
    const outer = vi.fn();
    const { getByRole } = render(
      <div onContextMenu={outer}>
        <DockWidgets core={core} />
      </div>,
    );
    await settled();
    const tile = getByRole("group", { name: "CPU 24%" });
    fireEvent.contextMenu(tile);
    expect(core.openMenu).toHaveBeenCalledWith(
      1,
      expect.objectContaining({ x: 0, y: 0 }),
      false,
    );
    fireEvent.keyDown(tile, { key: "ContextMenu" });
    expect(core.openMenu).toHaveBeenLastCalledWith(1, expect.anything(), true);
    expect(outer).not.toHaveBeenCalled();
  });
});

describe("the widgets without room (+3)", () => {
  const more = () => document.querySelector<HTMLButtonElement>(".dock-more");
  const press = async () => {
    await act(async () => {
      more()?.click();
      await Promise.resolve();
      await Promise.resolve();
    });
  };

  it("stands after the last widget, says how many and names them, only when there are any", async () => {
    const { core } = fakeCore([1, 3, 6, 4]);
    const { rerender, container } = render(<DockWidgets core={core} />);
    await settled();
    expect(more()?.hidden).toBe(true);
    rerender(<DockWidgets core={core} behind={[6, 4]} />);
    expect(more()?.hidden).toBe(false);
    expect(more()?.textContent).toBe("+2");
    expect(more()?.title).toBe("Stopwatch, Now playing");
    expect(more()?.getAttribute("aria-label")).toBe("More widgets, 2: Stopwatch, Now playing");
    expect(container.querySelector(".dock-widgets")?.lastElementChild).toBe(more());
  });

  it("forgets one that is unpinned", async () => {
    const { core, tell } = fakeCore([1, 6]);
    render(<DockWidgets core={core} behind={[6]} />);
    await settled();
    expect(more()?.textContent).toBe("+1");
    act(() => {
      tell(layout([1]));
    });
    expect(more()?.hidden).toBe(true);
  });

  it("opens a list with each one's icon, name and value, and a row does what its tile does", async () => {
    const { core } = fakeCore([1, 2, 3, 6, 4]);
    core.openMoreWidgets.mockResolvedValueOnce({ id: 6, menu: false });
    render(<DockWidgets core={core} behind={[1, 2, 3, 6, 4]} />);
    await settled();
    await press();
    const [rows, , keyboard] = core.openMoreWidgets.mock.calls[0] ?? [];
    expect(keyboard).toBe(true);
    expect(rows?.map(({ id, name, value }) => [id, name, value])).toEqual([
      [1, "CPU", "24%"],
      [2, "Memory", "61% RAM"],
      [3, "Weather", "64°"],
      [6, "Stopwatch", "00:00"],
      [4, "Now playing", "Low Tide Study, Mara Ilse"],
    ]);
    for (const row of rows ?? []) expect(decodeURIComponent(row.icon)).toMatch(/^data:image\/svg\+xml,<svg .*currentColor/);
    // Chosen: the stopwatch runs, as after a press on its tile.
    expect(loadWatch(6).since).not.toBeNull();
    expect(core.openMenu).not.toHaveBeenCalled();
  });

  it("opens a widget's own menu from its row, at the tile", async () => {
    const { core } = fakeCore([1, 6]);
    core.openMoreWidgets.mockResolvedValueOnce({ id: 6, menu: true });
    render(<DockWidgets core={core} behind={[6]} />);
    await settled();
    await press();
    expect(core.openMenu).toHaveBeenCalledWith(6, core.openMoreWidgets.mock.calls[0]?.[1], true);
    expect(loadWatch(6).since).toBeNull();
  });

  it("keeps the list as the tiles are while it is open, and only then", async () => {
    const { core } = fakeCore([1, 6]);
    let close: () => void = () => undefined;
    core.openMoreWidgets.mockImplementationOnce(
      () =>
        new Promise((done) => {
          close = () => {
            done(null);
          };
        }),
    );
    render(<DockWidgets core={core} behind={[1]} />);
    await settled();
    const figure = document.querySelector('[data-widget-id="1"] .dock-w-figure');
    const say = async (text: string) => {
      await act(async () => {
        if (figure?.firstChild) figure.firstChild.textContent = text;
        await Promise.resolve();
      });
    };
    await say("25");
    expect(core.reportMoreWidgets).not.toHaveBeenCalled();
    await press();
    await say("31");
    expect(core.reportMoreWidgets.mock.lastCall?.[0]).toMatchObject([{ id: 1, value: "31%" }]);
    const calls = core.reportMoreWidgets.mock.calls.length;
    await act(async () => {
      close();
      await Promise.resolve();
    });
    await say("40");
    expect(core.reportMoreWidgets).toHaveBeenCalledTimes(calls);
  });

  // KD-639: a row whose tile does nothing says so, and only that one.
  it("says which rows open something", async () => {
    const { core } = fakeCore([1, 2, 6]);
    render(<DockWidgets core={core} behind={[1, 2, 6]} />);
    await settled();
    await press();
    expect(core.openMoreWidgets.mock.calls[0]?.[0].map(({ name, opens }) => [name, opens])).toEqual([
      ["CPU", false],
      ["Memory", false],
      ["Stopwatch", true],
    ]);
  });

  // KD-639: in the list a sign is a picture of its own, which knows none of
  // the page's variables and classes: Claude Code's was black.
  describe("a sign that is no icon of ours", () => {
    afterEach(() => {
      vi.restoreAllMocks();
    });

    const drawn = (inner: string, ink: string) => {
      document.body.innerHTML = `<style>.sign { color: ${ink}; } .by-class { fill: rgb(1, 2, 3); stroke: rgb(4, 5, 6); } .by-ink { fill: currentColor; } .by-variable { --mark: rgb(217, 119, 87); }</style><div class="by-variable"><svg class="kd-icon sign">${inner}</svg></div>`;
      return decodeURIComponent(iconOf(document.querySelector("div"), "claudeCode"));
    };

    it.each(["rgb(27, 25, 22)", "rgb(250, 249, 246)"])("keeps its colours, on a card with the ink %s", (ink) => {
      // jsdom leaves a paint from an attribute out; a browser says it with the variable filled in.
      const read = window.getComputedStyle.bind(window);
      vi.spyOn(window, "getComputedStyle").mockImplementation((one) => {
        const style = read(one);
        if (one.getAttribute("fill") === "var(--mark)") Object.defineProperty(style, "fill", { value: style.getPropertyValue("--mark").trim() });
        return style;
      });
      const variable = drawn('<path fill="var(--mark)" d="M0 0h1"/>', ink);
      expect(variable).toContain('fill="rgb(217, 119, 87)"');
      expect(variable).not.toContain("var(");
      expect(variable).not.toContain("currentColor");
      const byClass = drawn('<path class="by-class" d="M0 0h1"/>', ink);
      expect(byClass).toContain('fill="rgb(1, 2, 3)"');
      expect(byClass).toContain('stroke="rgb(4, 5, 6)"');
    });

    it.each(["rgb(27, 25, 22)", "rgb(250, 249, 246)"])("leaves the ink to the row, which follows the card's tone (%s)", (ink) => {
      for (const inner of ['<path fill="currentColor" d="M0 0h1"/>', '<g fill="currentColor"><path d="M0 0h1"/></g>', '<path class="by-ink" d="M0 0h1"/>']) {
        const sign = drawn(inner, ink);
        expect(sign).toContain('fill="currentColor"');
        expect(sign).not.toContain(ink);
      }
    });
  });

  it.each([
    ["CPU", '<svg></svg><span>24<span>%</span></span>', "24%"],
    // Two facts, and a unit.
    ["World clock", "<span>01:58</span><span>London</span>", "01:58, London"],
    ["Disk space", "<span>213 GB</span><span>free</span>", "213 GB free"],
    // The name's own word, twice over in the row; "Pick" isn't one.
    ["Battery health", "<span>91%</span><span>health</span>", "91%"],
    ["Colour picker", "<span>Pick</span><span>a colour</span>", "Pick a colour"],
    // A small tile's short form, beside the words it stands for and alone.
    ["Trip countdown", '<span>No trip yet</span><span data-small="true">No trip</span>', "No trip yet"],
    ["Weather", '<span data-small="true">Offline</span>', "Offline"],
    ["To-dos", "<span>No to\u2011dos</span>", "No to-dos"],
    ["Palette", '<span aria-hidden="true"></span>', "Ink, Rust"],
    ["Search", "<span>Search</span>", ""],
  ])("%s says %s as %s", (name, inner, value) => {
    const tile = document.createElement("button");
    tile.innerHTML = inner;
    tile.setAttribute("aria-label", name === "Palette" ? "My palette, Ink, Rust. Copy all" : name);
    expect(valueOf(tile, name)).toBe(value);
  });
});
