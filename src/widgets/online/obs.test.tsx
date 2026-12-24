import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, OnlineHealth, WidgetSize } from "../../ipc/bindings";
import type { Reading } from "./core";
import { OBS_NOW, status, stream } from "./fixtures/obs";
import { bytes, clock, doing, share } from "./obs";
import type { ObsAccount, ObsCore, ObsStatus } from "./obs";
import { quietOnlineCore } from "./quiet";
import { left } from "./RecordingWidget";
import { OnlineFace } from "./registry";
import { curvePath } from "./StarsWidget";
import { OnlineTile } from "./tiles";

const calendar = { locale: "en-US", hour12: false } as CalendarView;
const KINDS = ["liveTimer", "bitrate", "droppedFrames", "recording"] as const;
const SIZES: WidgetSize[] = ["S", "M", "L"];
type Kind = (typeof KINDS)[number];

const reading = (value: ObsStatus | null, health: OnlineHealth = "good"): Reading<ObsStatus> => ({
  value,
  updatedMs: OBS_NOW,
  health,
  nextMs: Date.now() + 60_000,
});

function fake(value: Reading<ObsStatus> = reading(status), account: ObsAccount = { state: "in" }) {
  const listeners = new Set<(account: ObsAccount) => void>();
  const obs = {
    account: vi.fn(() => Promise.resolve(account)),
    onAccount: (listener: (account: ObsAccount) => void) => {
      listeners.add(listener);
      return Promise.resolve(() => {
        listeners.delete(listener);
      });
    },
    connect: vi.fn(),
    disconnect: vi.fn(),
    status: vi.fn(() => Promise.resolve(value)),
    act: vi.fn<ObsCore["act"]>(() => Promise.resolve(true)),
  };
  const takeKeyboard = vi.fn();
  const changed = (next: ObsAccount) => {
    act(() => {
      for (const listener of listeners) listener(next);
    });
  };
  return { core: { ...quietOnlineCore, obs, takeKeyboard }, obs, takeKeyboard, changed };
}

const draw = (kind: Kind, size: WidgetSize, core: ReturnType<typeof fake>["core"]) =>
  render(<OnlineFace id={7} kind={kind} size={size} calendar={calendar} core={core} now={OBS_NOW} />);

beforeEach(() => {
  window.localStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("setting OBS up", () => {
  it.each(KINDS.flatMap((kind) => SIZES.map((size) => [kind, size] as const)))(
    "%s at %s offers it and asks OBS nothing before",
    async (kind, size) => {
      const { core, obs } = fake(undefined, { state: "out", failure: null });
      draw(kind, size, core);
      expect(await screen.findByRole("button", { name: "Set up OBS" })).toBeTruthy();
      expect(obs.status).not.toHaveBeenCalled();
      expect(obs.connect).not.toHaveBeenCalled();
    },
  );

  it("sends the password and the port, says it was wrong, and lets the user try again", async () => {
    const { core, obs, takeKeyboard, changed } = fake(undefined, { state: "out", failure: null });
    draw("bitrate", "M", core);
    fireEvent.click(await screen.findByRole("button", { name: "Set up OBS" }));
    expect(takeKeyboard).toHaveBeenCalledTimes(1);
    const field = screen.getByLabelText("WebSocket server password");
    expect(field.getAttribute("type")).toBe("password");
    expect(document.activeElement).toBe(field);
    fireEvent.change(field, { target: { value: "one" } });
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    expect(obs.connect).toHaveBeenLastCalledWith(4455, "one");

    changed({ state: "asking" });
    expect(screen.getByText("Connecting")).toBeTruthy();
    changed({ state: "out", failure: "password" });
    expect(screen.getByText("OBS did not take that password.")).toBeTruthy();
    fireEvent.change(field, { target: { value: "two" } });
    expect(screen.queryByText("OBS did not take that password.")).toBeNull();
    fireEvent.change(screen.getByLabelText("WebSocket server port"), { target: { value: "4460" } });
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    expect(obs.connect).toHaveBeenLastCalledWith(4460, "two");

    changed({ state: "in" });
    expect(await screen.findByText("5,820")).toBeTruthy();
  });

  it("takes no port that isn't one", async () => {
    const { core, obs } = fake(undefined, { state: "out", failure: null });
    draw("bitrate", "L", core);
    fireEvent.click(await screen.findByRole("button", { name: "Set up OBS" }));
    fireEvent.change(screen.getByLabelText("WebSocket server port"), { target: { value: "70000" } });
    expect(screen.getByRole("button", { name: "Connect" }).hasAttribute("disabled")).toBe(true);
    fireEvent.submit(screen.getByLabelText("WebSocket server password"));
    expect(obs.connect).not.toHaveBeenCalled();
  });

  it("asks again when OBS has a new password", async () => {
    const { core } = fake(undefined, { state: "ended" });
    draw("recording", "M", core);
    expect(await screen.findByText("OBS has a new password. Set it up again.")).toBeTruthy();
  });

  it("doesn't bring its form back when another widget forgets OBS", async () => {
    const { core, takeKeyboard, changed } = fake(undefined, { state: "out", failure: null });
    draw("bitrate", "L", core);
    fireEvent.click(await screen.findByRole("button", { name: "Set up OBS" }));
    expect(takeKeyboard).toHaveBeenCalledTimes(1);
    changed({ state: "in" });
    expect(screen.queryByLabelText("WebSocket server password")).toBeNull();
    changed({ state: "out", failure: null });
    expect(screen.getByRole("button", { name: "Set up OBS" })).toBeTruthy();
    expect(screen.queryByLabelText("WebSocket server password")).toBeNull();
    // The user may be typing in another app by now.
    expect(takeKeyboard).toHaveBeenCalledTimes(1);
  });

  it("forgets OBS from the card behind the heading", async () => {
    const { core, obs } = fake();
    draw("droppedFrames", "M", core);
    // The heading is drawn anew with the first reading.
    await screen.findByText("Healthy");
    fireEvent.click(await screen.findByRole("button", { name: "Dropped frames. Your OBS setup" }));
    fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
    expect(obs.disconnect).toHaveBeenCalledTimes(1);
  });
});

describe("the widgets", () => {
  it.each([
    ["liveTimer", "1:24:08"],
    ["bitrate", "5,820"],
    ["droppedFrames", "38"],
    ["recording", "1:18:52"],
  ] as const)("%s shows OBS' own figure", async (kind, figure) => {
    draw(kind, "M", fake().core);
    expect(await screen.findByText(figure)).toBeTruthy();
  });

  it.each(KINDS.flatMap((kind) => SIZES.map((size) => [kind, size] as const)))(
    "%s at %s says when nothing is going, and when OBS isn't open",
    async (kind, size) => {
      draw(kind, size, fake(reading({ ...status, stream: null, recording: null })).core);
      expect(await screen.findByText(kind === "recording" ? /^Not recording\./ : /^Not live\./)).toBeTruthy();
      cleanup();
      draw(kind, size, fake(reading(null, "offline")).core);
      expect(await screen.findByText("OBS is not open.")).toBeTruthy();
    },
  );

  it("ends the stream only on a second press", async () => {
    const { core, obs } = fake();
    draw("liveTimer", "L", core);
    const button = await screen.findByRole("button", { name: "End stream" });
    vi.useFakeTimers();
    fireEvent.click(button);
    expect(obs.act).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(4_000);
    });
    expect(button.textContent).toBe("End stream");
    fireEvent.click(button);
    fireEvent.click(button);
    expect(obs.act).toHaveBeenCalledExactlyOnceWith("endStream");
  });

  it("names OBS' scene and its figures, and nothing of Twitch's", async () => {
    const { container } = draw("liveTimer", "L", fake().core);
    expect(await screen.findByText("Fieldnote demo")).toBeTruthy();
    const figures = [...container.querySelectorAll(".kd-on-stat")].map((stat) => [...stat.children].map((part) => part.textContent));
    expect(figures).toEqual([
      ["FPS", "60"],
      ["Bitrate", "5.8 Mbps"],
      ["Dropped frames", "0.01%"],
    ]);
    expect(container.innerHTML).not.toMatch(/twitch/i);
  });

  it("shows the longest stream the core kept, once this one isn't it", async () => {
    // One that began and ended while the desktop was covered.
    const longestMs = 84 * 60_000;
    draw("liveTimer", "L", fake(reading({ ...status, longestMs, stream: { ...stream, startedMs: OBS_NOW - 60_000 } })).core);
    expect(await screen.findByText(/Longest stream 1h 24m$/)).toBeTruthy();
    cleanup();
    draw("liveTimer", "L", fake(reading({ ...status, longestMs })).core);
    expect((await screen.findByText(/^Started/)).textContent).not.toContain("Longest");
  });

  it("says when the longest one can't be read (KD-092)", async () => {
    draw("liveTimer", "L", fake(reading({ ...status, longestMs: null })).core);
    expect(await screen.findByText(/Longest one can't be read\.$/)).toBeTruthy();
  });

  it("pauses, and says so when OBS can't", async () => {
    const { core, obs } = fake();
    obs.act.mockResolvedValueOnce(false);
    draw("recording", "L", core);
    fireEvent.click(await screen.findByRole("button", { name: "Pause" }));
    expect(obs.act).toHaveBeenLastCalledWith("pauseRecording");
    expect(await screen.findByText(/^OBS can't pause/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    expect(obs.act).toHaveBeenLastCalledWith("stopRecording");
  });
});

describe("the dock's tiles", () => {
  const tile = (kind: Kind, core: ReturnType<typeof fake>["core"]) =>
    render(
      <OnlineTile
        calendar={calendar}        kind={kind}
        id={7}
        core={core}
        now={OBS_NOW}
        frame={({ label, children }) => (
          <div role="group" aria-label={label}>
            {children}
          </div>
        )}
      />,
    );

  it.each([
    ["liveTimer", "Live timer, live"],
    ["bitrate", "Bitrate, 5.8 Mbps"],
    ["droppedFrames", "Dropped frames, 0.01%"],
    ["recording", "Recording now"],
  ] as const)("%s reads as %s", async (kind, label) => {
    tile(kind, fake().core);
    expect(await screen.findByRole("group", { name: label })).toBeTruthy();
  });

  it.each(KINDS)("%s says where to set OBS up", async (kind) => {
    tile(kind, fake(undefined, { state: "out", failure: null }).core);
    expect(await screen.findByRole("group", { name: /Set up OBS on a desktop widget$/ })).toBeTruthy();
  });

  it("says when OBS is closed", async () => {
    tile("recording", fake(reading(null, "offline")).core);
    expect(await screen.findByText("OBS closed")).toBeTruthy();
  });
});

describe("the small sums", () => {
  it("writes a running time", () => {
    expect([0, 65_000, 3_600_000, 100_000_000].map(clock)).toEqual(["0:00", "1:05", "1:00:00", "27:46:40"]);
  });

  it("writes sizes as Explorer does", () => {
    const gb = 1024 ** 3;
    expect([2e6, 9.6 * gb, 212.4 * gb, 1536 * gb].map((size) => bytes(size, "en-US"))).toEqual([
      "2 MB",
      "9.6 GB",
      "212 GB",
      "1.5 TB",
    ]);
  });

  it("writes the share of dropped frames", () => {
    const of = (network: number, frames: number) => share({ ...stream, network, frames }, "en-US");
    expect([of(38, 302_880), of(0, 0), of(120, 1000)]).toEqual(["0.01", "0", "12.0"]);
  });

  it("warns by the last minute, not the whole stream", () => {
    const words = [0, 0.02, 0.2].map((lately) => doing({ ...stream, lately }, "Healthy"));
    expect(words.map(({ tone }) => tone)).toEqual(["up", "warn", "down"]);
    expect(doing({ ...stream, reconnecting: true }, "Stable").word).toBe("Retrying");
  });

  it("tells how long the disk lasts", () => {
    const recording = { startedMs: 0, durationMs: 3_600_000, paused: false, bytes: 1e10, freeBytes: 1e11, diskBytes: null };
    expect(left(recording)).toBe("about 10h left");
    expect(left({ ...recording, freeBytes: 5e9 })).toBe("about 30 min left");
    expect(left({ ...recording, freeBytes: 1e12 })).toBe("about 4 days left");
    expect(left({ ...recording, durationMs: 5000 })).toBeNull();
  });

  it("keeps a steady stream's chart level", () => {
    const heights = (least: number) =>
      [...curvePath([5800, 5810], 10, 72, least).line.matchAll(/,([\d.]+)/g)].map((match) => Number(match[1]));
    const [first = 0, last = 0] = heights(580);
    expect(first - last).toBeLessThan(3);
  });
});
