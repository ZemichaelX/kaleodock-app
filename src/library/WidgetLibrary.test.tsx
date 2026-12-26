import { act, fireEvent, render, screen } from "@testing-library/react";
import { lazy } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { WaitingWidget, WidgetKind, WidgetView } from "../ipc/bindings";
import { Widget } from "../widgets/Desktop";
import { forgetSpots } from "../widgets/local/spots";
import { noteOf, whereabouts } from "./catalogue";
import type { LibraryCore, LibraryView, LibraryWidget } from "./core";
import { WidgetLibrary } from "./WidgetLibrary";

const widget = (kind: WidgetKind, name: string, docks = false): LibraryWidget => ({
  kind,
  name,
  docks,
});
/** Every kind in the registry (kaleo-core widgets.rs). */
const widgets = [
  widget("date", "Date"),
  widget("analogClock", "Analog clock"),
  widget("weekNumber", "Week number"),
  widget("memory", "Memory", true),
  widget("cpu", "CPU", true),
  widget("battery", "Battery"),
  widget("keepAwake", "Keep awake"),
  widget("stopwatch", "Stopwatch", true),
  widget("recycleBin", "Recycle Bin"),
  widget("nowPlaying", "Now playing", true),
  widget("focus", "Focus timer", true),
  widget("weather", "Weather", true),
  widget("nextEvent", "Next event"),
  widget("timer", "Timer", true),
  widget("calculator", "Calculator"),
  widget("worldClock", "World clock", true),
  widget("unitConverter", "Unit converter"),
  widget("clock", "Clock", true),
  widget("alarm", "Alarm", true),
  widget("sun", "Sunrise and sunset", true),
  widget("timeUntil", "Time until", true),
  widget("timeZones", "Time zones", true),
  widget("trip", "Trip countdown", true),
  widget("todos", "To-dos", true),
  widget("quickNote", "Quick note", true),
  widget("stickyNote", "Sticky note", true),
  widget("holidays", "Holidays", true),
  widget("breakReminder", "Break reminder", true),
  widget("water", "Water", true),
  widget("standUp", "Stand up", true),
  widget("breathing", "Breathing", true),
  widget("eyeRest", "Eye rest", true),
  widget("jsonFormatter", "JSON formatter", true),
  widget("base64", "Base64", true),
  widget("uuid", "UUID", true),
  widget("colourPicker", "Colour picker", true),
  widget("colourCodes", "Colour codes", true),
  widget("palette", "Palette", true),
  widget("contrastChecker", "Contrast checker", true),
  widget("brightness", "Brightness", true),
  widget("warmScreen", "Warm screen", true),
  widget("uptime", "Uptime", true),
  widget("networkSpeed", "Network speed", true),
  widget("wifi", "Wi-Fi", true),
  widget("bluetooth", "Bluetooth", true),
  widget("headphoneBattery", "Headphone battery", true),
  widget("controllerBattery", "Controller battery", true),
  widget("gpu", "GPU", true),
  widget("gpuTemperature", "GPU temperature", true),
  widget("diskSpace", "Disk space", true),
  widget("batteryHealth", "Battery health", true),
  widget("month", "Month", true),
  widget("quoteOfTheDay", "Quote of the day", true),
  widget("wordOfTheDay", "Word of the day", true),
  widget("miniPlayer", "Mini player", true),
  widget("volume", "Volume", true),
  widget("audioOutput", "Audio output", true),
  widget("sleepTimer", "Sleep timer", true),
  widget("recentlyPlayed", "Recently played", true),
  widget("waveform", "Waveform", true),
  widget("doNotDisturb", "Do not disturb", true),
  widget("sessionTimer", "Session timer", true),
  widget("gameLibrary", "Game library", true),
  widget("downloadQueue", "Download queue", true),
  widget("downloads", "Downloads", true),
  widget("screenshots", "Screenshots", true),
  widget("screenshot", "Screenshot", true),
  widget("pinnedFiles", "Pinned files", true),
  widget("recentFiles", "Recent files", true),
  widget("quickLauncher", "Quick launcher", true),
  widget("search", "Search", true),
  widget("commands", "Commands", true),
  widget("screenTime", "Screen time", true),
  widget("gitBranch", "Git branch", true),
  widget("devServers", "Dev servers", true),
  widget("portMonitor", "Port monitor", true),
  widget("claudeCode", "Claude Code usage", true),
  widget("clipboardHistory", "Clipboard history", true),
  widget("dockerContainers", "Docker containers", true),
  widget("ruler", "Ruler", true),
  widget("referenceImage", "Reference image", true),
  widget("exportProgress", "Export progress", true),
  widget("micLevel", "Mic level", true),
  widget("notifications", "Notifications", true),
  widget("fileShelf", "File shelf", true),
  widget("githubStreak", "GitHub streak", true),
  widget("githubPulls", "GitHub PRs", true),
  widget("githubChecks", "GitHub CI", true),
  widget("githubStars", "GitHub stars", true),
  widget("liveTimer", "Live timer", true),
  widget("bitrate", "Bitrate", true),
  widget("droppedFrames", "Dropped frames", true),
  widget("recording", "Recording", true),
  widget("hourlyForecast", "Hourly forecast", true),
  widget("fiveDayForecast", "5-day forecast", true),
  widget("uvIndex", "UV index", true),
  widget("wind", "Wind", true),
  widget("exchangeRates", "Exchange rates", true),
  widget("currencyConverter", "Currency converter", true),
  widget("headlines", "Headlines", true),
  widget("rssFeed", "RSS feed", true),
  widget("readLater", "Read later", true),
  widget("calendarToday", "Calendar - Today", true),
  widget("weekAgenda", "Week agenda", true),
  widget("joinMeeting", "Join meeting", true),
  widget("onThisDay", "On this day", true),
  widget("latency", "Latency", true),
  widget("buildStatus", "Build status", true),
  widget("vercelDeploys", "Vercel deploys", true),
  widget("netlifyDeploys", "Netlify deploys", true),
];

const placed = (id: number, kind: WidgetKind): WidgetView => ({
  id,
  kind,
  size: "M",
  x: 0,
  y: 0,
});

function libraryOf(
  items: WidgetView[] = [],
  dock: number[] = [],
  kinds = widgets,
  waiting: WaitingWidget[] = [],
): LibraryView {
  return {
    widgets: kinds,
    out: {
      items,
      dock,
      held: [],
      waiting,
      away: [], takenOut: [],
      forget: true,
      calendar: { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false },
    },
  };
}

async function settle() {
  await act(async () => {
    await Promise.resolve();
  });
}

async function open(view = libraryOf(), Face: LibraryCore["Face"] = Widget) {
  const heard: { tell?: (view: LibraryView | null) => void } = {};
  const core = {
    read: () => Promise.resolve(view),
    listen: (next: (view: LibraryView | null) => void) => {
      heard.tell = next;
      return Promise.resolve(() => undefined);
    },
    add: vi.fn(),
    place: vi.fn<LibraryCore["place"]>(() => Promise.resolve({ kind: "placed" })),
    remove: vi.fn(),
    doing: {
      keepAwake: {
        read: () => new Promise(() => undefined),
        listen: () => Promise.resolve(() => undefined),
      },
      readWarm: () => Promise.resolve(null),
      readSleep: undefined,
      readQuietUntil: undefined,
      clips: undefined,
      alarm: undefined,
    },
    searchCities: vi.fn<LibraryCore["searchCities"]>((name) =>
      Promise.resolve([{ name, country: "Kenya", latitude: -1.2833, longitude: 36.8167 }]),
    ),
    Face,
  } satisfies LibraryCore;
  const onRequest = vi.fn();
  render(<WidgetLibrary core={core} onRequest={onRequest} />);
  await settle();
  return { core, heard, onRequest };
}

const cards = () =>
  [...document.querySelectorAll(".kd-lib-pick")].map((card) =>
    card.getAttribute("aria-label"),
  );
const pick = (name: string) => {
  fireEvent.click(screen.getByRole("button", { name }));
};
const type = (text: string) => {
  fireEvent.change(screen.getByRole("searchbox"), { target: { value: text } });
};

const waits = (
  id: number,
  kind: WidgetKind,
  size: WaitingWidget["size"],
): WaitingWidget => ({ id, kind, size });
const openWaiting = (waiting: WaitingWidget[]) =>
  open(libraryOf([], [], widgets, waiting), () => null);
const rows = () =>
  [...document.querySelectorAll(".kd-set-row")].map((row) =>
    [...row.querySelectorAll("p")].map((line) => line.textContent).join(": "),
  );
/** As the keyboard does it: the button has the focus. */
const press = async (name: string) => {
  const button = screen.getByRole("button", { name });
  button.focus();
  fireEvent.click(button);
  await settle();
};

afterEach(() => {
  window.localStorage.clear();
});

describe("The sun in a preview", () => {
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    forgetSpots();
  });

  // The preview names the PC's own town and shows its time. The sun was
  // that of a city at 45 degrees north: "Nairobi 4:34 PM, Sunset 4:24 PM".
  it.each(["Sunrise and sunset", "Clock"])("is the sun of the town it names: %s", async (name) => {
    forgetSpots();
    vi.useFakeTimers({ toFake: ["Date"], now: Date.UTC(2026, 11, 26, 10, 0) });
    const options = { ...new Intl.DateTimeFormat("en-GB").resolvedOptions(), timeZone: "Africa/Nairobi" };
    vi.spyOn(Intl.DateTimeFormat.prototype, "resolvedOptions").mockReturnValue(options);
    const { core } = await open();
    pick(name);
    await settle();
    expect(core.searchCities).toHaveBeenCalledWith("Nairobi");
    const sunset = new Date(Date.UTC(2026, 11, 26, 15, 39));
    const shown = `${String(sunset.getHours()).padStart(2, "0")}:${String(sunset.getMinutes()).padStart(2, "0")}`;
    expect(document.querySelector(".kd-lib-preview")?.textContent).toContain(shown);
  });
});

describe("Widget library", () => {
  it("lists every kind once, under its heading", async () => {
    await open();
    const headings = screen
      .getAllByRole("heading", { level: 2 })
      .map((heading) => heading.textContent);
    expect(headings).toEqual([
      "Time",
      "Notes",
      "Health",
      "System",
      "Connections",
      "Media",
      "Games",
      "Files",
      "Streaming",
      "News",
      "Money",
      "Weather",
      "Utilities",
      "Colour",
      "Developer",
    ]);
    expect(document.querySelectorAll(".kd-lib-pick")).toHaveLength(widgets.length);
    expect(document.querySelectorAll(".kd-lib-preview[inert]")).toHaveLength(widgets.length);
  });

  it("has a line for every kind", () => {
    expect(widgets.filter(({ kind }) => !noteOf(kind))).toEqual([]);
  });

  it("searches names, lines and headings", async () => {
    await open(libraryOf(), () => null);
    type("clock");
    expect(cards()).toEqual(["Analog clock", "World clock", "Clock"]);
    type("laps");
    expect(cards()).toEqual(["Stopwatch"]);
    type("system proc");
    expect(cards()).toEqual(["CPU"]);
    type("strava");
    expect(screen.getByRole("status").textContent).toContain(
      "No widgets match “strava”",
    );
  });

  it("Esc clears the search before it closes the window", async () => {
    await open(libraryOf(), () => null);
    const closed = vi.fn();
    window.addEventListener("keydown", closed);
    type("cpu");
    fireEvent.keyDown(screen.getByRole("searchbox"), { key: "Escape" });
    expect(closed).not.toHaveBeenCalled();
    expect(cards()).toHaveLength(widgets.length);
    fireEvent.keyDown(screen.getByRole("searchbox"), { key: "Escape" });
    expect(closed).toHaveBeenCalledTimes(1);
    window.removeEventListener("keydown", closed);
  });

  it("shows only what is out, by where it is", async () => {
    await open(
      libraryOf([placed(1, "date"), placed(2, "cpu")], [2]),
      () => null,
    );
    fireEvent.click(screen.getByRole("radio", { name: "In the dock" }));
    expect(cards()).toEqual(["CPU"]);
    fireEvent.click(screen.getByRole("radio", { name: "On the desktop" }));
    expect(cards()).toEqual(["Date", "CPU"]);
  });

  it("counts the tile of a widget that waits for space on the desktop", async () => {
    await open(libraryOf([], [2], widgets, [waits(2, "cpu", "M")]), () => null);
    fireEvent.click(screen.getByRole("radio", { name: "In the dock" }));
    expect(cards()).toEqual(["CPU"]);
    fireEvent.click(screen.getByRole("radio", { name: "On the desktop" }));
    expect(cards()).toEqual([]);
  });

  it("says so when nothing is out", async () => {
    await open(libraryOf(), () => null);
    fireEvent.click(screen.getByRole("radio", { name: "In the dock" }));
    expect(screen.getByText("No widgets in the dock")).toBeTruthy();
  });

  it("asks for a widget by email", async () => {
    const { onRequest } = await open(libraryOf(), () => null);
    fireEvent.click(screen.getByRole("button", { name: /Request a widget/ }));
    expect(onRequest).toHaveBeenCalledTimes(1);
  });

  it("previews and adds a widget at S, M, L and in the dock", async () => {
    const { core } = await open();
    pick("CPU");
    await settle();
    for (const [label, size] of [
      ["S", "S"],
      ["M", "M"],
      ["L", "L"],
    ] as const) {
      fireEvent.click(screen.getByRole("radio", { name: label }));
      expect(
        document.querySelector(".kd-lib-stage .kd-widget")?.getAttribute("data-size"),
      ).toBe(size);
      fireEvent.click(screen.getByRole("button", { name: "Add to the desktop" }));
    }
    fireEvent.click(screen.getByRole("radio", { name: "Dock" }));
    await settle();
    expect(document.querySelector(".kd-lib-stage .dock-w")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Add to the dock" }));
    expect(core.add.mock.calls).toEqual([
      ["cpu", "s"],
      ["cpu", "m"],
      ["cpu", "l"],
      ["cpu", "dock"],
    ]);
  });

  it("doesn't offer the dock to a widget without a tile", async () => {
    await open(libraryOf(), () => null);
    pick("Date");
    fireEvent.click(screen.getByRole("radio", { name: "Dock" }));
    const add = screen.getByRole<HTMLButtonElement>("button", {
      name: "Add to the dock",
    });
    expect(add.disabled).toBe(true);
    expect(screen.getByText(/Date has no dock tile yet/)).toBeTruthy();
  });

  it("counts what is out as it changes", async () => {
    const { heard } = await open(libraryOf(), () => null);
    pick("CPU");
    act(() => {
      heard.tell?.(libraryOf([placed(1, "cpu"), placed(2, "cpu")], [2]));
    });
    expect(screen.getByRole("status").textContent).toBe(
      "2 on the desktop, 1 in the dock",
    );
  });

  it("has no row for waiting widgets when none waits", async () => {
    await open(libraryOf([placed(1, "cpu")]), () => null);
    expect(screen.queryByText("Waiting for space")).toBeNull();
    expect(screen.queryByRole("button", { name: /^Place/ })).toBeNull();
  });

  it("lists what waits for space, by name and size, longest first", async () => {
    await openWaiting([waits(7, "weather", "L"), waits(3, "cpu", "M")]);
    expect(screen.getByRole("heading", { name: "Waiting for space" })).toBeTruthy();
    expect(rows()).toEqual(["Weather: Size L", "CPU: Size M"]);
    // Not while looking for something else.
    type("date");
    expect(rows()).toEqual([]);
    type("");
    fireEvent.click(screen.getByRole("radio", { name: "On the desktop" }));
    expect(rows()).toEqual([]);
  });

  it("Place puts a waiting widget out, and the keyboard goes on to the next", async () => {
    const { core, heard } = await openWaiting([waits(7, "weather", "L"), waits(3, "cpu", "M")]);
    await press("Place Weather");
    expect(core.place.mock.calls).toEqual([[7, "L"]]);
    act(() => {
      heard.tell?.(libraryOf([placed(7, "weather")], [], widgets, [waits(3, "cpu", "M")]));
    });
    expect(rows()).toEqual(["CPU: Size M"]);
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Place CPU" }));
    await press("Place CPU");
    act(() => {
      heard.tell?.(libraryOf());
    });
    expect(screen.queryByText("Waiting for space")).toBeNull();
    expect(document.activeElement).toBe(screen.getByRole("searchbox"));
  });

  it("Remove takes a waiting widget away, and the keyboard goes on", async () => {
    const { core, heard } = await openWaiting([waits(7, "weather", "L"), waits(3, "cpu", "M")]);
    await press("Remove CPU");
    expect(core.remove.mock.calls).toEqual([[3]]);
    expect(core.place).not.toHaveBeenCalled();
    act(() => {
      heard.tell?.(libraryOf([], [], widgets, [waits(7, "weather", "L")]));
    });
    expect(rows()).toEqual(["Weather: Size L"]);
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Place Weather" }));
  });

  it("offers one smaller size when only that fits, and places it when picked", async () => {
    const { core } = await openWaiting([waits(7, "weather", "L")]);
    core.place.mockResolvedValueOnce({ kind: "noRoom", smaller: ["M", "S"] });
    await press("Place Weather");
    expect(rows()).toEqual(["Weather: No room at L yet. M fits now."]);
    // Nothing smaller is placed until the user picks it.
    expect(core.place).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("button", { name: "Place at S: Weather" })).toBeNull();
    await press("Place at M: Weather");
    expect(core.place.mock.calls).toEqual([
      [7, "L"],
      [7, "M"],
    ]);
  });

  it("says so when nothing fits, or it wasn't placed", async () => {
    const { core } = await openWaiting([waits(7, "weather", "M")]);
    core.place.mockResolvedValueOnce({ kind: "noRoom", smaller: [] });
    await press("Place Weather");
    expect(rows()).toEqual(["Weather: No room at M yet."]);
    expect(screen.queryByRole("button", { name: /^Place at/ })).toBeNull();
    core.place.mockResolvedValueOnce({ kind: "refused" });
    await press("Place Weather");
    expect(rows()).toEqual(["Weather: It wasn’t placed. Try again."]);
  });

  it("leaves the keyboard alone when a widget comes out by itself", async () => {
    const { heard } = await openWaiting([waits(7, "weather", "L")]);
    const all = screen.getByRole("radio", { name: "All" });
    all.focus();
    act(() => {
      heard.tell?.(libraryOf([placed(7, "weather")]));
    });
    expect(rows()).toEqual([]);
    expect(document.activeElement).toBe(all);
  });

  it("shows an added widget that waits, on its own page", async () => {
    const { core, heard } = await open(libraryOf(), () => null);
    pick("CPU");
    act(() => {
      heard.tell?.(libraryOf([placed(1, "cpu")], [1], widgets, [waits(5, "weather", "L"), waits(2, "cpu", "M")]));
    });
    expect(
      screen.getByText("1 on the desktop, 1 in the dock, 1 waiting for space"),
    ).toBeTruthy();
    expect(rows()).toEqual(["CPU: Size M"]);
    await press("Place CPU");
    expect(core.place.mock.calls).toEqual([[2, "M"]]);
  });

  it("counts one put in with Edit dock as in the dock, and nowhere else", () => {
    const view = libraryOf([placed(1, "cpu")], [2], widgets);
    const away = [waits(2, "weather", "M"), waits(3, "cpu", "M")];
    const { dock, desktop } = whereabouts({ ...view, out: { ...view.out, away } });
    expect([...dock]).toEqual(["weather"]);
    expect([...desktop]).toEqual(["cpu"]);
  });

  it("goes back to the card it came from", async () => {
    await open(libraryOf(), () => null);
    pick("Weather");
    const back = screen.getByRole("button", { name: "All widgets" });
    expect(document.activeElement).toBe(back);
    fireEvent.click(back);
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Weather");
  });

  it("shows a widget it can't draw by its name, and the rest", async () => {
    const log = vi.spyOn(console, "error").mockImplementation(() => undefined);
    await open(libraryOf([], [], widgets.slice(0, 2)), ({ item }) => {
      if (item.kind === "date") throw new Error("needs a real reading");
      return <i data-testid="drawn" />;
    });
    expect(screen.getByText("Date").className).toBe("kd-w-title");
    expect(screen.getByTestId("drawn")).toBeTruthy();
    log.mockRestore();
  });

  it("stays in sight while the widgets' drawings load", async () => {
    // As the app does it: src/ipc/core.ts loads them on demand.
    let loaded: (face: { default: LibraryCore["Face"] }) => void = () => undefined;
    const Face = lazy(
      () =>
        new Promise<{ default: LibraryCore["Face"] }>((resolve) => {
          loaded = resolve;
        }),
    );
    await open(libraryOf([], [], widgets.slice(0, 2)), Face);
    expect(screen.getByRole("searchbox")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Date" })).toBeTruthy();
    loaded({ default: () => <i data-testid="drawn" /> });
    expect(await screen.findAllByTestId("drawn")).toHaveLength(2);
  });

  // One test each, so it stays short however many widgets there are.
  it.each(widgets)("keeps nothing in storage for $name", async (one) => {
    // To-dos are shared by every widget of the kind, under the same id.
    window.localStorage.setItem("kd.todos.0", "[]");
    await open(libraryOf([], [], [one]));
    // Drawn by the widget, and not only its name.
    const drawn = document.querySelector(".kd-lib-preview")?.innerHTML;
    expect(drawn).toBeTruthy();
    expect(drawn).not.toBe(`<p class="kd-w-title">${one.name}</p>`);
    pick(one.name);
    await settle();
    if (one.docks) {
      fireEvent.click(screen.getByRole("radio", { name: "Dock" }));
      await settle();
      expect(document.querySelector(".kd-lib-dock > *")).toBeTruthy();
    }
    pick("All widgets");
    await vi.waitFor(() => {
      expect(Object.keys(window.localStorage)).toEqual(["kd.todos.0"]);
    });
  });
});
