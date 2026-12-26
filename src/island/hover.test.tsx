import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { NowPlayingView, TrayView } from "../ipc/bindings";
import type { AgendaEvent } from "../widgets/agenda";
import { fresh, keyOf, left, pause, ready, running, start, stop, todayMs, type Focus } from "../widgets/focus";
import { chargeDetail, hasTimeline, isMeetingHost, MEETING_HOSTS, meetingLink, placeOf } from "./hover";
import { Island, shadowShares, type IslandControls, type IslandCore } from "./Island";
import { contains, covered, HOVER_MUSIC, parts, physical, STAGE } from "./shape";
import { at, frames, sensor } from "./testing";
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
  song: 1,
  changing: false,
};

function tray(quiet = false): TrayView {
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
      end: (wanted, now) => {
        if (wanted === id) focus = stop(focus, now);
      },
    } satisfies FocusTimers,
  };
}

/** The core's sensor, as the Island under test hears it. */
let mouse = sensor();

function controls() {
  mouse = sensor();
  return {
    surface: vi.fn<IslandControls["surface"]>(() => Promise.resolve()),
    onInput: mouse.onInput,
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

/** The mouse on the surface, at (`x`, `y`) of the window. */
function pointer(x: number, y: number) {
  mouse.move(x, y);
}

/** Runs the Island's animation frames until it rests. */
let run: (count?: number) => void = () => undefined;

/** The mouse off the surface, once the surface rests. */
function away() {
  run();
  mouse.leave();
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
  run = frames();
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
    away();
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
    away();
    act(() => {
      vi.advanceTimersByTime(200);
    });
    pointer(100, 90);
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(level()).toBe("hover");
    away();
    act(() => {
      vi.advanceTimersByTime(249);
    });
    expect(level()).toBe("hover");
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(level()).toBe("compact");
  });

  it("a pointer that leaves while it opens has left only if the surface rests without it", async () => {
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await act(async () => {
      await Promise.resolve();
    });
    run();
    pointer(240, 20);
    act(() => {
      vi.advanceTimersByTime(150);
    });
    expect(level()).toBe("hover");
    // A few frames in, the pointer moves down, onto a part still to come.
    run(4);
    mouse.leave();
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(level()).toBe("hover");
    // The surface rests and has grown under the pointer: the core says so.
    run();
    pointer(240, 90);
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(level()).toBe("hover");
    // Again, and this time the pointer is really gone.
    away();
    act(() => {
      vi.advanceTimersByTime(250);
    });
    expect(level()).toBe("compact");
    pointer(240, 20);
    act(() => {
      vi.advanceTimersByTime(150);
    });
    run(4);
    mouse.leave();
    run();
    act(() => {
      vi.advanceTimersByTime(99);
    });
    expect(level()).toBe("hover");
    act(() => {
      vi.advanceTimersByTime(1 + 250);
    });
    expect(level()).toBe("compact");
  });

  it("a tap opens it at once and it closes a few seconds after the last touch", async () => {
    const { island } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await act(async () => {
      await Promise.resolve();
    });
    mouse.tap(240, 20);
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

  it("tells the core where the pointer may be taken: what is drawn, as it grows", async () => {
    const widest = (cut: readonly { width: number }[] = []) => Math.max(0, ...cut.map((part) => part.width));
    const { island, buttons } = core();
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    const said = buttons.surface.mock.calls;
    // The compact pill (44 wide in jsdom, which lays nothing out). A
    // circle's widest row stops a pixel short each side: parts are never
    // outside the shape.
    expect(widest(said.at(-1)?.[0])).toBe(42);
    pointer(240, 20);
    act(() => {
      vi.advanceTimersByTime(150);
    });
    expect(level()).toBe("hover");
    // The hover level is where it is going, not where it is: still the pill.
    expect(widest(said.at(-1)?.[0])).toBe(42);
    // A few frames in: wider, and not yet all of it.
    run(4);
    const partWay = widest(said.at(-1)?.[0]);
    expect(partWay).toBeGreaterThan(42);
    expect(partWay).toBeLessThan(HOVER_MUSIC.width);
    // Never more than the hover level, whatever the spring does on the way.
    run(600);
    expect(Math.max(...said.map(([cut]) => widest(cut)))).toBe(HOVER_MUSIC.width);
    expect(widest(said.at(-1)?.[0])).toBe(HOVER_MUSIC.width);
    // Only then is it said to rest there.
    expect(said.filter(([cut, resting]) => resting && widest(cut) > 42 && widest(cut) < HOVER_MUSIC.width)).toEqual([]);
    expect(said.at(-1)?.[1]).toBe(true);
    // The pointer leaves: the pill at once, though it is still drawn large.
    away();
    act(() => {
      vi.advanceTimersByTime(250);
    });
    expect(level()).toBe("compact");
    expect(widest(said.at(-1)?.[0])).toBe(42);
    // On its way back, and said to rest only once it has stopped.
    expect(said.at(-1)?.[1]).toBe(false);
    run();
    expect(said.at(-1)).toEqual([said.at(-1)?.[0], true]);
    expect(widest(said.at(-1)?.[0])).toBe(42);
  });

  it("with nothing live, no part takes the pointer", async () => {
    const { island, buttons } = core();
    const { rerender } = render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await act(async () => {
      await Promise.resolve();
    });
    rerender(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    expect(buttons.surface.mock.calls.at(-1)?.[0]).toEqual([]);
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
    mouse.wheel(120);
    expect(buttons.volume).toHaveBeenLastCalledWith(66);
    expect(live().getByText("66%")).toBeTruthy();
    expect(live().getByRole("progressbar", { name: "Volume" })).toBeTruthy();
    mouse.wheel(-120);
    mouse.wheel(-120);
    // The wheel that turns sideways is not the volume's.
    mouse.say("wheel", { delta: 120, horizontal: true });
    expect(buttons.volume).toHaveBeenLastCalledWith(62);
    act(() => {
      vi.advanceTimersByTime(1500);
    });
    expect(live().getByRole("progressbar", { name: "Position" })).toBeTruthy();
  });

  it("a finger's tap opens it, and the next presses its controls", async () => {
    const { island, buttons } = core(tray(true));
    render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(level()).toBe("compact");
    // The first tap: the hover level, at once, and nothing pressed.
    mouse.tap(240, 20);
    expect(level()).toBe("hover");
    // The second, on Turn off (jsdom lays nothing out, so say what is there).
    const turnOff = live().getByRole("button", { name: "Turn off" });
    const found = at(() => turnOff);
    mouse.tap(300, 30);
    expect(found.spy).toHaveBeenCalledWith(300, 30);
    expect(buttons.quietOff).toHaveBeenCalledTimes(1);
    // A finger does not hover: no button is marked as under the pointer.
    expect(turnOff.hasAttribute("data-hover")).toBe(false);
    // Four seconds after the last tap it closes.
    act(() => {
      vi.advanceTimersByTime(4000);
    });
    expect(level()).toBe("compact");
    found.restore();
  });

  it("a click presses the button it began on, and no other", async () => {
    const { island, buttons } = core();
    await hovered(island, TRACK);
    const next = live().getByRole("button", { name: "Next" });
    const pause = live().getByRole("button", { name: "Pause" });
    const found = at((x) => (x < 200 ? pause : next));
    // Down and up on Next.
    mouse.click(260, 40);
    expect(buttons.media.mock.calls).toEqual([["next"]]);
    // Down on Pause, up on Next: neither.
    mouse.say("press", { x: 150, y: 40 });
    expect(pause.hasAttribute("data-press")).toBe(true);
    mouse.say("release", { x: 260, y: 40 });
    expect(pause.hasAttribute("data-press")).toBe(false);
    expect(buttons.media.mock.calls).toEqual([["next"]]);
    // The right and the middle button press nothing.
    mouse.click(260, 40, { button: "right" });
    mouse.click(260, 40, { button: "middle" });
    expect(buttons.media.mock.calls).toEqual([["next"]]);
    // A button that is off is not pressed.
    const previous = live().getByRole<HTMLButtonElement>("button", { name: "Previous" });
    found.restore();
    const off = at(() => previous);
    previous.disabled = true;
    mouse.click(100, 40);
    expect(buttons.media.mock.calls).toEqual([["next"]]);
    off.restore();
    expect(level()).toBe("hover");
  });

  it("the button under the pointer is marked, until the pointer moves off it or leaves", async () => {
    const { island } = core();
    await hovered(island, TRACK);
    const next = live().getByRole("button", { name: "Next" });
    const pause = live().getByRole("button", { name: "Pause" });
    const found = at((x) => (x < 200 ? pause : x < 300 ? next : null));
    pointer(260, 40);
    expect(next.hasAttribute("data-hover")).toBe(true);
    pointer(150, 40);
    expect(next.hasAttribute("data-hover")).toBe(false);
    expect(pause.hasAttribute("data-hover")).toBe(true);
    pointer(350, 40);
    expect(pause.hasAttribute("data-hover")).toBe(false);
    pointer(150, 40);
    away();
    expect(pause.hasAttribute("data-hover")).toBe(false);
    found.restore();
  });

  it("Music: a click on the timeline moves the track there", async () => {
    const { island, buttons } = core();
    const seek = vi.fn(() => Promise.resolve());
    await hovered({ ...island, controls: { ...buttons, seek } }, TRACK);
    const track = live().getByRole("slider", { name: "Position" });
    track.getBoundingClientRect = () => new DOMRect(100, 80, 200, 4);
    const found = at(() => track);
    mouse.click(150, 82);
    expect(seek).toHaveBeenCalledWith(Math.round(0.25 * (TRACK.durationMs ?? 0)));
    found.restore();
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
    away();
    act(() => {
      vi.advanceTimersByTime(250);
    });
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("none");
  });

  it("Timer: End stops it for good, with no toast, and the Island closes (KD-450)", async () => {
    const focus = focusTimers(4, start(fresh(NOW), NOW - 6 * 60_000));
    const { island, buttons } = core();
    const sessionEnded = vi.fn();
    await hovered({ ...island, sessionEnded, controls: { ...buttons, timers: focus.timers } });
    fireEvent.click(live().getByRole("button", { name: "End timer" }));
    // Nothing is left to resume, the pointer still on it.
    expect(ready(focus.now())).toBe(true);
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("none");
    act(() => {
      vi.advanceTimersByTime(30 * 60_000);
    });
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("none");
    expect(sessionEnded).not.toHaveBeenCalled();
    // The six minutes still count for today.
    expect(todayMs(focus.now(), NOW)).toBe(6 * 60_000);
  });

  it("Timer: a paused one ends too", async () => {
    const focus = focusTimers(4, start(fresh(NOW), NOW - 6 * 60_000));
    const { island, buttons } = core();
    await hovered({ ...island, controls: { ...buttons, timers: focus.timers } });
    fireEvent.click(live().getByRole("button", { name: "Pause timer" }));
    fireEvent.click(live().getByRole("button", { name: "End timer" }));
    expect(ready(focus.now())).toBe(true);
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

  it("Do Not Disturb says when it ends, where it has an end (KD-262)", async () => {
    vi.setSystemTime(NOW);
    const island: IslandCore = {
      ...core(tray(true)).island,
      quietUntil: {
        read: vi.fn(() => Promise.resolve(NOW + 49 * 60_000)),
        listen: vi.fn(() => Promise.resolve(() => undefined)),
      },
    };
    await hovered(island);
    // The end is asked for once the tray has said that it is on.
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(level()).toBe("hover");
    expect(live().getByText("Until 09:49")).toBeTruthy();
    expect(live().queryByText("Until you turn it off")).toBeNull();
  });

  it("Do Not Disturb the user switched names no time", async () => {
    const { island } = core(tray(true));
    await hovered(island);
    expect(live().getByText("Until you turn it off")).toBeTruthy();
  });

  it("without the controls it only shows: nothing tells it of a pointer", async () => {
    const { island } = core(tray(true), false);
    await hovered(island);
    expect(level()).toBe("compact");
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("quiet");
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
    link: null,
    guests: [],
  };

  it("joins the first link to a known meeting service: the event's own link, then the place, then the notes", () => {
    expect(meetingLink(event)).toBeNull();
    // The calendar's own link for the call comes first.
    expect(
      meetingLink({
        ...event,
        link: "https://meet.google.com/abc-defg-hij",
        location: "https://zoom.us/j/123456789",
      }),
    ).toBe("https://meet.google.com/abc-defg-hij");
    expect(meetingLink({ ...event, location: "https://acme.zoom.us/j/123456789?pwd=x" })).toBe(
      "https://acme.zoom.us/j/123456789?pwd=x",
    );
    expect(
      meetingLink({
        ...event,
        location: "Room 4",
        notes: "Join: https://teams.microsoft.com/l/meetup-join/19%3a1?x=2 (or dial in)",
      }),
    ).toBe("https://teams.microsoft.com/l/meetup-join/19%3a1?x=2");
    // Only https: a plain http link is not opened, nor a phone number.
    expect(meetingLink({ ...event, notes: "http://zoom.us/j/1" })).toBeNull();
    expect(meetingLink({ ...event, link: "tel:+15550100" })).toBeNull();
  });

  it("an event's web page is not a meeting: Join goes to the meeting in the notes, or is not there", () => {
    const booked = { ...event, link: "https://www.meetup.com/design-club/events/301234567/" };
    // A Meetup page as the event's link, a Zoom link in the notes: Zoom.
    expect(
      meetingLink({ ...booked, notes: "Agenda: https://docs.google.com/document/d/1 Join https://zoom.us/j/987654321" }),
    ).toBe("https://zoom.us/j/987654321");
    // The same event without the Zoom link: no Join.
    expect(meetingLink(booked)).toBeNull();
    expect(meetingLink({ ...booked, location: "https://calendly.com/acme/intro" })).toBeNull();
    // A document in the notes is not a meeting either.
    expect(meetingLink({ ...event, notes: "Notes: https://docs.google.com/document/d/1abc/edit" })).toBeNull();
  });

  it("a host that only looks like a meeting service is refused", () => {
    for (const link of [
      "https://zoom.us.evil.com/j/1",
      "https://evilzoom.us/j/1",
      "https://zoom.us@evil.com/j/1",
      "https://evil.com/zoom.us/j/1",
      "https://meet.google.com.evil.com/abc",
      "https://notwebex.com/meet/1",
      "https://teams.microsoft.com.evil.example/l/1",
    ]) {
      expect(meetingLink({ ...event, notes: link })).toBeNull();
    }
    // A host is matched whole or as a subdomain, in any letter case.
    expect(isMeetingHost("zoom.us")).toBe(true);
    expect(isMeetingHost("us02web.zoom.us")).toBe(true);
    expect(isMeetingHost("ACME.WEBEX.COM")).toBe(true);
    expect(isMeetingHost("meet.jit.si")).toBe(true);
    expect(isMeetingHost("jit.si")).toBe(false);
    expect(isMeetingHost("google.com")).toBe(false);
    expect(isMeetingHost("oom.us")).toBe(false);
    // One list, each entry a plain host.
    expect(new Set(MEETING_HOSTS).size).toBe(MEETING_HOSTS.length);
    for (const host of MEETING_HOSTS) expect(host).toMatch(/^[a-z0-9-]+(\.[a-z0-9-]+)+$/);
  });

  it("names a place, but not one that is only a link", () => {
    expect(placeOf({ ...event, location: " Room 4 " })).toBe("Room 4");
    expect(placeOf({ ...event, location: "https://meet.google.com/abc-defg-hij" })).toBeNull();
    expect(placeOf(event)).toBeNull();
  });

  it("says when the battery is full and how long that is", () => {
    const charge = { percent: 82, minutesToFull: 48, at: Date.parse("2026-12-22T22:22:00") };
    expect(chargeDetail(charge, tray())).toBe("Full at 23:10, in 48 min");
    // KD-255: from an hour it is written as the Battery widget writes it.
    expect(chargeDetail({ ...charge, minutesToFull: 74 }, tray())).toMatch(/, in 1h 14m$/);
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

  it("the pointer is taken only on what is drawn now and stays", () => {
    const pill = parts({ width: 200, height: 44, radius: 22 });
    const hover = parts(HOVER_MUSIC);
    const area = (cut: readonly { width: number; height: number }[]) =>
      cut.reduce((sum, part) => sum + part.width * part.height, 0);
    // Growing, not yet begun: the pill. Shrinking: the pill at once.
    expect(area(covered(pill, hover))).toBe(area(pill));
    expect(area(covered(hover, pill))).toBe(area(pill));
    // At rest: all of it. Nothing live: nothing.
    expect(area(covered(hover, hover))).toBe(area(hover));
    expect(covered(hover, [])).toEqual([]);
    expect(covered([], hover)).toEqual([]);
    // Every rectangle is inside both shapes, moved sideways or not.
    const moved = pill.map((part) => ({ ...part, x: part.x - 60.5 }));
    const inside = (cut: readonly { x: number; y: number; width: number; height: number }[], x: number, y: number) =>
      cut.some((part) => x >= part.x && x < part.x + part.width && y >= part.y && y < part.y + part.height);
    for (const part of covered(moved, hover)) {
      for (const [x, y] of [
        [part.x, part.y],
        [part.x + part.width - 0.001, part.y + part.height - 0.001],
      ] as const) {
        expect(inside(moved, x, y)).toBe(true);
        expect(inside(hover, x, y)).toBe(true);
      }
    }
  });
});
