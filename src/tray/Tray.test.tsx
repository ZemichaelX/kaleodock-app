import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MirroredIcon, PanelView, PxRect, TrayCore, TrayTile, TrayView } from "../ipc/core";
import { ClockTile, Tray, batteryLabel, batteryLevel, clockStatus, wifiLabel } from "./Tray";
import type { ClockStatus } from "./Tray";
import { withShown } from "./useTileOrder";
import { TOOLTIP_DWELL_MS } from "../dock/usePreviewTrigger";
import { fakeIconCore } from "../test/fakeIcons";
import { bellLabel } from "../notifications/BellIcon";
import type { Bell } from "../notifications/types";

/** The hero desk in Figma: 82% on battery, home Wi-Fi, speakers at 64%. */
const desk: TrayView = {
  battery: { percent: 82, charging: false, plugged: false },
  wifi: { state: "connected", name: "Home", bars: 4 },
  sound: { volume: 64, muted: false, headphones: false },
  clock: { locale: "en-GB", hour12: false, seconds: false },
  week: { firstDay: 0, firstWeek: 2 },
  quiet: { on: false, windows: true, pending: false },
  order: ["battery", "wifi", "sound", "clock"],
};

function fakeCore(initial: TrayView | null = desk, icons: MirroredIcon[] | null = []) {
  const iconFake = fakeIconCore(icons);
  let listener: ((next: TrayView) => void) | undefined;
  let panelListener: ((next: PanelView | null) => void) | undefined;
  const core = {
    ...iconFake.core,
    getTray: vi.fn(() => Promise.resolve(initial)),
    onTray: vi.fn((next: (tray: TrayView) => void) => {
      listener = next;
      return Promise.resolve(() => {
        listener = undefined;
      });
    }),
    setVolume: vi.fn<(percent: number) => Promise<void>>(() => Promise.resolve()),
    setMuted: vi.fn<(muted: boolean) => Promise<void>>(() => Promise.resolve()),
    openTile: vi.fn<(tile: TrayTile, anchor: PxRect, keyboard: boolean) => Promise<void>>(() => Promise.resolve()),
    getPanel: vi.fn(() => Promise.resolve<PanelView | null>(null)),
    onPanel: vi.fn((next: (panel: PanelView | null) => void) => {
      panelListener = next;
      return Promise.resolve(() => {
        panelListener = undefined;
      });
    }),
    openClockMenu: vi.fn<(anchor: PxRect, keyboard: boolean) => Promise<void>>(() => Promise.resolve()),
    showTooltip: vi.fn<(tile: TrayTile, anchor: PxRect) => Promise<void>>(() => Promise.resolve()),
    hideTooltip: vi.fn<() => Promise<void>>(() => Promise.resolve()),
    setTrayOrder: vi.fn<(order: TrayTile[]) => Promise<void>>(() => Promise.resolve()),
    showIconTooltip: vi.fn<(id: number, anchor: PxRect) => Promise<void>>(() => Promise.resolve()),
    openHiddenIcons: vi.fn<TrayCore["openHiddenIcons"]>(() => Promise.resolve()),
  } satisfies TrayCore;
  return {
    core,
    emit: (next: TrayView) => listener?.(next),
    emitPanel: (next: PanelView | null) => panelListener?.(next),
    emitIcons: iconFake.emitIcons,
    emitDrag: iconFake.emitDrag,
  };
}

async function mounted(initial: TrayView | null = desk, icons: MirroredIcon[] | null = []) {
  const fake = fakeCore(initial, icons);
  const view = render(<Tray core={fake.core} />);
  await act(async () => {
    await Promise.resolve();
  });
  return { ...fake, ...view };
}

describe("Tray", () => {
  it("shows each tile the PC has, then the clock", async () => {
    await mounted();
    const group = screen.getByRole("group", { name: "System" });
    const labels = [...group.querySelectorAll("button.tile, .tile-sound")].map(
      (tile) => tile.getAttribute("aria-label") ?? tile.className,
    );
    expect(labels[0]).toBe("Battery 82%");
    expect(labels[1]).toBe("Wi-Fi, connected to Home");
    expect(labels[2]).toContain("tile-sound");
    expect(screen.getByText("Home")).toBeTruthy();
    expect(screen.getByText("82%")).toBeTruthy();
  });

  it("leaves out what the PC doesn't have; the clock never goes", async () => {
    await mounted({ ...desk, battery: null, wifi: null, sound: null });
    expect(screen.queryByLabelText(/Battery/)).toBeNull();
    expect(screen.queryByLabelText(/Wi-Fi/)).toBeNull();
    expect(screen.queryByRole("slider")).toBeNull();
    expect(document.querySelector(".tile-clock")).toBeTruthy();
  });

  it("draws nothing until the core has read the tray", async () => {
    const { container } = await mounted(null);
    expect(container.innerHTML).toBe("");
  });

  it("follows the core's changes", async () => {
    const { emit } = await mounted();
    act(() => {
      emit({ ...desk, battery: { percent: 21, charging: true, plugged: true } });
    });
    const battery = screen.getByLabelText("Battery 21%, charging");
    expect(battery.dataset.level).toBe("low");
    expect(battery.dataset.moving).toBe("");
    expect(battery.querySelector(".battery-lens [data-icon=\"lightning\"]")).toBeTruthy();
    expect(battery.querySelector(".glyph-battery")?.getAttribute("data-icon")).toBe("battery-charging");
  });

  it("keeps the liquid still when plugged in at 100%", async () => {
    await mounted({ ...desk, battery: { percent: 100, charging: false, plugged: true } });
    const battery = screen.getByLabelText("Battery 100%, plugged in");
    expect(battery.dataset.moving).toBeUndefined();
  });

  it("opens the Control Center over the tile, with the keyboard when Enter made the click", async () => {
    const { core } = await mounted();
    fireEvent.click(screen.getByLabelText("Battery 82%"), { detail: 1 });
    fireEvent.click(screen.getByLabelText("Wi-Fi, connected to Home"), { detail: 0 });
    expect(core.openTile.mock.calls.map(([tile, , keyboard]) => [tile, keyboard])).toEqual([
      ["battery", false],
      ["wifi", true],
    ]);
    const anchor = core.openTile.mock.calls[0]?.[1];
    expect(anchor && Object.keys(anchor).sort()).toEqual(["height", "width", "x", "y"]);
  });

  it("opens it from the sound tile's own padding and Enter on the volume, not from mute", async () => {
    const { core } = await mounted();
    const tile = document.querySelector<HTMLElement>(".tile-sound");
    if (!tile) throw new Error("no sound tile");
    fireEvent.click(screen.getByRole("button", { name: "Mute speakers" }));
    expect(core.openTile).not.toHaveBeenCalled();
    fireEvent.click(tile, { detail: 1 });
    fireEvent.keyDown(screen.getByRole("slider", { name: "Speakers volume" }), { key: "Enter" });
    expect(core.openTile.mock.calls.map(([name, , keyboard]) => [name, keyboard])).toEqual([
      ["sound", false],
      ["sound", true],
    ]);
  });

  it("shows Panel = Open on the tile whose panel is on screen", async () => {
    const { emitPanel } = await mounted();
    const wifi = screen.getByLabelText("Wi-Fi, connected to Home");
    expect(wifi.dataset.panel).toBeUndefined();
    act(() => {
      emitPanel({
        seq: 1,
        kind: "control",
        tile: "wifi",
        keyboard: false,
        look: { dark: false, guard: 0 },
        edge: "bottom",
        stage: "show",
      });
    });
    expect(wifi.dataset.panel).toBe("open");
    expect(wifi.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByLabelText("Battery 82%").dataset.panel).toBeUndefined();
    act(() => {
      emitPanel({ seq: 1, kind: "control", tile: "wifi", keyboard: false, look: { dark: false, guard: 0 }, edge: "bottom", stage: "leave" });
    });
    // Closed as soon as its panel starts to fade out.
    expect(wifi.dataset.panel).toBeUndefined();
    act(() => {
      emitPanel(null);
    });
    expect(wifi.dataset.panel).toBeUndefined();
  });

  it("sets the volume by wheel and keys, in 2% steps", async () => {
    const { core } = await mounted();
    const slider = screen.getByRole("slider", { name: "Speakers volume" });
    expect(slider.getAttribute("aria-valuenow")).toBe("64");
    fireEvent.wheel(slider, { deltaY: -100 });
    fireEvent.wheel(slider, { deltaY: 100 });
    fireEvent.keyDown(slider, { key: "ArrowRight" });
    fireEvent.keyDown(slider, { key: "End" });
    expect(core.setVolume.mock.calls).toEqual([[66], [62], [66], [100]]);
  });

  it("mutes and unmutes from the speaker", async () => {
    const { core, emit } = await mounted();
    fireEvent.click(screen.getByRole("button", { name: "Mute speakers" }));
    expect(core.setMuted).toHaveBeenCalledWith(true);
    act(() => {
      emit({ ...desk, sound: { volume: 64, muted: true, headphones: true } });
    });
    expect(screen.getByRole("button", { name: "Unmute headphones" }).getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByRole("slider").getAttribute("aria-valuetext")).toBe("64%, muted");
  });

  // Down to its sign, with no slider: the one tile of the row that did
  // something else than its neighbours on a click (KD-602).
  describe.each([
    ["as icons", "bottom", true],
    ["on the left edge", "left", false],
    ["on the right edge", "right", false],
  ])("the sound's sign alone, %s", (_, edge, icons) => {
    let sheet: HTMLStyleElement;
    beforeEach(() => {
      sheet = document.head.appendChild(document.createElement("style"));
      sheet.textContent = readFileSync("src/tray/Tray.css", "utf8");
    });
    afterEach(() => {
      sheet.remove();
    });

    async function alone(sound = desk.sound) {
      const fake = fakeCore({ ...desk, sound });
      const view = render(
        <div className="dock-band" data-edge={edge}>
          <Tray core={fake.core} side={edge !== "bottom"} />
        </div>,
      );
      await act(async () => {
        await Promise.resolve();
      });
      const tray = view.container.querySelector<HTMLElement>(".tray");
      const tile = view.container.querySelector<HTMLElement>(".tile-sound");
      if (!tray || !tile) throw new Error("no sound tile");
      if (icons) tray.dataset.layout = "icon";
      expect(within(tile).queryByRole("slider")).toBeNull();
      // Exactly one thing to press, and it isn't the mute.
      return { ...fake, ...view, tile, sign: within(tile).getByRole("button") };
    }

    it("opens its panel on a click, and mutes nothing", async () => {
      const { core, sign } = await alone();
      fireEvent.click(sign, { detail: 1 });
      expect(core.openTile.mock.calls.map(([tile, , keyboard]) => [tile, keyboard])).toEqual([["sound", false]]);
      expect(core.setMuted).not.toHaveBeenCalled();
    });

    it("opens it on Enter and Space too, with the keyboard", async () => {
      const { core, sign } = await alone();
      // What a browser makes of either key on a button.
      fireEvent.click(sign, { detail: 0 });
      expect(core.openTile.mock.calls.map(([tile, , keyboard]) => [tile, keyboard])).toEqual([["sound", true]]);
      expect(core.setMuted).not.toHaveBeenCalled();
    });

    it("mutes and unmutes on the middle button, and on no other", async () => {
      const { core, sign, emit } = await alone();
      const press = (button: number) => fireEvent(sign, new MouseEvent("auxclick", { bubbles: true, cancelable: true, button }));
      press(2);
      expect(core.setMuted).not.toHaveBeenCalled();
      press(1);
      act(() => {
        emit({ ...desk, sound: { volume: 64, muted: true, headphones: false } });
      });
      press(1);
      expect(core.setMuted.mock.calls).toEqual([[true], [false]]);
      expect(core.openTile).not.toHaveBeenCalled();
      // The page must not begin to scroll under the wheel's press.
      expect(fireEvent.mouseDown(sign, { button: 1 })).toBe(false);
    });

    it("is read as what it shows, and as open while its panel is", async () => {
      const { sign, emit, emitPanel } = await alone();
      expect(sign.getAttribute("aria-label")).toBe("Speakers, 64%");
      expect(sign.getAttribute("aria-expanded")).toBe("false");
      act(() => {
        emit({ ...desk, sound: { volume: 30, muted: true, headphones: true } });
        emitPanel({
          seq: 1,
          kind: "control",
          tile: "sound",
          keyboard: false,
          look: { dark: false, guard: 0 },
          edge: "bottom",
          stage: "show",
        });
      });
      expect(sign.getAttribute("aria-label")).toBe("Headphones, 30%, muted");
      expect(sign.getAttribute("aria-expanded")).toBe("true");
    });

    it("still changes the volume by the wheel", async () => {
      const { core, sign } = await alone();
      fireEvent.wheel(sign, { deltaY: -100 });
      expect(core.setVolume.mock.calls).toEqual([[66]]);
    });
  });

  it("keeps the mute and the slider, and nothing else to press, where the slider shows", async () => {
    const sheet = document.head.appendChild(document.createElement("style"));
    sheet.textContent = readFileSync("src/tray/Tray.css", "utf8");
    const { core, container } = await mounted();
    const tile = container.querySelector<HTMLElement>(".tile-sound");
    if (!tile) throw new Error("no sound tile");
    const mute = within(tile).getByRole("button");
    expect(mute.getAttribute("aria-label")).toBe("Mute speakers");
    expect(within(tile).getByRole("slider")).toBeTruthy();
    fireEvent(mute, new MouseEvent("auxclick", { bubbles: true, button: 1 }));
    expect(core.setMuted).not.toHaveBeenCalled();
    sheet.remove();
  });

  it("opens the clock's menu on a right-click or the menu key", async () => {
    const { core } = await mounted();
    const clock = document.querySelector(".tile-clock");
    if (!clock) throw new Error("no clock");
    fireEvent.contextMenu(clock);
    fireEvent.keyDown(clock, { key: "ContextMenu" });
    expect(core.openClockMenu.mock.calls.map((call) => call[1])).toEqual([false, true]);
  });

  it("ticks on the minute, or on the second with seconds on", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 11, 5, 21, 27, 8, 500));
    try {
      const { emit } = await mounted();
      const time = () => document.querySelector(".clock-time")?.textContent;
      expect(time()).toBe("21:27");
      act(() => {
        emit({ ...desk, clock: { ...desk.clock, seconds: true } });
      });
      expect(time()).toBe("21:27:08");
      act(() => {
        vi.advanceTimersByTime(600);
      });
      expect(time()).toBe("21:27:09");
      expect(document.querySelector(".clock-day")?.textContent).toBe("Sat");
      expect(document.querySelector(".clock-line")?.textContent).toBe("5 Dec");
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("tile words", () => {
  it("colours the battery at Figma's thresholds", () => {
    expect(batteryLevel(100)).toBe("charge");
    expect(batteryLevel(23)).toBe("charge");
    expect(batteryLevel(22)).toBe("low");
    expect(batteryLevel(9)).toBe("low");
    expect(batteryLevel(8)).toBe("critical");
  });

  it("names every state for Narrator", () => {
    expect(batteryLabel({ percent: 64, charging: true, plugged: true })).toBe("Battery 64%, charging");
    expect(wifiLabel({ state: "off" })).toBe("Wi-Fi off");
    expect(wifiLabel({ state: "connecting" })).toBe("Wi-Fi, connecting");
    expect(wifiLabel({ state: "connected", name: "", bars: 2 })).toBe("Wi-Fi, connected");
    expect(wifiLabel({ state: "wired", link: "internet" })).toBe("Ethernet, connected");
    expect(wifiLabel({ state: "wired", link: "local" })).toBe("Ethernet, no internet");
    expect(wifiLabel({ state: "wired", link: "none" })).toBe("Ethernet, not connected");
    expect(wifiLabel({ state: "online", cellular: true })).toBe("Cellular, connected");
    expect(wifiLabel({ state: "online", cellular: false })).toBe("Internet, connected");
  });

  it("shows the battery's and the sound's tooltips after a rest, and hides them", async () => {
    vi.useFakeTimers();
    try {
      const { core, container } = await mounted();
      const battery = container.querySelector(".tile-battery");
      const sound = container.querySelector(".tile-sound");
      if (!battery || !sound) throw new Error("tiles expected");
      fireEvent.pointerEnter(battery);
      act(() => {
        vi.advanceTimersByTime(399);
      });
      expect(core.showTooltip).not.toHaveBeenCalled();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(core.showTooltip.mock.calls[0]?.[0]).toBe("battery");
      fireEvent.pointerLeave(battery);
      expect(core.hideTooltip).toHaveBeenCalledTimes(1);
      fireEvent.pointerEnter(sound);
      fireEvent.pointerDown(sound);
      act(() => {
        vi.advanceTimersByTime(1000);
      });
      // Pressed before the rest: no tooltip.
      expect(core.showTooltip).toHaveBeenCalledTimes(1);
      // The Wi-Fi and clock tiles have none here.
      const wifi = container.querySelector(".tile-wifi");
      if (wifi) fireEvent.pointerEnter(wifi);
      act(() => {
        vi.advanceTimersByTime(1000);
      });
      expect(core.showTooltip).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("shows a wired connection with the router icon and its reach", async () => {
    const { container } = await mounted({ ...desk, wifi: { state: "wired", link: "local" } });
    const tile = container.querySelector(".tile-wifi");
    expect(tile?.getAttribute("data-state")).toBe("wired");
    expect(tile?.querySelector("[data-icon=\"router\"]")).not.toBeNull();
    expect(tile?.textContent).toBe("No internet");
  });
});

describe("The network tile online another way", () => {
  it("says so with the globe", async () => {
    const { container } = await mounted({ ...desk, wifi: { state: "online", cellular: true } });
    const tile = container.querySelector(".tile-wifi");
    expect(tile?.querySelector("[data-icon=\"globe\"]")).not.toBeNull();
    expect(tile?.textContent).toBe("Connected");
  });
});

describe("Tray tile order", () => {
  const tiles = (container: HTMLElement) =>
    Array.from(container.querySelectorAll<HTMLElement>("[data-tile]"), (tile) => tile.dataset.tile);

  /** jsdom has no layout: the tiles side by side with 8 px gaps. */
  function layOut(container: HTMLElement) {
    let left = 0;
    for (const tile of container.querySelectorAll<HTMLElement>("[data-tile]")) {
      const width = { battery: 80, wifi: 100, sound: 120, clock: 90 }[tile.dataset.tile ?? "clock"] ?? 90;
      const at = left;
      tile.getBoundingClientRect = () => new DOMRect(at, 0, width, 40);
      left += width + 8;
    }
  }

  const pointer = (x: number, buttons = 1) => ({ pointerId: 1, button: 0, buttons, clientX: x, clientY: 20 });

  beforeEach(() => {
    Element.prototype.setPointerCapture = vi.fn();
    Element.prototype.releasePointerCapture = vi.fn();
  });

  it("keeps a tile the PC lacks in its place, so it comes back there", () => {
    expect(withShown(["battery", "wifi", "sound", "clock"], ["battery", "clock", "wifi"])).toEqual([
      "battery",
      "clock",
      "sound",
      "wifi",
    ]);
    expect(withShown(["clock", "battery", "wifi", "sound"], ["wifi", "clock", "sound"])).toEqual([
      "wifi",
      "battery",
      "clock",
      "sound",
    ]);
  });

  it("draws the tiles in the saved order", async () => {
    const { container } = await mounted({ ...desk, order: ["clock", "sound", "battery", "wifi"] });
    expect(tiles(container)).toEqual(["clock", "sound", "battery", "wifi"]);
  });

  it("moves the focused tile one place with Alt+Shift and an arrow, saves it and says where", async () => {
    const { core, container } = await mounted();
    const battery = screen.getByRole("button", { name: "Battery 82%" });
    battery.focus();
    fireEvent.keyDown(battery, { key: "ArrowRight", altKey: true, shiftKey: true });
    expect(tiles(container)).toEqual(["wifi", "battery", "sound", "clock"]);
    expect(core.setTrayOrder).toHaveBeenCalledWith(["wifi", "battery", "sound", "clock"]);
    expect(document.activeElement).toBe(battery);
    expect(screen.getByRole("status").textContent).toBe("Battery, moved to position 2 of 4");
    // On the volume slider the keys move the tile, not the volume.
    const slider = screen.getByRole("slider");
    slider.focus();
    fireEvent.keyDown(slider, { key: "ArrowLeft", altKey: true, shiftKey: true });
    expect(core.setVolume).not.toHaveBeenCalled();
    expect(core.setTrayOrder).toHaveBeenLastCalledWith(["wifi", "sound", "battery", "clock"]);
  });

  it("skips a tile the PC lacks when moving, and keeps its place", async () => {
    const { core } = await mounted({ ...desk, sound: null });
    const clock = screen.getByRole("button", { name: /\d:\d\d/ });
    clock.focus();
    fireEvent.keyDown(clock, { key: "ArrowLeft", altKey: true, shiftKey: true });
    expect(core.setTrayOrder).toHaveBeenCalledWith(["battery", "clock", "sound", "wifi"]);
    expect(screen.getByRole("status").textContent).toBe("Clock, moved to position 2 of 3");
  });

  it("drags a tile along the tray, slides the others, drops it there and is not also a click", async () => {
    const { core, container } = await mounted();
    layOut(container);
    const battery = screen.getByRole("button", { name: "Battery 82%" });
    fireEvent.pointerDown(battery, pointer(40));
    fireEvent.pointerMove(battery, pointer(42));
    expect(container.querySelector(".tray")?.hasAttribute("data-dragging")).toBe(false);
    fireEvent.pointerMove(battery, pointer(46));
    expect(core.hideTooltip).toHaveBeenCalled();
    fireEvent.pointerMove(battery, pointer(300));
    expect(battery.hasAttribute("data-dragging")).toBe(true);
    expect(battery.style.transform).toBe("translateX(260px)");
    // Wi-Fi and sound slide back by the battery's width and a gap.
    const wifi = container.querySelector<HTMLElement>('[data-tile="wifi"]');
    expect(wifi?.style.transform).toBe("translateX(-88px)");
    expect(container.querySelector<HTMLElement>('[data-tile="clock"]')?.style.transform).toBe("translateX(0px)");
    fireEvent.pointerUp(battery, pointer(300, 0));
    fireEvent.click(battery);
    expect(core.openTile).not.toHaveBeenCalled();
    expect(core.setTrayOrder).toHaveBeenCalledWith(["wifi", "sound", "battery", "clock"]);
    expect(tiles(container)).toEqual(["wifi", "sound", "battery", "clock"]);
    expect(battery.hasAttribute("data-dragging")).toBe(false);
    // The saved order coming back changes nothing.
    expect(screen.getByRole("status").textContent).toBe("Battery, moved to position 3 of 4");
  });

  it("leaves the volume slider's drag alone", async () => {
    const { core, container } = await mounted();
    layOut(container);
    const slider = screen.getByRole("slider");
    fireEvent.pointerDown(slider, pointer(250));
    fireEvent.pointerMove(slider, pointer(270));
    expect(container.querySelector(".tray")?.hasAttribute("data-dragging")).toBe(false);
    fireEvent.pointerUp(slider, pointer(270, 0));
    expect(core.setTrayOrder).not.toHaveBeenCalled();
  });
});

describe("Tray.css", () => {
  const css = readFileSync("src/tray/Tray.css", "utf8");

  it("animates only transform", () => {
    const keyframes = css.match(/@keyframes[^{]+\{[\s\S]*?\n\}/g) ?? [];
    expect(keyframes.length).toBeGreaterThan(0);
    for (const block of keyframes) {
      const properties = [...block.matchAll(/^\s+([a-z-]+):/gm)].map((match) => match[1]);
      expect(properties.every((property) => property === "transform" || property === "opacity")).toBe(true);
    }
  });

  it("lifts a dragged tile 12 px off the dock with the glass's drop shadow, as apps do", () => {
    expect(css).toMatch(/\.tray \.tile\[data-dragging\] \{\s+translate: 0 -12px;\s+box-shadow:\s+var\(--kd-shadow-clear\)/);
  });

  it("goes solid with transparency effects off", () => {
    expect(css).toMatch(/\[data-surface="solid"\] \.tile \{\s+background-color: var\(--kd-surface-cover\);/);
  });
});

describe("Other apps' icons", () => {
  const steam: MirroredIcon = { id: 3, name: "Steam\nOnline", picture: "data:image/png;base64,AAAA", hidden: false, behind: false };
  const blank: MirroredIcon = { id: 4, name: "Backup", picture: null, hidden: false, behind: false };

  it("come before the tiles, named by their tooltips", async () => {
    await mounted(desk, [steam, blank]);
    const group = screen.getByRole("group", { name: "Other apps' icons" });
    const buttons = [...group.querySelectorAll("button[data-icon-id]")];
    expect(buttons.map((button) => button.getAttribute("aria-label"))).toEqual(["Steam, Online", "Backup"]);
    expect(group.nextElementSibling?.getAttribute("aria-label")).toBe("Battery 82%");
    expect(buttons[0]?.querySelector("img")?.getAttribute("src")).toBe(steam.picture);
    expect(buttons[1]?.textContent).toBe("B");
  });

  it("are not there when Windows shows none", async () => {
    await mounted(desk, []);
    expect(screen.queryByRole("group", { name: "Other apps' icons" })).toBeNull();
  });

  it("forward a click, and the right button opens the app's menu", async () => {
    const { core } = await mounted(desk, [steam]);
    const icon = screen.getByRole("button", { name: "Steam, Online" });
    fireEvent.click(icon);
    expect(core.clickTrayIcon).toHaveBeenLastCalledWith(3, false);
    fireEvent.contextMenu(icon);
    expect(core.clickTrayIcon).toHaveBeenLastCalledWith(3, true);
  });

  it("open only the app's menu, never the dock's as well, by mouse or keyboard", async () => {
    const { core } = await mounted(desk, [steam]);
    const icon = screen.getByRole("button", { name: "Steam, Online" });
    const dock = vi.fn();
    document.body.addEventListener("contextmenu", dock);
    document.body.addEventListener("keydown", dock);
    try {
      fireEvent.contextMenu(icon);
      fireEvent.keyDown(icon, { key: "ContextMenu" });
      fireEvent.keyDown(icon, { key: "F10", shiftKey: true });
    } finally {
      document.body.removeEventListener("contextmenu", dock);
      document.body.removeEventListener("keydown", dock);
    }
    expect(dock).not.toHaveBeenCalled();
    expect(core.clickTrayIcon.mock.calls).toEqual([
      [3, true],
      [3, true],
      [3, true],
    ]);
  });

  it("follow Windows as icons come and go", async () => {
    const { emitIcons } = await mounted(desk, [steam]);
    act(() => {
      emitIcons([blank]);
    });
    expect(screen.queryByRole("button", { name: "Steam, Online" })).toBeNull();
    expect(screen.getByRole("button", { name: "Backup" })).toBeTruthy();
  });

  it("show the tooltip after the same rest as an app", async () => {
    vi.useFakeTimers();
    try {
      const { core } = await mounted(desk, [steam]);
      const icon = screen.getByRole("button", { name: "Steam, Online" });
      fireEvent.pointerEnter(icon);
      act(() => {
        vi.advanceTimersByTime(TOOLTIP_DWELL_MS);
      });
      expect(core.showIconTooltip).toHaveBeenCalledWith(3, expect.any(Object));
      fireEvent.pointerLeave(icon);
      expect(core.hideTooltip).toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
    }
  });

  it("come after the chevron, which opens Hidden icons and shows it open", async () => {
    const hidden: MirroredIcon = { ...blank, hidden: true };
    const { core, emitPanel } = await mounted(desk, [steam, hidden]);
    const group = screen.getByRole("group", { name: "Other apps' icons" });
    const chevron = screen.getByRole("button", { name: "Show hidden icons" });
    expect(group.firstElementChild).toBe(chevron);
    expect(screen.queryByRole("button", { name: "Backup" })).toBeNull();
    fireEvent.click(chevron, { detail: 1 });
    expect(core.openHiddenIcons).toHaveBeenLastCalledWith(expect.any(Object), false, false);
    act(() => {
      emitPanel({ seq: 2, kind: "hidden", tile: null, keyboard: false, look: { dark: false, guard: 0 }, edge: "bottom", stage: "show" });
    });
    expect(chevron.getAttribute("data-panel")).toBe("open");
    expect(chevron.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByRole("button", { name: "Battery 82%" }).getAttribute("data-panel")).toBeNull();
  });

  it("move one place with Alt+Shift and an arrow, and back past the first into Hidden icons", async () => {
    const { core } = await mounted(desk, [steam, blank]);
    fireEvent.keyDown(screen.getByRole("button", { name: "Steam, Online" }), {
      key: "ArrowRight",
      altKey: true,
      shiftKey: true,
    });
    expect(core.placeTrayIcon).toHaveBeenLastCalledWith(3, { hidden: false, index: 1 });
    expect(core.setTrayOrder).not.toHaveBeenCalled();
    fireEvent.keyDown(screen.getByRole("button", { name: "Steam, Online" }), {
      key: "ArrowLeft",
      altKey: true,
      shiftKey: true,
    });
    expect(core.placeTrayIcon).toHaveBeenLastCalledWith(3, { hidden: true, index: 0 });
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Show hidden icons");
  });

  it("go no further along the dock than there is room for (KD-084)", async () => {
    const { core } = await mounted(desk, [steam, blank]);
    // The dock has room for one (src/dock/Apps.tsx).
    screen.getByRole("button", { name: "Backup" }).dataset.dropped = "";
    fireEvent.keyDown(screen.getByRole("button", { name: "Steam, Online" }), { key: "ArrowRight", altKey: true, shiftKey: true });
    expect(core.placeTrayIcon).not.toHaveBeenCalled();
    expect(readFileSync("src/tray/Tray.css", "utf8")).toMatch(/\.mirror\[data-dropped\] \{\s+display: none;/);
  });

  it("make room for an icon dragged in from Hidden icons and say where", async () => {
    const { core, emitDrag } = await mounted(desk, [steam, { ...blank, hidden: true }]);
    act(() => {
      emitDrag({ id: 4, window: "dock", x: 5000, y: 0 });
    });
    const group = screen.getByRole("group", { name: "Other apps' icons" });
    expect(group.querySelectorAll(".mirror-place")).toHaveLength(1);
    expect(core.iconDropSlot).toHaveBeenLastCalledWith({ hidden: false, index: 1 });
    act(() => {
      emitDrag(null);
    });
    expect(group.querySelectorAll(".mirror-place")).toHaveLength(0);
  });

  it("tell the core a press on an icon, so Hidden icons stays open for a drag", () => {
    const dock = readFileSync("src/dock/Dock.tsx", "utf8");
    expect(dock).toContain('closest("[data-icon-id]")');
  });

  it("sit in the tray's spacing as bare 20 px pictures in 40 px tiles", () => {
    const css = readFileSync("src/tray/Tray.css", "utf8");
    expect(css).toMatch(/\.mirrors \{[^}]*gap: inherit;/);
    expect(css).toMatch(/\.mirror \{[^}]*width: 40px;[^}]*height: 40px;/);
    expect(css).toMatch(/\.mirror-picture \{[^}]*width: 20px;[^}]*height: 20px;/);
  });
});

describe("a tile lifted off the dock", () => {
  const css = readFileSync("src/tray/Tray.css", "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  const rules = [...css.matchAll(/^([^@{}]+)\{([^}]*)\}/gm)].flatMap(([, selectors = "", body = ""]) => {
    const fill = /^ {2}background(?:-color)?: (.+);$/m.exec(body)?.[1];
    return fill === undefined ? [] : selectors.split(/,\s*(?![^(]*\))/).map((selector) => ({ selector: selector.trim(), fill }));
  });
  /** Classes, attributes and pseudo-classes: the sheet has no ids, and `:is` counts what is in it once. */
  const weight = (selector: string) => selector.replace(/:is\(([^,)]*)[^)]*\)/g, "$1").match(/\.[\w-]+|\[[^\]]+\]|:(?!not)[a-z]/g)?.length ?? 0;
  /** The background the sheet gives, as a browser picks it (jsdom reads none with a variable). */
  const fillOf = (element: Element) =>
    rules
      .filter(({ selector }) => element.matches(selector))
      .reduce<{ fill: string; weight: number }>((won, { selector, fill }) => (weight(selector) >= won.weight ? { fill, weight: weight(selector) } : won), { fill: "", weight: 0 }).fill;

  afterEach(() => {
    delete document.documentElement.dataset.glass;
    delete document.documentElement.dataset.surface;
    document.body.replaceChildren();
  });

  // Text or a bare glyph, on any edge, in the glass every other tile has.
  it.each([
    ["clear", "var(--kd-glass-clear)"],
    ["prism", "var(--kd-glass-prism)"],
    ["frost", "var(--kd-glass-frost)"],
    ["solid", "var(--kd-surface-cover)"],
  ])("keeps the user's glass: %s", (glass, fill) => {
    if (glass !== "clear") document.documentElement.dataset.glass = glass;
    if (glass === "solid") document.documentElement.dataset.surface = "solid";
    for (const layout of ["text", "icon"]) {
      for (const edge of ["bottom", "left", "right"]) {
        document.body.innerHTML = `<div class="dock-band" data-edge="${edge}"><div class="tray" data-layout="${layout}" data-dragging><button class="tile" data-dragging></button></div></div>`;
        const tile = document.querySelector(".tile");
        if (!tile) throw new Error("no tile");
        expect(fillOf(tile), `${layout}, ${edge}`).toBe(fill);
      }
    }
  });
});

describe("clock tile A3b (Figma 425:22900)", () => {
  const slot = { style: {}, "data-tile": "clock" } as unknown as Parameters<typeof ClockTile>[0]["slot"];
  const drawn = (status: ClockStatus, open = false, side = false, clock: TrayView["clock"] = desk.clock) => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 11, 5, 21, 27, 8));
    try {
      const view = render(
        <ClockTile clock={clock} status={status} core={fakeCore().core} slot={slot} open={open} side={side} />,
      );
      return view.container.querySelector<HTMLButtonElement>(".tile-clock");
    } finally {
      vi.useRealTimers();
    }
  };

  it("draws the time, a hairline, the day over the date", () => {
    const tile = drawn({ kind: "none" });
    expect(tile?.querySelector(".clock-time")?.textContent).toBe("21:27");
    expect(tile?.querySelector(".clock-divider")).not.toBeNull();
    expect(tile?.querySelector(".clock-day")?.textContent).toBe("Sat");
    expect(tile?.querySelector(".clock-line")?.textContent).toBe("5 Dec");
    expect(tile?.getAttribute("aria-label")).toBe("21:27, Sat 5 Dec");
  });

  it("puts the moon after the date while Do Not Disturb is on", () => {
    const tile = drawn({ kind: "quiet" });
    expect(tile?.querySelector(".clock-line .clock-moon")).not.toBeNull();
    expect(tile?.getAttribute("aria-label")).toBe("21:27, Sat 5 Dec, Do not disturb is on");
  });

  it("puts a dot after the day for notifications waiting", () => {
    const tile = drawn({ kind: "notifications" });
    expect(tile?.querySelector(".clock-day .clock-dot")).not.toBeNull();
    expect(tile?.querySelector(".clock-moon")).toBeNull();
  });

  it("gives the next event the second line, the date joining the day", () => {
    const tile = drawn({ kind: "nextEvent", at: new Date(2026, 11, 5, 21, 40) });
    expect(tile?.querySelector(".clock-day")?.textContent).toBe("Sat 5 Dec");
    expect(tile?.querySelector(".clock-event")?.textContent).toBe("21:40");
    expect(tile?.getAttribute("aria-label")).toBe("21:27, Sat 5 Dec, next event at 21:40");
  });

  it("is marked open while its flyout is on screen", () => {
    expect(drawn({ kind: "none" }, true)?.getAttribute("data-panel")).toBe("open");
  });

  it("on a side edge writes a date too wide for the tile shorter", () => {
    const wide = vi.spyOn(Range.prototype, "getBoundingClientRect").mockImplementation(function (this: Range) {
      return new DOMRect(0, 0, this.toString().length * 9, 14);
    });
    const box = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(() => new DOMRect(0, 0, 41, 14));
    const tile = drawn({ kind: "none" }, false, true);
    expect(tile?.querySelector(".clock-side")?.textContent).toBe("S 5");
    expect(tile?.getAttribute("aria-label")).toBe("21:27, Sat 5 Dec");
    wide.mockRestore();
    box.mockRestore();
  });

  it("on a side edge stands the time over the weekday and day, and its status under them", () => {
    const tile = drawn({ kind: "none" }, false, true);
    expect(tile?.querySelector(".clock-time")?.textContent).toBe("21:27");
    expect(tile?.querySelector(".clock-side")?.textContent).toBe("Sat 5");
    expect(tile?.querySelector(".clock-divider")).toBeNull();
    expect(tile?.getAttribute("aria-label")).toBe("21:27, Sat 5 Dec");
    expect(drawn({ kind: "quiet" }, false, true)?.querySelector(".clock-side > .clock-moon")).not.toBeNull();
    expect(drawn({ kind: "notifications" }, false, true)?.querySelector(".clock-side > .clock-dot")).not.toBeNull();
    const next = drawn({ kind: "nextEvent", at: new Date(2026, 11, 5, 21, 40) }, false, true);
    expect(next?.querySelector(".clock-event")?.textContent).toBe("21:40");
  });

  it("on a side edge lets a 12-hour time break before PM, with the seconds beside it", () => {
    const clock = { locale: "en-US", hour12: true, seconds: false };
    expect(drawn({ kind: "none" }, false, true, clock)?.querySelector(".clock-time")?.textContent).toBe("9:27 PM");
    const ticking = drawn({ kind: "none" }, false, true, { ...clock, seconds: true });
    expect(ticking?.querySelector(".clock-seconds")?.textContent).toMatch(/^:08\sPM$/);
  });

  it("takes the moon from Do Not Disturb, Windows' own or Kaleo-only", () => {
    expect(clockStatus(desk)).toEqual({ kind: "none" });
    expect(clockStatus({ ...desk, quiet: { on: true, windows: true, pending: false } })).toEqual({ kind: "quiet" });
    expect(clockStatus({ ...desk, quiet: { on: true, windows: false, pending: false } })).toEqual({ kind: "quiet" });
  });
});

describe("the bell (Figma 463:27308)", () => {
  function bellCore(first: Bell) {
    let hear: ((bell: Bell) => void) | undefined;
    return {
      bell: {
        read: vi.fn(() => Promise.resolve<Bell | null>(first)),
        listen: vi.fn((heard: (bell: Bell) => void) => {
          hear = heard;
          return Promise.resolve(() => undefined);
        }),
      },
      openBell: vi.fn<(anchor: PxRect, keyboard: boolean) => Promise<void>>(() => Promise.resolve()),
      tell: (bell: Bell) => {
        act(() => {
          hear?.(bell);
        });
      },
    };
  }
  const settle = () => act(() => Promise.resolve());

  it("is the last tile, after the clock, and says how many are new", async () => {
    const fake = fakeCore();
    const { bell, openBell, tell } = bellCore({ unread: 3 });
    render(<Tray core={{ ...fake.core, bell, openBell }} />);
    await settle();
    const tile = screen.getByRole("button", { name: "Notifications, 3 new" });
    const tiles = [...document.querySelectorAll(".tray > .tile")];
    expect(tiles.at(-1)).toBe(tile);
    expect(tiles.at(-2)?.classList.contains("tile-clock")).toBe(true);
    expect(tile.querySelector(".bell-badge")?.textContent).toBe("3");
    tell("doNotDisturb");
    expect(screen.getByRole("button", { name: bellLabel("doNotDisturb") })).toBe(tile);
    expect(tile.querySelector(".bell-badge")).toBeNull();
  });

  it("a click opens its list above it, and it shows open while the list is on screen", async () => {
    const fake = fakeCore();
    const { bell, openBell } = bellCore("none");
    render(<Tray core={{ ...fake.core, bell, openBell }} />);
    await settle();
    const tile = screen.getByRole("button", { name: "Notifications" });
    expect(tile.getAttribute("data-opener")).toBe("bell");
    expect(tile.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(tile, { detail: 1 });
    expect(openBell).toHaveBeenCalledWith(expect.objectContaining({ width: expect.any(Number) as number }), false);
    // The keyboard's click has no pointer: the list takes the focus.
    fireEvent.click(tile, { detail: 0 });
    expect(openBell).toHaveBeenLastCalledWith(expect.anything(), true);
    const panel: PanelView = {
      seq: 3,
      kind: "notifications",
      tile: null,
      keyboard: false,
      look: { dark: false, guard: 0 },
      edge: "bottom",
      stage: "show",
    };
    act(() => {
      fake.emitPanel(panel);
    });
    expect(tile.getAttribute("data-panel")).toBe("open");
    expect(tile.getAttribute("aria-expanded")).toBe("true");
    // Fading out, it is no longer open, and no other tile ever was.
    act(() => {
      fake.emitPanel({ ...panel, stage: "leave" });
    });
    expect(tile.getAttribute("data-panel")).toBeNull();
    expect(document.querySelectorAll('.tray > .tile[data-panel="open"]')).toHaveLength(0);
  });

  it("is not there where the core has no bell", async () => {
    const fake = fakeCore();
    render(<Tray core={fake.core} />);
    await settle();
    expect(document.querySelector(".tile-bell")).toBeNull();
  });
});

describe("an icon that can't be seen on the dock's glass", () => {
  const picture = "data:image/png;base64,iVBORw0KGgo=";
  const icon = (id: number, well?: "dark" | "light"): MirroredIcon => ({
    id,
    name: `App ${String(id)}`,
    picture,
    hidden: false,
    behind: false,
    ...(well ? { well } : {}),
  });

  it("gets the neutral the core names behind its picture, and others get none", async () => {
    const { container } = await mounted(desk, [icon(1, "dark"), icon(2), icon(3, "light")]);
    const pictures = [...container.querySelectorAll(".mirror-picture")];
    expect(pictures.map((img) => img.getAttribute("data-well"))).toEqual(["dark", null, "light"]);
    // The dark well is the light tone's ink, the light well the dark tone's.
    expect(pictures.map((img) => img.getAttribute("data-tone"))).toEqual(["light", null, "dark"]);
  });

  it("the well is the palette's ink in that tone, and keeps the picture's box", () => {
    const css = readFileSync("src/tray/Tray.css", "utf8");
    expect(css).toMatch(
      /\.mirror-picture\[data-well\] \{[^}]*box-sizing: border-box;[^}]*padding: 2px;[^}]*background: var\(--kd-ink-primary\);/,
    );
    const tokens = readFileSync("src/styles/tokens.css", "utf8");
    expect(tokens).toMatch(/\[data-tone="light"\] \{\s*--kd-ink-primary: #16181b;/);
    expect(tokens).toMatch(/\[data-tone="dark"\] \{\s*--kd-ink-primary: #f4f1ea;/);
  });
});

describe("the Windows taskbar tile, where no tray can be mirrored", () => {
  const tileName = "Other apps' icons: show the Windows taskbar";

  it("is not there while the core mirrors a tray", async () => {
    const fake = fakeCore();
    const core = { ...fake.core, windowsTray: { needed: () => Promise.resolve(false), pointer: () => Promise.resolve(), open: () => Promise.resolve() } };
    render(<Tray core={core} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.queryByRole("button", { name: tileName })).toBeNull();
  });

  it("comes when the core gives up finding a tray, and goes when it finds one again", async () => {
    const fake = fakeCore();
    let none = false;
    const core = { ...fake.core, windowsTray: { needed: () => Promise.resolve(none), pointer: () => Promise.resolve(), open: () => Promise.resolve() } };
    render(<Tray core={core} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.queryByRole("button", { name: tileName })).toBeNull();

    // Half a minute of tries later the core tells of its icons again.
    none = true;
    await act(async () => {
      fake.emitIcons([]);
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(screen.getByRole("button", { name: tileName })).toBeTruthy();

    // Explorer restarted and its tray is there.
    none = false;
    await act(async () => {
      fake.emitIcons([]);
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(screen.queryByRole("button", { name: tileName })).toBeNull();
  });
});

describe("open tiles (Figma Panel = Open)", () => {
  const css = readFileSync("src/tray/Tray.css", "utf8");

  it("are page/raised with a 2 px accent/tile ring and keep their ink", () => {
    const rule = /\.dock-band \.tray \.tile\[data-panel="open"\] \{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(rule).toContain("background-color: var(--kd-page-raised)");
    expect(rule).toContain("border-color: var(--kd-accent-tile)");
    expect(rule).toContain("box-shadow: inset 0 0 0 1px var(--kd-accent-tile)");
    expect(rule).toContain("color: var(--kd-ink-primary)");
    expect(css).not.toContain("accent-on-tile");
  });
});
