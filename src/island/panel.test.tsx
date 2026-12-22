import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { NowPlayingView, TrayView } from "../ipc/bindings";
import { fresh, keyOf, start } from "../widgets/focus";
import { chooseKind, Island, shadowShares, type IslandControls, type IslandCore } from "./Island";
import { loadQuick, QUICK_KEY, quickStart } from "./quickTimer";

const NOW = Date.parse("2026-12-22T09:00:00Z");

const TRACK: NowPlayingView = {
  title: "Low Tide Study",
  artist: "Mara Ilse",
  app: "Spotify",
  appIcon: null,
  art: null,
  playing: true,
  controls: { toggle: true, next: true, previous: true },
  positionMs: 72_000,
  durationMs: 240_000,
  sampledMs: NOW,
};

function tray(quiet = false, pending = false): TrayView {
  return {
    battery: { percent: 82, charging: false, plugged: false },
    wifi: null,
    sound: { volume: 64, muted: false, headphones: false },
    clock: { locale: "en-GB", hour12: false, seconds: false },
    quiet: { on: quiet, windows: true, pending },
    order: [],
  };
}

function core(view: TrayView = tray(), keyboard = true) {
  let closed: (() => void) | null = null;
  const controls = {
    hit: vi.fn<IslandControls["hit"]>(() => Promise.resolve()),
    onPointer: vi.fn<IslandControls["onPointer"]>(() => Promise.resolve(() => undefined)),
    media: vi.fn(() => Promise.resolve()),
    volume: vi.fn(() => Promise.resolve()),
    quietOff: vi.fn(() => Promise.resolve()),
    quietOn: vi.fn(() => Promise.resolve()),
    open: vi.fn(() => Promise.resolve()),
    panel: vi.fn((open: boolean) => Promise.resolve(open && keyboard)),
    onPanelClosed: vi.fn((listener: () => void) => {
      closed = listener;
      return Promise.resolve(() => undefined);
    }),
  } satisfies IslandControls;
  const island: IslandCore = {
    nowPlaying: {
      read: vi.fn(() => Promise.resolve(null)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
    },
    live: vi.fn(() => Promise.resolve()),
    onShown: vi.fn(() => Promise.resolve(() => undefined)),
    tray: {
      read: vi.fn(() => Promise.resolve(view)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
    },
    apps: {
      read: vi.fn(() => Promise.resolve([])),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      icon: vi.fn(() => Promise.resolve(null)),
    },
    minutesToFull: vi.fn(() => Promise.resolve(null)),
    agenda: {
      read: vi.fn(() => Promise.resolve(null)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
    },
    controls,
  };
  return {
    island,
    controls,
    /** The core says the Island lost the keyboard: a click elsewhere. */
    clickElsewhere: () => {
      act(() => {
        closed?.();
      });
    },
  };
}

const group = () => screen.getByRole("group", { name: /^(Music|Timer|Do Not Disturb|Island)/ });
const level = () => group().getAttribute("data-level");
const kind = () => group().getAttribute("data-kind");

function panel() {
  const layer = document.querySelector<HTMLElement>(".island-panel");
  if (!layer) throw new Error("no panel");
  return within(layer);
}

async function settle() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

/** Renders, puts the pointer on the Island and clicks it. */
async function opened(island: IslandCore, music: NowPlayingView | null = TRACK) {
  render(<Island core={island} fixedNow={NOW} fixedMusic={music} />);
  await settle();
  // x 225 is on the Island with one live (44 wide in jsdom, 218 to 262)
  // and on the left capsule with two (193 to 236).
  fireEvent.pointerMove(group(), { clientX: 225, clientY: 20, pointerType: "mouse" });
  fireEvent.click(group(), { clientX: 225, clientY: 20 });
  await settle();
}

beforeEach(() => {
  window.localStorage.clear();
  vi.useFakeTimers();
  vi.spyOn(window, "requestAnimationFrame").mockImplementation(() => 1);
  vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => undefined);
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("Island panel", () => {
  it("a click opens it, with what is live and the quick tiles", async () => {
    window.localStorage.setItem(keyOf(4), JSON.stringify(start(fresh(NOW), NOW - 6 * 60_000 - 36_000)));
    const { island, controls } = core();
    await opened(island);
    expect(level()).toBe("panel");
    expect(controls.panel).toHaveBeenLastCalledWith(true);
    expect(panel().getByText("Live now")).toBeTruthy();
    expect(panel().getByText("Low Tide Study")).toBeTruthy();
    expect(panel().getByText("18:24")).toBeTruthy();
    expect(panel().getByRole("button", { name: /^Do Not Disturb/ })).toBeTruthy();
    expect(panel().getByRole("button", { name: "Timer, 5, 10 or 25 min" })).toBeTruthy();
    // No Scene tile until Scenes are in the app.
    expect(panel().queryByText("Scene")).toBeNull();
  });

  it("a click on a control does not open it", async () => {
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    fireEvent.pointerMove(group(), { clientX: 240, clientY: 20, pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(150);
    });
    const pause = document.querySelector<HTMLElement>(".island-content[data-live='true'] button");
    if (!pause) throw new Error("no control");
    fireEvent.click(pause, { clientX: 240, clientY: 20 });
    expect(level()).toBe("hover");
  });

  it("Esc closes it and gives the keyboard back", async () => {
    const { island, controls } = core();
    await opened(island);
    fireEvent.keyDown(group(), { key: "Escape" });
    await settle();
    expect(level()).not.toBe("panel");
    expect(controls.panel).toHaveBeenLastCalledWith(false);
  });

  it("a click elsewhere closes it", async () => {
    const { island, clickElsewhere } = core();
    await opened(island);
    clickElsewhere();
    expect(level()).not.toBe("panel");
  });

  it("without the keyboard it closes once the pointer has left", async () => {
    const { island } = core(tray(), false);
    await opened(island);
    expect(level()).toBe("panel");
    act(() => {
      vi.advanceTimersByTime(150);
    });
    fireEvent.pointerMove(group(), { clientX: 240, clientY: 430, pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(249);
    });
    expect(level()).toBe("panel");
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(level()).toBe("compact");
  });

  it("with the keyboard it stays while the pointer is away", async () => {
    const { island } = core();
    await opened(island);
    act(() => {
      vi.advanceTimersByTime(150);
    });
    fireEvent.pointerMove(group(), { clientX: 240, clientY: 430, pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(5000);
    });
    expect(level()).toBe("panel");
  });

  it("the arrow keys move between its controls, around the ends", async () => {
    const { island } = core();
    await opened(island);
    const stops = Array.from(
      document.querySelectorAll<HTMLElement>(".island-panel button:not(:disabled)"),
    );
    expect(stops.length).toBeGreaterThan(3);
    fireEvent.keyDown(group(), { key: "ArrowRight" });
    expect(document.activeElement).toBe(stops[0]);
    fireEvent.keyDown(group(), { key: "ArrowDown" });
    expect(document.activeElement).toBe(stops[1]);
    fireEvent.keyDown(group(), { key: "ArrowLeft" });
    fireEvent.keyDown(group(), { key: "ArrowUp" });
    expect(document.activeElement).toBe(stops.at(-1));
  });

  it("the Do Not Disturb tile turns it on and off, and waits for Windows", async () => {
    const off = core();
    await opened(off.island);
    fireEvent.click(panel().getByRole("button", { name: "Do Not Disturb, Off" }));
    expect(off.controls.quietOn).toHaveBeenCalledTimes(1);
    document.body.innerHTML = "";
    const on = core(tray(true));
    await opened(on.island);
    const tile = panel().getByRole("button", { name: "Do Not Disturb, On" });
    expect(tile.getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(tile);
    expect(on.controls.quietOff).toHaveBeenCalledTimes(1);
    document.body.innerHTML = "";
    const pending = core(tray(false, true));
    await opened(pending.island);
    expect(
      panel().getByRole<HTMLButtonElement>("button", { name: "Do Not Disturb, Waiting for Windows" }).disabled,
    ).toBe(true);
  });

  it("the Timer tile offers 5, 10 or 25 minutes and starts the one picked", async () => {
    const { island } = core();
    await opened(island);
    fireEvent.click(panel().getByRole("button", { name: "Timer, 5, 10 or 25 min" }));
    expect(panel().getByRole("button", { name: "5 minutes" })).toBeTruthy();
    fireEvent.click(panel().getByRole("button", { name: "10 minutes" }));
    expect(loadQuick(NOW)?.minutes).toBe(10);
    // The timer is live at once, as a card, and the tile is itself again.
    expect(panel().getByText("10:00")).toBeTruthy();
    expect(panel().getByText("of 10 min")).toBeTruthy();
    expect(panel().getByRole("button", { name: "Timer, 5, 10 or 25 min" })).toBeTruthy();
  });

  it("a finger's first tap opens the hover level, its second the panel", async () => {
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    const touch = { clientX: 240, clientY: 20, pointerType: "touch" };
    fireEvent.pointerDown(group(), touch);
    fireEvent(group(), new PointerEvent("click", { bubbles: true, ...touch }));
    expect(level()).toBe("hover");
    fireEvent.pointerDown(group(), touch);
    fireEvent(group(), new PointerEvent("click", { bubbles: true, ...touch }));
    expect(level()).toBe("panel");
  });
  it("taps told by the core do the same, and the window never takes the pointer", async () => {
    const { island, controls } = core();
    let tapped: ((x: number, y: number) => void) | null = null;
    const onTap = vi.fn((listener: (x: number, y: number) => void) => {
      tapped = listener;
      return Promise.resolve(() => undefined);
    });
    render(
      <Island core={{ ...island, controls: { ...controls, onTap } }} fixedNow={NOW} fixedMusic={TRACK} />,
    );
    await settle();
    // jsdom lays nothing out: the tap lands on the surface itself, not on a control.
    Object.defineProperty(document, "elementFromPoint", { value: () => group(), configurable: true });
    act(() => {
      tapped?.(240, 20);
    });
    expect(level()).toBe("hover");
    act(() => {
      tapped?.(240, 20);
    });
    expect(level()).toBe("panel");
    expect(controls.hit.mock.calls.some(([, inside]) => inside)).toBe(false);
    Reflect.deleteProperty(document, "elementFromPoint");
  });
});

describe("Timer done", () => {
  it("shows when the quick timer ends, above a running timer and music", () => {
    window.localStorage.setItem(QUICK_KEY, JSON.stringify(quickStart(10, NOW - 600_000 - 1000)));
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    expect(kind()).toBe("done");
    expect(screen.getByRole("group", { name: "Timer done, 10 min" })).toBeTruthy();
    const layer = document.querySelector<HTMLElement>(".island-content[data-live='true']");
    expect(layer && within(layer).getByText("Timer done")).toBeTruthy();
    expect(chooseKind({ charge: null, launch: null, timer: true, done: true, music: true, quiet: true })).toBe(
      "done",
    );
  });

  it("Dismiss forgets it, and the Island goes back to what is live", () => {
    window.localStorage.setItem(QUICK_KEY, JSON.stringify(quickStart(5, NOW - 300_000 - 1000)));
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(window.localStorage.getItem(QUICK_KEY)).toBeNull();
    expect(kind()).toBe("music");
  });

  it("has no hover level: its one control is in the pill", () => {
    window.localStorage.setItem(QUICK_KEY, JSON.stringify(quickStart(5, NOW - 300_000 - 1000)));
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    fireEvent.pointerMove(group(), { clientX: 240, clientY: 20, pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(500);
    });
    expect(level()).toBe("compact");
  });

  it("a quick timer that still runs is a timer, with its length as the caption", () => {
    window.localStorage.setItem(QUICK_KEY, JSON.stringify(quickStart(25, NOW - 60_000)));
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    expect(screen.getByRole("group", { name: "Timer, 24:00 left, of 25 min" })).toBeTruthy();
  });
});

describe("the panel's shadow", () => {
  it("joins the others above the tallest hover level", () => {
    const heights = [44, 64, 108, 384];
    expect(shadowShares(384, heights)).toEqual({ 44: 0, 64: 0, 108: 0, 384: 1 });
    expect(shadowShares(246, heights)).toEqual({ 44: 0, 64: 0, 108: 0.5, 384: 0.5 });
    expect(shadowShares(44, heights)).toEqual({ 44: 1, 64: 0, 108: 0, 384: 0 });
  });
});
