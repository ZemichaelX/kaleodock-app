import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, CityView, WidgetSize } from "../../ipc/bindings";
import type { LocalCore } from "./core";
import type { LocalKind } from "./registry";
import { LOCAL, LocalFace, isLocal, pruneLocal } from "./registry";
import { LocalTile } from "./tiles";
import { forgetSpots } from "./spots";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
const SIZES: WidgetSize[] = ["S", "M", "L"];

function core(): LocalCore & { copied: string[] } {
  const copied: string[] = [];
  return {
    copied,
    takeKeyboard: vi.fn(),
    searchCities: () => Promise.resolve<CityView[]>([]),
    setRings: () => Promise.resolve(),
    hush: () => Promise.resolve(),
    copyText: (text) => {
      copied.push(text);
      return Promise.resolve();
    },
  };
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date("2026-12-06T02:27:00Z"));
  window.localStorage.clear();
  forgetSpots();
});

afterEach(() => {
  vi.useRealTimers();
});

const settle = () => act(() => vi.advanceTimersByTimeAsync(5));

describe("every local widget", () => {
  const kinds = Object.keys(LOCAL) as LocalKind[];

  it.each(kinds.flatMap((kind) => SIZES.map((size) => [kind, size] as const)))("%s draws at %s", async (kind, size) => {
    const { container } = render(<LocalFace kind={kind} id={1} size={size} calendar={calendar} core={core()} />);
    await settle();
    expect(container.textContent).not.toBe("");
    // Every button says what it does.
    for (const button of screen.queryAllByRole("button")) {
      expect((button.getAttribute("aria-label") ?? "") + button.textContent).not.toBe("");
    }
    // House rules for copy.
    const words = container.innerHTML;
    expect(words).not.toMatch(/—|(?<!<)!(?!--)/);
  });

  it.each(kinds)("%s has a dock tile with a label", (kind) => {
    render(<LocalTile kind={kind} id={1} calendar={calendar} core={core()} frame={({ label, children }) => <div aria-label={label}>{children}</div>} />);
    if ("Tile" in LOCAL[kind]) expect(document.querySelector("[aria-label]")?.getAttribute("aria-label")).toBeTruthy();
  });

  it("knows its own kinds only", () => {
    expect(isLocal("timer")).toBe(true);
    expect(isLocal("cpu")).toBe(false);
    expect(isLocal("toString")).toBe(false);
  });

  it("forgets a removed widget and keeps the rest", () => {
    window.localStorage.setItem("kd.timer.1", "[]");
    window.localStorage.setItem("kd.timer.2", "[]");
    window.localStorage.setItem("kd.sum.1", "{}");
    window.localStorage.setItem("kd.watch.9", "{}");
    pruneLocal([
      { id: 2, kind: "timer" },
      { id: 1, kind: "calculator" },
    ]);
    expect(window.localStorage.getItem("kd.timer.1")).toBeNull();
    expect(window.localStorage.getItem("kd.timer.2")).not.toBeNull();
    expect(window.localStorage.getItem("kd.sum.1")).not.toBeNull();
    // Another lane's entries are not ours to clear.
    expect(window.localStorage.getItem("kd.watch.9")).not.toBeNull();
  });
});

describe("tile and widget share one state", () => {
  it("starting the timer in the dock starts it on the desktop", async () => {
    const face = render(<LocalFace kind="timer" id={4} size="S" calendar={calendar} core={core()} />);
    let press: (() => void) | undefined;
    render(
      <LocalTile
        kind="timer"
        id={4}
        calendar={calendar}
        core={core()}
        frame={(tile) => {
          press = tile.onPress;
          return <span data-testid="tile">{tile.label}</span>;
        }}
      />,
    );
    act(() => press?.());
    // Another window's change arrives as a storage event.
    act(() => {
      window.dispatchEvent(new StorageEvent("storage", { key: "kd.timer.4" }));
    });
    // The shared clock wakes just after each whole second.
    await act(() => vi.advanceTimersByTimeAsync(3_020));
    expect(face.container.textContent).toContain("04:57");
    expect(screen.getByTestId("tile").textContent).toContain("04:57");
  });

  it("the calculator's tile copies the result", () => {
    window.localStorage.setItem("kd.sum.7", JSON.stringify({ text: "1240×15%", done: true, before: "" }));
    const shell = core();
    render(<LocalTile kind="calculator" id={7} calendar={calendar} core={shell} frame={(tile) => <button onClick={tile.onPress}>{tile.children}</button>} />);
    fireEvent.click(screen.getByRole("button"));
    expect(shell.copied).toEqual(["186"]);
  });
});
