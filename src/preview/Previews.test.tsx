import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AppIcon, PreviewCore, WindowPreview } from "../ipc/core";
import { Previews } from "./Previews";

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
    },
    {
      id: "102",
      title: "",
      minimized: true,
      frame: { x: 216, y: 8, width: 200, height: 148 },
      thumb: { x: 216, y: 36, width: 200, height: 120 },
    },
  ],
};

function fakeCore() {
  let listener: ((next: WindowPreview | null) => void) | undefined;
  const core = {
    getAppIcons: vi.fn(() => Promise.resolve<AppIcon[]>([{ key: preview.key, url: "data:image/png;base64,AA==" }])),
    onAppIcons: vi.fn(() => Promise.resolve(() => undefined)),
    getPreview: vi.fn(() => Promise.resolve<WindowPreview | null>(null)),
    onPreview: vi.fn((next: (value: WindowPreview | null) => void) => {
      listener = next;
      return Promise.resolve(() => {
        listener = undefined;
      });
    }),
    previewDrawn: vi.fn<(seq: number) => Promise<void>>(() => Promise.resolve()),
    setPreviewHovered: vi.fn<(on: boolean) => Promise<void>>(() => Promise.resolve()),
    focusWindow: vi.fn<(id: string) => Promise<void>>(() => Promise.resolve()),
    closeWindow: vi.fn<(id: string) => Promise<void>>(() => Promise.resolve()),
    hidePreview: vi.fn(() => Promise.resolve()),
  } satisfies PreviewCore;
  return { core, emit: (next: WindowPreview | null) => listener?.(next) };
}

async function mounted() {
  const fake = fakeCore();
  const view = render(<Previews core={fake.core} />);
  await act(async () => {
    await Promise.resolve();
  });
  act(() => {
    fake.emit(preview);
  });
  return { ...fake, ...view };
}

describe("Previews", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] });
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
    Object.defineProperty(window, "devicePixelRatio", { configurable: true, value: 2 });
    try {
      const { container } = await mounted();
      const tile = container.querySelector<HTMLElement>(".preview");
      expect(tile?.style.left).toBe("4px");
      expect(tile?.style.width).toBe("100px");
    } finally {
      Object.defineProperty(window, "devicePixelRatio", { configurable: true, value: 1 });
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

  it("names an untitled window after its app and shows a minimised one's icon", async () => {
    const { container } = await mounted();
    expect(screen.getByRole("button", { name: "Show Notepad" })).toBeTruthy();
    expect(container.querySelector(".preview-minimized img")?.getAttribute("src")).toBe("data:image/png;base64,AA==");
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

  it("empties when the core closes it", async () => {
    const { emit, container } = await mounted();
    act(() => {
      emit(null);
    });
    expect(container.querySelector(".previews")).toBeNull();
  });
});
