import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AppIcon, PreviewCore, WindowPreview } from "../ipc/core";
import { Previews } from "./Previews";
import { readFileSync } from "node:fs";

const preview: WindowPreview = {
  seq: 3,
  key: "aumid:notepad",
  name: "Notepad",
  tiles: [
    {
      id: "101",
      title: "notes.txt",
      minimized: false,
      frame: { x: 8, y: 8, width: 200, height: 148 },
      thumb: { x: 8, y: 39, width: 200, height: 113 },
      shown: true,
    },
    {
      id: "102",
      title: "",
      minimized: true,
      frame: { x: 216, y: 8, width: 200, height: 148 },
      thumb: { x: 216, y: 36, width: 200, height: 120 },
      shown: true,
    },
  ],
  first: 0,
  visible: 2,
  look: { dark: false, guard: 0, help: 0 },
};

/** Nine windows, three in view from the second: a sliver of the first and fifth. */
const many: WindowPreview = {
  seq: 4,
  key: preview.key,
  name: "Notepad",
  tiles: Array.from({ length: 9 }, (_, at) => {
    const x = 40 + (at - 1) * 152;
    return {
      id: String(200 + at),
      title: `window ${String(at)}`,
      minimized: false,
      frame: { x, y: 16, width: 140, height: 110 },
      thumb: { x: x + 8, y: 52, width: 124, height: 66 },
      shown: at >= 1 && at <= 3,
    };
  }),
  first: 1,
  visible: 3,
  look: { dark: false, guard: 0, help: 0 },
};

function fakeCore() {
  let listener: ((next: WindowPreview | null) => void) | undefined;
  const core = {
    getAppIcons: vi.fn(() =>
      Promise.resolve<AppIcon[]>([
        { key: preview.key, url: "data:image/png;base64,AA==" },
      ]),
    ),
    onAppIcons: vi.fn(() => Promise.resolve(() => undefined)),
    getPreview: vi.fn(() => Promise.resolve<WindowPreview | null>(null)),
    onPreview: vi.fn((next: (value: WindowPreview | null) => void) => {
      listener = next;
      return Promise.resolve(() => {
        listener = undefined;
      });
    }),
    previewDrawn: vi.fn<(seq: number) => Promise<void>>(() =>
      Promise.resolve(),
    ),
    scrollPreview: vi.fn<(first: number) => Promise<void>>(() =>
      Promise.resolve(),
    ),
    setPreviewHovered: vi.fn<(on: boolean) => Promise<void>>(() =>
      Promise.resolve(),
    ),
    focusWindow: vi.fn<(id: string) => Promise<void>>(() => Promise.resolve()),
    closeWindow: vi.fn<(id: string) => Promise<void>>(() => Promise.resolve()),
    peekPreview: vi.fn<(id: string | null) => Promise<void>>(() =>
      Promise.resolve(),
    ),
    hidePreview: vi.fn(() => Promise.resolve()),
  } satisfies PreviewCore;
  return { core, emit: (next: WindowPreview | null) => listener?.(next) };
}

async function mounted(shown: WindowPreview = preview) {
  const fake = fakeCore();
  const view = render(<Previews core={fake.core} />);
  await act(async () => {
    await Promise.resolve();
  });
  act(() => {
    fake.emit(shown);
  });
  return { ...fake, ...view };
}

/** sRGB channel to linear light. */
function linear(channel: number): number {
  const c = channel / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
}

function luminance([r, g, b]: number[]): number {
  return (
    0.2126 * linear(r ?? 0) + 0.7152 * linear(g ?? 0) + 0.0722 * linear(b ?? 0)
  );
}

function contrast(a: number[], b: number[]): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return ((hi ?? 0) + 0.05) / ((lo ?? 0) + 0.05);
}

/** #RRGGBB or #RRGGBBAA as [r, g, b, alpha 0..1]. */
function hex(value: string): number[] {
  const parts = value.replace("#", "").match(/../g) ?? [];
  const [r, g, b, a] = parts.map((part) => parseInt(part, 16));
  return [r ?? 0, g ?? 0, b ?? 0, (a ?? 255) / 255];
}

/** A colour with alpha laid over an opaque one, as the browser blends. */
function over([r, g, b, a]: number[], under: number[]): number[] {
  const alpha = a ?? 1;
  return [r, g, b].map(
    (channel, at) => (channel ?? 0) * alpha + (under[at] ?? 0) * (1 - alpha),
  );
}

/** A stylesheet's text (Vitest hands CSS imports over empty). */
function stylesheet(path: string): string {
  return readFileSync(new URL(path, import.meta.url), "utf8");
}

function values(css: string, name: string): string[] {
  return [
    ...css.matchAll(new RegExp(`${name}:\\s*(#[0-9a-fA-F]{6,8})`, "g")),
  ].map((match) => match[1] ?? "");
}

describe("Previews", () => {
  beforeEach(() => {
    vi.useFakeTimers({
      toFake: ["requestAnimationFrame", "cancelAnimationFrame"],
    });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("says when a layout is painted, so the window shows with its thumbnails", async () => {
    const { core } = await mounted();
    expect(core.previewDrawn).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersToNextFrame();
      vi.advanceTimersToNextFrame();
    });
    expect(core.previewDrawn).toHaveBeenCalledWith(3);
  });

  it("places tiles where the core laid them out, in CSS pixels", async () => {
    Object.defineProperty(window, "devicePixelRatio", {
      configurable: true,
      value: 2,
    });
    try {
      const { container } = await mounted();
      const tile = container.querySelector<HTMLElement>(".preview");
      expect(tile?.style.left).toBe("4px");
      expect(tile?.style.width).toBe("100px");
    } finally {
      Object.defineProperty(window, "devicePixelRatio", {
        configurable: true,
        value: 1,
      });
    }
  });

  it("brings a window forward or closes it", async () => {
    const { core } = await mounted();
    fireEvent.click(screen.getByRole("button", { name: "Show notes.txt" }));
    expect(core.focusWindow).toHaveBeenCalledWith("101");
    fireEvent.click(screen.getByRole("button", { name: "Close notes.txt" }));
    expect(core.closeWindow).toHaveBeenCalledWith("101");
    expect(core.focusWindow).toHaveBeenCalledTimes(1);
  });

  it("shows the close button on the hovered or focused tile, named for Narrator", async () => {
    const { container } = await mounted();
    const close = screen.getByRole("button", { name: "Close notes.txt" });
    // One per tile in view, inside its tile, top-right (Figma 830:36479).
    expect(close.closest(".preview")).toBe(container.querySelector(".preview"));
    expect(screen.getByRole("button", { name: "Close Notepad" })).toBeTruthy();
    const css = stylesheet("./Previews.css");
    const rule = (selector: string) =>
      new RegExp(`${selector}\\s*\\{([^}]*)\\}`).exec(css)?.[1] ?? "";
    expect(rule("\\.preview-close")).toMatch(/opacity:\s*0;/);
    expect(rule("\\.preview-close")).toMatch(/top:\s*8px;/);
    expect(rule("\\.preview-close")).toMatch(/right:\s*8px;/);
    // Hover shows it, and so does the keyboard reaching the tile.
    expect(css).toMatch(
      /\.preview:hover \.preview-close,\s*\.preview:focus-within \.preview-close\s*\{\s*opacity:\s*1;/,
    );
    // It is a real button, reached with Tab.
    expect(close.tagName).toBe("BUTTON");
    expect(close.tabIndex).toBe(0);
  });

  it("closes a window with its close button, only that window", async () => {
    const { core } = await mounted();
    const tile = screen
      .getByRole("button", { name: "Close notes.txt" })
      .closest(".preview");
    if (tile) fireEvent.pointerEnter(tile);
    fireEvent.click(screen.getByRole("button", { name: "Close notes.txt" }));
    expect(core.closeWindow.mock.calls).toEqual([["101"]]);
    expect(core.focusWindow).not.toHaveBeenCalled();
  });

  it("closes the window whose tile has the keyboard with Delete", async () => {
    const { core } = await mounted();
    const pick = screen.getByRole("button", { name: "Show Notepad" });
    pick.focus();
    fireEvent.keyDown(pick, { key: "Delete" });
    expect(core.closeWindow.mock.calls).toEqual([["102"]]);
    // From the close button too, and other keys close nothing.
    const close = screen.getByRole("button", { name: "Close notes.txt" });
    close.focus();
    fireEvent.keyDown(close, { key: "Enter" });
    fireEvent.keyDown(close, { key: "Delete" });
    expect(core.closeWindow.mock.calls).toEqual([["102"], ["101"]]);
  });

  it("closes a window on a middle-click of its tile, not on other buttons", async () => {
    const { core } = await mounted();
    const pick = screen.getByRole("button", { name: "Show notes.txt" });
    fireEvent(pick, new MouseEvent("auxclick", { bubbles: true, button: 2 }));
    fireEvent(pick, new MouseEvent("auxclick", { bubbles: true, button: 1 }));
    expect(core.closeWindow.mock.calls).toEqual([["101"]]);
  });

  it("tells the core which tile the pointer rests on for Peek, and when it leaves", async () => {
    const { core, container } = await mounted();
    const tiles = container.querySelectorAll<HTMLElement>(".preview");
    const [first, second] = tiles;
    if (first) fireEvent.pointerEnter(first);
    if (second) fireEvent.pointerEnter(second);
    const card = screen.getByRole("region", { name: "Notepad windows" });
    fireEvent.pointerLeave(card);
    expect(core.peekPreview.mock.calls).toEqual([["101"], ["102"], [null]]);
  });

  it("ends Peek on Esc, and never peeks a tile out of view", async () => {
    const { core, container } = await mounted(many);
    const card = screen.getByRole("region", { name: "Notepad windows" });
    const off = container.querySelector<HTMLElement>(".preview[data-off]");
    if (off) fireEvent.pointerEnter(off);
    expect(core.peekPreview).not.toHaveBeenCalled();
    fireEvent.keyDown(card, { key: "Escape" });
    expect(core.peekPreview).toHaveBeenCalledWith(null);
    expect(core.hidePreview).toHaveBeenCalled();
  });

  it("names an untitled window after its app and shows a minimised one's icon", async () => {
    const { container } = await mounted();
    expect(screen.getByRole("button", { name: "Show Notepad" })).toBeTruthy();
    expect(
      container.querySelector(".preview-minimized img")?.getAttribute("src"),
    ).toBe("data:image/png;base64,AA==");
    // Each title row starts with the app's icon.
    const heads = container.querySelectorAll(".preview-head img");
    expect(heads).toHaveLength(2);
    expect(heads[0]?.getAttribute("src")).toBe("data:image/png;base64,AA==");
  });

  it("keeps itself open while the pointer is on it", async () => {
    const { core } = await mounted();
    const card = screen.getByRole("region", { name: "Notepad windows" });
    fireEvent.pointerEnter(card);
    fireEvent.pointerLeave(card);
    expect(core.setPreviewHovered.mock.calls).toEqual([[true], [false]]);
  });

  /** A token's Light and Dark values (`:root`, then the dark media query). */
  function pair(name: string): string[] {
    return values(stylesheet("../styles/tokens.css"), name).slice(0, 2);
  }

  /**
   * The shared glass (styles/glass.css) the card is made of: Light and Dark
   * Clear glass, then glass/guard (a mixed patch behind the card), then
   * solid (transparency effects off).
   */
  function glassFills(): string[] {
    return [
      ...pair("--kd-glass-clear"),
      ...pair("--kd-glass-guard"),
      ...pair(solidCover()),
    ];
  }

  /** The Tone variable Figma's Surface mode Solid aliases surface/cover to. */
  function solidCover(): string {
    const solid = /\[data-surface="solid"\][^{]*\{([^}]*)\}/.exec(stylesheet("../styles/tokens.css"))?.[1] ?? "";
    return /--kd-surface-cover:\s*var\((--kd-[\w-]+)\)/.exec(solid)?.[1] ?? "";
  }

  /**
   * What can be behind the card for each fill. The Clear glass is tinted
   * only 10% / 20% (Figma 389:20361), so its ink keeps 4.5:1 over windows of
   * its own tone as far as mid-grey: Light glass down to #737373, Dark glass
   * up to #777777 (a hovered tile included). Past that the core picks the
   * other tone, or glass/guard where both are behind the card
   * (kaleo_core::tone::pick_patch): Light guard keeps it over anything,
   * Dark guard over dark windows. Solid glass keeps it over anything.
   */
  function behind(at: number): number[][] {
    const light = [
      [251, 250, 247],
      [255, 255, 255],
      [115, 115, 115],
    ];
    const dark = [
      [0, 0, 0],
      [14, 16, 20],
      [119, 119, 119],
    ];
    if (at === 3) return dark;
    if (at >= 2) return [...light, ...dark];
    return at === 0 ? light : dark;
  }

  it("keeps titles at 4.5:1 or better over windows of its tone as far as mid-grey, light and dark", () => {
    const fills = glassFills();
    const inks = pair("--kd-ink-primary");
    expect(fills).toHaveLength(6);
    expect(inks).toHaveLength(2);
    fills.forEach((fill, at) => {
      const ink = hex(inks[at % 2] ?? "");
      for (const window of behind(at)) {
        const card = over(hex(fill), window);
        expect(contrast(ink, card)).toBeGreaterThanOrEqual(4.5);
      }
    });
  });

  it("keeps titles at 4.5:1 on a hovered tile and the close button at 3:1, resting or hovered", () => {
    const fills = glassFills();
    const inks = pair("--kd-ink-primary");
    const wells = pair("--kd-fill-well");
    const strong = pair("--kd-fill-well-strong");
    fills.forEach((fill, at) => {
      const tone = at % 2;
      const ink = hex(inks[tone] ?? "");
      const well = hex(wells[tone] ?? "");
      for (const window of behind(at)) {
        // The hovered tile's well, then the close button's on top of it.
        const tile = over(well, over(hex(fill), window));
        expect(contrast(ink, tile)).toBeGreaterThanOrEqual(4.5);
        expect(contrast(ink, over(well, tile))).toBeGreaterThanOrEqual(3);
        const pressed = over(hex(strong[tone] ?? ""), tile);
        expect(contrast(ink, pressed)).toBeGreaterThanOrEqual(3);
      }
    });
  });

  it("keeps the close button 8 px from the title", () => {
    const css = stylesheet("./Previews.css");
    const px = (block: string, name: string) =>
      Number(
        new RegExp(`${block}\\s*\\{[^}]*?${name}:\\s*(\\d+)px`).exec(css)?.[1],
      );
    // While the button shows, the title row stops short of it.
    const rowRight = px("\\.preview:focus-within \\.preview-head", "right");
    const button =
      px("\\.preview-close", "right") + px("\\.preview-close", "width");
    expect(rowRight - button).toBe(8);
  });

  it("scrolls by whole tiles: arrow keys and a click on a sliver", async () => {
    const { core, container } = await mounted(many);
    const card = screen.getByRole("region", { name: "Notepad windows" });
    expect(card.dataset.moreBefore).toBe("true");
    expect(card.dataset.moreAfter).toBe("true");
    // Only the tiles in view are buttons for the window.
    expect(screen.getAllByRole("button", { name: /^Show / })).toHaveLength(3);
    expect(container.querySelectorAll(".preview[data-off]")).toHaveLength(6);
    // The wheel is the core's (a hook sees it before the inactive window).
    fireEvent.keyDown(card, { key: "ArrowRight" });
    fireEvent.keyDown(card, { key: "ArrowLeft" });
    expect(core.scrollPreview.mock.calls).toEqual([[2], [0]]);
    // The sliver after the last tile in view brings that tile in.
    const sliver = container.querySelectorAll<HTMLElement>(
      ".preview[data-off] .preview-pick",
    )[1];
    if (sliver) fireEvent.click(sliver);
    expect(core.scrollPreview).toHaveBeenLastCalledWith(2);
    expect(core.focusWindow).not.toHaveBeenCalled();
  });

  it("doesn't scroll when every tile is in view", async () => {
    const { core } = await mounted();
    const card = screen.getByRole("region", { name: "Notepad windows" });
    expect(card.dataset.moreBefore).toBeUndefined();
    fireEvent.keyDown(card, { key: "ArrowRight" });
    expect(core.scrollPreview).not.toHaveBeenCalled();
  });

  it("takes the tone the core read from what is behind it, and guard on a mixed patch", async () => {
    const { emit } = await mounted();
    const card = () => screen.getByRole("region", { name: "Notepad windows" });
    expect(card().dataset.tone).toBe("light");
    expect(card().dataset.guarded).toBeUndefined();
    act(() => {
      emit({ ...preview, seq: 6, look: { dark: true, guard: 68, help: 0 } });
    });
    expect(card().dataset.tone).toBe("dark");
    expect(card().style.getPropertyValue("--kd-guard")).toBe("68%");
  });

  it("gives each look its own tokens: a popup's tone wins over the dock's", () => {
    const tokens = stylesheet("../styles/tokens.css");
    const block = (tone: string) =>
      new RegExp(`\\[data-tone="${tone}"\\]\\s*\\{([^}]*)\\}`).exec(tokens)?.[1] ?? "";
    // Each tone block carries the same values as that tone's default.
    for (const [at, tone] of ["light", "dark"].entries()) {
      for (const name of ["--kd-ink-primary", "--kd-glass-clear", "--kd-glass-guard", solidCover()]) {
        expect(values(block(tone), name)).toEqual([pair(name)[at]]);
      }
    }
    // The solid cover is an alias into Tone, declared again on each element
    // with its own tone, so a dark popup on a light page is solid dark.
    expect(solidCover()).toBe("--kd-page-raised");
    expect(tokens).toContain('[data-surface="solid"], [data-surface="solid"] [data-tone] {');
    // Guard and solid swap the fill, solid last so it wins.
    const glass = stylesheet("../styles/glass.css");
    const guard = glass.indexOf("--kd-glass-fill: rgb(from var(--kd-glass-guard)");
    const solid = glass.indexOf("--kd-glass-fill: var(--kd-surface-cover)");
    expect(guard).toBeGreaterThan(0);
    expect(solid).toBeGreaterThan(guard);
  });

  it("empties when the core closes it", async () => {
    const { emit, container } = await mounted();
    act(() => {
      emit(null);
    });
    expect(container.querySelector(".previews")).toBeNull();
  });
});
