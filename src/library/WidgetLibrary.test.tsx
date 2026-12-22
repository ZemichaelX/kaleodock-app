import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { WidgetKind, WidgetView } from "../ipc/bindings";
import { CpuWidget } from "../widgets/CpuWidget";
import { FocusWidget } from "../widgets/FocusWidget";
import { StopwatchWidget } from "../widgets/StopwatchWidget";
import { WeatherWidget } from "../widgets/WeatherWidget";
import { noteOf } from "./catalogue";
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
];

/** The faces that read something or keep something. */
const Widget: LibraryCore["Face"] = ({ item, calendar, core }) => {
  const { id, size } = item;
  switch (item.kind) {
    case "cpu":
      return <CpuWidget size={size} locale="en-GB" read={core.readCpu} />;
    case "stopwatch":
      return <StopwatchWidget id={id} size={size} />;
    case "focus":
      return <FocusWidget id={id} size={size} calendar={calendar} />;
    case "weather":
      return (
        <WeatherWidget
          id={id}
          size={size}
          calendar={calendar}
          core={core.weather}
        />
      );
    default:
      return null;
  }
};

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
): LibraryView {
  return {
    widgets: kinds,
    out: {
      items,
      dock,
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

afterEach(() => {
  window.localStorage.clear();
});

describe("Widget library", () => {
  it("lists every kind once, under its heading", async () => {
    await open();
    const headings = screen
      .getAllByRole("heading", { level: 2 })
      .map((heading) => heading.textContent);
    expect(headings).toEqual(["Time", "System", "Media", "Weather", "Utilities"]);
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

  it("keeps nothing in the widgets' own storage", async () => {
    await open();
    for (const { name } of widgets) {
      pick(name);
      await settle();
      pick("All widgets");
    }
    expect(window.localStorage).toHaveLength(0);
  });
});
