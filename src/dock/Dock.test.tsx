import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DockCore, DockPlacement } from "../ipc/core";
import { Dock } from "./Dock";

function fakeCore() {
  let listener: ((placement: DockPlacement) => void) | undefined;
  const core = {
    getPlacement: vi.fn(() => Promise.resolve<DockPlacement>({ edge: "bottom" })),
    onPlacement: vi.fn((next: (placement: DockPlacement) => void) => {
      listener = next;
      return Promise.resolve(() => {
        listener = undefined;
      });
    }),
    ready: vi.fn(() => Promise.resolve()),
    openMenu: vi.fn(() => Promise.resolve()),
    setActive: vi.fn<(active: boolean) => Promise<void>>(() => Promise.resolve()),
  } satisfies DockCore;
  return { core, emit: (placement: DockPlacement) => listener?.(placement) };
}

describe("Dock", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("is a named landmark for screen readers and keyboard users", () => {
    render(<Dock core={fakeCore().core} />);
    const dock = screen.getByRole("navigation", { name: "Kaleo Dock" });
    expect(dock.tabIndex).toBe(0);
  });

  it("tells the core once the first frame is painted", () => {
    const { core } = fakeCore();
    render(<Dock core={core} />);
    expect(core.ready).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersToNextFrame();
      vi.advanceTimersToNextFrame();
    });
    expect(core.ready).toHaveBeenCalledTimes(1);
  });

  it("opens the native menu on right-click, the Menu key and Shift+F10", () => {
    const { core } = fakeCore();
    render(<Dock core={core} />);
    const dock = screen.getByRole("navigation");
    fireEvent.contextMenu(dock);
    fireEvent.keyDown(dock, { key: "ContextMenu" });
    fireEvent.keyDown(dock, { key: "F10", shiftKey: true });
    fireEvent.keyDown(dock, { key: "F10" });
    expect(core.openMenu).toHaveBeenCalledTimes(3);
  });

  it("tells the core when the pointer is on the dock, so memory can go back to normal", () => {
    const { core } = fakeCore();
    const { container } = render(<Dock core={core} />);
    const band = container.querySelector(".dock-band");
    if (!band) throw new Error("no dock band");
    fireEvent.pointerEnter(band);
    fireEvent.pointerLeave(band);
    expect(core.setActive.mock.calls).toEqual([[true], [false]]);
  });

  it("follows placement changes from the core", async () => {
    const { core, emit } = fakeCore();
    const { container } = render(<Dock core={core} />);
    await act(async () => {
      await Promise.resolve();
    });
    act(() => {
      emit({ edge: "top" });
    });
    expect(container.querySelector(".dock-band")?.getAttribute("data-edge")).toBe("top");
  });
});
