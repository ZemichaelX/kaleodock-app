import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, NowPlayingView } from "../../ipc/bindings";
import type { Device, Level, LocalCore, Sleep, SoundOutput, Sounds } from "./core";
import { MiniPlayerWidget } from "./MiniPlayerWidget";
import { OutputWidget } from "./OutputWidget";
import { SleepWidget } from "./SleepWidget";
import { leftOf, lengthText, sleepStore, trackEnd } from "./sleep";
import { nextOutput, outputWords, volumeIcon, volumeText } from "./sound";
import { load } from "./store";
import { LocalTile } from "./tiles";
import { VolumeWidget } from "./VolumeWidget";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
const NOW = new Date(2026, 11, 22, 21, 27, 0).getTime();
const MINUTE = 60_000;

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
  ...more,
});

const output = (id: string, name: string, more: Partial<SoundOutput> = {}): SoundOutput => ({ id, name, kind: "speakers", by: "builtIn", main: false, ...more });
const sounds: Sounds = {
  outputs: [output("a", "Aura Buds Pro", { kind: "headphones", by: "bluetooth", main: true }), output("b", "Speakers")],
  apps: [
    { id: 1, name: "Spotify", icon: null, percent: 80 },
    { id: 0, name: "System sounds", icon: null, percent: 30 },
  ],
};
const buds: Device = { id: 1, name: "Aura Buds Pro", kind: "headphones", connected: true, battery: 66, minutes: null, last: 0 };

/** What the core tells, with a way to tell more. */
function teller<T>(first: T | null) {
  let hear: ((value: T | null) => void) | undefined;
  return {
    read: () => Promise.resolve(first),
    listen: (listener: (value: T | null) => void) => {
      hear = listener;
      return Promise.resolve(() => undefined);
    },
    tell: (value: T | null) => {
      act(() => {
        hear?.(value);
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

describe("Mini player", () => {
  const player = (seek: LocalCore["seek"] = () => Promise.resolve(true)) => {
    const press = vi.fn();
    const playing = { ...teller<NowPlayingView>(track()), press };
    return { press, playing, core: { playing, seek } };
  };

  it("shows the track, moves the bar on and presses the app's buttons", async () => {
    const { core, press } = player();
    render(<MiniPlayerWidget size="M" core={core} />);
    await settle();
    expect(text()).toContain("Low Tide Study");
    expect(text()).toContain("Playing in Spotify");
    expect(text()).toContain("1:11");
    await act(() => vi.advanceTimersByTimeAsync(2020));
    expect(text()).toContain("1:13");
    fireEvent.click(screen.getByRole("button", { name: "Pause" }));
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    expect(press.mock.calls).toEqual([["playPause"], ["next"]]);
  });

  it("moves the track once the pointer is let go", async () => {
    const seek = vi.fn(() => Promise.resolve(true));
    const { core } = player(seek);
    render(<MiniPlayerWidget size="S" core={core} />);
    await settle();
    const bar = screen.getByRole("slider", { name: "Position" });
    bar.setPointerCapture = vi.fn();
    bar.getBoundingClientRect = () => ({ left: 0, width: 100 }) as DOMRect;
    fireEvent.pointerDown(bar, { button: 0, clientX: 25 });
    fireEvent.pointerMove(bar, { clientX: 50 });
    expect(seek).not.toHaveBeenCalled();
    expect(bar.getAttribute("aria-valuetext")).toBe("1:47 of 3:34");
    fireEvent.pointerUp(bar, { clientX: 50 });
    expect(seek.mock.calls).toEqual([[107_000]]);
    expect(bar.getAttribute("aria-valuetext")).toBe("1:47 of 3:34");
  });

  it("puts the bar back when the app doesn't move", async () => {
    const { core } = player(() => Promise.resolve(false));
    render(<MiniPlayerWidget size="S" core={core} />);
    await settle();
    const bar = screen.getByRole("slider", { name: "Position" });
    fireEvent.keyDown(bar, { key: "Home" });
    expect(bar.getAttribute("aria-valuetext")).toBe("0:00 of 3:34");
    await settle();
    expect(bar.getAttribute("aria-valuetext")).toBe("1:11 of 3:34");
  });

  it("has no bar for a stream, and says when nothing plays", () => {
    const { rerender } = render(<MiniPlayerWidget size="M" core={{}} playing={track({ durationMs: 0 })} now={NOW} />);
    expect(screen.queryByRole("slider")).toBeNull();
    rerender(<MiniPlayerWidget size="M" core={{}} playing={null} now={NOW} />);
    expect(text()).toContain("Nothing playing");
    expect(screen.getByRole("button", { name: "Play" }).hasAttribute("disabled")).toBe(true);
  });

  it("has its buttons in the dock", async () => {
    const { core, press } = player();
    render(<LocalTile kind="miniPlayer" id={1} calendar={calendar} core={core as unknown as LocalCore} frame={({ label, children }) => <div aria-label={label}>{children}</div>} />);
    await settle();
    expect(screen.getByLabelText("Mini player, Low Tide Study, Mara Ilse")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Previous" }));
    expect(press).toHaveBeenCalledWith("previous");
  });
});

describe("Volume", () => {
  const level = (volume: number, muted = false): Level => ({ volume, muted });

  it("follows the PC and changes it", async () => {
    const volume = { ...teller<Level>(level(64)), set: vi.fn(), mute: vi.fn() };
    render(<VolumeWidget size="M" core={{ volume, readSounds: () => Promise.resolve(sounds) }} />);
    await settle();
    expect(text()).toContain("64%");
    expect(text()).toContain("Aura Buds Pro");
    volume.tell(level(20));
    expect(text()).toContain("20%");
    fireEvent.keyDown(screen.getByRole("slider"), { key: "ArrowRight" });
    expect(volume.set).toHaveBeenCalledWith(22);
    expect(text()).toContain("22%");
    fireEvent.click(screen.getByRole("button", { name: "Mute the PC" }));
    expect(volume.mute).toHaveBeenCalledWith(true);
    expect(text()).toContain("Muted");
  });

  it("turns with the wheel over its figure and over its dock tile", async () => {
    const volume = { ...teller<Level>(level(99)), set: vi.fn(), mute: vi.fn() };
    const { unmount } = render(<VolumeWidget size="S" core={{ volume, readSounds: () => Promise.resolve(sounds) }} />);
    await settle();
    fireEvent.wheel(screen.getByRole("button", { name: /Mute the PC/ }), { deltaY: -100 });
    expect(volume.set).toHaveBeenLastCalledWith(100);
    fireEvent.wheel(screen.getByRole("button", { name: /Mute the PC/ }), { deltaY: 100 });
    expect(volume.set).toHaveBeenLastCalledWith(98);
    unmount();
    render(
      <LocalTile
        kind="volume"
        id={1}
        calendar={calendar}
        core={{ volume } as unknown as LocalCore}
        frame={({ label, onPress, onTurn, children }) => (
          <button aria-label={label} onClick={onPress} onWheel={({ deltaY }) => onTurn?.(deltaY < 0)}>
            {children}
          </button>
        )}
      />,
    );
    volume.tell(level(40, true));
    fireEvent.wheel(screen.getByRole("button"), { deltaY: -100 });
    // Turning it up also unmutes, from nothing: never a burst of sound.
    expect(volume.set).toHaveBeenLastCalledWith(2);
  });

  it("asks for the mixer only at L, and sets one app", async () => {
    const readSounds = vi.fn(() => Promise.resolve(sounds));
    const setAppVolume = vi.fn();
    const volume = { ...teller<Level>(level(64)), set: vi.fn(), mute: vi.fn() };
    const { unmount } = render(<VolumeWidget size="S" core={{ volume, readSounds }} />);
    await settle();
    expect(readSounds).toHaveBeenCalledWith(false);
    unmount();
    render(<VolumeWidget size="L" core={{ volume, readSounds, setAppVolume }} />);
    await settle();
    expect(readSounds).toHaveBeenLastCalledWith(true);
    fireEvent.keyDown(screen.getByRole("slider", { name: "Volume, Spotify" }), { key: "Home" });
    expect(setAppVolume).toHaveBeenCalledWith(1, 0);
    expect(screen.getByRole("slider", { name: "Volume, Spotify" }).getAttribute("aria-valuenow")).toBe("0");
    expect(screen.getByRole("slider", { name: "Volume, System sounds" }).getAttribute("aria-valuenow")).toBe("30");
  });

  it("names the level and its icon", () => {
    expect([0, 20, 50, 90].map((one) => volumeIcon(level(one)))).toEqual(["volume-none", "volume-low", "volume-medium", "volume-high"]);
    expect(volumeIcon(level(50, true))).toBe("volume-off");
    expect(volumeText(level(50, true))).toBe("Muted");
    expect(volumeText(null)).toBe("–");
  });
});

describe("Audio output", () => {
  it("switches from the list, and shows it at once", () => {
    const setOutput = vi.fn();
    render(<OutputWidget size="L" core={{ setOutput }} sounds={sounds} devices={{ devices: [buds], pads: [] }} />);
    expect(text()).toContain("Bluetooth, 66%");
    const row = screen.getByRole("radio", { name: /Speakers/ });
    expect(row.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(row);
    expect(setOutput).toHaveBeenCalledWith("b");
    expect(row.getAttribute("aria-checked")).toBe("true");
    // The one in use already.
    fireEvent.click(row);
    expect(setOutput).toHaveBeenCalledTimes(1);
  });

  it("goes round them at S", () => {
    const setOutput = vi.fn();
    render(<OutputWidget size="S" core={{ setOutput }} sounds={sounds} />);
    fireEvent.click(screen.getByRole("button", { name: "2 outputs. Switch to Speakers" }));
    expect(setOutput).toHaveBeenCalledWith("b");
    fireEvent.click(screen.getByRole("button", { name: "2 outputs. Switch to Aura Buds Pro" }));
    expect(setOutput).toHaveBeenLastCalledWith("a");
  });

  it("says so for a while when Windows keeps the old device", async () => {
    let now = sounds;
    const readSounds = () => Promise.resolve({ ...now });
    // Windows refuses: the next readings still have the old device.
    render(<OutputWidget size="M" core={{ readSounds, setOutput: vi.fn() }} />);
    await act(() => vi.advanceTimersByTimeAsync(50));
    fireEvent.click(screen.getByRole("radio", { name: /Speakers/ }));
    await act(() => vi.advanceTimersByTimeAsync(4000));
    expect(screen.getByRole("status").textContent).toBe("2 outputs");
    await act(() => vi.advanceTimersByTimeAsync(2000));
    expect(screen.getByRole("status").textContent).toBe("Couldn’t switch");
    expect(screen.getByRole("radio", { name: /Aura Buds Pro/ }).getAttribute("aria-checked")).toBe("true");
    await act(() => vi.advanceTimersByTimeAsync(9000));
    expect(screen.getByRole("status").textContent).toBe("2 outputs");
    // And takes it: nothing to say.
    fireEvent.click(screen.getByRole("radio", { name: /Speakers/ }));
    now = { ...sounds, outputs: sounds.outputs.map((one) => ({ ...one, main: one.id === "b" })) };
    await act(() => vi.advanceTimersByTimeAsync(4000));
    await act(() => vi.advanceTimersByTimeAsync(3000));
    expect(screen.getByRole("status").textContent).toBe("2 outputs");
  });

  it("has nowhere to go with one device, and says when there is none", () => {
    expect(nextOutput({ outputs: [output("a", "Speakers", { main: true })], apps: [] })).toBeUndefined();
    render(<OutputWidget size="S" core={{}} sounds={{ outputs: [], apps: [] }} />);
    expect(text()).toContain("No speakers or headphones are plugged in.");
  });

  it("only takes the battery of the same Bluetooth device, while it is connected", () => {
    const [main] = sounds.outputs;
    if (!main) throw new Error("no output");
    expect(outputWords(main, [buds])).toEqual({ by: "Bluetooth", battery: 66 });
    expect(outputWords(main, [{ ...buds, connected: false }]).battery).toBeNull();
    expect(outputWords(main, [{ ...buds, name: "Other buds" }]).battery).toBeNull();
    expect(outputWords({ ...main, by: "usb" }, [buds]).battery).toBeNull();
  });
});

describe("Sleep timer", () => {
  const off: Sleep = { on: null, minutes: null, fade: true, keptOn: null };
  const on = (left: number, more: Partial<Sleep> = {}): Sleep => ({ on: { from: NOW - MINUTE, to: NOW + left }, minutes: 30, fade: true, keptOn: null, ...more });
  const core = (first: Sleep = off) => ({ readSleep: () => Promise.resolve(first), startSleep: vi.fn(), stopSleep: vi.fn(), fadeSleep: vi.fn() });

  it("starts with a press, keeps the length and stops", async () => {
    const asked = core();
    render(<SleepWidget size="M" calendar={calendar} core={asked} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "1 h" }));
    expect(asked.startSleep).toHaveBeenCalledWith(60, true);
    expect(text()).toContain("Music pauses at 22:27");
    expect(screen.getByRole("button", { name: "1 h" }).getAttribute("aria-pressed")).toBe("true");
    expect(load(sleepStore, 0)).toEqual({ minutes: 60, fade: true });
    fireEvent.click(screen.getByRole("button", { name: "60 min left. Stop" }));
    expect(asked.stopSleep).toHaveBeenCalledTimes(1);
    expect(text()).toContain("Pause the music later");
  });

  it("counts the last minute in seconds, and is off after it", async () => {
    render(<SleepWidget size="S" calendar={calendar} core={core(on(42_000))} />);
    await settle();
    expect(text()).toContain("42sec");
    await act(() => vi.advanceTimersByTimeAsync(10_020));
    expect(text()).toContain("32sec");
    await act(() => vi.advanceTimersByTimeAsync(33_000));
    expect(screen.getByRole("button", { name: "Start, 30 min" })).toBeTruthy();
  });

  it("offers the end of the track only when it is known", () => {
    const asked = core();
    const { rerender } = render(<SleepWidget size="L" calendar={calendar} core={asked} sleep={off} playing={track({ durationMs: 0 })} now={NOW} />);
    expect(screen.getByRole("button", { name: "End of track" }).hasAttribute("disabled")).toBe(true);
    rerender(<SleepWidget size="L" calendar={calendar} core={asked} sleep={off} playing={track()} now={NOW} />);
    fireEvent.click(screen.getByRole("button", { name: "End of track" }));
    expect(asked.startSleep).toHaveBeenCalledWith(null, true);
    expect(trackEnd(track())).toBe(NOW + 143_000);
    expect(trackEnd(track({ playing: false }))).toBeNull();
    // It isn't a length to start with next time.
    expect(load(sleepStore, 0).minutes).toBe(30);
  });

  it("keeps the fade for the next one, and changes the one that runs", () => {
    const asked = core();
    render(<SleepWidget size="L" calendar={calendar} core={asked} sleep={on(24 * MINUTE)} playing={null} now={NOW} />);
    fireEvent.click(screen.getByRole("switch", { name: "Fade out at the end" }));
    expect(asked.fadeSleep).toHaveBeenCalledWith(false);
    expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe("false");
    expect(load(sleepStore, 0).fade).toBe(false);
  });

  it("says which app didn't pause", () => {
    render(<SleepWidget size="M" calendar={calendar} core={core()} sleep={{ ...off, keptOn: "Spotify" }} now={NOW} />);
    expect(text()).toContain("Spotify didn’t pause last time");
  });

  it("starts from the dock", async () => {
    const asked = core();
    let press: (() => void) | undefined;
    render(
      <LocalTile
        kind="sleepTimer"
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
    act(() => press?.());
    expect(asked.startSleep).toHaveBeenCalledWith(30, true);
    expect(screen.getByLabelText("Sleep timer, 30 min left. Stop")).toBeTruthy();
  });

  it("counts minutes as the clock does", () => {
    const at = new Date(2026, 11, 22, 21, 21, 40).getTime();
    expect(leftOf(at + 30 * MINUTE, at)).toEqual({ count: 30, unit: "min" });
    expect(leftOf(at + 30 * MINUTE, at + 20_000)).toEqual({ count: 29, unit: "min" });
    expect(leftOf(at + 59_500, at)).toEqual({ count: 60, unit: "sec" });
    expect([15, 60, 90, 120].map(lengthText)).toEqual(["15 min", "1 h", "90 min", "2 h"]);
  });

  it("forgets a choice it can't use", () => {
    window.localStorage.setItem("kd.sleep.0", JSON.stringify({ minutes: 0, fade: true }));
    expect(load(sleepStore, 0)).toEqual({ minutes: 30, fade: true });
  });
});
