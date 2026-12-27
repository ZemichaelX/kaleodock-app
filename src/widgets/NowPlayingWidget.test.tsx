import { act, fireEvent, render, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { NowPlayingView, SoundView } from "../ipc/bindings";
import { NowPlayingWidget } from "./NowPlayingWidget";
import { clock, positionAt, speaker, useListened } from "./nowPlaying";
import type { NowPlayingCore } from "./nowPlaying";

// Figma 62:1001: Low Tide Study by Mara Ilse, 1:11 of 3:34.
const now = 1_766_000_000_000;
const track: NowPlayingView = {
  title: "Low Tide Study",
  artist: "Mara Ilse",
  app: "Spotify",
  appIcon: "data:image/png;base64,AA==",
  art: "data:image/png;base64,AA==",
  playing: true,
  controls: { previous: true, next: true, toggle: true },
  positionMs: 71_000,
  durationMs: 214_000,
  sampledMs: now,
  song: 1,
  changing: false,
};
const sound: SoundView = { volume: 80, muted: false, headphones: false };

function fakeCore(): NowPlayingCore {
  return {
    read: vi.fn(() => Promise.resolve(null)),
    listen: vi.fn(() => Promise.resolve(() => undefined)),
    press: vi.fn(),
    readSound: vi.fn(() => Promise.resolve(null)),
    listenSound: vi.fn(() => Promise.resolve(() => undefined)),
    setMuted: vi.fn(),
  };
}

afterEach(() => {
  vi.useRealTimers();
});

describe("Now playing words and times", () => {
  it("writes times like a player", () => {
    expect(clock(71_000)).toBe("1:11");
    expect(clock(214_999)).toBe("3:34");
    expect(clock(3_725_000)).toBe("1:02:05");
    expect(clock(-5)).toBe("0:00");
  });

  it("moves on from the app's last report while playing, never past the end", () => {
    expect(positionAt(track, now + 5_000)).toBe(76_000);
    expect(positionAt({ ...track, playing: false }, now + 5_000)).toBe(71_000);
    expect(positionAt(track, now + 999_000)).toBe(214_000);
    expect(positionAt({ ...track, sampledMs: 0 }, now + 5_000)).toBe(71_000);
  });

  it("shows the PC's speaker by its volume", () => {
    expect(speaker(null)).toBe("volume-high");
    expect(speaker({ ...sound, muted: true })).toBe("volume-off");
    expect(speaker({ ...sound, volume: 0 })).toBe("volume-none");
    expect(speaker({ ...sound, volume: 20 })).toBe("volume-low");
    expect(speaker({ ...sound, volume: 50 })).toBe("volume-medium");
    expect(speaker(sound)).toBe("volume-high");
  });
});

describe("Now playing widget", () => {
  it("S: the track, the artist and pause", () => {
    const { getByText, getByRole, queryByRole } = render(
      <NowPlayingWidget size="S" core={fakeCore()} playing={track} now={now} />,
    );
    expect(getByText("Low Tide Study")).toBeTruthy();
    expect(getByText("Mara Ilse")).toBeTruthy();
    expect(getByRole("button", { name: "Pause" })).toBeTruthy();
    expect(queryByRole("button", { name: "Next" })).toBeNull();
    expect(getByRole("progressbar").getAttribute("aria-valuetext")).toBe(
      "1:11 of 3:34",
    );
  });

  it("M: the times and the three buttons, which press the app's", () => {
    const core = fakeCore();
    const { getByText, getByRole } = render(
      <NowPlayingWidget size="M" core={core} playing={track} now={now} />,
    );
    expect(getByText("1:11")).toBeTruthy();
    expect(getByText("3:34")).toBeTruthy();
    fireEvent.click(getByRole("button", { name: "Previous" }));
    fireEvent.click(getByRole("button", { name: "Pause" }));
    fireEvent.click(getByRole("button", { name: "Next" }));
    expect(core.press).toHaveBeenNthCalledWith(1, "previous");
    expect(core.press).toHaveBeenNthCalledWith(2, "playPause");
    expect(core.press).toHaveBeenNthCalledWith(3, "next");
  });

  it("L: the speaker mutes and unmutes the PC", () => {
    const core = fakeCore();
    const { getByRole, rerender } = render(
      <NowPlayingWidget
        size="L"
        core={core}
        playing={track}
        sound={sound}
        now={now}
      />,
    );
    fireEvent.click(getByRole("button", { name: "Mute the PC" }));
    expect(core.setMuted).toHaveBeenCalledWith(true);
    rerender(
      <NowPlayingWidget
        size="L"
        core={core}
        playing={track}
        sound={{ ...sound, muted: true }}
        now={now}
      />,
    );
    fireEvent.click(getByRole("button", { name: "Unmute the PC" }));
    expect(core.setMuted).toHaveBeenLastCalledWith(false);
  });

  it("buttons the app doesn't take are disabled", () => {
    const paused = {
      ...track,
      playing: false,
      controls: { previous: false, next: true, toggle: true },
    };
    const { getByRole } = render(
      <NowPlayingWidget
        size="M"
        core={fakeCore()}
        playing={paused}
        now={now}
      />,
    );
    expect(
      (getByRole("button", { name: "Previous" }) as HTMLButtonElement).disabled,
    ).toBe(true);
    expect(
      (getByRole("button", { name: "Play" }) as HTMLButtonElement).disabled,
    ).toBe(false);
  });

  it.each(["S", "M", "L"] as const)("nothing playing says so at %s, with a button that opens a player in place of grey ones", async (size) => {
    const open = vi.fn();
    const apps = { list: () => Promise.resolve([{ id: "aumid:x!microsoft.zunemusic", name: "Media Player", pinned: false }]), open };
    const { getByText, getByRole, queryByRole } = render(<NowPlayingWidget size={size} core={{ ...fakeCore(), apps }} playing={null} now={now} />);
    expect(getByText("Nothing playing")).toBeTruthy();
    expect(queryByRole("button", { name: "Play" })).toBeNull();
    fireEvent.click(getByRole("button", { name: /^Open music/ }));
    await vi.waitFor(() => {
      expect(open).toHaveBeenCalledWith("aumid:x!microsoft.zunemusic");
    });
  });

  it("without the Start menu's list it has words and no button", () => {
    const { getByText, queryByRole } = render(<NowPlayingWidget size="M" core={fakeCore()} playing={null} now={now} />);
    expect(getByText("Nothing playing")).toBeTruthy();
    expect(getByText("Play music in any app")).toBeTruthy();
    expect(queryByRole("progressbar")).toBeNull();
    expect(queryByRole("button")).toBeNull();
  });

  it("a live stream with no length has no bar", () => {
    const live = { ...track, durationMs: 0 };
    const { queryByRole } = render(
      <NowPlayingWidget
        size="L"
        core={fakeCore()}
        playing={live}
        sound={sound}
        now={now}
      />,
    );
    expect(queryByRole("progressbar")).toBeNull();
  });

  it("follows what Windows reports, and the bar moves each second while playing", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(now);
    let tell: ((view: NowPlayingView | null) => void) | null = null;
    const core = fakeCore();
    core.listen = vi.fn((listener: (view: NowPlayingView | null) => void) => {
      tell = listener;
      return Promise.resolve(() => undefined);
    });
    const { getByText } = render(<NowPlayingWidget size="M" core={core} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(getByText("Nothing playing")).toBeTruthy();
    act(() => {
      tell?.(track);
    });
    expect(getByText("1:11")).toBeTruthy();
    act(() => {
      vi.advanceTimersByTime(3_000);
    });
    expect(getByText("1:14")).toBeTruthy();
    act(() => {
      tell?.({
        ...track,
        playing: false,
        positionMs: 74_000,
        sampledMs: now + 3_000,
      });
    });
    act(() => {
      vi.advanceTimersByTime(5_000);
    });
    expect(getByText("1:14")).toBeTruthy();
  });
});

describe("a song on its way", () => {
  const widget = (view: Partial<NowPlayingView>) =>
    render(
      <NowPlayingWidget size="M" core={fakeCore()} playing={{ ...track, ...view }} now={now} />,
    ).container;

  it("shows the app's icon while the cover isn't there", () => {
    const container = widget({ art: null, appIcon: "data:image/png;base64,AA" });
    const art = container.querySelector(".kd-np-art img");
    expect(art?.getAttribute("src")).toBe("data:image/png;base64,AA");
    expect(widget({ art: null, appIcon: null }).querySelector(".kd-np-art img")).toBeNull();
  });

  it.each(["S", "M", "L"] as const)("the old song's words on %s stay readable while the new one comes (KD-502)", (size) => {
    // In its frame and with its kind, as on the desktop: so the check of
    // what text is drawn in (scripts/readable.mjs) reads this state too.
    const Placed = ({ children }: { kind: "nowPlaying"; children: ReactNode }) => <div className="kd-widget" data-size={size}>{children}</div>;
    const { container } = render(
      <Placed kind="nowPlaying">
        <NowPlayingWidget size={size} core={fakeCore()} playing={{ ...track, changing: true }} now={now} />
      </Placed>,
    );
    expect(container.querySelector("[data-changing] .kd-np-title")?.textContent).toBe("Low Tide Study");
  });

  it("shows at once that Next was taken", () => {
    expect(widget({}).querySelector("[data-changing]")).toBeNull();
    expect(widget({ changing: true }).querySelector("[data-changing]")).toBeTruthy();
  });
});

describe("useListened", () => {
  it("keeps an event that came before the first read's answer", async () => {
    let send: ((value: string | null) => void) | null = null;
    let answer: ((value: string | null) => void) | null = null;
    const read = () =>
      new Promise<string | null>((resolve) => {
        answer = resolve;
      });
    const listen = (listener: (value: string | null) => void) => {
      send = listener;
      return Promise.resolve(() => undefined);
    };
    const { result } = renderHook(() => useListened(read, listen, undefined));
    await act(async () => {
      send?.("new track");
      answer?.("old track");
      await Promise.resolve();
    });
    expect(result.current).toBe("new track");
  });
});
