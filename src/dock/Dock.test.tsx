import { readFileSync } from "node:fs";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PxRect, DockCore, DockPlacement } from "../ipc/core";
import { sampleDock } from "../library/sample";
import { Dock } from "./Dock";

const placed: DockPlacement = {
  edge: "bottom",
  size: "m",
  reserve: true,
  corners: "rounded",
  radiusPx: 24,
  glassPx: 62,
  gapPx: 8,
  grownPx: 0,
  movePx: 0,
  windowWidthPx: 0,
  windowHeightPx: 0,
  hidden: false,
  changing: false,
};

function fakeCore() {
  let listener: ((placement: DockPlacement) => void) | undefined;
  let pulseListener: (() => void) | undefined;
  const stopPulse = vi.fn(() => {
    pulseListener = undefined;
  });
  const core = {
    getPlacement: vi.fn(() => Promise.resolve<DockPlacement>(placed)),
    onPlacement: vi.fn((next: (placement: DockPlacement) => void) => {
      listener = next;
      return Promise.resolve(() => {
        listener = undefined;
      });
    }),
    ready: vi.fn(() => Promise.resolve(true)),
    settled: vi.fn(() => Promise.resolve()),
    slid: vi.fn<(hidden: boolean) => Promise<void>>(() => Promise.resolve()),
    openMenu: vi.fn<(keyboard: boolean) => Promise<void>>(() => Promise.resolve()),
    setActive: vi.fn<(active: boolean) => Promise<void>>(() => Promise.resolve()),
    setRaised: vi.fn<(lifted: boolean, icons: PxRect[]) => Promise<void>>(() => Promise.resolve()),
    reportHoverFrame: vi.fn<(latencyUs: number) => Promise<void>>(() => Promise.resolve()),
    reportMotion: vi.fn(() => Promise.resolve()),
    reportTray: vi.fn(() => Promise.resolve()),
    onPulse: vi.fn((next: () => void) => {
      pulseListener = next;
      return Promise.resolve(stopPulse);
    }),
    onFocusApps: vi.fn(() => Promise.resolve(() => undefined)),
    onKeysToDock: vi.fn(() => Promise.resolve(() => undefined)),
    getApps: vi.fn(() => Promise.resolve([])),
    onApps: vi.fn(() => Promise.resolve(() => undefined)),
    getAppIcons: vi.fn(() => Promise.resolve([])),
    onAppIcons: vi.fn(() => Promise.resolve(() => undefined)),
    dockPressed: vi.fn<DockCore["dockPressed"]>(() => Promise.resolve()),
    returnKeyboard: vi.fn(() => Promise.resolve()),
    keysOn: vi.fn<DockCore["keysOn"]>(() => Promise.resolve()),
    clickApp: vi.fn(() => Promise.resolve()),
    openAppMenu: vi.fn(() => Promise.resolve()),
    openMoreApps: vi.fn(() => Promise.resolve()),
    reportBehind: vi.fn(() => Promise.resolve()),
    openStart: vi.fn(() => Promise.resolve()),
    showDesktop: vi.fn(() => Promise.resolve()),
    openSearch: vi.fn(() => Promise.resolve()),
    showPreview: vi.fn<(key: string, anchor: PxRect) => Promise<void>>(() => Promise.resolve()),
    hidePreview: vi.fn(() => Promise.resolve()),
    showTooltip: vi.fn<(key: string, anchor: PxRect) => Promise<void>>(() => Promise.resolve()),
    hideTooltip: vi.fn(() => Promise.resolve()),
    getDragThreshold: vi.fn(() => Promise.resolve(4)),
    dragStarted: vi.fn(() => Promise.resolve()),
    dragApp: vi.fn(() => Promise.resolve()),
    dragOutside: vi.fn(() => Promise.resolve()),
    onDragEscape: vi.fn(() => Promise.resolve(() => undefined)),
  } satisfies DockCore;
  return {
    core,
    emit: (placement: DockPlacement) => listener?.(placement),
    pulse: () => pulseListener?.(),
    stopPulse,
  };
}

describe("Dock", () => {
  beforeEach(() => {
    vi.useFakeTimers({
      toFake: ["requestAnimationFrame", "cancelAnimationFrame"],
    });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("is a named landmark whose apps, not the landmark, take focus", () => {
    render(<Dock core={fakeCore().core} />);
    const dock = screen.getByRole("navigation", { name: "Kaleo Dock" });
    // A focusable landmark is the first Tab stop, and a screen reader then
    // reads only "Kaleo Dock". The Start button and apps are the stops.
    expect(dock.hasAttribute("tabindex")).toBe(false);
    expect(screen.getByRole("button", { name: "Start" }).tabIndex).toBe(0);
  });

  it("opens the dock menu from the Start button by keyboard", () => {
    const { core } = fakeCore();
    render(<Dock core={core} />);
    const start = screen.getByRole("button", { name: "Start" });
    fireEvent.keyDown(start, { key: "ContextMenu" });
    fireEvent.keyDown(start, { key: "F10", shiftKey: true });
    expect(core.openMenu).toHaveBeenCalledTimes(2);
  });

  it("sends the keyboard on with F6, and back with Shift+F6", () => {
    const { core } = fakeCore();
    render(<Dock core={core} />);
    const start = screen.getByRole("button", { name: "Start" });
    // Chromium has a use for F6 of its own.
    expect(fireEvent.keyDown(start, { key: "F6" })).toBe(false);
    fireEvent.keyDown(start, { key: "F6", shiftKey: true });
    expect(core.keysOn.mock.calls).toEqual([
      ["dock", false],
      ["dock", true],
    ]);
  });

  it("keeps Tab on the dock: at Show desktop and at Start it stays, and never lands on nothing", () => {
    const { core } = fakeCore();
    render(<Dock core={core} />);
    const start = screen.getByRole("button", { name: "Start" });
    const strip = screen.getByRole("button", { name: "Show desktop" });
    // False: the browser's own Tab, which would leave the page, is not done.
    expect(fireEvent.keyDown(start, { key: "Tab" })).toBe(true);
    expect(fireEvent.keyDown(start, { key: "Tab", shiftKey: true })).toBe(false);
    expect(fireEvent.keyDown(strip, { key: "Tab" })).toBe(false);
    expect(fireEvent.keyDown(strip, { key: "Tab", shiftKey: true })).toBe(true);
  });

  it("hears its keys with the focus on nothing", () => {
    const { core } = fakeCore();
    const { unmount } = render(<Dock core={core} />);
    expect(document.activeElement).toBe(document.body);
    fireEvent.keyDown(document.body, { key: "F6", shiftKey: true });
    expect(core.keysOn.mock.calls).toEqual([["dock", true]]);
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(core.returnKeyboard).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(document.body, { key: "Tab" });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Start" }));
    // Once each, not also as a key on what has the focus.
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "F6" });
    expect(core.keysOn).toHaveBeenCalledTimes(2);
    unmount();
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(core.returnKeyboard).toHaveBeenCalledTimes(1);
  });

  it("gives the keyboard back with Esc from a widget's tile and from Show desktop", async () => {
    const { core } = fakeCore();
    render(<Dock core={core} widgets={sampleDock("uuid", { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false })} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(50);
    });
    const tile = document.querySelector<HTMLElement>(".dock-w");
    for (const [at, one] of [tile, screen.getByRole("button", { name: "Show desktop" })].entries()) {
      if (!one) throw new Error("no tile");
      one.focus();
      fireEvent.keyDown(one, { key: "Escape" });
      expect(core.returnKeyboard).toHaveBeenCalledTimes(at + 1);
      expect(document.activeElement).toBe(document.body);
    }
    // The apps answer it themselves: once, not twice.
    fireEvent.keyDown(screen.getByRole("button", { name: "Start" }), { key: "Escape" });
    expect(core.returnKeyboard).toHaveBeenCalledTimes(3);
  });

  it("tells the core once a frame is drawn", async () => {
    const { core } = fakeCore();
    render(<Dock core={core} />);
    expect(core.ready).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersToNextFrame();
      vi.advanceTimersToNextFrame();
    });
    expect(core.ready).toHaveBeenCalledTimes(1);
    await act(async () => {
      await Promise.resolve();
      vi.advanceTimersToNextFrame();
      vi.advanceTimersToNextFrame();
    });
    expect(core.ready).toHaveBeenCalledTimes(1);
  });

  it("draws again until the core counts the dock as on screen", async () => {
    const { core } = fakeCore();
    core.ready.mockResolvedValueOnce(false).mockResolvedValueOnce(false);
    render(<Dock core={core} />);
    for (const calls of [1, 2, 3, 3]) {
      await act(async () => {
        vi.advanceTimersToNextFrame();
        vi.advanceTimersToNextFrame();
        await Promise.resolve();
      });
      expect(core.ready).toHaveBeenCalledTimes(calls);
    }
  });

  it("opens the dock menu on right-click, the Menu key and Shift+F10", () => {
    const { core } = fakeCore();
    render(<Dock core={core} />);
    const dock = screen.getByRole("navigation");
    fireEvent.contextMenu(dock);
    fireEvent.keyDown(dock, { key: "ContextMenu" });
    fireEvent.keyDown(dock, { key: "F10", shiftKey: true });
    fireEvent.keyDown(dock, { key: "F10" });
    expect(core.openMenu.mock.calls).toEqual([[false], [true], [true]]);
  });

  it("closes an open menu on a left or middle press, not on the right-click that opens one", () => {
    const { core } = fakeCore();
    render(<Dock core={core} />);
    const dock = screen.getByRole("navigation");
    fireEvent.pointerDown(dock, { button: 0 });
    fireEvent.pointerDown(dock, { button: 1 });
    fireEvent.pointerDown(dock, { button: 2 });
    expect(core.dockPressed.mock.calls).toEqual([
      [false, null],
      [false, null],
    ]);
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

  it("tells the core while a drag lifts something above the glass, until it has landed", async () => {
    vi.useFakeTimers();
    try {
      const { core } = fakeCore();
      render(<Dock core={core} />);
      const dock = screen.getByRole("navigation");
      const tile = document.createElement("span");
      dock.append(tile);
      tile.dataset.dragging = "";
      await act(() => Promise.resolve());
      expect(core.setRaised.mock.calls).toEqual([[true, []]]);
      delete tile.dataset.dragging;
      await act(() => Promise.resolve());
      expect(core.setRaised).toHaveBeenCalledTimes(1);
      act(() => {
        vi.advanceTimersByTime(250);
      });
      expect(core.setRaised.mock.calls).toEqual([
        [true, []],
        [false, []],
      ]);
    } finally {
      vi.useRealTimers();
    }
  });

  it("reports how long a hover took to reach its first frame, once per arrival", () => {
    const { core } = fakeCore();
    const { container } = render(<Dock core={core} />);
    const band = container.querySelector(".dock-band");
    if (!band) throw new Error("no dock band");
    fireEvent.pointerEnter(band);
    act(() => {
      vi.advanceTimersToNextFrame();
    });
    expect(core.reportHoverFrame).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersToNextFrame();
    });
    expect(core.reportHoverFrame).toHaveBeenCalledTimes(1);
    const [us] = core.reportHoverFrame.mock.calls[0] ?? [];
    expect(Number.isInteger(us)).toBe(true);
    expect(us).toBeGreaterThanOrEqual(0);
  });

  it("shows the hover probe only in the measurement build", () => {
    const { container, rerender } = render(<Dock core={fakeCore().core} />);
    expect(container.querySelector(".dock-probe")).toBeNull();
    rerender(<Dock core={fakeCore().core} probe />);
    expect(container.querySelector(".dock-probe")).not.toBeNull();
  });

  it("takes its corners from the core at once, and Slight squares the tiles with them", async () => {
    const { core, emit } = fakeCore();
    const { container } = render(<Dock core={core} />);
    const glass = screen.getByRole("navigation", { name: "Kaleo Dock" });
    const band = container.querySelector(".dock-band");
    await act(async () => Promise.resolve());
    expect([glass.style.borderRadius, band?.getAttribute("data-corners")]).toEqual(["24px", "rounded"]);
    act(() => {
      emit({ ...placed, corners: "slight", radiusPx: 12 });
    });
    expect([glass.style.borderRadius, band?.getAttribute("data-corners")]).toEqual(["12px", "slight"]);
    // Every tile's own corners give way to that one value, on each edge.
    expect(readFileSync("src/dock/Dock.css", "utf8")).toMatch(
      /\[data-corners="slight"\] \{\s*--dock-tile-corner: 10px;/,
    );
    const tiles = [readFileSync("src/tray/Tray.css", "utf8"), readFileSync("src/dock/DockWidgets.css", "utf8")].join();
    for (const own of [14, 16, 20, 22])
      expect(tiles).toContain(`border-radius: var(--dock-tile-corner, ${String(own)}px);`);
  });

  it("follows placement and size changes from the core", async () => {
    const { core, emit } = fakeCore();
    const { container } = render(<Dock core={core} />);
    const band = () => container.querySelector(".dock-band");
    await act(async () => {
      await Promise.resolve();
    });
    expect(band()?.getAttribute("data-size")).toBe("m");
    act(() => {
      emit({ ...placed, edge: "top", size: "l" });
    });
    expect(band()?.getAttribute("data-edge")).toBe("top");
    expect(band()?.getAttribute("data-size")).toBe("l");
  });

  describe("when Keep windows clear of the dock is turned off", () => {
    const off: DockPlacement = {
      ...placed,
      reserve: false,
      gapPx: 20,
      movePx: -12,
    };

    async function mounted() {
      const fake = fakeCore();
      render(<Dock core={fake.core} />);
      await act(async () => {
        await Promise.resolve();
      });
      return { ...fake, glass: screen.getByRole("navigation") };
    }

    it("animates the glass up with a transform, then lets the core shrink the window", async () => {
      const finish = { onfinish: null as (() => void) | null, cancel: vi.fn() };
      const animate = vi.spyOn(Element.prototype, "animate").mockReturnValueOnce(finish as unknown as Animation);
      const { core, emit, glass } = await mounted();

      act(() => {
        emit(off);
      });
      expect(animate).toHaveBeenCalledTimes(1);
      expect(animate.mock.calls[0]?.[0]).toEqual([{ transform: "translateY(12px)" }, { transform: "none" }]);
      // While moving, anchored to the screen-edge side at the new 20 px gap.
      expect(glass.style.bottom).toBe("20px");

      act(() => {
        finish.onfinish?.();
      });
      // Arrived: anchored to the inner side, which stays put when the window
      // shrinks.
      expect(glass.style.top).toBe("0px");
      expect(core.settled).not.toHaveBeenCalled();
      act(() => {
        vi.advanceTimersToNextFrame();
        vi.advanceTimersToNextFrame();
      });
      expect(core.settled).toHaveBeenCalledTimes(1);
      animate.mockRestore();
    });

    it("jumps straight there with reduced motion", async () => {
      const animate = vi.spyOn(Element.prototype, "animate");
      const media = vi.spyOn(window, "matchMedia").mockImplementation(
        (query) =>
          ({
            matches: true,
            media: query,
            addEventListener: vi.fn(),
            removeEventListener: vi.fn(),
          }) as unknown as MediaQueryList,
      );
      const { core, emit } = await mounted();
      act(() => {
        emit(off);
      });
      act(() => {
        vi.advanceTimersToNextFrame();
        vi.advanceTimersToNextFrame();
        vi.advanceTimersToNextFrame();
      });
      expect(animate).not.toHaveBeenCalled();
      expect(core.settled).toHaveBeenCalledTimes(1);
      media.mockRestore();
      animate.mockRestore();
    });
  });

  describe("when the dock hides itself", () => {
    const floating: DockPlacement = { ...placed, reserve: false, gapPx: 20, grownPx: 16 };

    function fakeAnimation() {
      return { onfinish: null as (() => void) | null, cancel: vi.fn() };
    }

    async function mounted() {
      const fake = fakeCore();
      fake.core.getPlacement.mockResolvedValue(floating);
      render(<Dock core={fake.core} />);
      await act(async () => {
        await Promise.resolve();
      });
      return { ...fake, glass: screen.getByRole("navigation") };
    }

    function reducedMotion() {
      return vi.spyOn(window, "matchMedia").mockImplementation(
        (query) =>
          ({
            matches: true,
            media: query,
            addEventListener: vi.fn(),
            removeEventListener: vi.fn(),
          }) as unknown as MediaQueryList,
      );
    }

    it("slides the glass down past the edge on the close spring, then tells the core", async () => {
      const out = fakeAnimation();
      const { core, emit, glass } = await mounted();
      const animate = vi.spyOn(Element.prototype, "animate").mockReturnValueOnce(out as unknown as Animation);

      act(() => {
        emit({ ...floating, hidden: true });
      });
      expect(animate).toHaveBeenCalledTimes(1);
      expect(animate.mock.contexts[0]).toBe(glass);
      const [frames, timing] = animate.mock.calls[0] ?? [];
      expect(frames).toEqual([{ transform: "none" }, { transform: "translateY(82px)" }]);
      const { easing, duration } = timing as KeyframeAnimationOptions;
      expect(easing).toMatch(/^linear\(0, .*, 1\)$/);
      expect(duration).toBeGreaterThan(200);
      expect(duration).toBeLessThan(500);
      // At rest it stays out, and lets the pointer through to the band.
      expect(glass.style.transform).toBe("translateY(82px)");
      expect(glass.style.pointerEvents).toBe("none");

      expect(core.slid).not.toHaveBeenCalled();
      act(() => {
        out.onfinish?.();
      });
      act(() => {
        vi.advanceTimersToNextFrame();
        vi.advanceTimersToNextFrame();
      });
      expect(core.slid).toHaveBeenCalledExactlyOnceWith(true);
      animate.mockRestore();
    });

    it("slides back in on the open spring and tells the core again", async () => {
      const { core, emit, glass } = await mounted();
      const animate = vi.spyOn(Element.prototype, "animate");
      act(() => {
        emit({ ...floating, hidden: true });
      });
      const out = animate.mock.results[0]?.value as { onfinish: (() => void) | null };
      act(() => {
        out.onfinish?.();
        vi.advanceTimersToNextFrame();
        vi.advanceTimersToNextFrame();
      });
      animate.mockClear();

      act(() => {
        emit(floating);
      });
      const [frames, timing] = animate.mock.calls[0] ?? [];
      expect(frames).toEqual([{ transform: "translateY(82px)" }, { transform: "none" }]);
      // The open spring is softer than the close one: it takes longer.
      expect((timing as KeyframeAnimationOptions).duration).toBeGreaterThan(300);
      expect(glass.style.transform).toBe("");
      expect(glass.style.pointerEvents).toBe("");
      const back = animate.mock.results[0]?.value as { onfinish: (() => void) | null };
      act(() => {
        back.onfinish?.();
        vi.advanceTimersToNextFrame();
        vi.advanceTimersToNextFrame();
      });
      expect(core.slid.mock.calls).toEqual([[true], [false]]);
      animate.mockRestore();
    });

    it("slides each edge's way", async () => {
      const cases = [
        ["top", "translateY(-82px)"],
        ["left", "translateX(-82px)"],
        ["right", "translateX(82px)"],
      ] as const;
      for (const [edge, away] of cases) {
        const { emit, glass } = await mounted();
        const animate = vi.spyOn(Element.prototype, "animate");
        act(() => {
          emit({ ...floating, edge });
        });
        animate.mockClear();
        act(() => {
          emit({ ...floating, edge, hidden: true });
        });
        expect(animate.mock.calls[0]?.[0]).toEqual([{ transform: "none" }, { transform: away }]);
        expect(glass.style.transform).toBe(away);
        animate.mockRestore();
        cleanup();
      }
    });

    it("changes place on the dock's 240 ms curve: out past the old edge, in from the new one", async () => {
      const { core, emit, glass } = await mounted();
      const animate = vi.spyOn(Element.prototype, "animate");
      const land = (at: number) => {
        const slide = animate.mock.results[at]?.value as { onfinish: (() => void) | null };
        act(() => {
          slide.onfinish?.();
          vi.advanceTimersToNextFrame();
          vi.advanceTimersToNextFrame();
        });
      };
      const curve = { duration: 240, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)" };
      act(() => {
        emit({ ...floating, hidden: true, changing: true });
      });
      expect(animate).toHaveBeenLastCalledWith([{ transform: "none" }, { transform: "translateY(82px)" }], curve);
      land(0);
      expect(core.slid.mock.calls).toEqual([[true]]);
      // The core moves the window to the new edge, showing nothing: the
      // glass is drawn away past that edge, with no slide, and the core is
      // told once it has been.
      act(() => {
        emit({ ...floating, edge: "left", hidden: true, changing: true });
      });
      expect(animate).toHaveBeenCalledTimes(1);
      expect(glass.style.transform).toBe("translateX(-82px)");
      expect(core.slid.mock.calls).toEqual([[true]]);
      act(() => {
        vi.advanceTimersToNextFrame();
        vi.advanceTimersToNextFrame();
      });
      expect(core.slid.mock.calls).toEqual([[true], [true]]);
      act(() => {
        emit({ ...floating, edge: "left", changing: true });
      });
      expect(animate).toHaveBeenLastCalledWith([{ transform: "translateX(-82px)" }, { transform: "none" }], curve);
      expect(glass.style.transform).toBe("");
      land(1);
      expect(core.slid.mock.calls).toEqual([[true], [true], [false]]);
      // The flag going out is no slide.
      act(() => {
        emit({ ...floating, edge: "left" });
      });
      expect(animate).toHaveBeenCalledTimes(2);
      animate.mockRestore();
    });

    it("fades for a change of place with reduced motion", async () => {
      const media = reducedMotion();
      const { emit } = await mounted();
      const animate = vi.spyOn(Element.prototype, "animate");
      act(() => {
        emit({ ...floating, hidden: true, changing: true });
      });
      expect(animate.mock.calls[0]?.[0]).toEqual([{ opacity: "1" }, { opacity: "0" }]);
      animate.mockRestore();
      media.mockRestore();
    });

    it("turns round from where the glass is when it comes back mid-slide", async () => {
      const out = fakeAnimation();
      const { core, emit } = await mounted();
      const animate = vi.spyOn(Element.prototype, "animate").mockReturnValueOnce(out as unknown as Animation);
      const style = vi
        .spyOn(window, "getComputedStyle")
        .mockReturnValue({ transform: "matrix(1, 0, 0, 1, 0, 30)", opacity: "1" } as CSSStyleDeclaration);
      act(() => {
        emit({ ...floating, hidden: true });
      });
      act(() => {
        emit(floating);
      });
      expect(out.cancel).toHaveBeenCalledTimes(1);
      expect(animate.mock.calls[1]?.[0]).toEqual([{ transform: "matrix(1, 0, 0, 1, 0, 30)" }, { transform: "none" }]);
      // The slide out never finished, so only the way back is reported.
      const back = animate.mock.results[1]?.value as { onfinish: (() => void) | null };
      act(() => {
        out.onfinish?.();
        back.onfinish?.();
        vi.advanceTimersToNextFrame();
        vi.advanceTimersToNextFrame();
      });
      expect(core.slid.mock.calls).toEqual([[false]]);
      style.mockRestore();
      animate.mockRestore();
    });

    it("fades in place with reduced motion, then tells the core", async () => {
      const media = reducedMotion();
      const { core, emit, glass } = await mounted();
      const animate = vi.spyOn(Element.prototype, "animate");
      act(() => {
        emit({ ...floating, hidden: true });
      });
      expect(animate.mock.calls[0]).toEqual([
        [{ opacity: "1" }, { opacity: "0" }],
        { duration: 150, easing: "linear" },
      ]);
      expect(glass.style.opacity).toBe("0");
      expect(glass.style.transform).toBe("");
      const fade = animate.mock.results[0]?.value as { onfinish: (() => void) | null };
      act(() => {
        fade.onfinish?.();
        vi.advanceTimersToNextFrame();
        vi.advanceTimersToNextFrame();
      });
      expect(core.slid).toHaveBeenCalledExactlyOnceWith(true);
      media.mockRestore();
      animate.mockRestore();
    });

    it("starts nothing while it stays hidden", async () => {
      const { core, emit } = await mounted();
      const animate = vi.spyOn(Element.prototype, "animate");
      act(() => {
        emit({ ...floating, hidden: true });
      });
      const out = animate.mock.results[0]?.value as { onfinish: (() => void) | null };
      act(() => {
        out.onfinish?.();
        vi.advanceTimersToNextFrame();
        vi.advanceTimersToNextFrame();
      });
      animate.mockClear();
      // The display changed while hidden: the glass waits further out, still.
      act(() => {
        emit({ ...floating, hidden: true, glassPx: 78, gapPx: 25 });
      });
      expect(animate).not.toHaveBeenCalled();
      expect(vi.getTimerCount()).toBe(0);
      expect(core.slid).toHaveBeenCalledTimes(1);
      animate.mockRestore();
    });

    it("tells the core when the pointer arrives at the edge", async () => {
      const { core } = await mounted();
      const band = document.querySelector(".dock-band");
      if (!band) throw new Error("no dock band");
      fireEvent.pointerEnter(band);
      fireEvent.pointerLeave(band);
      expect(core.setActive.mock.calls).toEqual([[true], [false]]);
    });
  });

  describe("second launch", () => {
    async function mountedForPulse() {
      const fake = fakeCore();
      const view = render(<Dock core={fake.core} />);
      await act(async () => {
        await Promise.resolve();
      });
      const band = view.container.querySelector(".dock-band");
      const glow = view.container.querySelector(".dock-glow");
      if (!band || !glow) throw new Error("no dock band or glow");
      return { ...fake, ...view, band, glow };
    }

    it("pulses the dock with a transform and a glow", async () => {
      const animate = vi.spyOn(Element.prototype, "animate");
      const { pulse, band, glow } = await mountedForPulse();
      animate.mockClear();
      act(() => {
        pulse();
      });
      const targets = animate.mock.contexts;
      expect(targets).toEqual([band, glow]);
      const [bandFrames, glowFrames] = animate.mock.calls.map((call) => call[0]);
      expect(bandFrames).toEqual([
        { transform: "scale(1)" },
        { transform: "scale(0.97)", offset: 0.35 },
        { transform: "scale(1)" },
      ]);
      expect(glowFrames).toEqual([{ opacity: 0 }, { opacity: 0.35, offset: 0.3 }, { opacity: 0 }]);
      for (const frames of [bandFrames, glowFrames]) {
        for (const frame of frames as Keyframe[]) {
          const animated = Object.keys(frame).filter((key) => key !== "offset");
          expect(animated.every((key) => key === "transform" || key === "opacity")).toBe(true);
        }
      }
      animate.mockRestore();
    });

    it("only glows with reduced motion", async () => {
      const animate = vi.spyOn(Element.prototype, "animate");
      const media = vi.spyOn(window, "matchMedia").mockImplementation(
        (query) =>
          ({
            matches: true,
            media: query,
            addEventListener: vi.fn(),
            removeEventListener: vi.fn(),
          }) as unknown as MediaQueryList,
      );
      const { pulse, glow } = await mountedForPulse();
      animate.mockClear();
      act(() => {
        pulse();
      });
      expect(animate.mock.contexts).toEqual([glow]);
      media.mockRestore();
      animate.mockRestore();
    });

    it("stops listening when the dock goes away", async () => {
      const { core, stopPulse, unmount } = await mountedForPulse();
      expect(core.onPulse).toHaveBeenCalledTimes(1);
      expect(stopPulse).not.toHaveBeenCalled();
      unmount();
      expect(stopPulse).toHaveBeenCalledTimes(1);
    });
  });
});
