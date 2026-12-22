import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { NowPlayingView, TrayView } from "../ipc/bindings";
import type { AgendaEvent } from "../widgets/agenda";
import { fresh, keyOf, left, pause, running, start, type Focus } from "../widgets/focus";
import { chargeDetail, hasTimeline, meetingLink, placeOf } from "./hover";
import { Island, shadowShares, type IslandControls, type IslandCore } from "./Island";
import { contains, HOVER_MUSIC, parts, physical, STAGE } from "./shape";
import type { FocusTimers } from "./timer";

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

function tray(quiet = false): TrayView {
  return {
    battery: { percent: 82, charging: false, plugged: false },
    wifi: null,
    sound: { volume: 64, muted: false, headphones: false },
    clock: { locale: "en-GB", hour12: false, seconds: false },
    quiet: { on: quiet, windows: true, pending: false },
    order: [],
  };
}

/**
 * Lane 2's Focus timers as the app will hand them over, kept here in
 * memory: one widget's timer, which the Island reads and acts on.
 */
function focusTimers(id: number, first: Focus) {
  let focus = first;
  const entry = () => ({ id, focus });
  return {
    now: () => focus,
    timers: {
      runningEntry: () => (running(focus) ? entry() : null),
      entry: (wanted) => (wanted === id ? entry() : null),
      addMinute: (wanted) => {
        if (wanted === id) focus = { ...focus, left: focus.left + 60_000 };
      },
      toggle: (wanted, now) => {
        if (wanted === id) focus = running(focus) ? pause(focus, now) : start(focus, now);
      },
    } satisfies FocusTimers,
  };
}

function controls() {
  return {
    hit: vi.fn<IslandControls["hit"]>(() => Promise.resolve()),
    onPointer: vi.fn<IslandControls["onPointer"]>(() => Promise.resolve(() => undefined)),
    media: vi.fn(() => Promise.resolve()),
    volume: vi.fn(() => Promise.resolve()),
    quietOff: vi.fn(() => Promise.resolve()),
    open: vi.fn(() => Promise.resolve()),
  } satisfies IslandControls;
}

function core(view: TrayView | null = tray(), withControls = true) {
  const island = {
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
  } satisfies IslandCore;
  const buttons = controls();
  return { island: withControls ? { ...island, controls: buttons } : island, buttons };
}

/** The pointer at (`x`, `y`) of the window: (240, 20) is on the surface, (240, 150) under it. */
function pointer(x: number, y: number) {
  fireEvent.pointerMove(screen.getByRole("group"), { clientX: x, clientY: y, pointerType: "mouse" });
}

function level() {
  return screen.getByRole("group").getAttribute("data-level");
}

function live() {
  const layer = document.querySelector<HTMLElement>(".island-content[data-live='true']");
  if (!layer) throw new Error("no content layer shows");
  return within(layer);
}

/** Renders, lets the first readings arrive, and hovers until the hover level is open. */
async function hovered(island: IslandCore, music: NowPlayingView | null = null) {
  render(<Island core={island} fixedNow={NOW} fixedMusic={music} />);
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
  pointer(240, 20);
  act(() => {
    vi.advanceTimersByTime(150);
  });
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

describe("Island hover level", () => {
  it("opens after 150 ms of hover, and not a moment before", async () => {
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await act(async () => {
      await Promise.resolve();
    });
    pointer(240, 20);
    act(() => {
      vi.advanceTimersByTime(149);
    });
    expect(level()).toBe("compact");
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(level()).toBe("hover");
    expect(live().getByRole("button", { name: "Pause" })).toBeTruthy();
  });

  it("a pointer that only passes over never opens it", async () => {
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await act(async () => {
      await Promise.resolve();
    });
    pointer(240, 20);
    act(() => {
      vi.advanceTimersByTime(100);
    });
    pointer(240, 150);
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(level()).toBe("compact");
  });

  it("closes 250 ms after the pointer leaves, unless it comes back", async () => {
    const { island } = core();
    await hovered(island, TRACK);
    expect(level()).toBe("hover");
    // Music's hover level is 380 x 108: (100, 90) is on it.
    pointer(100, 90);
    pointer(240, 150);
    act(() => {
      vi.advanceTimersByTime(200);
    });
    pointer(100, 90);
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(level()).toBe("hover");
    pointer(240, 150);
    act(() => {
      vi.advanceTimersByTime(249);
    });
    expect(level()).toBe("hover");
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(level()).toBe("compact");
  });

  it("the pointer leaving the window counts as leaving", async () => {
    const { island } = core();
    await hovered(island, TRACK);
    fireEvent.pointerLeave(screen.getByRole("group"), { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(250);
    });
    expect(level()).toBe("compact");
  });

  it("a tap opens it at once and it closes a few seconds after the last touch", async () => {
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await act(async () => {
      await Promise.resolve();
    });
    fireEvent.pointerDown(screen.getByRole("group"), { clientX: 240, clientY: 20, pointerType: "touch" });
    expect(level()).toBe("hover");
    act(() => {
      vi.advanceTimersByTime(3999);
    });
    expect(level()).toBe("hover");
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(level()).toBe("compact");
  });

  it("a tap the core took for the page opens it too", async () => {
    const { island, buttons } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await act(async () => {
      await Promise.resolve();
    });
    const told = buttons.onPointer.mock.calls[0]?.[0];
    act(() => {
      told?.(true);
    });
    expect(level()).toBe("hover");
  });

  it("a pointer the core handed over but the page never saw is handed back", async () => {
    const { island, buttons } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await act(async () => {
      await Promise.resolve();
    });
    const told = buttons.onPointer.mock.calls[0]?.[0];
    buttons.hit.mockClear();
    act(() => {
      told?.(false);
      vi.advanceTimersByTime(300);
    });
    expect(buttons.hit).toHaveBeenCalledTimes(1);
    expect(buttons.hit.mock.calls[0]?.[1]).toBe(false);
    expect(level()).toBe("compact");
  });

  it("tells the core which parts take the pointer, and when it is on them", async () => {
    const { island, buttons } = core();
    await hovered(island, TRACK);
    const calls = buttons.hit.mock.calls;
    // First the compact pill (44 wide in jsdom, which lays nothing out), the pointer not on it.
    expect(calls[0]?.[1]).toBe(false);
    // A circle's widest row stops a pixel short each side: parts are never outside the shape.
    expect(Math.max(...(calls[0]?.[0] ?? []).map((part) => part.width))).toBe(42);
    // Then the pointer on it, then the hover level's 380 px.
    expect(calls.some(([, inside]) => inside)).toBe(true);
    const last = calls.at(-1);
    expect(last?.[1]).toBe(true);
    expect(Math.max(...(last?.[0] ?? []).map((part) => part.width))).toBe(HOVER_MUSIC.width);
  });

  it("with nothing live, no part takes the pointer", async () => {
    const { island, buttons } = core();
    const { rerender } = render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await act(async () => {
      await Promise.resolve();
    });
    rerender(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    expect(buttons.hit).toHaveBeenLastCalledWith([], false);
  });

  it("Music: the buttons press the app's own, and one it doesn't take is off", async () => {
    const { island, buttons } = core();
    await hovered(island, { ...TRACK, controls: { toggle: true, next: true, previous: false } });
    fireEvent.click(live().getByRole("button", { name: "Next" }));
    fireEvent.click(live().getByRole("button", { name: "Pause" }));
    expect(buttons.media.mock.calls).toEqual([["next"], ["playPause"]]);
    expect(live().getByRole<HTMLButtonElement>("button", { name: "Previous" }).disabled).toBe(true);
    // The controls never close it.
    expect(level()).toBe("hover");
  });

  it("Music: shows where the track is, and Play while paused", async () => {
    const { island } = core();
    await hovered(island, { ...TRACK, playing: false });
    expect(live().getByText("1:12")).toBeTruthy();
    expect(live().getByText("-2:48")).toBeTruthy();
    expect(live().getByRole("button", { name: "Play" })).toBeTruthy();
    // No seeking where the core can't: the timeline only shows.
    expect(live().getByRole("progressbar", { name: "Position" })).toBeTruthy();
  });

  it("Music: the wheel turns the volume 2% a notch, with the volume row meanwhile", async () => {
    const { island, buttons } = core();
    await hovered(island, TRACK);
    const group = screen.getByRole("group");
    fireEvent.wheel(group, { deltaY: -100 });
    expect(buttons.volume).toHaveBeenLastCalledWith(66);
    expect(live().getByText("66%")).toBeTruthy();
    expect(live().getByRole("progressbar", { name: "Volume" })).toBeTruthy();
    fireEvent.wheel(group, { deltaY: 100 });
    fireEvent.wheel(group, { deltaY: 100 });
    expect(buttons.volume).toHaveBeenLastCalledWith(62);
    act(() => {
      vi.advanceTimersByTime(1500);
    });
    expect(live().getByRole("progressbar", { name: "Position" })).toBeTruthy();
  });

  it("a finger's tap opens it and presses its controls, and the window never takes the pointer", async () => {
    const { island, buttons } = core(tray(true));
    let tapped: ((x: number, y: number) => void) | null = null;
    const onTap = vi.fn((listener: (x: number, y: number) => void) => {
      tapped = listener;
      return Promise.resolve(() => undefined);
    });
    render(<Island core={{ ...island, controls: { ...buttons, onTap } }} fixedNow={NOW} fixedMusic={null} />);
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(screen.getByRole("group").getAttribute("data-level")).toBe("compact");
    // The first tap: the hover level, at once.
    act(() => {
      tapped?.(240, 20);
    });
    expect(screen.getByRole("group").getAttribute("data-level")).toBe("hover");
    // The second, on Turn off (jsdom lays nothing out, so say what is there).
    const turnOff = live().getByRole("button", { name: "Turn off" });
    const at = vi.fn(() => turnOff);
    Object.defineProperty(document, "elementFromPoint", { value: at, configurable: true });
    act(() => {
      tapped?.(300, 30);
    });
    expect(at).toHaveBeenCalledWith(300, 30);
    expect(buttons.quietOff).toHaveBeenCalledTimes(1);
    // The page never said the pointer was on it: nothing was taken.
    expect(buttons.hit.mock.calls.some(([, inside]) => inside)).toBe(false);
    // Four seconds after the last tap it closes.
    act(() => {
      vi.advanceTimersByTime(4000);
    });
    expect(screen.getByRole("group").getAttribute("data-level")).toBe("compact");
    Reflect.deleteProperty(document, "elementFromPoint");
  });

  it("Music without a length shows the volume in place of a timeline", async () => {
    const { island } = core();
    await hovered(island, { ...TRACK, durationMs: 0 });
    expect(hasTimeline({ ...TRACK, durationMs: 0 })).toBe(false);
    expect(live().getByText("64%")).toBeTruthy();
  });

  it("Timer: +1 min adds a minute, and pause keeps it there to start again", async () => {
    const focus = focusTimers(4, start(fresh(NOW), NOW - 6 * 60_000 - 36_000));
    const { island, buttons } = core();
    await hovered({ ...island, controls: { ...buttons, timers: focus.timers } });
    expect(live().getByText("18:24")).toBeTruthy();
    fireEvent.click(live().getByRole("button", { name: "+1 min" }));
    expect(live().getByText("19:24")).toBeTruthy();
    expect(left(focus.now(), NOW)).toBe(19 * 60_000 + 24_000);
    fireEvent.click(live().getByRole("button", { name: "Pause timer" }));
    expect(running(focus.now())).toBe(false);
    // Still there, paused, while the hover level is open.
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("timer");
    fireEvent.click(live().getByRole("button", { name: "Resume timer" }));
    expect(running(focus.now())).toBe(true);
    fireEvent.click(live().getByRole("button", { name: "Pause timer" }));
    // The pointer leaves: a paused timer is not live, and the Island closes.
    pointer(240, 150);
    act(() => {
      vi.advanceTimersByTime(250);
    });
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("none");
  });

  it("Timer without lane 2's timers: the running one shows, with no buttons and nothing written", async () => {
    const stored = JSON.stringify(start(fresh(NOW), NOW - 6 * 60_000 - 36_000));
    window.localStorage.setItem(keyOf(4), stored);
    const { island } = core();
    await hovered(island);
    expect(live().getByText("18:24")).toBeTruthy();
    expect(live().queryByRole("button", { name: "+1 min" })).toBeNull();
    expect(live().queryByRole("button", { name: "Pause timer" })).toBeNull();
    expect(window.localStorage.getItem(keyOf(4))).toBe(stored);
  });

  it("Do Not Disturb: Turn off asks the core", async () => {
    const { island, buttons } = core(tray(true));
    await hovered(island);
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("quiet");
    fireEvent.click(live().getByRole("button", { name: "Turn off" }));
    expect(buttons.quietOff).toHaveBeenCalledTimes(1);
  });

  it("without the controls it still shows, with its buttons off", async () => {
    const { island } = core(tray(true), false);
    await hovered(island);
    expect(level()).toBe("hover");
    expect(live().getByRole<HTMLButtonElement>("button", { name: "Turn off" }).disabled).toBe(true);
  });

  it("the hidden level's controls can't be reached", async () => {
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await act(async () => {
      await Promise.resolve();
    });
    const hover = document.querySelector("[data-level='hover'][data-kind='music']");
    expect(hover?.getAttribute("aria-hidden")).toBe("true");
    expect(hover?.querySelector("button")?.tabIndex).toBe(-1);
  });
});

describe("Island hover words", () => {
  const event: AgendaEvent = {
    title: "Design review",
    startMs: NOW + 30 * 60_000,
    endMs: NOW + 90 * 60_000,
    allDay: false,
    location: null,
    notes: null,
  };

  it("finds a meeting's link in the place, then in the notes", () => {
    expect(meetingLink(event)).toBeNull();
    expect(meetingLink({ ...event, location: "https://meet.example.com/abc" })).toBe(
      "https://meet.example.com/abc",
    );
    expect(
      meetingLink({ ...event, location: "Room 4", notes: "Join: https://teams.example.com/l/1?x=2 (or dial in)" }),
    ).toBe("https://teams.example.com/l/1?x=2");
    // Only https: a plain http link is not opened.
    expect(meetingLink({ ...event, notes: "http://example.com/room" })).toBeNull();
  });

  it("names a place, but not one that is only a link", () => {
    expect(placeOf({ ...event, location: " Room 4 " })).toBe("Room 4");
    expect(placeOf({ ...event, location: "https://meet.example.com/abc" })).toBeNull();
    expect(placeOf(event)).toBeNull();
  });

  it("says when the battery is full and how long that is", () => {
    const charge = { percent: 82, minutesToFull: 48, at: Date.parse("2026-12-22T22:22:00") };
    expect(chargeDetail(charge, tray())).toBe("Full at 23:10, in 48 min");
    expect(chargeDetail({ ...charge, minutesToFull: null }, tray())).toBe("Charging");
  });
});

describe("Island shapes", () => {
  it("the surface's parts are never outside it, and miss at most its outermost pixels", () => {
    for (const shape of [
      { width: 202, height: 44, radius: 22 },
      { width: 309, height: 64, radius: 32 },
      HOVER_MUSIC,
    ]) {
      const cut = parts(shape);
      const on = (x: number, y: number) =>
        cut.some((part) => x >= part.x && x < part.x + part.width && y >= part.y && y < part.y + part.height);
      let covered = 0;
      let missed = 0;
      for (let y = 0; y < STAGE.height; y += 1) {
        for (let x = 0; x < STAGE.width; x += 1) {
          // A pixel is the Island's only if all of it is on the shape.
          const whole = [0.001, 0.999].every((dx) =>
            [0.001, 0.999].every((dy) => contains(shape, x + dx, y + dy)),
          );
          const part = contains(shape, x + 0.5, y + 0.5);
          if (on(x, y)) {
            expect(whole).toBe(true);
            covered += 1;
          } else if (part) missed += 1;
        }
      }
      expect(covered).toBeGreaterThan(0);
      // Only pixels along the curves are left out.
      expect(missed).toBeLessThan(shape.radius * 8);
      expect(cut.every((part) => part.y >= 0 && part.y + part.height <= shape.height)).toBe(true);
      // No row of the shape is left out between two parts.
      const rows = new Set(cut.flatMap((part) => Array.from({ length: part.height }, (_, at) => part.y + at)));
      for (let y = 1; y < shape.height - 1; y += 1) expect(rows.has(y)).toBe(true);
    }
  });

  it("in physical pixels the parts shrink sideways to whole pixels and stay joined down the screen", () => {
    expect(physical([{ x: 149, y: 2, width: 182, height: 2 }], 1)).toEqual([
      { x: 149, y: 2, width: 182, height: 2 },
    ]);
    // 149 to 331 at 125% is 186.25 to 413.75: 187 to 413.
    expect(physical([{ x: 149, y: 2, width: 182, height: 2 }], 1.25)).toEqual([
      { x: 187, y: 3, width: 226, height: 2 },
    ]);
    for (const ratio of [1, 1.25, 1.5, 1.75, 2]) {
      const cut = physical(parts({ width: 309, height: 64, radius: 32 }), ratio);
      const sorted = [...cut].sort((a, b) => a.y - b.y);
      for (let at = 1; at < sorted.length; at += 1) {
        const before = sorted[at - 1];
        const after = sorted[at];
        if (before && after) expect(after.y).toBe(before.y + before.height);
      }
    }
  });

  it("the corners are not on the surface", () => {
    const pill = { width: 200, height: 44, radius: 22 };
    expect(contains(pill, 240, 22)).toBe(true);
    expect(contains(pill, 141, 1)).toBe(false);
    expect(contains(pill, 240, 44)).toBe(false);
    expect(contains(pill, 139, 22)).toBe(false);
  });

  it("each resting height has its own shadow, and between two a share of each", () => {
    expect(shadowShares(44)).toEqual({ 44: 1, 64: 0, 108: 0 });
    expect(shadowShares(64)).toEqual({ 44: 0, 64: 1, 108: 0 });
    expect(shadowShares(108)).toEqual({ 44: 0, 64: 0, 108: 1 });
    expect(shadowShares(54)).toEqual({ 44: 0.5, 64: 0.5, 108: 0 });
    expect(shadowShares(86)).toEqual({ 44: 0, 64: 0.5, 108: 0.5 });
    // A spring that overshoots stays with the nearest.
    expect(shadowShares(40)).toEqual({ 44: 1, 64: 0, 108: 0 });
    expect(shadowShares(110)).toEqual({ 44: 0, 64: 0, 108: 1 });
  });
});
