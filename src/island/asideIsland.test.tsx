import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Island, type IslandCore } from "./Island";
import type { Way } from "./aside";
import type { DockAppInfo } from "../ipc/bindings";
import { startQuick } from "./timer";
import { SETTLING_MS } from "./useAside";

// KD-419 (docs/island-and-music.md): the Island steps aside for windows.
// The rule itself is in aside.test.ts; here it is the Island that follows
// it: what it shows, what it tells the app, and that a skip never closes it.

const NOW = Date.parse("2026-12-26T13:00:00Z");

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

const UNDER: Way = { mode: "automatic", covered: true, called: false };

function core() {
  const waits = vi.fn<(waits: boolean) => Promise<void>>(() => Promise.resolve());
  const live = vi.fn<(live: boolean) => Promise<void>>(() => Promise.resolve());
  const island: IslandCore = {
    nowPlaying: {
      read: vi.fn(() => Promise.resolve(null)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
    },
    live,
    waits,
    onShown: vi.fn(() => Promise.resolve(() => undefined)),
    tray: {
      read: vi.fn(() => Promise.resolve(null)),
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
  };
  return { island, waits, live };
}

const kind = () => screen.getByRole("group").getAttribute("data-kind");

/** Lets what was heard be kept (a task of its own) and the page draw again. */
async function settle() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

/** `ms` go by on the clock and for the timers. */
async function pass(ms: number) {
  await act(async () => {
    vi.advanceTimersByTime(ms);
    await Promise.resolve();
  });
  await settle();
}

beforeEach(() => {
  window.localStorage.clear();
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
  vi.setSystemTime(NOW);
  vi.spyOn(window, "requestAnimationFrame").mockImplementation(() => 1);
  vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => undefined);
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("the Island with a window under it (KD-419)", () => {
  it("shows a song for 4 s when it starts, and steps aside again", async () => {
    const { island } = core();
    const view = render(<Island core={island} fixedMusic={null} fixedWay={UNDER} />);
    await settle();
    await pass(SETTLING_MS + 1000);
    expect(kind()).toBe("none");
    view.rerender(<Island core={island} fixedMusic={TRACK} fixedWay={UNDER} />);
    await settle();
    expect(kind()).toBe("music");
    await pass(3900);
    expect(kind()).toBe("music");
    await pass(200);
    expect(kind()).toBe("none");
  });

  it("gives a song that starts under a launch message its own 4 s after it", async () => {
    const { island } = core();
    let tell: ((apps: DockAppInfo[]) => void) | null = null;
    island.apps.listen = vi.fn((listener: (apps: DockAppInfo[]) => void) => {
      tell = listener;
      return Promise.resolve(() => undefined);
    });
    const view = render(<Island core={island} fixedMusic={null} fixedWay={UNDER} />);
    await settle();
    await pass(SETTLING_MS + 1000);
    const player = { key: "player", name: "Player", windows: [{}] } as unknown as DockAppInfo;
    act(() => {
      tell?.([player]);
    });
    await settle();
    expect(kind()).toBe("launched");
    await pass(1500);
    view.rerender(<Island core={island} fixedMusic={TRACK} fixedWay={UNDER} />);
    await settle();
    expect(kind()).toBe("launched");
    await pass(1100);
    expect(kind()).toBe("music");
    await pass(3700);
    expect(kind()).toBe("music");
    await pass(300);
    expect(kind()).toBe("none");
  });

  it("stays through ten skips in 5 s and goes 4 s after the last", async () => {
    const { island, live } = core();
    const view = render(<Island core={island} fixedMusic={null} fixedWay={UNDER} />);
    await settle();
    await pass(SETTLING_MS + 1000);
    const closed: boolean[] = [];
    for (let skip = 0; skip < 10; skip += 1) {
      const song = { ...TRACK, title: `Song ${String(skip)}`, song: skip + 1 };
      view.rerender(<Island core={island} fixedMusic={song} fixedWay={UNDER} />);
      await settle();
      for (let step = 0; step < 5; step += 1) {
        closed.push(kind() !== "music");
        await pass(100);
      }
    }
    expect(closed.filter(Boolean)).toEqual([]);
    expect(live).not.toHaveBeenCalledWith(false);
    await pass(3400);
    expect(kind()).toBe("music");
    await pass(300);
    expect(kind()).toBe("none");
  });

  it("is not called by a cover that comes later, or by the same song handed over again", async () => {
    const { island } = core();
    const view = render(<Island core={island} fixedMusic={null} fixedWay={UNDER} />);
    await settle();
    await pass(SETTLING_MS + 1000);
    view.rerender(<Island core={island} fixedMusic={TRACK} fixedWay={UNDER} />);
    await settle();
    await pass(4100);
    expect(kind()).toBe("none");
    view.rerender(
      <Island core={island} fixedMusic={{ ...TRACK, art: "data:image/png;base64,AAAA", positionMs: 9000 }} fixedWay={UNDER} />,
    );
    await settle();
    await pass(100);
    expect(kind()).toBe("none");
  });

  it("takes a song that already plays as the page begins for one that has not started", async () => {
    const { island } = core();
    render(<Island core={island} fixedMusic={TRACK} fixedWay={UNDER} />);
    await settle();
        expect(kind()).toBe("none");
    await pass(SETTLING_MS + 5000);
    expect(kind()).toBe("none");
  });

  it("shows everything while nothing is under it, on Always, and when brought by hand", async () => {
    for (const way of [
      { ...UNDER, covered: false },
      { ...UNDER, mode: "always" as const },
      { ...UNDER, called: true },
    ]) {
      const { island } = core();
      const view = render(<Island core={island} fixedMusic={TRACK} fixedWay={way} />);
      await settle();
      await pass(SETTLING_MS + 60_000);
      expect(kind(), JSON.stringify(way)).toBe("music");
      view.unmount();
    }
  });

  it("goes 300 ms after the hand that brought it has left", async () => {
    const { island } = core();
    const view = render(<Island core={island} fixedMusic={TRACK} fixedWay={{ ...UNDER, called: true }} />);
    await settle();
    await pass(SETTLING_MS + 10_000);
    expect(kind()).toBe("music");
    view.rerender(<Island core={island} fixedMusic={TRACK} fixedWay={UNDER} />);
    await settle();
    expect(kind()).toBe("music");
    await pass(250);
    expect(kind()).toBe("music");
    await pass(100);
    expect(kind()).toBe("none");
  });

  it("is back at once when the window has gone", async () => {
    const { island } = core();
    const view = render(<Island core={island} fixedMusic={TRACK} fixedWay={UNDER} />);
    await settle();
    await pass(SETTLING_MS + 10_000);
    expect(kind()).toBe("none");
    view.rerender(<Island core={island} fixedMusic={TRACK} fixedWay={{ ...UNDER, covered: false }} />);
    await settle();
    expect(kind()).toBe("music");
  });

  it("shows nothing on Off, with nothing under it either", async () => {
    const { island, live } = core();
    render(<Island core={island} fixedMusic={TRACK} fixedWay={{ mode: "off", covered: false, called: true }} />);
    await settle();
    await pass(SETTLING_MS + 1000);
    expect(kind()).toBe("none");
    expect(live).not.toHaveBeenCalledWith(true);
  });

  it("stays away while the app has not said what is under it", async () => {
    const { island } = core();
    render(<Island core={island} fixedMusic={TRACK} fixedWay={{ ...UNDER, covered: null }} />);
    await settle();
    await pass(SETTLING_MS + 10_000);
    expect(kind()).toBe("none");
  });

  it("tells the app while something lasting is live, shown or not", async () => {
    const { island, waits } = core();
    const view = render(<Island core={island} fixedMusic={null} fixedWay={UNDER} />);
    await settle();
        expect(waits).toHaveBeenLastCalledWith(false);
    view.rerender(<Island core={island} fixedMusic={TRACK} fixedWay={UNDER} />);
    await settle();
    await pass(SETTLING_MS + 10_000);
    expect(kind()).toBe("none");
    expect(waits).toHaveBeenLastCalledWith(true);
    view.rerender(<Island core={island} fixedMusic={null} fixedWay={UNDER} />);
    await settle();
    expect(waits).toHaveBeenLastCalledWith(false);
  });

  it("says that a timer has ended when the app wakes it, also on Off with the page hidden", async () => {
    // The page's own timers are held back, as a hidden page's are; only
    // the app's word that the moment has come gets through.
    const { island } = core();
    let come: () => void = () => undefined;
    const at = vi.fn<(atMs: number | null) => Promise<void>>(() => Promise.resolve());
    const sessionEnded = vi.fn();
    const woken: IslandCore = {
      ...island,
      sessionEnded,
      wake: {
        at,
        listen: (listener) => {
          come = listener;
          return Promise.resolve(() => undefined);
        },
      },
    };
    startQuick(1, NOW);
    render(<Island core={woken} fixedMusic={null} fixedWay={{ mode: "off", covered: false, called: false }} />);
    await settle();
    // First the timer's last 10 s, then its end.
    expect(at).toHaveBeenLastCalledWith(NOW + 50_000 + 20);
    vi.setSystemTime(NOW + 50_020);
    await act(async () => {
      come();
      await Promise.resolve();
    });
    await settle();
    expect(at).toHaveBeenLastCalledWith(NOW + 60_000 + 20);
    expect(sessionEnded).not.toHaveBeenCalled();
    vi.setSystemTime(NOW + 60_020);
    await act(async () => {
      come();
      await Promise.resolve();
    });
    expect(sessionEnded).toHaveBeenCalledTimes(1);
    expect(kind()).toBe("none");
  });
});
