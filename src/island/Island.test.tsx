import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { NowPlayingView } from "../ipc/bindings";
import { fresh, keyOf, start } from "../widgets/focus";
import { Island, islandLabel, timerCaption, type IslandCore } from "./Island";

const NOW = Date.parse("2026-12-22T09:00:00Z");

const TRACK: NowPlayingView = {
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
};

function core(): IslandCore & { live: ReturnType<typeof vi.fn> } {
  return {
    nowPlaying: {
      read: vi.fn(() => Promise.resolve(null)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
    },
    live: vi.fn(() => Promise.resolve()),
    onShown: vi.fn(() => Promise.resolve(() => undefined)),
  };
}

let frames: FrameRequestCallback[] = [];
let clock = 0;

/** Runs animation frames 16 ms apart until the loop stops (or `limit`). */
function flushFrames(limit = 200) {
  for (let at = 0; at < limit && frames.length > 0; at += 1) {
    const run = frames;
    frames = [];
    clock += 16;
    for (const frame of run) frame(clock);
  }
}

beforeEach(() => {
  window.localStorage.clear();
  frames = [];
  clock = 0;
  vi.spyOn(performance, "now").mockImplementation(() => clock);
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((frame) => {
    frames.push(frame);
    return frames.length;
  });
  vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => undefined);
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("Island", () => {
  it("stays closed with nothing live, and never asks to show", () => {
    const island = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("none");
    flushFrames();
    expect(island.live).not.toHaveBeenCalledWith(true);
  });

  it("shows what plays, title and artist, with bars while it plays", () => {
    const island = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    expect(island.live).toHaveBeenCalledWith(true);
    expect(
      screen.getByRole("group", {
        name: "Music, Low Tide Study by Mara Ilse, playing",
      }),
    ).toBeTruthy();
    expect(screen.getByText("Low Tide Study")).toBeTruthy();
    expect(screen.getByText("Mara Ilse")).toBeTruthy();
    expect(document.querySelectorAll(".island-bars > i")).toHaveLength(7);
    expect(screen.getByRole("status").textContent).toBe(
      "Music, Low Tide Study by Mara Ilse, playing",
    );
  });

  it("paused music shows the pause mark instead of bars", () => {
    render(
      <Island
        core={core()}
        fixedNow={NOW}
        fixedMusic={{ ...TRACK, playing: false }}
      />,
    );
    expect(document.querySelector(".island-bars")).toBeNull();
    expect(document.querySelector("[data-icon='pause']")).toBeTruthy();
    expect(screen.getByRole("group", { name: /paused$/ })).toBeTruthy();
  });

  it("a running Focus timer comes first, with its time and round", () => {
    window.localStorage.setItem(
      keyOf(4),
      JSON.stringify(start(fresh(NOW), NOW - 6 * 60_000 - 36_000)),
    );
    render(<Island core={core()} fixedNow={NOW} fixedMusic={TRACK} />);
    const group = screen.getByRole("group");
    expect(group.getAttribute("data-kind")).toBe("timer");
    expect(screen.getByText("18:24")).toBeTruthy();
    expect(screen.getByText("of 25 min, round 1")).toBeTruthy();
    expect(group.getAttribute("aria-label")).toBe(
      "Timer, 18:24 left, of 25 min, round 1",
    );
    // Music stays drawn underneath, hidden from Narrator.
    expect(
      document
        .querySelector("[data-kind='music'].island-content")
        ?.getAttribute("aria-hidden"),
    ).toBe("true");
  });

  it("a paused timer is not live", () => {
    window.localStorage.setItem(keyOf(4), JSON.stringify(fresh(NOW)));
    render(<Island core={core()} fixedNow={NOW} fixedMusic={null} />);
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("none");
  });

  it("morphs open from a circle, then settles and stops the frame loop", () => {
    render(<Island core={core()} fixedNow={NOW} fixedMusic={TRACK} />);
    const pill = document.querySelector<HTMLElement>(
      ".island-half-left .island-pill",
    );
    // jsdom lays nothing out: the content measures 0, so the pill opens to its 44 px minimum.
    expect(pill?.style.transform).toBe("translateX(218px)");
    flushFrames();
    expect(frames).toHaveLength(0);
    expect(
      document.querySelector<HTMLElement>(".island-surface")?.style.opacity,
    ).toBe("1");
    expect(
      document.querySelector<HTMLElement>("[data-kind='music'].island-content")
        ?.style.opacity,
    ).toBe("1");
  });

  it("closes: content out, surface out, then tells the core it can hide", () => {
    const island = core();
    const { rerender } = render(
      <Island core={island} fixedNow={NOW} fixedMusic={TRACK} />,
    );
    flushFrames();
    rerender(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    expect(island.live).not.toHaveBeenCalledWith(false);
    flushFrames();
    expect(
      document.querySelector<HTMLElement>(".island-surface")?.style.opacity,
    ).toBe("0");
    expect(island.live).toHaveBeenLastCalledWith(false);
  });

  it("pauses its bars while the window is hidden", () => {
    let tell: ((shown: boolean) => void) | null = null;
    const island = core();
    island.onShown = vi.fn((listener: (shown: boolean) => void) => {
      tell = listener;
      return Promise.resolve(() => undefined);
    });
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    return Promise.resolve().then(() => {
      act(() => {
        tell?.(false);
      });
      expect(screen.getByRole("group").getAttribute("data-shown")).toBe(
        "false",
      );
    });
  });
});

describe("Island words", () => {
  it("captions focus, break and the long break", () => {
    const focus = fresh(NOW);
    expect(timerCaption(focus)).toBe("of 25 min, round 1");
    expect(timerCaption({ ...focus, phase: "break", round: 2 })).toBe(
      "of 5 min, break",
    );
    expect(timerCaption({ ...focus, phase: "break", round: 4 })).toBe(
      "of 15 min, long break",
    );
  });

  it("names music without an artist", () => {
    expect(islandLabel("music", { ...TRACK, artist: "" }, null, NOW)).toBe(
      "Music, Low Tide Study, playing",
    );
    expect(islandLabel(null, null, null, NOW)).toBe("Island");
  });
});
