import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DockAppInfo, IslandGlass, IslandName, NowPlayingView, TrayView } from "../ipc/bindings";
import { fresh, keyOf, start } from "../widgets/focus";
import {
  chooseKind,
  Island,
  islandLabel,
  timerCaption,
  type IslandCore,
} from "./Island";
import { chargeCaption } from "./sources";
import { startQuick } from "./timer";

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
  song: 1,
  changing: false,
};

function core(): IslandCore & { live: ReturnType<typeof vi.fn> } {
  return {
    nowPlaying: {
      read: vi.fn(() => Promise.resolve(null)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
    },
    live: vi.fn(() => Promise.resolve()),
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
}

/** The content layer that shows now: every state is drawn at both levels, warm. */
function shown() {
  const layer = document.querySelector<HTMLElement>(".island-content[data-live='true']");
  if (!layer) throw new Error("no content layer shows");
  return within(layer);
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

const ICON_NAME: IslandName = { left: 200, top: 20, right: 260, bottom: 40, colour: [40, 44, 60], strength: 100, seen: null };

describe("Island", () => {
  it("what can't be drawn says so, and the Island stays", () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => undefined);
    // Not a text: React refuses to draw it.
    const odd = { ...TRACK, title: { not: "a text" } as unknown as string };
    render(<Island core={core()} fixedNow={NOW} fixedMusic={odd} />);
    const content = document.querySelector('.island-content[data-level="compact"][data-kind="music"]');
    expect(content?.textContent).toBe("Couldn’t be shown");
    expect(document.querySelector('.island-content[data-level="compact"][data-kind="quiet"]')?.textContent).toMatch(/^Do not disturb/);
    error.mockRestore();
  });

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
    expect(shown().getByText("Low Tide Study")).toBeTruthy();
    expect(shown().getByText("Mara Ilse")).toBeTruthy();
    expect(
      document.querySelectorAll(".island-content[data-live='true'] .island-bars > i"),
    ).toHaveLength(7);
    expect(screen.getByRole("status").textContent).toBe(
      "Music, Low Tide Study by Mara Ilse, playing",
    );
  });

  it("paused music shows Play instead of bars, and no pause sign", () => {
    const media = vi.fn(() => Promise.resolve());
    const island: IslandCore = {
      ...core(),
      controls: {
        surface: vi.fn(() => Promise.resolve()),
        onInput: vi.fn(() => Promise.resolve(() => undefined)),
        media,
        volume: vi.fn(() => Promise.resolve()),
        quietOff: vi.fn(() => Promise.resolve()),
        open: vi.fn(() => Promise.resolve()),
      },
    };
    const paused = { ...TRACK, playing: false };
    const { rerender } = render(<Island core={island} fixedNow={NOW} fixedMusic={paused} />);
    const closed = () => document.querySelector<HTMLElement>(".island-content[data-level='compact'][data-kind='music']");
    expect(document.querySelector(".island-bars")).toBeNull();
    expect(document.querySelector("[data-icon='pause']")).toBeNull();
    expect(screen.getByRole("group", { name: /paused$/ })).toBeTruthy();
    const play = closed()?.querySelector("button");
    expect(play?.getAttribute("aria-label")).toBe("Play");
    if (play) fireEvent.click(play);
    expect(media).toHaveBeenCalledWith("playPause");
    // A player that can't be started from here: no sign that says it can.
    rerender(<Island core={island} fixedNow={NOW} fixedMusic={{ ...paused, controls: { ...TRACK.controls, toggle: false } }} />);
    expect(closed()?.querySelector("button")).toBeNull();
  });

  it("a running Focus timer comes first, with its time and round", () => {
    window.localStorage.setItem(
      keyOf(4),
      JSON.stringify(start(fresh(NOW), NOW - 6 * 60_000 - 36_000)),
    );
    render(<Island core={core()} fixedNow={NOW} fixedMusic={null} />);
    const group = screen.getByRole("group");
    expect(group.getAttribute("data-kind")).toBe("timer");
    expect(group.getAttribute("data-level")).toBe("compact");
    expect(shown().getByText("18:24")).toBeTruthy();
    expect(shown().getByText("of 25 min, round 1")).toBeTruthy();
    expect(group.getAttribute("aria-label")).toBe(
      "Timer, 18:24 left, of 25 min, round 1",
    );
    // Music's layer, were there any, stays hidden from Narrator.
    expect(
      document
        .querySelector("[data-level='compact'][data-kind='quiet'].island-content")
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
      ".island-half-left .island-body",
    );
    // jsdom lays nothing out: the content measures 0, so the pill opens to its 44 px minimum.
    // 218 in from the left; up by the 22 the split sits down at, so its top stays on the window's.
    expect(pill?.style.transform).toBe("translate(218px, -22px)");
    expect(document.querySelector<HTMLElement>(".island-split")?.style.transform).toBe(
      "translateY(22px)",
    );
    flushFrames();
    expect(frames).toHaveLength(0);
    expect(
      document.querySelector<HTMLElement>(".island-surface")?.style.opacity,
    ).toBe("1");
    expect(
      document.querySelector<HTMLElement>(
        "[data-level='compact'][data-kind='music'].island-content",
      )?.style.opacity,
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

function tray(plugged: boolean, quiet = false): TrayView {
  return {
    battery: { percent: 82, charging: plugged, plugged },
    wifi: null,
    sound: null,
    clock: { locale: "en-GB", hour12: false, seconds: false },
    week: { firstDay: 0, firstWeek: 2 },
    quiet: { on: quiet, windows: true, pending: false },
    order: [],
  };
}

function app(key: string, name: string, windows: number): DockAppInfo {
  return {
    key,
    name,
    pinned: false,
    active: false,
    attention: false,
    starting: false,
    cameBack: false,
    windows: Array.from({ length: windows }, (_, at) => ({
      id: `${key}${String(at)}`,
      title: name,
      minimized: false,
    })),
  };
}

/** A core whose tray and apps the test sends by hand. */
function feeding() {
  const island = core();
  const send: {
    tray: ((value: TrayView | null) => void) | null;
    apps: ((value: DockAppInfo[]) => void) | null;
  } = {
    tray: null,
    apps: null,
  };
  island.tray.listen = vi.fn((listener: (value: TrayView | null) => void) => {
    send.tray = listener;
    return Promise.resolve(() => undefined);
  });
  island.apps.listen = vi.fn((listener: (value: DockAppInfo[]) => void) => {
    send.apps = listener;
    return Promise.resolve(() => undefined);
  });
  return { island, send };
}

describe("Island transients and Do Not Disturb", () => {
  it("plugging in shows Charging for 6 s, then gives way", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
    vi.setSystemTime(NOW);
    const { island, send } = feeding();
    island.minutesToFull = vi.fn(() => Promise.resolve(48));
    render(<Island core={island} fixedNow={NOW} fixedMusic={TRACK} />);
    await act(async () => {
      send.tray?.(tray(false));
      await Promise.resolve();
    });
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("music");
    await act(async () => {
      send.tray?.(tray(true));
      await Promise.resolve();
    });
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe(
      "charging",
    );
    expect(shown().getByText("82%")).toBeTruthy();
    expect(shown().getByText("Full at 09:48")).toBeTruthy();
    expect(screen.getByRole("group").getAttribute("aria-label")).toBe(
      "Charging, 82%, full at 09:48",
    );
    act(() => {
      vi.advanceTimersByTime(6000);
    });
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("music");
    vi.useRealTimers();
  });

  it("already plugged in at start shows nothing", async () => {
    const { island, send } = feeding();
    render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    await act(async () => {
      send.tray?.(tray(true));
      await Promise.resolve();
    });
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("none");
  });

  it("an app's first window shows it launched, with its icon", async () => {
    const { island, send } = feeding();
    island.apps.icon = vi.fn(() =>
      Promise.resolve("data:image/png;base64,AA=="),
    );
    render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    await act(async () => {
      send.apps?.([app("notepad", "Notepad", 1)]);
      await Promise.resolve();
    });
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("none");
    await act(async () => {
      send.apps?.([app("notepad", "Notepad", 2), app("discord", "Discord", 1)]);
      await Promise.resolve();
    });
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe(
      "launched",
    );
    expect(shown().getByText("Discord")).toBeTruthy();
    expect(shown().getByText("Launched")).toBeTruthy();
    expect(
      document.querySelector(".island-app-icon")?.getAttribute("src"),
    ).toBe("data:image/png;base64,AA==");
    expect(island.apps.icon).toHaveBeenCalledWith("discord");
  });

  it("a window that only comes back is no launch (KD-695)", async () => {
    const { island, send } = feeding();
    render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    for (const apps of [
      [app("snip", "Snipping Tool", 1)],
      [app("snip", "Snipping Tool", 0)],
      [{ ...app("snip", "Snipping Tool", 1), cameBack: true }],
    ]) {
      await act(async () => {
        send.apps?.(apps);
        await Promise.resolve();
      });
      expect(screen.getByRole("group").getAttribute("data-kind")).toBe("none");
    }
  });

  it("the launch message takes the icon when it comes after the app list (KD-387)", async () => {
    const { island, send } = feeding();
    // The app's first opening since the dock started: no icon is made yet.
    island.apps.icon = vi.fn(() => Promise.resolve(null));
    let icons: ((made: readonly { key: string; url: string }[]) => void) | null = null;
    const stopped = vi.fn();
    const sources = island.apps as typeof island.apps & {
      onIcons?: (
        listener: (made: readonly { key: string; url: string }[]) => void,
      ) => Promise<() => void>;
    };
    sources.onIcons = vi.fn(
      (listener: (made: readonly { key: string; url: string }[]) => void) => {
        icons = listener;
        return Promise.resolve(stopped);
      },
    );
    const { unmount } = render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    await act(async () => {
      send.apps?.([app("notepad", "Notepad", 1)]);
      await Promise.resolve();
    });
    await act(async () => {
      send.apps?.([app("notepad", "Notepad", 1), app("discord", "Discord", 1)]);
      await Promise.resolve();
    });
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("launched");
    expect(shown().getByText("Discord")).toBeTruthy();
    // Asked, and none there: the plain glyph, no picture.
    expect(island.apps.icon).toHaveBeenCalledWith("discord");
    expect(document.querySelector(".island-app-icon")).toBeNull();
    // Another app's icon changes nothing.
    await act(async () => {
      icons?.([{ key: "notepad", url: "data:image/png;base64,Tk8=" }]);
      await Promise.resolve();
    });
    expect(document.querySelector(".island-app-icon")).toBeNull();
    // Its own icon is made: the message shows it at once.
    await act(async () => {
      icons?.([{ key: "discord", url: "data:image/png;base64,REk=" }]);
      await Promise.resolve();
    });
    expect(
      document.querySelector(".island-app-icon")?.getAttribute("src"),
    ).toBe("data:image/png;base64,REk=");
    // A later batch does not swap the picture it has.
    await act(async () => {
      icons?.([{ key: "discord", url: "data:image/png;base64,WFg=" }]);
      await Promise.resolve();
    });
    expect(
      document.querySelector(".island-app-icon")?.getAttribute("src"),
    ).toBe("data:image/png;base64,REk=");
    unmount();
    expect(stopped).toHaveBeenCalled();
  });

  it("a late answer to the first ask never takes the icon away or swaps it (KD-387)", async () => {
    for (const late of [null, "data:image/png;base64,TEFURQ=="]) {
      const { island, send } = feeding();
      // The first ask stays open until the test answers it.
      let answer: ((icon: string | null) => void) | null = null;
      island.apps.icon = vi.fn(
        () =>
          new Promise<string | null>((resolve) => {
            answer = resolve;
          }),
      );
      let icons: ((made: readonly { key: string; url: string }[]) => void) | null = null;
      const sources = island.apps as typeof island.apps & {
        onIcons?: (
          listener: (made: readonly { key: string; url: string }[]) => void,
        ) => Promise<() => void>;
      };
      sources.onIcons = vi.fn(
        (listener: (made: readonly { key: string; url: string }[]) => void) => {
          icons = listener;
          return Promise.resolve(() => undefined);
        },
      );
      const { unmount } = render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
      await act(async () => {
        send.apps?.([app("notepad", "Notepad", 1)]);
        await Promise.resolve();
      });
      await act(async () => {
        send.apps?.([app("notepad", "Notepad", 1), app("discord", "Discord", 1)]);
        await Promise.resolve();
      });
      // The icons' own word comes first: the picture shows.
      await act(async () => {
        icons?.([{ key: "discord", url: "data:image/png;base64,REk=" }]);
        await Promise.resolve();
      });
      expect(
        document.querySelector(".island-app-icon")?.getAttribute("src"),
      ).toBe("data:image/png;base64,REk=");
      // Then the first ask answers, with none or with an older copy.
      await act(async () => {
        answer?.(late);
        await Promise.resolve();
        await Promise.resolve();
      });
      expect(
        document.querySelector(".island-app-icon")?.getAttribute("src"),
        `after a late answer of ${late === null ? "none" : "another picture"}`,
      ).toBe("data:image/png;base64,REk=");
      unmount();
    }
  });

  it("Do Not Disturb stays while on, below everything else", async () => {
    const { island, send } = feeding();
    render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    await act(async () => {
      send.tray?.(tray(false, true));
      await Promise.resolve();
    });
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("quiet");
    expect(shown().getByText("Do not disturb")).toBeTruthy();
    expect(shown().getByText("Until you turn it off")).toBeTruthy();
  });

  it("says when Do Not Disturb ends while it has an end, and follows a new one (KD-262)", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
    vi.setSystemTime(NOW);
    const { island, send } = feeding();
    let hear: ((until: number | null) => void) | null = null;
    island.quietUntil = {
      // The widget's "30 min", a meeting's end or the end of quiet hours.
      read: vi.fn(() => Promise.resolve(NOW + 30 * 60_000)),
      listen: vi.fn((listener: (until: number | null) => void) => {
        hear = listener;
        return Promise.resolve(() => undefined);
      }),
    };
    render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    await act(async () => {
      send.tray?.(tray(false, true));
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("quiet");
    expect(shown().getByText("Until 09:30")).toBeTruthy();
    expect(shown().queryByText("Until you turn it off")).toBeNull();
    expect(screen.getByRole("group").getAttribute("aria-label")).toBe("Do not disturb, on until 09:30");
    // Another length is pressed: the new end, without a new read.
    act(() => {
      hear?.(NOW + 60 * 60_000);
    });
    expect(shown().getByText("Until 10:00")).toBeTruthy();
    // The end is taken away (it is the user's own now): no time to name.
    act(() => {
      hear?.(null);
    });
    expect(shown().getByText("Until you turn it off")).toBeTruthy();
    expect(screen.getByRole("group").getAttribute("aria-label")).toBe(
      "Do not disturb, on until you turn it off",
    );
  });

  it("never names an end that has passed", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
    vi.setSystemTime(NOW);
    const { island, send } = feeding();
    island.quietUntil = {
      read: vi.fn(() => Promise.resolve(NOW + 30 * 60_000)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
    };
    render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    await act(async () => {
      send.tray?.(tray(false, true));
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(shown().getByText("Until 09:30")).toBeTruthy();
    // Windows is slow to switch it off: the time is not left standing.
    act(() => {
      vi.advanceTimersByTime(30 * 60_000);
    });
    expect(shown().getByText("Until you turn it off")).toBeTruthy();
  });

  it("asks for the end only while Do Not Disturb is on", async () => {
    const { island, send } = feeding();
    const read = vi.fn(() => Promise.resolve(null));
    island.quietUntil = { read, listen: vi.fn(() => Promise.resolve(() => undefined)) };
    render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    await act(async () => {
      send.tray?.(tray(false, false));
      await Promise.resolve();
    });
    expect(read).not.toHaveBeenCalled();
    await act(async () => {
      send.tray?.(tray(false, true));
      await Promise.resolve();
    });
    expect(read).toHaveBeenCalledTimes(1);
  });

  it("chooses by the spec's priority", () => {
    const charge = { percent: 50, minutesToFull: null, at: 2 };
    const launch = { key: "a", name: "A", icon: null, at: 1 };
    const none = {
      charge: null,
      launch: null,
      timer: false,
      music: false,
      quiet: false,
    };
    expect(chooseKind(none)).toBeNull();
    expect(chooseKind({ ...none, quiet: true, music: true })).toBe("music");
    expect(chooseKind({ ...none, music: true, timer: true })).toBe("timer");
    expect(chooseKind({ ...none, timer: true, launch })).toBe("launched");
    expect(chooseKind({ ...none, charge, launch })).toBe("charging");
    expect(chooseKind({ ...none, charge, launch: { ...launch, at: 3 } })).toBe(
      "launched",
    );
    expect(chargeCaption(charge, null)).toBe("Charging");
    // Next event: within 5 minutes above a running timer, else below music.
    expect(chooseKind({ ...none, timer: true, event: { close: true } })).toBe("event");
    expect(chooseKind({ ...none, music: true, event: { close: false } })).toBe("music");
    expect(chooseKind({ ...none, quiet: true, event: { close: false } })).toBe("event");
    expect(chooseKind({ ...none, launch, event: { close: true } })).toBe("launched");
  });

  it("shows the next event from 30 minutes before it", async () => {
    const island = core();
    const start = NOW + 12 * 60_000;
    island.agenda.read = vi.fn(() =>
      Promise.resolve({
        connected: true,
        name: "Work",
        updatedMs: NOW,
        failed: false,
        events: [
          { title: "Design review", startMs: start, endMs: start + 3_600_000, allDay: false, location: null, notes: null },
        ],
      }),
    );
    render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.getByRole("group").getAttribute("data-kind")).toBe("event");
    expect(shown().getByText("Design review")).toBeTruthy();
    const time = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit", hour12: false }).format(new Date(start));
    expect(shown().getByText(`In 12 min, ${time}`)).toBeTruthy();
    expect(screen.getByRole("group").getAttribute("aria-label")).toBe(`Next event, Design review, in 12 min, ${time}`);
  });

  describe("with \"Next event on the Island\" in Settings (KD-021)", () => {
    const soon = () => {
      const start = NOW + 12 * 60_000;
      return {
        connected: true,
        name: "Work",
        updatedMs: NOW,
        failed: false,
        events: [
          { title: "Design review", startMs: start, endMs: start + 3_600_000, allDay: false, location: null, notes: null },
        ],
      };
    };
    const tick = () =>
      act(async () => {
        await Promise.resolve();
      });

    it("switched off, no event shows, though the calendar has one", async () => {
      const island = core();
      island.agenda.read = vi.fn(() => Promise.resolve(soon()));
      island.agenda.shown = {
        read: () => Promise.resolve(false),
        listen: () => Promise.resolve(() => undefined),
      };
      render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
      await tick();
      await tick();
      expect(screen.queryByText("Design review")).toBeNull();
      expect(screen.getByRole("group").getAttribute("data-kind")).not.toBe("event");
    });

    it("shows nothing until the switch has answered, then the event if it is on", async () => {
      const island = core();
      island.agenda.read = vi.fn(() => Promise.resolve(soon()));
      let answer: ((on: boolean) => void) | undefined;
      island.agenda.shown = {
        read: () => new Promise<boolean>((done) => (answer = done)),
        listen: () => Promise.resolve(() => undefined),
      };
      render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
      await tick();
      expect(screen.queryByText("Design review")).toBeNull();
      await act(async () => {
        answer?.(true);
        await Promise.resolve();
      });
      expect(shown().getByText("Design review")).toBeTruthy();
    });

    it("follows the switch while the Island runs", async () => {
      const island = core();
      island.agenda.read = vi.fn(() => Promise.resolve(soon()));
      let hear: ((on: boolean | null) => void) | undefined;
      island.agenda.shown = {
        read: () => Promise.resolve(true),
        listen: (heard) => {
          hear = heard;
          return Promise.resolve(() => undefined);
        },
      };
      render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
      await tick();
      await tick();
      expect(screen.getByRole("group").getAttribute("data-kind")).toBe("event");
      act(() => {
        hear?.(false);
      });
      expect(screen.getByRole("group").getAttribute("data-kind")).not.toBe("event");
      act(() => {
        hear?.(true);
      });
      expect(screen.getByRole("group").getAttribute("data-kind")).toBe("event");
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
    expect(islandLabel("music", { ...TRACK, artist: "" }, null)).toBe(
      "Music, Low Tide Study, playing",
    );
    expect(islandLabel(null, null, null)).toBe("Island");
  });
});

describe("Island look", () => {
  /** A core whose look the test tells, as the app's core does when what is behind the Island changes. */
  function lookCore() {
    let tell: (look: IslandGlass) => void = () =>
      undefined;
    const lookDrawn = vi.fn(() => Promise.resolve());
    const onLook = vi.fn((listener: typeof tell) => {
      tell = listener;
      return Promise.resolve(() => undefined);
    });
    return {
      core: { ...core(), onLook, lookDrawn },
      lookDrawn,
      tell: (look: Parameters<typeof tell>[0]) => {
        act(() => {
          tell(look);
        });
      },
    };
  }
  const root = () => document.querySelector<HTMLElement>(".island");

  it("has no tone of its own until the core tells one", () => {
    const { core: island, lookDrawn } = lookCore();
    render(<Island core={island} />);
    expect(root()?.hasAttribute("data-tone")).toBe(false);
    expect(root()?.hasAttribute("data-guarded")).toBe(false);
    expect(lookDrawn).not.toHaveBeenCalled();
  });

  it("asks for the look it was told before it listened, and an answer never replaces a newer one (KD-571)", async () => {
    const { core: island } = lookCore();
    let there: () => void = () => undefined;
    let tell: (look: IslandGlass) => void = () => undefined;
    let answer: (look: IslandGlass | null) => void = () => undefined;
    const getLook = vi.fn(() => new Promise<IslandGlass | null>((resolve) => (answer = resolve)));
    const onLook = (listener: typeof tell) =>
      new Promise<() => void>((resolve) => {
        there = () => {
          tell = listener;
          resolve(() => undefined);
        };
      });
    const { rerender } = render(<Island key="late" core={{ ...island, onLook, getLook }} />);
    // The core told it here, and nobody listened: it won't tell it again.
    expect(getLook).not.toHaveBeenCalled();
    const listens = () => act(async () => {
      there();
      for (let turn = 0; turn < 8; turn++) await Promise.resolve();
    });
    await listens();
    expect(getLook).toHaveBeenCalledTimes(1);
    await act(async () => {
      answer({ dark: false, guard: 0 });
      await Promise.resolve();
    });
    expect(root()?.dataset.tone).toBe("light");
    rerender(<Island key="newer" core={{ ...island, onLook, getLook }} />);
    await listens();
    act(() => {
      tell({ dark: true, guard: 40 });
    });
    await act(async () => {
      answer({ dark: false, guard: 0 });
      await Promise.resolve();
    });
    expect(root()?.dataset.tone).toBe("dark");
  });

  it("has no solid box behind its texts, only what covers an icon's name behind a line (KD-570)", async () => {
    const { core: island, tell } = lookCore();
    render(<Island core={{ ...island, nowPlaying: { read: () => Promise.resolve(TRACK), listen: () => Promise.resolve(() => undefined) } }} />);
    await act(async () => {
      await Promise.resolve();
    });
    const layers = () => document.querySelectorAll(".island-content > .kd-named");
    const boxes = () => document.querySelectorAll(".island .kd-covers, .island [data-backed]");
    tell({ dark: false, guard: 0 });
    expect(layers()).toHaveLength(0);
    // Its inks stay as they are: what covers the name has the glass's own colour.
    tell({ dark: false, guard: 0, names: [ICON_NAME] });
    expect(layers()).toHaveLength(document.querySelectorAll(".island-content").length);
    expect(boxes()).toHaveLength(0);
    expect(document.querySelectorAll(".island [data-help]")).toHaveLength(0);
    // A window came over the desktop.
    tell({ dark: false, guard: 62 });
    expect(layers()).toHaveLength(0);
    // And as the app said it until then.
    tell({ dark: false, guard: 0, backed: true, backedOpen: true } as IslandGlass);
    expect(boxes()).toHaveLength(0);
  });

  it("covers only the shape whose own lines an icon lies behind, and nothing for one beside it (KD-576)", async () => {
    // Every thing it draws is 10 px at its shape's left top corner: the pill
    // is 200 wide and rests at 140, all the rest 400 and at 40.
    const wide = (element: Element) => (element.closest<HTMLElement>(".island-content")?.dataset.level === "compact" ? 200 : 400);
    const box = (width: number, height: number) => new DOMRect(0, 0, width, height);
    const elements = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      return this.matches(".island-content") ? box(wide(this), 44) : box(10, 10);
    });
    const words = vi.spyOn(Range.prototype, "getClientRects").mockReturnValue([box(10, 10)] as unknown as DOMRectList);
    const widths = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function (this: HTMLElement) {
      return wide(this);
    });
    try {
      const { core: island, tell } = lookCore();
      render(<Island core={{ ...island, nowPlaying: { read: () => Promise.resolve(TRACK), listen: () => Promise.resolve(() => undefined) } }} />);
      await act(async () => {
        await Promise.resolve();
      });
      const over = (...places: [number, number, number, number][]) => {
        tell({ dark: false, guard: 0, names: places.map(([left, top, right, bottom]) => ({ ...ICON_NAME, left, top, right, bottom })) });
        const patched = [...document.querySelectorAll(".kd-named > i")].map((patch) => patch.closest<HTMLElement>(".island-content")?.dataset.level);
        return [...new Set(patched)].sort();
      };
      expect(over([44, 0, 60, 20])).toEqual(expect.arrayContaining(["hover", "panel"]));
      expect(over([44, 0, 60, 20])).not.toContain("compact");
      expect(over([144, 0, 160, 20])).toEqual(["compact"]);
      // Beside every shape, and under them all.
      expect(over([0, 0, 30, 44], [450, 0, 480, 44], [40, 60, 400, 90])).toEqual([]);
    } finally {
      elements.mockRestore();
      words.mockRestore();
      widths.mockRestore();
    }
  });

  it("puts a soft patch behind its texts at every level where its glass isn't enough (KD-484)", async () => {
    const { core: island, tell } = lookCore();
    render(<Island core={{ ...island, nowPlaying: { read: () => Promise.resolve(TRACK), listen: () => Promise.resolve(() => undefined) } }} />);
    await act(async () => {
      await Promise.resolve();
    });
    const patched = () => [...new Set([...document.querySelectorAll<HTMLElement>(".island-content[data-patched]")].map(({ dataset }) => dataset.level))].sort();
    tell({ dark: false, guard: 30 });
    expect(patched()).toEqual([]);
    expect(document.querySelectorAll(".kd-patches")).toHaveLength(0);
    tell({ dark: false, guard: 30, help: 32 });
    expect(patched()).toEqual(expect.arrayContaining(["compact", "hover", "panel"]));
    expect(document.querySelectorAll(".island-content[data-patched] > .kd-patches")).toHaveLength(document.querySelectorAll(".island-content[data-patched]").length);
    // Over an icon's name what covers it lies under them.
    tell({ dark: false, guard: 30, help: 32, names: [ICON_NAME] });
    expect(patched()).toEqual(expect.arrayContaining(["compact", "hover", "panel"]));
    expect(document.querySelectorAll(".kd-named + .kd-patches")).toHaveLength(document.querySelectorAll(".kd-patches").length);
    tell({ dark: true, guard: 30 });
    expect(patched()).toEqual([]);
  });

  it("closed has one crisp panel where the tone was picked by hand, and a soft patch open and on Auto (KD-484)", async () => {
    const { core: island, tell } = lookCore();
    render(<Island core={{ ...island, nowPlaying: { read: () => Promise.resolve(TRACK), listen: () => Promise.resolve(() => undefined) } }} />);
    await act(async () => {
      await Promise.resolve();
    });
    const levels = (what: string) => [...new Set([...document.querySelectorAll<HTMLElement>(what)].map((each) => each.closest<HTMLElement>(".island-content")?.dataset.level))].sort();
    const crisp = () => levels(".kd-patches.kd-panels");
    const soft = () => levels(".kd-patches:not(.kd-panels)");
    tell({ dark: false, guard: 30, help: 39 });
    expect(crisp()).toEqual([]);
    expect(levels("[data-panels]")).toEqual([]);
    try {
      // The user picks the tone while it shows.
      await act(async () => {
        document.documentElement.setAttribute("data-asked", "");
        await Promise.resolve();
      });
      expect(crisp()).toEqual(expect.arrayContaining(["compact", "split"]));
      expect(crisp()).toEqual(levels("[data-panels]"));
      expect(soft()).toEqual(["hover", "panel"]);
      expect(document.querySelectorAll('.island-content[data-level="compact"] > .kd-panels')).toHaveLength(document.querySelectorAll('.island-content[data-level="compact"]').length);
      // Over an icon's name too.
      tell({ dark: false, guard: 30, help: 39, names: [ICON_NAME] });
      expect(crisp()).toEqual(levels("[data-panels]"));
      // Where its glass is enough it stays clear.
      tell({ dark: false, guard: 30 });
      expect([...crisp(), ...soft()]).toEqual([]);
    } finally {
      document.documentElement.removeAttribute("data-asked");
    }
  });

  it("takes the tone of what is behind it, not the dock's", async () => {
    const { core: island, tell } = lookCore();
    render(<Island core={island} />);
    await act(async () => {
      await Promise.resolve();
    });
    // Over a light window: light glass, dark ink.
    tell({ dark: false, guard: 0 });
    expect(root()?.getAttribute("data-tone")).toBe("light");
    expect(root()?.hasAttribute("data-guarded")).toBe(false);
    // The window under it changed to a dark one.
    tell({ dark: true, guard: 0 });
    expect(root()?.getAttribute("data-tone")).toBe("dark");
    // Over a patch that is light and dark at once: the guard fill.
    tell({ dark: true, guard: 62 });
    expect(root()?.getAttribute("data-tone")).toBe("dark");
    expect(root()?.hasAttribute("data-guarded")).toBe(true);
  });

  it("says it has drawn each look only after the frame that carries it", async () => {
    const frames: FrameRequestCallback[] = [];
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((frame) =>
      frames.push(frame),
    );
    const { core: island, lookDrawn, tell } = lookCore();
    render(<Island core={island} />);
    await act(async () => {
      await Promise.resolve();
    });
    tell({ dark: false, guard: 0 });
    // On the root, not yet a frame old: the window must not show yet.
    expect(root()?.getAttribute("data-tone")).toBe("light");
    expect(lookDrawn).not.toHaveBeenCalled();
    act(() => {
      frames.splice(0).forEach((frame) => {
        frame(0);
      });
    });
    expect(lookDrawn).toHaveBeenCalledTimes(1);
    tell({ dark: true, guard: 0 });
    expect(lookDrawn).toHaveBeenCalledTimes(1);
    act(() => {
      frames.splice(0).forEach((frame) => {
        frame(16);
      });
    });
    expect(lookDrawn).toHaveBeenCalledTimes(2);
  });

  it("says it has drawn a look after a moment where no frame comes", async () => {
    // A hidden window may be given no frame; the show waits for this word.
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
    vi.setSystemTime(NOW);
    vi.spyOn(window, "requestAnimationFrame").mockImplementation(() => 1);
    const { core: island, lookDrawn, tell } = lookCore();
    render(<Island core={island} fixedNow={NOW} fixedMusic={null} />);
    await act(async () => {
      await Promise.resolve();
    });
    tell({ dark: false, guard: 0 });
    expect(lookDrawn).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(60);
    });
    expect(lookDrawn).toHaveBeenCalledTimes(1);
    vi.useRealTimers();
  });

  it("has the right time on it before it is shown again (KD-335)", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"] });
    vi.setSystemTime(NOW);
    startQuick(20, NOW);
    let show: ((shown: boolean) => void) | null = null;
    const { core: island, lookDrawn, tell } = lookCore();
    island.onShown = vi.fn((listener: (shown: boolean) => void) => {
      show = listener;
      return Promise.resolve(() => undefined);
    });
    render(<Island core={island} fixedMusic={null} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(shown().getByText("20:00")).toBeTruthy();
    // Hidden, for a full-screen app: nothing on it moves.
    act(() => {
      show?.(false);
    });
    act(() => {
      vi.setSystemTime(NOW + 150_000);
    });
    expect(shown().getByText("20:00")).toBeTruthy();
    // The core tells the look before it shows the window, also the one
    // the page has: the time is read again in the same draw.
    tell({ dark: true, guard: 0 });
    expect(shown().getByText("17:30")).toBeTruthy();
    expect(shown().queryByText("20:00")).toBeNull();
    // And only then does the core hear that it is drawn. The page has
    // not been told that it shows yet.
    expect(lookDrawn).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(60);
    });
    expect(lookDrawn).toHaveBeenCalledTimes(1);
    vi.useRealTimers();
  });
});
