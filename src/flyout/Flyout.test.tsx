import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { FlyoutCore, FlyoutView } from "../ipc/core";
import { CANCEL_LABEL, Flyout, windowCount } from "./Flyout";
import { readFileSync } from "node:fs";

function fakeCore() {
  let listener: ((next: FlyoutView | null) => void) | undefined;
  const core = {
    getFlyout: vi.fn(() => Promise.resolve<FlyoutView | null>(null)),
    onFlyout: vi.fn((next: (view: FlyoutView | null) => void) => {
      listener = next;
      return Promise.resolve(() => {
        listener = undefined;
      });
    }),
    flyoutDrawn: vi.fn<(seq: number, width: number, height: number) => Promise<void>>(() => Promise.resolve()),
  } satisfies FlyoutCore;
  return { core, emit: (next: FlyoutView | null) => listener?.(next) };
}

async function mounted(shown: FlyoutView) {
  const fake = fakeCore();
  const view = render(<Flyout core={fake.core} />);
  await act(async () => {
    await Promise.resolve();
  });
  await act(async () => {
    fake.emit(shown);
    await Promise.resolve();
  });
  return { ...fake, ...view };
}

describe("windowCount", () => {
  it("follows the name from 2 windows only (Figma 683:69688)", () => {
    expect(windowCount(0)).toBeNull();
    expect(windowCount(1)).toBeNull();
    expect(windowCount(2)).toBe("2 windows");
    expect(windowCount(12)).toBe("12 windows");
  });
});

describe("Flyout", () => {
  const load = vi.fn(() => Promise.resolve([]));
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] });
    Object.defineProperty(document, "fonts", { configurable: true, value: { load } });
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 104.3, 32));
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it("shows the name only, measured in whole pixels, then tells the core its size", async () => {
    const { core, container } = await mounted({
      seq: 3,
      content: { kind: "tooltip", name: "Notepad", windows: 1 },
      look: { dark: false, guard: 0, help: 0 },
    });
    expect(screen.getByRole("tooltip").textContent).toBe("Notepad");
    expect(container.querySelector(".tooltip-count")).toBeNull();
    expect(load).toHaveBeenCalledWith(expect.any(String), "Notepad");
    expect(core.flyoutDrawn).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersToNextFrame();
      vi.advanceTimersToNextFrame();
    });
    expect(core.flyoutDrawn).toHaveBeenCalledWith(3, 105, 32);
    expect(container.querySelector<HTMLElement>(".flyout")?.style.width).toBe("105px");
  });

  it("adds the window count in the secondary ink from 2 windows", async () => {
    const { container } = await mounted({
      seq: 4,
      content: { kind: "tooltip", name: "Telegram", windows: 2 },
      look: { dark: false, guard: 0, help: 0 },
    });
    expect(container.querySelector(".tooltip-name")?.textContent).toBe("Telegram");
    expect(container.querySelector(".tooltip-count")?.textContent).toBe("2 windows");
    expect(screen.getByRole("tooltip").getAttribute("aria-label")).toBe("Telegram, 2 windows");
  });

  it("shows a tile's two-line note, the detail in the secondary ink", async () => {
    const { container } = await mounted({
      seq: 6,
      content: { kind: "note", title: "82%, Balanced", detail: "About 5h 10m left" },
      look: { dark: false, guard: 0, help: 0 },
    });
    expect(container.querySelector(".tooltip-note .tooltip-name")?.textContent).toBe("82%, Balanced");
    expect(container.querySelector(".tooltip-note .tooltip-detail")?.textContent).toBe(
      "About 5h 10m left",
    );
    expect(screen.getByRole("tooltip")).toBeTruthy();
  });

  it("goes with None", async () => {
    const { emit } = await mounted({
      seq: 5,
      content: { kind: "tooltip", name: "Paint", windows: 0 },
      look: { dark: false, guard: 0, help: 0 },
    });
    expect(screen.getByRole("tooltip")).toBeTruthy();
    act(() => {
      emit(null);
    });
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("shows an app dragged off the dock as its faded tile with 'Let go to cancel', and reports its size", async () => {
    const { core, container } = await mounted({
      seq: 9,
      content: { kind: "ghost", name: "Telegram", icon: "data:image/png;base64,AA==" },
      look: { dark: false, guard: 0, help: 0 },
    });
    expect(container.querySelector(".ghost-tile img")?.getAttribute("src")).toBe("data:image/png;base64,AA==");
    expect(screen.getByRole("tooltip").textContent).toBe(CANCEL_LABEL);
    expect(screen.getByRole("tooltip").getAttribute("aria-label")).toBe("Telegram: Let go to cancel");
    act(() => {
      vi.advanceTimersToNextFrame();
      vi.advanceTimersToNextFrame();
    });
    expect(core.flyoutDrawn).toHaveBeenCalledWith(9, 105, 32);
  });

  it("draws a dragged tile's label in the tone read from behind it, with guard on a mixed patch", async () => {
    const { container } = await mounted({
      seq: 11,
      content: { kind: "ghost", name: "Paint", icon: null },
      look: { dark: true, guard: 68, help: 0 },
    });
    const root = container.querySelector<HTMLElement>(".flyout");
    expect(root?.dataset.tone).toBe("dark");
    expect(root?.style.getPropertyValue("--kd-guard")).toBe("68%");
  });

  it("an app with no icon yet shows its first letter in the tile", async () => {
    const { container } = await mounted({
      seq: 10,
      content: { kind: "ghost", name: "Paint", icon: null },
      look: { dark: false, guard: 0, help: 0 },
    });
    expect(container.querySelector(".ghost-icon-blank")?.textContent).toBe("P");
  });

  it("draws the dragged tile as Figma's lifted tile at 55%, 10 px above its label", () => {
    const css = readFileSync("src/flyout/Flyout.css", "utf8");
    expect(css).toMatch(
      /\.ghost-tile \{[^}]*width: 48px;[^}]*height: 48px;[^}]*border-radius: 14px;[^}]*opacity: 0\.55;/s,
    );
    expect(css).toMatch(/\.flyout \{[^}]*gap: 10px;/s);
  });

  it("pins its measured width as the whole box, padding included, so the window holds all of it", () => {
    const css = readFileSync("src/flyout/Flyout.css", "utf8");
    expect(css).toMatch(/\.flyout \{[^}]*box-sizing: border-box;/s);
  });

  it("matches Figma's label: 32 px tall, 7 x 12 padding, radius 10, a 6 px gap", () => {
    const css = readFileSync("src/flyout/Flyout.css", "utf8");
    expect(css).toMatch(/height: 32px;/);
    expect(css).toMatch(/padding: 7px 12px;/);
    expect(css).toMatch(/border-radius: 10px;/);
    expect(css).toMatch(/gap: 6px;/);
  });
});
