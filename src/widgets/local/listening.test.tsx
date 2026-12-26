import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AgendaView, CalendarView, NowPlayingView } from "../../ipc/bindings";
import type { LocalCore, Played, PlayedTrack, Quiet, Stretch, WaveStep } from "./core";
import { PlayedWidget } from "./PlayedWidget";
import { agoText, playedToday } from "./played";
import { QuietWidget } from "./QuietWidget";
import { eventNow, morning, quietLeft } from "./quiet";
import { LocalTile } from "./tiles";
import { WaveWidget } from "./WaveWidget";
import { mixText, wavePath } from "./wave";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const at = (hour: number, minute = 0, day = 22) => new Date(2026, 11, day, hour, minute).getTime();
const NOW = at(21, 27);

const track = (more: Partial<NowPlayingView> = {}): NowPlayingView => ({
  title: "Low Tide Study",
  artist: "Mara Ilse",
  app: "Spotify",
  appIcon: null,
  art: null,
  playing: true,
  controls: { previous: true, next: true, toggle: true },
  positionMs: 71_000,
  durationMs: 214_000,
  sampledMs: NOW,
  song: 1,
  changing: false,
  ...more,
});

/** What the core tells, with a way to tell more. */
function teller<T>(first: T | null) {
  const hear = new Set<(value: T | null) => void>();
  return {
    read: () => Promise.resolve(first),
    listen: (listener: (value: T | null) => void) => {
      hear.add(listener);
      return Promise.resolve(() => {
        hear.delete(listener);
      });
    },
    tell: (value: T | null) => {
      act(() => {
        for (const one of hear) one(value);
      });
    },
  };
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  window.localStorage.clear();
});

afterEach(() => {
  vi.useRealTimers();
});

const settle = () => act(() => vi.advanceTimersByTimeAsync(5));
const text = () => document.body.textContent;

describe("Recently played", () => {
  const one = (title: string, when: number, more: Partial<PlayedTrack> = {}): PlayedTrack => ({ title, artist: "Noor Atlas", app: "Spotify", art: null, icon: null, at: when, ...more });

  it("reads again when another track starts", async () => {
    const playing = { ...teller<NowPlayingView>(track()), press: vi.fn() };
    let played: Played = { tracks: [one("Glasshouse", NOW - 20 * MINUTE)], times: [{ from: NOW - 134 * MINUTE, to: NOW }] };
    const core = { playing, readPlayed: () => Promise.resolve(played) };
    render(<PlayedWidget size="L" core={core} />);
    await settle();
    expect(text()).toContain("Glasshouse");
    expect(text()).toContain("20 min ago");
    expect(text()).toContain("2h 14m of listening today");
    expect(text()).toContain("Today");
    played = { ...played, tracks: [one("Low Tide Study", NOW), ...played.tracks] };
    playing.tell(track({ title: "Night Ferry" }));
    await settle();
    expect(screen.getAllByRole("listitem").map((row) => row.textContent)).toEqual(["Low Tide StudyNoor AtlasJust now", "GlasshouseNoor Atlas20 min ago"]);
  });

  it("shows three at M and five at L, and names the app without an artist", () => {
    const tracks = Array.from({ length: 8 }, (_, n) => one(`Track ${String(n)}`, NOW - n * HOUR, { artist: "" }));
    const { rerender } = render(<PlayedWidget size="M" core={{}} played={{ tracks, times: [] }} now={NOW} />);
    expect(screen.getAllByRole("listitem")).toHaveLength(3);
    expect(text()).toContain("Spotify");
    rerender(<PlayedWidget size="L" core={{}} played={{ tracks, times: [] }} now={NOW} />);
    expect(screen.getAllByRole("listitem")).toHaveLength(5);
  });

  it("says how it fills while it is empty", () => {
    render(<PlayedWidget size="S" core={{}} played={{ tracks: [], times: [] }} now={NOW} />);
    expect(text()).toContain("Music shows up here when it ends.");
  });

  it("tells how long ago, and only counts today", () => {
    expect([10_000, 45 * MINUTE, 3 * HOUR, 23 * HOUR, 50 * HOUR].map((past) => agoText(NOW - past, NOW))).toEqual(["Just now", "45 min ago", "3h ago", "Yesterday", "2 days ago"]);
    // Shortly after midnight an hour ago is still an hour ago.
    expect(agoText(at(23, 30), at(0, 40, 23))).toBe("1h ago");
    const times = [
      { from: at(20, 0, 21), to: at(22, 0, 21) },
      { from: at(23, 0, 21), to: at(1) },
      { from: at(9), to: at(9, 30) },
    ];
    expect(playedToday(times, NOW)).toBe(90 * MINUTE);
  });
});

describe("Waveform", () => {
  const hearing = () => {
    const steps = teller<WaveStep>(null);
    const watch = vi.fn(() => Promise.resolve(null));
    const listen = (listener: (step: WaveStep) => void) =>
      steps.listen((step) => {
        if (step) listener(step);
      });
    return { steps, wave: { watch, listen } };
  };
  const shape = () => document.querySelector(".kl-wave path")?.getAttribute("d") ?? "";

  it("draws what it hears, and asks only while something plays", async () => {
    const { steps, wave } = hearing();
    const playing = { ...teller<NowPlayingView>(track()), press: vi.fn() };
    render(<WaveWidget size="L" core={{ playing, wave }} />);
    await settle();
    expect(wave.watch).toHaveBeenCalledTimes(1);
    const flat = shape();
    steps.tell({ level: 80, parts: { bass: 72, mid: 54, treble: 38, beat: 92 } });
    expect(shape()).not.toBe(flat);
    expect(text()).toContain("72%");
    expect(text()).toContain("92 BPM, bass-heavy mix");
    await act(() => vi.advanceTimersByTimeAsync(4000));
    const asked = wave.watch.mock.calls.length;
    expect(asked).toBeGreaterThan(1);
    playing.tell(track({ playing: false }));
    const last = shape();
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    expect(wave.watch).toHaveBeenCalledTimes(asked);
    // What was heard last stays.
    steps.tell({ level: 10, parts: null });
    expect(shape()).toBe(last);
    expect(text()).toContain("Paused");
  });

  it("puts the newest at the right and keeps every bar inside", () => {
    const box = { wide: 40, high: 20, bars: 4, thick: 4 };
    expect(wavePath([], box).match(/M/g)).toHaveLength(4);
    const path = wavePath([100, 50, 0, 100, 25], box);
    expect(path).toBe("M2.0 7.00v6.00M14.0 9.99v0.02M26.0 2.00v16.00M38.0 9.50v1.00");
  });

  it("names the mix", () => {
    expect(mixText({ bass: 72, mid: 54, treble: 38, beat: null })).toBe("Bass-heavy mix");
    expect(mixText({ bass: 60, mid: 60, treble: 55, beat: 120 })).toBe("120 BPM, bright mix");
    expect(mixText({ bass: 60, mid: 60, treble: 30, beat: null })).toBe("Even mix");
    expect(mixText({ bass: 0, mid: 0, treble: 0, beat: null })).toBe("Silent");
  });

  it("listens for the dock's tile too", async () => {
    const { wave } = hearing();
    const playing = { ...teller<NowPlayingView>(track()), press: vi.fn() };
    render(<LocalTile kind="waveform" id={1} calendar={calendar} core={{ playing, wave } as unknown as LocalCore} frame={({ label, children }) => <div aria-label={label}>{children}</div>} />);
    await settle();
    expect(screen.getByLabelText("Waveform, Low Tide Study, Mara Ilse")).toBeTruthy();
    expect(wave.watch).toHaveBeenCalled();
  });
});

describe("Do not disturb", () => {
  const quiet = (on: boolean, more: Partial<Quiet> = {}): Quiet => ({ on, windows: true, pending: false, ...more });
  const event = (title: string, from: number, to: number, allDay = false) => ({ title, startMs: from, endMs: to, allDay, location: null, notes: null });
  const agenda = (...events: ReturnType<typeof event>[]): AgendaView => ({ connected: true, name: null, updatedMs: NOW, failed: false, events });
  const core = (first: Quiet, until: Stretch | null = null) => ({
    quiet: { ...teller<Quiet>(first), set: vi.fn() },
    readQuietUntil: () => Promise.resolve({ until }),
    setQuietUntil: vi.fn(),
    openSettings: vi.fn(),
  });

  it("is the Control Center's own switch", async () => {
    const asked = core(quiet(false));
    render(<QuietWidget size="S" calendar={calendar} core={asked} />);
    await settle();
    fireEvent.click(screen.getByRole("switch", { name: "Do not disturb" }));
    expect(asked.quiet.set).toHaveBeenCalledWith(true);
    asked.quiet.tell(quiet(true));
    await settle();
    expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe("true");
    expect(text()).toContain("No end set");
  });

  it("starts with an end, marks its chip, and stops with a second press", async () => {
    const asked = core(quiet(false));
    render(<QuietWidget size="M" calendar={calendar} core={asked} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "30 min" }));
    const [[to]] = asked.setQuietUntil.mock.calls as [[number]];
    expect(to - Date.now()).toBe(30 * MINUTE);
    asked.readQuietUntil = () => Promise.resolve({ until: { from: to - 30 * MINUTE, to } });
    asked.quiet.tell(quiet(true));
    await act(() => vi.advanceTimersByTimeAsync(2100));
    expect(screen.getByRole("button", { name: "30 min" }).getAttribute("aria-pressed")).toBe("true");
    expect(text()).toContain("On until 21:57");
    fireEvent.click(screen.getByRole("button", { name: "30 min" }));
    expect(asked.setQuietUntil).toHaveBeenCalledTimes(1);
    expect(asked.quiet.set).toHaveBeenCalledWith(false);
  });

  it("offers the end of the event that is on", () => {
    const asked = core(quiet(true));
    const on = agenda(event("All day", at(0), at(0, 0, 23), true), event("Call with Alex", at(21), at(22)), event("Later", at(23), at(23, 30)));
    const { rerender } = render(<QuietWidget size="L" calendar={calendar} core={asked} state={{ quiet: quiet(true), until: null }} agenda={on} now={NOW} />);
    expect(screen.queryByRole("button", { name: "1 h" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Until 22:00" }));
    expect(asked.setQuietUntil).toHaveBeenCalledWith(at(22), undefined);
    rerender(<QuietWidget size="L" calendar={calendar} core={asked} state={{ quiet: quiet(true), until: { from: NOW, to: at(22) } }} agenda={on} now={NOW} />);
    expect(text()).toContain("On until 22:00");
    expect(text()).toContain("Ends with your event, Call with Alex");
    fireEvent.click(screen.getByRole("button", { name: "Until 22:00" }));
    expect(asked.quiet.set).toHaveBeenCalledWith(false);
  });

  it("takes no press while Windows thinks, and says so", () => {
    const asked = core(quiet(false));
    render(<QuietWidget size="M" calendar={calendar} core={asked} state={{ quiet: quiet(true, { pending: true }), until: null }} agenda={null} now={NOW} />);
    expect(text()).toContain("Waiting");
    for (const one of [screen.getByRole("switch"), screen.getByRole("button", { name: "Until morning" })]) {
      expect(one.getAttribute("aria-disabled")).toBe("true");
      expect(one.hasAttribute("disabled")).toBe(false);
      fireEvent.click(one);
    }
    expect(asked.quiet.set).not.toHaveBeenCalled();
  });

  it.each(["S", "M", "L"] as const)("says nothing of off before the first answer, at %s (KD-249)", (size) => {
    render(<QuietWidget size={size} calendar={calendar} core={core(quiet(false))} state={{ quiet: null, until: null }} agenda={null} now={NOW} />);
    expect(text()).toContain("Waiting");
    expect(text()).not.toMatch(/–|\bOff\b|usual/);
    expect(screen.getByRole("switch").hasAttribute("disabled")).toBe(true);
  });

  it("says when only Kaleo Dock can be quiet, and leads to Windows' switch", () => {
    const asked = core(quiet(false));
    render(<QuietWidget size="L" calendar={calendar} core={asked} state={{ quiet: quiet(false, { windows: false }), until: null }} agenda={null} now={NOW} />);
    expect(text()).toContain("Kaleo Dock quiet");
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(asked.openSettings).toHaveBeenCalledWith("doNotDisturb");
  });

  it("switches from the dock", async () => {
    const asked = core(quiet(true), { from: NOW, to: at(22) });
    let press: (() => void) | undefined;
    render(
      <LocalTile
        kind="doNotDisturb"
        id={1}
        calendar={calendar}
        core={asked as unknown as LocalCore}
        frame={({ label, onPress, children }) => {
          press = onPress;
          return <div aria-label={label}>{children}</div>;
        }}
      />,
    );
    await settle();
    expect(screen.getByLabelText("Do not disturb, Until 22:00. Turn off")).toBeTruthy();
    act(() => press?.());
    expect(asked.quiet.set).toHaveBeenCalledWith(false);
  });

  it("knows the morning, the event and what is left", () => {
    expect(morning(NOW).at).toBe(at(7, 0, 23));
    expect(morning(at(3)).at).toBe(at(7));
    expect(morning(at(7)).at).toBe(at(7, 0, 23));
    expect(eventNow(null, NOW)).toBeNull();
    expect(eventNow(agenda(event("Long", at(20), at(23)), event("Short", at(21), at(21, 45))), NOW)?.title).toBe("Short");
    expect(quietLeft({ from: 0, to: NOW + 24 * MINUTE }, NOW)).toBe("24 min left");
    expect(quietLeft({ from: 0, to: NOW + 120 * MINUTE }, NOW)).toBe("2h left");
    expect(quietLeft({ from: 0, to: NOW + 573 * MINUTE }, NOW)).toBe("9h 33m left");
  });
});
