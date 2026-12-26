import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { TOOLTIP_DWELL_MS } from "../dock/usePreviewTrigger";
import type { FlyoutCore, FlyoutView } from "../ipc/core";
import { Flyout } from "../flyout/Flyout";
import { IN_USE_HINT, InUse } from "./InUse";
import { PrivacyTile } from "./PrivacyTile";
import { inUseLabel } from "./privacyCore";
import type { PrivacyCore, PrivacyView } from "./privacyCore";

const MEET: PrivacyView = {
  rows: [
    { sensor: "camera", apps: "Google Meet" },
    { sensor: "microphone", apps: "Google Meet" },
  ],
};

function fakeCore(first: PrivacyView | null = null) {
  let hear: ((view: PrivacyView) => void) | undefined;
  const core = {
    read: vi.fn(() => Promise.resolve(first)),
    listen: vi.fn((listener: (view: PrivacyView) => void) => {
      hear = listener;
      return Promise.resolve(() => {
        hear = undefined;
      });
    }),
    showFlyout: vi.fn(() => Promise.resolve()),
    openSettings: vi.fn(() => Promise.resolve()),
  } satisfies PrivacyCore;
  const hideTooltip = vi.fn(() => Promise.resolve());
  return { core, hideTooltip, tell: (view: PrivacyView) => hear?.(view) };
}

async function mounted(first: PrivacyView | null = null) {
  const fake = fakeCore(first);
  const view = render(<PrivacyTile core={fake.core} hideTooltip={fake.hideTooltip} />);
  await act(async () => {
    await Promise.resolve();
  });
  return { ...fake, ...view };
}

async function tell(fake: { tell: (view: PrivacyView) => void }, view: PrivacyView) {
  await act(async () => {
    fake.tell(view);
    await Promise.resolve();
  });
}

describe("PrivacyTile", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("is not there while nothing is in use", async () => {
    const { container } = await mounted({ rows: [] });
    expect(container.querySelector(".tile-privacy")).toBeNull();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("shows a dot and its icon for each sensor in use, in the core's order", async () => {
    const { container } = await mounted(MEET);
    const pairs = [...container.querySelectorAll(".privacy-pair")];
    expect(pairs.map((pair) => pair.getAttribute("data-sensor"))).toEqual(["camera", "microphone"]);
    expect(pairs.map((pair) => pair.querySelector("svg")?.getAttribute("data-icon"))).toEqual(["camera", "microphone"]);
    expect(pairs.every((pair) => pair.querySelector(".privacy-dot") !== null)).toBe(true);
    // And says so to a screen reader, apps included.
    expect(screen.getByRole("button").getAttribute("aria-label")).toBe(
      "In use now: Camera, Google Meet. Microphone, Google Meet. Opens privacy settings",
    );
  });

  it("comes when a sensor is taken and goes when the core says the last dot went", async () => {
    const fake = await mounted({ rows: [] });
    await tell(fake, { rows: [{ sensor: "location", apps: "Weather" }] });
    expect(fake.container.querySelector("[data-sensor='location'] svg")?.getAttribute("data-icon")).toBe("map-pin");
    await tell(fake, { rows: [] });
    expect(fake.container.querySelector(".tile-privacy")).toBeNull();
  });

  it("keeps what it heard over an older first answer", async () => {
    let answer: ((view: PrivacyView | null) => void) | undefined;
    const fake = fakeCore();
    fake.core.read.mockImplementation(
      () =>
        new Promise<PrivacyView | null>((resolve) => {
          answer = resolve;
        }),
    );
    const { container } = render(<PrivacyTile core={fake.core} hideTooltip={fake.hideTooltip} />);
    await tell(fake, MEET);
    await act(async () => {
      answer?.({ rows: [] });
      await Promise.resolve();
    });
    expect(container.querySelectorAll(".privacy-pair")).toHaveLength(2);
  });

  it("opens Windows' privacy settings on a click", async () => {
    const { core } = await mounted(MEET);
    fireEvent.click(screen.getByRole("button"));
    expect(core.openSettings).toHaveBeenCalledTimes(1);
  });

  it("lists who uses what once the pointer has rested on it, and takes it away when the pointer leaves", async () => {
    const { core, hideTooltip } = await mounted(MEET);
    const tile = screen.getByRole("button");
    fireEvent.pointerEnter(tile);
    act(() => {
      vi.advanceTimersByTime(TOOLTIP_DWELL_MS - 1);
    });
    expect(core.showFlyout).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(core.showFlyout).toHaveBeenCalledTimes(1);
    fireEvent.pointerLeave(tile);
    expect(hideTooltip).toHaveBeenCalledTimes(1);
  });

  it("shows nothing for a pointer that only passed over it", async () => {
    const { core, hideTooltip } = await mounted(MEET);
    const tile = screen.getByRole("button");
    fireEvent.pointerEnter(tile);
    fireEvent.pointerLeave(tile);
    act(() => {
      vi.advanceTimersByTime(TOOLTIP_DWELL_MS * 2);
    });
    expect(core.showFlyout).not.toHaveBeenCalled();
    expect(hideTooltip).not.toHaveBeenCalled();
  });

  it("takes the flyout away with the tile when the last dot goes under the pointer", async () => {
    const fake = await mounted(MEET);
    fireEvent.pointerEnter(screen.getByRole("button"));
    act(() => {
      vi.advanceTimersByTime(TOOLTIP_DWELL_MS);
    });
    expect(fake.core.showFlyout).toHaveBeenCalledTimes(1);
    await tell(fake, { rows: [] });
    expect(fake.hideTooltip).toHaveBeenCalledTimes(1);
  });
});

describe("InUse", () => {
  it("names each sensor in use and the app that uses it, and what a click does", () => {
    const { container } = render(
      <InUse rows={[...MEET.rows, { sensor: "location", apps: "Weather, Maps" }]} />,
    );
    const rows = [...container.querySelectorAll(".in-use-row")];
    expect(rows.map((row) => row.textContent)).toEqual(["CameraGoogle Meet", "MicrophoneGoogle Meet", "LocationWeather, Maps"]);
    expect(rows.map((row) => row.getAttribute("data-sensor"))).toEqual(["camera", "microphone", "location"]);
    expect(screen.getByText("In use now")).toBeTruthy();
    expect(screen.getByText(IN_USE_HINT)).toBeTruthy();
    expect(screen.getByRole("tooltip").getAttribute("aria-label")).toBe(
      `In use now: Camera, Google Meet. Microphone, Google Meet. Location, Weather, Maps. ${IN_USE_HINT}`,
    );
  });

  it("names a sensor alone when Windows names no app for it", () => {
    expect(inUseLabel([{ sensor: "microphone", apps: "" }])).toBe("In use now: Microphone.");
  });

  it("is what the flyout's window draws for the dots", async () => {
    let listener: ((next: FlyoutView | null) => void) | undefined;
    const core = {
      getFlyout: vi.fn(() => Promise.resolve<FlyoutView | null>(null)),
      onFlyout: vi.fn((next: (view: FlyoutView | null) => void) => {
        listener = next;
        return Promise.resolve(() => undefined);
      }),
      flyoutDrawn: vi.fn(() => Promise.resolve()),
    } satisfies FlyoutCore;
    Object.defineProperty(document, "fonts", { configurable: true, value: { load: () => Promise.resolve([]) } });
    const { container } = render(<Flyout core={core} />);
    await act(async () => {
      await Promise.resolve();
    });
    await act(async () => {
      listener?.({ seq: 3, content: { kind: "inUse", rows: MEET.rows }, look: { dark: true, guard: 0, help: 0 } });
      await Promise.resolve();
    });
    expect(container.querySelector(".flyout > .in-use")).not.toBeNull();
    expect(container.querySelectorAll(".in-use-row")).toHaveLength(2);
  });
});

describe("privacy.css", () => {
  const css = readFileSync("src/privacy/privacy.css", "utf8");

  it("gives each sensor the frame's own colour", () => {
    expect(css).toContain("--sensor-camera: #2e9e5b");
    expect(css).toContain("--sensor-microphone: #e8892b");
    expect(css).toContain("--sensor-location: #3a76e0");
  });
});
