import { readFileSync } from "node:fs";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { tabStops } from "../dock/keysStay";
import type { NowPlayingView, TrayView } from "../ipc/bindings";
import { fresh, keyOf, start } from "../widgets/focus";
import { chooseKind, Island, shadowShares, type IslandControls, type IslandCore } from "./Island";
import { loadQuick, QUICK_KEY, quickStart } from "./quickTimer";
import { at, frames, sensor } from "./testing";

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
  song: 1,
  changing: false,
};

function tray(quiet = false, pending = false): TrayView {
  return {
    battery: { percent: 82, charging: false, plugged: false },
    wifi: null,
    sound: { volume: 64, muted: false, headphones: false },
    clock: { locale: "en-GB", hour12: false, seconds: false },
    week: { firstDay: 0, firstWeek: 2 },
    quiet: { on: quiet, windows: true, pending },
    order: [],
  };
}

/** The core's sensor, as the Island under test hears it. */
let mouse = sensor();
/** Runs the Island's animation frames until it rests. */
let run: (count?: number) => void = () => undefined;

function core(view: TrayView = tray(), keyboard = true) {
  let closed: (() => void) | null = null;
  let here: (() => void) | null = null;
  mouse = sensor();
  const controls = {
    surface: vi.fn<IslandControls["surface"]>(() => Promise.resolve()),
    onInput: mouse.onInput,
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
    keys: {
      onHere: vi.fn((listener: () => void) => {
        here = listener;
        return Promise.resolve(() => undefined);
      }),
      on: vi.fn(() => Promise.resolve()),
      giveBack: vi.fn(() => Promise.resolve()),
    },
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
    /** F6 brought the keyboard here. */
    keysHere: () => {
      act(() => {
        here?.();
      });
    },
    /** The core says the Island lost the keyboard: a click elsewhere. */
    clickElsewhere: () => {
      act(() => {
        closed?.();
      });
    },
  };
}

const group = () => screen.getByRole("group", { name: /^(Music|Timer|Do not disturb|Island)/ });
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
  mouse.move(225, 20);
  mouse.click(225, 20);
  await settle();
}

beforeEach(() => {
  window.localStorage.clear();
  vi.useFakeTimers();
  vi.spyOn(window, "requestAnimationFrame").mockImplementation(() => 1);
  vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => undefined);
  run = frames();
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
    expect(panel().getByRole("button", { name: /^Do not disturb/ })).toBeTruthy();
    expect(panel().getByRole("button", { name: "Timer, 5, 10 or 25 min" })).toBeTruthy();
    // No Scene tile until Scenes are in the app.
    expect(panel().queryByText("Scene")).toBeNull();
  });

  it("a click on a control does not open it", async () => {
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    mouse.move(240, 20);
    act(() => {
      vi.advanceTimersByTime(150);
    });
    const pause = document.querySelector<HTMLElement>(".island-content[data-live='true'] button");
    if (!pause) throw new Error("no control");
    const found = at(() => pause);
    mouse.click(240, 20);
    found.restore();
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
    run();
    mouse.leave();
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
    run();
    mouse.leave();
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
    // Round 2C: the bell is crossed out only while it is on.
    const offTile = panel().getByRole("button", { name: "Do not disturb, Off" });
    expect(offTile.querySelector("svg")?.getAttribute("data-icon")).toBe("bell");
    fireEvent.click(offTile);
    expect(off.controls.quietOn).toHaveBeenCalledTimes(1);
    document.body.innerHTML = "";
    const on = core(tray(true));
    await opened(on.island);
    const tile = panel().getByRole("button", { name: "Do not disturb, On" });
    expect(tile.querySelector("svg")?.getAttribute("data-icon")).toBe("bell-off");
    expect(tile.getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(tile);
    expect(on.controls.quietOff).toHaveBeenCalledTimes(1);
    document.body.innerHTML = "";
    const pending = core(tray(false, true));
    await opened(pending.island);
    expect(
      panel().getByRole<HTMLButtonElement>("button", { name: "Do not disturb, Waiting for Windows" }).disabled,
    ).toBe(true);
  });

  it("a tile that waits is as filled as its neighbours, only its words are quieter (KD-485)", () => {
    // Faded as a whole, the tile let through what lies behind the Island.
    const css = readFileSync("src/island/Island.css", "utf8");
    const rules = [...css.matchAll(/([^{}]*\.island-tile[^{}]*:disabled[^{}]*)\{([^}]*)\}/g)];
    expect(rules.length).toBeGreaterThan(0);
    for (const [, , body] of rules) expect(body).not.toMatch(/opacity|background|filter/);
    expect(rules.some(([, , body]) => body?.includes("color: var(--kd-ink-tertiary)"))).toBe(true);
  });

  it("a layer of words moves by whole screen pixels, at every scale and when the scale changes", async () => {
    // On a part of one, the letters came out soft at 100% and 125%. The
    // plain half stays for a browser that can't round.
    const css = readFileSync("src/island/Island.css", "utf8");
    const moves = [...css.matchAll(/\.island-content \{([^}]*)\}/g)].flatMap(([, body]) => body?.match(/translate: [^;]+/g) ?? []);
    expect(moves).toEqual(["translate: -50% 0", "translate: round(-50%, var(--island-step, 1px)) 0"]);

    vi.stubGlobal("devicePixelRatio", 1.25);
    const { island } = core();
    await opened(island);
    // On the root: the panel, the second capsule and every other layer take it from there.
    const step = () => document.querySelector<HTMLElement>(".island")?.style.getPropertyValue("--island-step");
    expect(step()).toBe("0.8px");
    vi.stubGlobal("devicePixelRatio", 2);
    act(() => {
      window.dispatchEvent(new Event("resize"));
    });
    expect(step()).toBe("0.5px");
    vi.unstubAllGlobals();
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
    mouse.tap(240, 20);
    expect(level()).toBe("hover");
    mouse.tap(240, 20);
    expect(level()).toBe("panel");
  });
});

describe("a timer that runs out", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("is told to the core once, with what it was and when it ended", async () => {
    vi.useFakeTimers({ now: NOW });
    // A 5 min timer with two seconds left.
    window.localStorage.setItem(QUICK_KEY, JSON.stringify(quickStart(5, NOW - 298_000)));
    const { island } = core();
    const sessionEnded = vi.fn();
    render(<Island core={{ ...island, sessionEnded }} fixedMusic={null} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });
    expect(sessionEnded).not.toHaveBeenCalled();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1500);
    });
    expect(sessionEnded.mock.calls).toEqual([[{ kind: "timer", key: "quick", minutes: 5, endedAt: NOW + 2000 }]]);
    // "Timer done" shows for its ten seconds and goes: nothing more is told.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(15_000);
    });
    expect(sessionEnded).toHaveBeenCalledTimes(1);
  });

  it("a timer paused before its time is not told", async () => {
    vi.useFakeTimers({ now: NOW });
    const running = quickStart(5, NOW - 298_000);
    window.localStorage.setItem(QUICK_KEY, JSON.stringify(running));
    const { island } = core();
    const sessionEnded = vi.fn();
    render(<Island core={{ ...island, sessionEnded }} fixedMusic={null} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(500);
    });
    // Paused from elsewhere: the storage says so, and the Island reads it.
    await act(async () => {
      const paused = { ...running, since: null, left: 1500 };
      window.localStorage.setItem(QUICK_KEY, JSON.stringify(paused));
      window.dispatchEvent(new StorageEvent("storage", { key: QUICK_KEY }));
      await vi.advanceTimersByTimeAsync(5000);
    });
    expect(sessionEnded).not.toHaveBeenCalled();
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
    mouse.move(240, 20);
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

describe("F6 on the Island", () => {
  it("puts the keyboard on the whole Island, with the ring at once, and goes on from there", async () => {
    const fake = core();
    render(<Island core={fake.island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    fake.keysHere();
    expect(document.activeElement).toBe(group());
    expect(group().dataset.keys).toBe("");
    expect(level()).toBe("compact");
    fireEvent.keyDown(group(), { key: "F6" });
    fireEvent.keyDown(group(), { key: "F6", shiftKey: true });
    expect(fake.controls.keys.on.mock.calls).toEqual([[false], [true]]);
    fireEvent.keyDown(group(), { key: "Escape" });
    expect(fake.controls.keys.giveBack).toHaveBeenCalledTimes(1);
    expect(readFileSync("src/island/Island.css", "utf8")).toMatch(/\.island\[data-keys\]:focus \.island-ring \{\s+display: block;/);
  });

  it("loses the ring with the keyboard: a click in another app", async () => {
    const fake = core();
    render(<Island core={fake.island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    fake.keysHere();
    expect(group().dataset.keys).toBe("");
    const inFront = vi.spyOn(document, "hasFocus").mockReturnValue(false);
    act(() => {
      group().blur();
      vi.advanceTimersByTime(1);
    });
    fake.clickElsewhere();
    inFront.mockRestore();
    expect(group().dataset.keys).toBeUndefined();
    expect(level()).toBe("compact");
    // The keyboard is where the click put it: nothing takes it back.
    expect(fake.controls.keys.giveBack).not.toHaveBeenCalled();
  });

  it("keeps Tab on the Island, and past the panel's last control", async () => {
    const fake = core();
    render(<Island core={fake.island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    fake.keysHere();
    expect(fireEvent.keyDown(group(), { key: "Tab" })).toBe(false);
    expect(fireEvent.keyDown(group(), { key: "Tab", shiftKey: true })).toBe(false);
    expect(group().dataset.keys).toBe("");
    fireEvent.keyDown(group(), { key: "Enter" });
    await settle();
    const stops = tabStops(group());
    expect(stops.length).toBeGreaterThan(2);
    const [first, last] = [stops[0], stops.at(-1)];
    if (!first || !last) throw new Error("no controls");
    last.focus();
    expect(fireEvent.keyDown(last, { key: "Tab" })).toBe(false);
    expect(fireEvent.keyDown(last, { key: "Tab", shiftKey: true })).toBe(true);
    first.focus();
    expect(fireEvent.keyDown(first, { key: "Tab", shiftKey: true })).toBe(false);
  });

  it("hears its keys with the focus on nothing", async () => {
    const fake = core();
    render(<Island core={fake.island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    const nothing = document.body;
    expect(document.activeElement).toBe(nothing);
    fireEvent.keyDown(nothing, { key: "F6" });
    fireEvent.keyDown(nothing, { key: "F6", shiftKey: true });
    expect(fake.controls.keys.on.mock.calls).toEqual([[false], [true]]);
    fireEvent.keyDown(nothing, { key: "Escape" });
    expect(fake.controls.keys.giveBack).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(nothing, { key: "Enter" });
    await settle();
    expect(level()).toBe("panel");
    act(() => {
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    });
    fireEvent.keyDown(nothing, { key: "Escape" });
    await settle();
    expect(level()).toBe("compact");
    expect(fake.controls.panel).toHaveBeenLastCalledWith(false);
  });

  it("opens the panel with Enter, and F6 goes on from the panel too", async () => {
    const fake = core();
    render(<Island core={fake.island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    fake.keysHere();
    fireEvent.keyDown(group(), { key: "Enter" });
    await settle();
    expect(level()).toBe("panel");
    fireEvent.keyDown(document.activeElement ?? group(), { key: "F6" });
    expect(fake.controls.keys.on).toHaveBeenLastCalledWith(false);
    // Esc closes the panel, and closing it gives the keyboard back.
    fireEvent.keyDown(document.activeElement ?? group(), { key: "Escape" });
    await settle();
    expect(level()).toBe("compact");
    expect(fake.controls.keys.giveBack).not.toHaveBeenCalled();
    expect(fake.controls.panel).toHaveBeenLastCalledWith(false);
  });
});
