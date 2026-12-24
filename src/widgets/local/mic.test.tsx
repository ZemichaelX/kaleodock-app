import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, MixSourceView, MixView, WidgetSize } from "../../ipc/bindings";
import type { ObsAccount, ObsCore } from "../online/obs";
import type { LocalCore } from "./core";
import { MicLevelWidget } from "./MicLevelWidget";
import { LocalTile } from "./tiles";

const source = (name: string, db: number, lit: number, more: Partial<MixSourceView> = {}): MixSourceView => ({
  name,
  db,
  lit,
  muted: false,
  clips: false,
  ...more,
});
/** Figma's three. */
const MIX: MixView = {
  mic: source("Studio mic", -12, 80),
  desktop: source("Desktop audio", -20, 67),
  other: source("Music", -28, 53),
};

function fake(state: ObsAccount = { state: "in" }) {
  const hear = new Set<(mix: MixView | null) => void>();
  const mixer = {
    obs: {
      account: () => Promise.resolve(state),
      onAccount: () => Promise.resolve(() => undefined),
      connect: vi.fn(),
      disconnect: vi.fn(),
      status: vi.fn<ObsCore["status"]>(),
      act: vi.fn<ObsCore["act"]>(),
    },
    watch: vi.fn(() => Promise.resolve(null)),
    leave: vi.fn(),
    listen: (listener: (mix: MixView | null) => void) => {
      hear.add(listener);
      return Promise.resolve(() => {
        hear.delete(listener);
      });
    },
    mute: vi.fn(() => Promise.resolve(true)),
  };
  return {
    mixer,
    hear,
    core: { mixer, takeKeyboard: vi.fn() },
    tell: (mix: MixView | null) => {
      act(() => {
        for (const listener of hear) listener(mix);
      });
    },
  };
}

async function show(size: WidgetSize, mix?: MixView | null, state?: ObsAccount) {
  const it = fake(state);
  const view = render(<MicLevelWidget size={size} core={it.core} />);
  await act(async () => Promise.resolve());
  if (mix !== undefined) it.tell(mix);
  return { ...it, ...view };
}

/** The lit segments of each meter: "18 of 23". */
const fills = (container: HTMLElement) =>
  [...container.querySelectorAll<HTMLElement>("[data-parts]")].map((bar) => {
    const parts = Number(bar.dataset.parts);
    const lit = Number(/^scaleX\((.+)\)$/.exec(bar.style.transform)?.[1]) * parts;
    return `${lit.toFixed(2).replace(".00", "")} of ${String(parts)}`;
  });

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("Mic level", () => {
  it("shows the mic at S", async () => {
    const { container } = await show("S", MIX);
    expect(screen.getByText("-12")).toBeTruthy();
    expect(screen.queryByText("Desktop audio")).toBeNull();
    // 18 of 23 segments: never a part of one.
    expect(fills(container)).toEqual(["18 of 23"]);
  });

  it("adds the desktop audio and the mic's switch at M", async () => {
    const { mixer } = await show("M", MIX);
    expect(screen.getByText("Studio mic")).toBeTruthy();
    expect(screen.getByText("Desktop audio")).toBeTruthy();
    const toggle = screen.getByRole("switch", { name: "Studio mic in OBS" });
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    await act(async () => {
      fireEvent.click(toggle);
      await Promise.resolve();
    });
    expect(mixer.mute).toHaveBeenCalledExactlyOnceWith("Studio mic", true);
  });

  it("is a small mixer at L", async () => {
    await show("L", MIX);
    for (const text of ["Audio mixer", "No clipping", "-12 dB", "-20 dB", "-28 dB", "Music"]) {
      expect(screen.getByText(text)).toBeTruthy();
    }
  });

  it("says when a source clips", async () => {
    const { container, tell } = await show("L", MIX);
    tell({ ...MIX, desktop: source("Desktop audio", 0, 100, { clips: true }) });
    expect(screen.getByText("Clipping")).toBeTruthy();
    expect(container.querySelectorAll("[data-clips]")).toHaveLength(1);
  });

  it("says that the mic is muted, and lets it be heard again", async () => {
    const muted = { ...MIX, mic: source("Studio mic", -60, 0, { muted: true }) };
    const { mixer, rerender, core } = await show("M", muted);
    expect(screen.getByText("Mic, muted")).toBeTruthy();
    mixer.mute.mockResolvedValueOnce(false);
    await act(async () => {
      fireEvent.click(screen.getByRole("switch"));
      await Promise.resolve();
    });
    expect(mixer.mute).toHaveBeenCalledWith("Studio mic", false);
    expect(screen.getByText("OBS did not change it.")).toBeTruthy();
    rerender(<MicLevelWidget size="S" core={core} mix={muted} />);
    expect(screen.getByText("Muted")).toBeTruthy();
  });

  it("moves the meters without drawing the widget again", async () => {
    const { container, tell } = await show("L", MIX);
    const seen = new MutationObserver(() => undefined);
    seen.observe(container, { subtree: true, childList: true, characterData: true, attributes: true });
    tell({ ...MIX, mic: source("Studio mic", -12, 40) });
    const changed = seen.takeRecords();
    expect(changed.length).toBeGreaterThan(0);
    expect(changed.every((record) => record.attributeName === "style")).toBe(true);
    expect(fills(container)[0]).toBe("21 of 52");
  });

  it("moves once a second when less motion is asked for", async () => {
    vi.stubGlobal("matchMedia", () => ({ matches: true }));
    const { container, tell } = await show("S", MIX);
    for (let step = 2; step < 10; step += 1) tell({ ...MIX, mic: source("Studio mic", -12, 40) });
    const before = fills(container);
    tell({ ...MIX, mic: source("Studio mic", -12, 0) });
    expect(before).not.toEqual(["0 of 23"]);
    expect(fills(container)).toEqual(["0 of 23"]);
  });

  it.each(["S", "M", "L"] as const)("says why there is no level at %s", async (size) => {
    const { tell } = await show(size);
    expect(screen.getByText("Looking for OBS")).toBeTruthy();
    tell(null);
    expect(screen.getByText("OBS is not open.")).toBeTruthy();
    tell({ mic: null, desktop: null, other: null });
    expect(screen.getByText(/No mic in OBS/)).toBeTruthy();
  });

  it.each(["S", "M", "L"] as const)("asks to set OBS up first at %s, and asks OBS nothing", async (size) => {
    const { mixer, hear } = await show(size, undefined, { state: "out", failure: null });
    expect(screen.getByRole("button", { name: "Set up OBS" })).toBeTruthy();
    expect(mixer.watch).not.toHaveBeenCalled();
    expect(hear.size).toBe(0);
  });

  it("lets go of OBS with the last one here, at once", async () => {
    const { hear, mixer, core, unmount } = await show("S", MIX);
    const other = render(<MicLevelWidget size="L" core={core} />);
    await act(async () => Promise.resolve());
    expect(hear.size).toBe(2);
    unmount();
    expect(hear.size).toBe(1);
    expect(mixer.leave).not.toHaveBeenCalled();
    other.unmount();
    expect(hear.size).toBe(0);
    expect(mixer.leave).toHaveBeenCalledOnce();
  });

  it("lets go of OBS while the page is hidden", async () => {
    const { mixer } = await show("S", MIX);
    const asked = mixer.watch.mock.calls.length;
    const state = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    document.dispatchEvent(new Event("visibilitychange"));
    expect(mixer.leave).toHaveBeenCalledOnce();
    state.mockReturnValue("visible");
    document.dispatchEvent(new Event("visibilitychange"));
    expect(mixer.watch.mock.calls.length).toBeGreaterThan(asked);
    state.mockRestore();
  });
});

describe("Mic level's tile", () => {
  async function tile(state?: ObsAccount) {
    const it = fake(state);
    const view = render(
      <LocalTile
        kind="micLevel"
        id={1}
        calendar={{} as CalendarView}
        core={it.core as unknown as LocalCore}
        frame={({ label, children }) => (
          <div aria-label={label} role="group">
            {children}
          </div>
        )}
      />,
    );
    await act(async () => Promise.resolve());
    return { ...it, ...view };
  }

  it("shows eight bars and the figure", async () => {
    const { container, tell } = await tile();
    tell(MIX);
    expect(screen.getByRole("group", { name: "Mic level, -12 dB" })).toBeTruthy();
    expect(fills(container)).toEqual(["6 of 8"]);
    tell({ ...MIX, mic: source("Studio mic", -60, 0, { muted: true }) });
    expect(screen.getByRole("group", { name: "Mic level, Muted" })).toBeTruthy();
  });

  it("says why there is no level", async () => {
    const { tell } = await tile();
    tell(null);
    expect(screen.getByText("OBS closed")).toBeTruthy();
    tell({ mic: null, desktop: null, other: null });
    expect(screen.getByText("No mic")).toBeTruthy();
  });

  it("sends to a desktop widget to set OBS up", async () => {
    const { mixer } = await tile({ state: "out", failure: null });
    expect(screen.getByText("OBS not set up")).toBeTruthy();
    expect(mixer.watch).not.toHaveBeenCalled();
  });
});
