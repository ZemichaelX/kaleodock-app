import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { Frame } from "../widgets/local/tiles";
import { ShelfDockTile, shelfLabel, ShelfPanel, ShelfWidget } from "./ShelfWidget";
import { NO_SHELF } from "./shelfCore";
import type { ShelfCore } from "./shelfCore";
import type { ShelfView } from "./types";

const FULL: ShelfView = {
  items: [
    { path: "C:\\Downloads\\Pitch deck v3.pdf", name: "Pitch deck v3.pdf", size: "4.8 MB", detail: "PDF, 4.8 MB, Downloads", glyph: "text", missing: false },
    { path: "C:\\Desktop\\hero-shot.png", name: "hero-shot.png", size: "1.2 MB", detail: "PNG, 1.2 MB, Desktop", glyph: "image", missing: false },
  ],
  count: "2 files",
  total: "6.0 MB in 2 files",
  summary: "2 files here",
};
const ONE: ShelfView = { items: FULL.items.slice(0, 1), count: "1 file", total: "4.8 MB in 1 file", summary: "1 file here" };

function shelfCore(first: ShelfView | null = FULL) {
  let hear: (() => void) | undefined;
  const made = {
    read: vi.fn<() => Promise<ShelfView | null>>(() => Promise.resolve(first)),
    listen: vi.fn((heard: () => void) => {
      hear = heard;
      return Promise.resolve(() => {
        hear = undefined;
      });
    }),
    remove: vi.fn(),
    clearAll: vi.fn(),
  } satisfies ShelfCore;
  return {
    core: made,
    change: () => {
      hear?.();
    },
  };
}

const settle = () => act(() => Promise.resolve());
const frame: Frame = ({ label, onPress, children }) => (
  <button type="button" aria-label={label} onClick={onPress}>
    {children}
  </button>
);

describe("the File shelf on the core", () => {
  it("the widget reads the shelf when it is made and again when it changed", async () => {
    const { core, change } = shelfCore();
    render(<ShelfWidget size="M" core={core} />);
    await settle();
    expect(core.read).toHaveBeenCalledTimes(1);
    expect(screen.getByText("Pitch deck v3.pdf")).toBeTruthy();
    core.read.mockResolvedValueOnce(ONE);
    act(change);
    await settle();
    expect(core.read).toHaveBeenCalledTimes(2);
    expect(screen.queryByText("hero-shot.png")).toBeNull();
  });

  it("draws nothing before the core's first answer", () => {
    const { core } = shelfCore();
    core.read.mockImplementationOnce(() => new Promise<ShelfView>(() => undefined));
    const { container } = render(<ShelfWidget size="L" core={core} />);
    expect(container.firstChild).toBeNull();
  });

  it("stops hearing when it goes", async () => {
    const { core, change } = shelfCore();
    const { unmount } = render(<ShelfWidget size="S" core={core} />);
    await settle();
    unmount();
    act(change);
    await settle();
    expect(core.read).toHaveBeenCalledTimes(1);
  });

  it("an answer a later read overtook is not shown", async () => {
    const { core, change } = shelfCore();
    let slow: (view: ShelfView) => void = () => undefined;
    core.read.mockImplementationOnce(() => new Promise<ShelfView>((done) => (slow = done)));
    render(<ShelfWidget size="M" core={core} />);
    core.read.mockResolvedValueOnce(ONE);
    act(change);
    await settle();
    await act(async () => {
      slow(FULL);
      await Promise.resolve();
    });
    expect(screen.queryByText("hero-shot.png")).toBeNull();
  });

  it("the dock's tile shows the count in the shell's frame, and a press opens the flyout", async () => {
    const { core } = shelfCore();
    const onOpen = vi.fn();
    const { container } = render(<ShelfDockTile core={core} frame={frame} onOpen={onOpen} />);
    await settle();
    expect(container.querySelector(".dock-w-figure")?.textContent).toBe("2");
    fireEvent.click(screen.getByRole("button", { name: "File shelf, 2 files" }));
    expect(onOpen).toHaveBeenCalledTimes(1);
    expect(shelfLabel(null)).toBe("File shelf");
    expect(shelfLabel(ONE)).toBe("File shelf, 1 file");
  });

  it("reads again when its page comes back into sight, so a file deleted meanwhile says so", async () => {
    // KD-055: a parked file deleted in Explorer kept its name and size.
    const { core } = shelfCore();
    render(<ShelfWidget size="M" core={core} />);
    await settle();
    expect(core.read).toHaveBeenCalledTimes(1);
    const gone: ShelfView = {
      ...FULL,
      items: FULL.items.map((item, at) =>
        at === 0 ? { ...item, size: "", detail: "Moved or deleted", glyph: "missing", missing: true } : item,
      ),
    };
    core.read.mockImplementation(() => Promise.resolve(gone));
    const sight = vi.spyOn(document, "visibilityState", "get");
    sight.mockReturnValue("hidden");
    document.dispatchEvent(new Event("visibilitychange"));
    expect(core.read).toHaveBeenCalledTimes(1);
    sight.mockReturnValue("visible");
    document.dispatchEvent(new Event("visibilitychange"));
    await settle();
    expect(core.read).toHaveBeenCalledTimes(2);
    expect(screen.getByText("Moved or deleted")).toBeTruthy();
    sight.mockRestore();
  });

  it("looks at its files again when the pointer comes onto it, once, and never on a timer", async () => {
    // The tester's addition to KD-055.
    vi.useFakeTimers();
    const { core } = shelfCore();
    render(<ShelfWidget size="M" core={core} />);
    await settle();
    expect(core.read).toHaveBeenCalledTimes(1);
    const face = screen.getByRole("group", { name: "File shelf, 2 files" });
    // A slow disk: the pointer coming on again meanwhile does not ask twice.
    let answer: ((view: ShelfView) => void) | undefined;
    core.read.mockImplementationOnce(() => new Promise<ShelfView>((done) => (answer = done)));
    fireEvent.pointerEnter(face);
    fireEvent.pointerEnter(face);
    expect(core.read).toHaveBeenCalledTimes(2);
    await act(async () => {
      answer?.(FULL);
      await Promise.resolve();
    });
    fireEvent.pointerEnter(face);
    await settle();
    expect(core.read).toHaveBeenCalledTimes(3);
    // Left alone for an hour, nothing more is read.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60 * 60_000);
    });
    expect(core.read).toHaveBeenCalledTimes(3);
    vi.useRealTimers();
  });

  it("says in one line how many of the oldest files came off to make room (KD-308)", async () => {
    // Past a hundred the oldest links went without a word.
    const line = "The 3 oldest files came off the shelf to make room.";
    const { core } = shelfCore({ ...FULL, madeRoom: line });
    const { unmount } = render(<ShelfWidget size="L" core={core} />);
    await settle();
    expect(screen.getByRole("status").textContent).toBe(line);
    unmount();
    const medium = render(<ShelfWidget size="M" core={core} />);
    await settle();
    expect(screen.getByRole("status").textContent).toBe(line);
    medium.unmount();
    // S has room for the count only: the line is its name and tooltip.
    const small = render(<ShelfWidget size="S" core={core} />);
    await settle();
    expect(screen.getByRole("group", { name: `File shelf, 2 files. ${line}` }).getAttribute("title")).toBe(line);
    small.unmount();
    const flyout = render(<ShelfPanel core={core} />);
    await settle();
    expect(screen.getByRole("status").textContent).toBe(line);
    flyout.unmount();
    expect(line).not.toMatch(/[!\u2014]|seamless|unlock|elevate/i);
    // Nothing went: no line, also where the core sends an empty one.
    const none = shelfCore({ ...FULL, madeRoom: "" });
    const quiet = render(<ShelfWidget size="L" core={none.core} />);
    await settle();
    expect(screen.queryByRole("status")).toBeNull();
    quiet.unmount();
    // One line at most: that nothing is kept is about every file, and
    // comes first.
    const both = shelfCore({ ...FULL, notKept: true, madeRoom: line });
    render(<ShelfWidget size="L" core={both.core} />);
    await settle();
    expect(screen.getAllByRole("status")).toHaveLength(1);
    expect(screen.getByRole("status").textContent).toBe("Files you add now won’t be kept after a restart.");
  });

  it("says in one line when what is parked now can't be kept, and only then", async () => {
    // The tester's addition to KD-057.
    const line = "Files you add now won’t be kept after a restart.";
    const { core } = shelfCore({ ...FULL, notKept: true });
    const { unmount } = render(<ShelfWidget size="L" core={core} />);
    await settle();
    expect(screen.getByRole("status").textContent).toBe(line);
    unmount();
    const medium = render(<ShelfWidget size="M" core={core} />);
    await settle();
    expect(screen.getByRole("status").textContent).toBe(line);
    medium.unmount();
    // S has room for the count only: the line is its name and tooltip.
    const small = render(<ShelfWidget size="S" core={core} />);
    await settle();
    expect(screen.getByRole("group", { name: `File shelf, 2 files. ${line}` }).getAttribute("title")).toBe(line);
    small.unmount();
    const flyout = render(<ShelfPanel core={core} />);
    await settle();
    expect(screen.getByRole("status").textContent).toBe(line);
    flyout.unmount();
    // Kept as usual: no line anywhere.
    const kept = shelfCore();
    render(<ShelfWidget size="L" core={kept.core} />);
    await settle();
    expect(screen.queryByRole("status")).toBeNull();
    expect(line).not.toMatch(/[!\u2014]|seamless|unlock|elevate/i);
  });

  it("the dock's tile reads again when it is pressed", async () => {
    const { core } = shelfCore();
    const open = vi.fn();
    render(<ShelfDockTile core={core} frame={frame} onOpen={open} />);
    await settle();
    expect(core.read).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button"));
    await settle();
    expect(core.read).toHaveBeenCalledTimes(2);
    expect(open).toHaveBeenCalledTimes(1);
  });

  it("parks files dropped on its own face, and leaves a drop anywhere else alone", async () => {
    // The paths never pass through the page: the core holds them, and
    // the shelf under the drop only says it takes them.
    const { core } = shelfCore();
    let drop: ((x: number, y: number) => void) | undefined;
    const takeDropped = vi.fn();
    const withDrops = {
      ...core,
      dropped: (hear: (x: number, y: number) => void) => {
        drop = hear;
        return Promise.resolve(() => undefined);
      },
      takeDropped,
    };
    const box = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function place(this: HTMLElement) {
      return this.classList.contains("shelf-face") ? new DOMRect(100, 50, 344, 164) : new DOMRect();
    });
    render(<ShelfWidget size="M" core={withDrops} />);
    await settle();
    drop?.(20, 20);
    drop?.(100 + 344, 60);
    expect(takeDropped).not.toHaveBeenCalled();
    drop?.(200, 100);
    expect(takeDropped).toHaveBeenCalledTimes(1);
    box.mockRestore();
  });

  it("the dock's tile opens its flyout above itself, names itself as its opener, and takes a drop on it", async () => {
    const { core } = shelfCore();
    let drop: ((x: number, y: number) => void) | undefined;
    const openFlyout = vi.fn();
    const takeDropped = vi.fn();
    const withFlyout = {
      ...core,
      openFlyout,
      dropped: (hear: (x: number, y: number) => void) => {
        drop = hear;
        return Promise.resolve(() => undefined);
      },
      takeDropped,
    };
    // The dock's own frame marks the tile with the widget's id and its opener.
    const dockFrame: Frame = ({ label, onPress, opener, children }) => (
      <button type="button" aria-label={label} data-widget-id={7} data-opener={opener} onClick={onPress}>
        {children}
      </button>
    );
    const box = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function place(this: HTMLElement) {
      return this.getAttribute("data-widget-id") === "7" ? new DOMRect(600, 10, 96, 40) : new DOMRect();
    });
    render(<ShelfDockTile core={withFlyout} frame={dockFrame} tileId={7} />);
    await settle();
    const tile = screen.getByRole("button", { name: "File shelf, 2 files" });
    expect(tile.getAttribute("data-opener")).toBe("shelf");
    fireEvent.click(tile);
    expect(openFlyout).toHaveBeenCalledWith({ x: 600, y: 10, width: 96, height: 40 }, false);
    // It read again on the press, as before.
    expect(core.read).toHaveBeenCalledTimes(2);
    drop?.(10, 10);
    expect(takeDropped).not.toHaveBeenCalled();
    drop?.(640, 30);
    expect(takeDropped).toHaveBeenCalledTimes(1);
    box.mockRestore();
  });

  it("a shelf with no core behind it shows as empty", async () => {
    render(<ShelfWidget size="L" core={NO_SHELF} />);
    await settle();
    expect(screen.getByRole("group", { name: "File shelf, No files" })).toBeTruthy();
  });

  it("the flyout removes one link and clears all through the core", async () => {
    const { core } = shelfCore();
    render(<ShelfPanel core={core} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: /Remove Pitch deck v3\.pdf/ }));
    expect(core.remove).toHaveBeenCalledWith("C:\\Downloads\\Pitch deck v3.pdf");
    fireEvent.click(screen.getByRole("button", { name: /Clear all/ }));
    expect(core.clearAll).toHaveBeenCalledTimes(1);
  });
});
