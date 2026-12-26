import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Island, type IslandCore } from "./Island";
import type { Way } from "./aside";
import { SETTLING_MS } from "./useAside";

// KD-419: the Island's way up out of the way and back, frame by frame on a
// clock that runs: what is drawn, not only what was asked for.

const NOW = Date.parse("2026-12-26T13:00:00Z");
const OPEN: Way = { mode: "automatic", covered: false, called: false };
const UNDER: Way = { ...OPEN, covered: true };

const TRACK = {
  title: "Low Tide Study",
  artist: "Mara Ilse",
  app: "Spotify",
  appIcon: null,
  art: null,
  playing: true,
  controls: { toggle: true, next: true, previous: true },
  positionMs: 0,
  durationMs: 0,
  sampledMs: 0,
  // The core's own (KD-420): which song it is, and whether it is changing.
  song: 0,
  changing: false,
};

function core(more: Partial<IslandCore> = {}): { island: IslandCore; live: ReturnType<typeof vi.fn> } {
  const live = vi.fn<(live: boolean) => Promise<void>>(() => Promise.resolve());
  const nothing = () => ({
    read: vi.fn(() => Promise.resolve(null)),
    listen: vi.fn(() => Promise.resolve(() => undefined)),
  });
  return {
    live,
    island: {
      nowPlaying: nothing(),
      live,
      waits: () => Promise.resolve(),
      onShown: () => Promise.resolve(() => undefined),
      tray: nothing(),
      apps: {
        read: () => Promise.resolve([]),
        listen: () => Promise.resolve(() => undefined),
        icon: () => Promise.resolve(null),
      },
      minutesToFull: () => Promise.resolve(null),
      agenda: nothing(),
      ...more,
    },
  };
}

const root = () => screen.getByRole("group");
/** How far up the Island stands, in px: 0 where it rests. */
const lifted = () => Number(/translateY\(-?([\d.]+)px\)/.exec(root().style.transform)?.[1] ?? 0);

async function pass(ms: number) {
  await act(async () => {
    vi.advanceTimersByTime(ms);
    await Promise.resolve();
    await Promise.resolve();
  });
}

beforeEach(() => {
  window.localStorage.clear();
  vi.useFakeTimers({
    toFake: ["setTimeout", "clearTimeout", "Date", "performance", "requestAnimationFrame", "cancelAnimationFrame"],
  });
  vi.setSystemTime(NOW);
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("the Island on its way out of the way (KD-419)", () => {
  // 0 to 200 ms: on its way up. 400 ms: it was away.
  it.each([0, 16, 30, 60, 100, 150, 200, 250, 400, 900])(
    "stands whole again when the window goes %i ms after it began to go",
    async (after) => {
      const { island } = core();
      const view = render(<Island core={island} fixedMusic={TRACK} fixedWay={OPEN} />);
      // The song is heard as the page begins, so it is no call later.
      await pass(0);
      await pass(SETTLING_MS + 1000);
      expect(root().getAttribute("data-kind")).toBe("music");
      expect(lifted()).toBe(0);
      view.rerender(<Island core={island} fixedMusic={TRACK} fixedWay={UNDER} />);
      await pass(after);
      if (after >= 60) expect(lifted()).toBeGreaterThan(0);
      view.rerender(<Island core={island} fixedMusic={TRACK} fixedWay={OPEN} />);
      await pass(1500);
      expect(root().getAttribute("data-kind")).toBe("music");
      expect(lifted()).toBe(0);
    },
  );
});

describe("the page as it starts (KD-419)", () => {
  it("shows no song that already plays before the app has said what is under it", async () => {
    let answer: (way: Way | null) => void = () => undefined;
    const read = () => new Promise<Way | null>((resolve) => (answer = resolve));
    const { island, live } = core({ way: { read, listen: () => Promise.resolve(() => undefined) } });
    render(<Island core={island} fixedMusic={TRACK} />);
    const seen: (string | null)[] = [];
    for (let step = 0; step < 40; step += 1) {
      await pass(50);
      seen.push(root().getAttribute("data-kind"));
    }
    expect(new Set(seen)).toEqual(new Set(["none"]));
    expect(live).not.toHaveBeenCalledWith(true);
    answer(OPEN);
    await pass(50);
    expect(root().getAttribute("data-kind")).toBe("music");
    expect(live).toHaveBeenCalledWith(true);
  });

  it("is as it always was where the app can't say", async () => {
    const { island } = core({
      way: { read: () => Promise.reject(new Error("no")), listen: () => Promise.resolve(() => undefined) },
    });
    render(<Island core={island} fixedMusic={TRACK} />);
    await pass(50);
    expect(root().getAttribute("data-kind")).toBe("music");
  });
});
