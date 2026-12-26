import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { NowPlayingView, TrayView } from "../ipc/bindings";
import { fresh, keyOf, pause, start } from "../widgets/focus";
import { Island, liveOrder, type IslandControls, type IslandCore } from "./Island";
import { frames, sensor } from "./testing";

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

function tray(quiet: boolean): TrayView {
  return {
    battery: { percent: 82, charging: false, plugged: false },
    wifi: null,
    sound: { volume: 64, muted: false, headphones: false },
    clock: { locale: "en-GB", hour12: false, seconds: false },
    week: { firstDay: 0, firstWeek: 2 },
    quiet: { on: quiet, windows: true, pending: false },
    order: [],
  };
}

/** The core's sensor, as the Island under test hears it. */
let mouse = sensor();
/** Runs the Island's animation frames until it rests. */
let run: (count?: number) => void = () => undefined;

function core(quiet = false) {
  const surface = vi.fn<IslandControls["surface"]>(() => Promise.resolve());
  mouse = sensor();
  const island: IslandCore = {
    nowPlaying: {
      read: vi.fn(() => Promise.resolve(null)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
    },
    live: vi.fn(() => Promise.resolve()),
    onShown: vi.fn(() => Promise.resolve(() => undefined)),
    tray: {
      read: vi.fn(() => Promise.resolve(tray(quiet))),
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
    controls: {
      surface,
      onInput: mouse.onInput,
      media: vi.fn(() => Promise.resolve()),
      volume: vi.fn(() => Promise.resolve()),
      quietOff: vi.fn(() => Promise.resolve()),
      open: vi.fn(() => Promise.resolve()),
    },
  };
  return { island, surface };
}

const group = () => screen.getByRole("group", { name: /^(Music|Timer|Do not disturb)/ });
const level = () => group().getAttribute("data-level");

function timer(running = true) {
  const focus = start(fresh(NOW), NOW - 6 * 60_000 - 36_000);
  window.localStorage.setItem(keyOf(4), JSON.stringify(running ? focus : pause(focus, NOW)));
  window.dispatchEvent(new StorageEvent("storage", { key: keyOf(4) }));
}

async function settle() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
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

describe("the order things became live", () => {
  it("keeps the older first, drops what ended, adds what is new", () => {
    expect(liveOrder([], ["music"])).toEqual(["music"]);
    expect(liveOrder(["music"], ["timer", "music"])).toEqual(["music", "timer"]);
    expect(liveOrder(["music", "timer"], ["timer"])).toEqual(["timer"]);
    expect(liveOrder(["timer"], ["music", "timer", "quiet"])).toEqual(["timer", "music", "quiet"]);
    expect(liveOrder(["music", "timer"], [])).toEqual([]);
  });
});

describe("Island split", () => {
  it("two live show as two capsules, the newer on the right", async () => {
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    expect(level()).toBe("compact");
    act(() => {
      timer();
    });
    expect(level()).toBe("split");
    expect(group().getAttribute("data-live")).toBe("2");
    // Music was first: it is the surface, on the left. The timer joins on the right.
    const left = document.querySelector(".island-clip [data-level='split'][data-live='true']");
    const right = document.querySelector(".island-second [data-level='split'][data-live='true']");
    expect(left?.getAttribute("data-kind")).toBe("music");
    expect(right?.getAttribute("data-kind")).toBe("timer");
    expect(right?.textContent).toBe("18:24");
    // Narrator hears both.
    expect(group().getAttribute("aria-label")).toBe(
      "Music, Low Tide Study by Mara Ilse, playing. Timer, 18:24 left, of 25 min, round 1",
    );
  });

  it("the one that was live first stays on the left whichever is more urgent", async () => {
    timer();
    const { island } = core();
    const { rerender } = render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    await settle();
    rerender(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    expect(level()).toBe("split");
    expect(
      document.querySelector(".island-clip [data-level='split'][data-live='true']")?.getAttribute("data-kind"),
    ).toBe("timer");
    expect(
      document.querySelector(".island-second [data-level='split'][data-live='true']")?.getAttribute("data-kind"),
    ).toBe("music");
  });

  it("they merge back into one when one ends", async () => {
    timer();
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    expect(level()).toBe("split");
    act(() => {
      timer(false);
    });
    expect(level()).toBe("compact");
    expect(group().getAttribute("data-kind")).toBe("music");
    expect(document.querySelector(".island-second [data-live='true']")).toBeNull();
  });

  it("both capsules take the pointer, and the gap between them does not", async () => {
    timer();
    const { island, surface } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    // Once both are drawn where they rest.
    run();
    const cut = surface.mock.calls.at(-1)?.[0] ?? [];
    // jsdom lays nothing out, so each capsule is 44 wide: 94 in all, centred on 240.
    const columns = new Set<number>();
    for (const part of cut) for (let x = part.x; x < part.x + part.width; x += 1) columns.add(x);
    // Each circle's parts stop a pixel short of its edge: never outside the shape.
    expect(Math.min(...columns)).toBe(194);
    expect(Math.max(...columns)).toBe(285);
    for (let x = 237; x < 243; x += 1) expect(columns.has(x)).toBe(false);
  });

  it("hovering two capsules opens the panel, which has both", async () => {
    timer();
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    mouse.move(215, 20);
    act(() => {
      vi.advanceTimersByTime(150);
    });
    expect(level()).toBe("panel");
    expect(document.querySelectorAll(".island-panel .island-card")).toHaveLength(2);
    // It is the hover that opened it: it closes when the pointer has left.
    run();
    mouse.leave();
    act(() => {
      vi.advanceTimersByTime(250);
    });
    expect(level()).toBe("split");
  });

  it("three live show the most urgent with how many more", async () => {
    timer();
    const { island } = core(true);
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    expect(level()).toBe("compact");
    expect(group().getAttribute("data-kind")).toBe("timer");
    expect(group().getAttribute("data-live")).toBe("3");
    expect(document.querySelector(".island-content[data-live='true'] .island-more")?.textContent).toBe("+2");
    expect(group().getAttribute("aria-label")).toBe(
      "Timer, 18:24 left, of 25 min, round 1, and 2 more live",
    );
    // Hover opens the full panel instead of the hover level.
    mouse.move(240, 20);
    act(() => {
      vi.advanceTimersByTime(150);
    });
    expect(level()).toBe("panel");
  });

  it("something passing by takes the whole Island, split or not", async () => {
    timer();
    window.localStorage.setItem(
      "kaleo.island.timer",
      JSON.stringify({ minutes: 5, since: NOW - 300_000 - 1000, left: 300_000 }),
    );
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await settle();
    expect(screen.getByRole("group", { name: "Timer done, 5 min" }).getAttribute("data-level")).toBe("compact");
  });
});
