import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ControlCore, ControlView, PanelView, TrayView } from "../ipc/core";
import { CONTROL_WITHIN_MS, ControlCenter, Panel } from "./ControlCenter";
import { fakeIconCore } from "../test/fakeIcons";

/** Figma 882:43124: Wi-Fi on at Home, Bluetooth off, speakers at 64%. */
const tray: TrayView = {
  battery: { percent: 82, charging: false, plugged: false },
  wifi: { state: "connected", name: "Home", bars: 4 },
  sound: { volume: 64, muted: false, headphones: false },
  clock: { locale: "en-GB", hour12: false, seconds: false },
  week: { firstDay: 0, firstWeek: 2 },
  quiet: { on: false, windows: true, pending: false },
  order: ["battery", "wifi", "sound", "clock"],
};

const control: ControlView = {
  wifi: "on",
  bluetooth: "off",
  brightness: 70,
  batterySaver: false,
  minutesLeft: 310,
  minutesToFull: null,
  micMuted: false,
  outputs: [
    { id: "speakers", name: "Realtek Speakers", headphones: false, default: true },
    { id: "headset", name: "WH-1000XM5", headphones: true, default: false },
  ],
  warmScreen: false,
};

/** The Wi-Fi tile itself, not its networks button. */
const WIFI = /^Wi-Fi(?! networks)/;

const panel: PanelView = {
  seq: 7,
  kind: "control",
  tile: "wifi",
  keyboard: false,
  look: { dark: false, guard: 0 },
  edge: "bottom",
  stage: "show",
};

function fakeCore(start: { panel?: PanelView | null; control?: ControlView | null } = {}) {
  const resolved = () => Promise.resolve();
  const core = {
    ...fakeIconCore().core,
    getPanel: vi.fn(() => Promise.resolve(start.panel === undefined ? panel : start.panel)),
    onPanel: vi.fn(() => Promise.resolve(() => undefined)),
    getTray: vi.fn(() => Promise.resolve<TrayView | null>(tray)),
    onTray: vi.fn(() => Promise.resolve(() => undefined)),
    getControl: vi.fn(() => Promise.resolve(start.control === undefined ? control : start.control)),
    onControl: vi.fn(() => Promise.resolve(() => undefined)),
    panelDrawn: vi.fn<ControlCore["panelDrawn"]>(resolved),
    closePanel: vi.fn<ControlCore["closePanel"]>(resolved),
    panelLeft: vi.fn<ControlCore["panelLeft"]>(resolved),
    setRadio: vi.fn<ControlCore["setRadio"]>(resolved),
    setVolume: vi.fn<ControlCore["setVolume"]>(resolved),
    setMuted: vi.fn<ControlCore["setMuted"]>(resolved),
    setMicMuted: vi.fn<ControlCore["setMicMuted"]>(resolved),
    setQuiet: vi.fn<ControlCore["setQuiet"]>(resolved),
    setWarmScreen: vi.fn<ControlCore["setWarmScreen"]>(resolved),
    setBrightness: vi.fn<ControlCore["setBrightness"]>(resolved),
    setOutput: vi.fn<ControlCore["setOutput"]>(resolved),
    openSettings: vi.fn<ControlCore["openSettings"]>(resolved),
  } satisfies ControlCore;
  return core;
}

function shown(view: { tray?: TrayView; control?: ControlView | null } = {}) {
  const core = fakeCore();
  render(<ControlCenter core={core} tray={view.tray ?? tray} control={view.control === undefined ? control : view.control} />);
  return core;
}

describe("ControlCenter", () => {
  it("shows the six tiles, sound, brightness and the battery", () => {
    shown();
    expect(screen.getByRole("button", { name: WIFI }).getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByText("Home")).toBeTruthy();
    expect(screen.getByRole("button", { name: /Bluetooth/ }).getAttribute("aria-pressed")).toBe("false");
    for (const name of ["Battery saver", "Airplane mode", "Do not disturb", "Warm screen"]) {
      expect(screen.getByText(name)).toBeTruthy();
    }
    expect(screen.getByRole("slider", { name: "Volume" }).getAttribute("aria-valuenow")).toBe("64");
    expect(screen.getByRole("slider", { name: "Brightness" }).getAttribute("aria-valuenow")).toBe("70");
    expect(screen.getByText("82%")).toBeTruthy();
    expect(screen.getByText("About 5h 10m left")).toBeTruthy();
  });

  it("switches the radios and opens Settings for what apps can't switch", () => {
    const core = shown();
    fireEvent.click(screen.getByRole("button", { name: WIFI }));
    fireEvent.click(screen.getByRole("button", { name: /Bluetooth/ }));
    expect(core.setRadio.mock.calls).toEqual([
      ["wifi", false],
      ["bluetooth", true],
    ]);
    fireEvent.click(screen.getByText("Airplane mode"));
    fireEvent.click(screen.getByText("Battery saver"));
    fireEvent.click(screen.getByRole("button", { name: "Wi-Fi networks" }));
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(core.openSettings.mock.calls.flat()).toEqual(["airplaneMode", "batterySaver", "wifi", "settings"]);
  });

  it("switches Do Not Disturb and Warm screen in place", () => {
    const core = shown();
    const dnd = screen.getByRole("button", { name: /Do not disturb/ });
    const warm = screen.getByRole("button", { name: /Warm screen/ });
    expect(dnd.getAttribute("aria-pressed")).toBe("false");
    expect(warm.getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(dnd);
    fireEvent.click(warm);
    expect(core.setQuiet).toHaveBeenCalledWith(true);
    expect(core.setWarmScreen).toHaveBeenCalledWith(true);
    expect(core.openSettings).not.toHaveBeenCalled();
    // Neither opens Windows: no Open glyph on either.
    expect(dnd.querySelector('[data-icon="external-link"]')).toBeNull();
    expect(warm.querySelector('[data-icon="external-link"]')).toBeNull();
  });

  it("shows both on and switches them off", () => {
    const core = shown({ tray: { ...tray, quiet: { on: true, windows: true, pending: false } }, control: { ...control, warmScreen: true } });
    const dnd = screen.getByRole("button", { name: /Do not disturb/ });
    const warm = screen.getByRole("button", { name: /Warm screen/ });
    expect(dnd.getAttribute("aria-pressed")).toBe("true");
    expect(warm.getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(dnd);
    fireEvent.click(warm);
    expect(core.setQuiet).toHaveBeenCalledWith(false);
    expect(core.setWarmScreen).toHaveBeenCalledWith(false);
  });

  it("waits for Windows without claiming a state, and takes no clicks meanwhile", () => {
    // At start-up and after a switch, until Windows answers: last known on.
    const core = shown({ tray: { ...tray, quiet: { on: true, windows: false, pending: true } } });
    const dnd = screen.getByRole("button", { name: /Do not disturb/ });
    expect(dnd.getAttribute("aria-busy")).toBe("true");
    expect(dnd.getAttribute("aria-disabled")).toBe("true");
    expect(dnd.getAttribute("aria-pressed")).toBeNull();
    expect(dnd.hasAttribute("data-on")).toBe(false);
    expect(dnd.textContent).toContain("Waiting for Windows");
    expect(dnd.textContent).not.toMatch(/\b(On|Off)\b/);
    expect(screen.queryByText("Kaleo quiet")).toBeNull();
    fireEvent.click(dnd);
    expect(core.setQuiet).not.toHaveBeenCalled();
  });

  it("falls back to Kaleo-only quiet with a link to Windows' setting", () => {
    const core = shown({ tray: { ...tray, quiet: { on: false, windows: false, pending: false } } });
    expect(screen.queryByText("Do not disturb")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: /Kaleo quiet/ }));
    expect(core.setQuiet).toHaveBeenCalledWith(true);
    fireEvent.click(screen.getByRole("button", { name: "Windows Do not disturb settings" }));
    expect(core.openSettings).toHaveBeenCalledWith("doNotDisturb");
  });

  it("never says Night light", () => {
    shown();
    expect(document.body.textContent).not.toMatch(/night light/i);
    expect(document.body.innerHTML).not.toMatch(/night light/i);
  });

  it("crosses the bell out only while Do not disturb is on (KD-278)", () => {
    const glyph = () =>
      screen.getAllByRole("button", { name: /Do not disturb/ })[0]?.querySelector("[data-icon]")?.getAttribute("data-icon");
    shown({ tray: { ...tray, quiet: { on: false, windows: true, pending: false } } });
    expect(glyph()).toBe("bell");
    cleanup();
    shown({ tray: { ...tray, quiet: { on: true, windows: true, pending: false } } });
    expect(glyph()).toBe("bell-off");
  });

  it("draws the Kitset icons in their live states", () => {
    shown({ tray: { ...tray, wifi: { state: "connected", name: "Cafe", bars: 2 } } });
    const glyph = (name: string | RegExp) =>
      screen.getAllByRole("button", { name })[0]?.querySelector("[data-icon]")?.getAttribute("data-icon");
    expect(glyph(WIFI)).toBe("wifi-2");
    expect(glyph(/Bluetooth/)).toBe("bluetooth-off");
    // A bell while off, crossed out while on, as the Island (KD-278).
    expect(glyph(/Do not disturb/)).toBe(tray.quiet.on ? "bell-off" : "bell");
    expect(glyph(/Airplane mode/)).toBe("plane");
    expect(glyph(/Warm screen/)).toBe("sunset");
    expect(glyph("Mute")).toBe("volume-medium");
    expect(glyph("Mute the microphone")).toBe("microphone");
    expect(document.querySelector(".cc-footer [data-icon]")?.getAttribute("data-icon")).toBe("battery-high");
  });

  it("draws Wi-Fi off when its radio is off", () => {
    shown({ tray: { ...tray, wifi: { state: "off" } }, control: { ...control, wifi: "off" } });
    expect(screen.getByRole("button", { name: WIFI }).querySelector("[data-icon]")?.getAttribute("data-icon")).toBe(
      "wifi-off",
    );
  });

  it("shows Ethernet in place of Wi-Fi on a wire", () => {
    const core = shown({ tray: { ...tray, wifi: { state: "wired", link: "internet" } } });
    expect(screen.queryByText("Wi-Fi")).toBeNull();
    fireEvent.click(screen.getByText("Ethernet"));
    expect(core.openSettings).toHaveBeenCalledWith("ethernet");
  });

  it("shows a phone network in place of Wi-Fi on a PC without it", () => {
    const core = shown({
      tray: { ...tray, wifi: { state: "online", cellular: true } },
      control: { ...control, wifi: null },
    });
    expect(screen.queryByText("Wi-Fi")).toBeNull();
    fireEvent.click(screen.getByText("Cellular"));
    expect(core.openSettings).toHaveBeenCalledWith("network");
  });

  it("mutes, picks the playback device and mutes the microphone", () => {
    const core = shown();
    fireEvent.click(screen.getByRole("button", { name: "Mute" }));
    expect(core.setMuted).toHaveBeenCalledWith(true);
    const devices = screen.getByRole("radiogroup", { name: "Play sound on" });
    expect([...devices.querySelectorAll("[role=radio]")].map((device) => device.textContent)).toEqual([
      "Speakers",
      "Headphones",
    ]);
    fireEvent.click(screen.getByRole("radio", { name: "Speakers" }));
    fireEvent.click(screen.getByRole("radio", { name: "Headphones" }));
    expect(core.setOutput.mock.calls).toEqual([["headset"]]);
    fireEvent.click(screen.getByRole("button", { name: "Mute the microphone" }));
    expect(core.setMicMuted).toHaveBeenCalledWith(true);
  });

  it("moves the sliders by key, in 2% steps", () => {
    const core = shown();
    fireEvent.keyDown(screen.getByRole("slider", { name: "Volume" }), { key: "ArrowRight" });
    fireEvent.keyDown(screen.getByRole("slider", { name: "Brightness" }), { key: "PageDown" });
    fireEvent.keyDown(screen.getByRole("slider", { name: "Brightness" }), { key: "End" });
    expect(core.setVolume.mock.calls).toEqual([[66]]);
    expect(core.setBrightness.mock.calls).toEqual([[60], [100]]);
  });

  it("says muted beside the volume", () => {
    shown({ tray: { ...tray, sound: { volume: 64, muted: true, headphones: false } } });
    expect(screen.getByText("Muted")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Unmute" }).getAttribute("aria-pressed")).toBe("true");
  });

  it("leaves out what the PC has none of", () => {
    shown({
      tray: { ...tray, battery: null, sound: null },
      control: { ...control, bluetooth: null, brightness: null, micMuted: null, outputs: [] },
    });
    expect(screen.queryByText("Bluetooth")).toBeNull();
    expect(screen.queryByText("Battery saver")).toBeNull();
    expect(screen.queryByRole("slider")).toBeNull();
    expect(screen.queryByRole("radiogroup")).toBeNull();
    expect(screen.getByRole("button", { name: "Settings" })).toBeTruthy();
  });

  it("shows the tray's Wi-Fi until the radios are read", () => {
    shown({ control: null });
    expect(screen.getByText("Home")).toBeTruthy();
    expect(screen.getByText("Working out the time left")).toBeTruthy();
  });
});

describe("Panel", () => {
  beforeEach(() => {
    Object.defineProperty(document, "fonts", { configurable: true, value: { ready: Promise.resolve() } });
  });

  async function mounted(core: ControlCore) {
    render(<Panel core={core} />);
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
  }

  it("draws nothing while no panel is open", async () => {
    await mounted(fakeCore({ panel: null }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("is a dialog in the tone the core picked, and Esc closes it", async () => {
    const core = fakeCore({ panel: { ...panel, look: { dark: true, guard: 68 } } });
    await mounted(core);
    const dialog = screen.getByRole("dialog", { name: "Control Center" });
    expect(dialog.dataset.tone).toBe("dark");
    expect(dialog.style.getPropertyValue("--kd-guard")).toBe("68%");
    fireEvent.keyDown(dialog, { key: "Escape" });
    expect(core.closePanel).toHaveBeenCalledWith(7);
  });

  it("closes on Esc when opened with the mouse, with nothing inside focused", async () => {
    const core = fakeCore({ panel: { ...panel, keyboard: false } });
    await mounted(core);
    expect(screen.getByRole("dialog", { name: "Control Center" }).contains(document.activeElement)).toBe(false);
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(core.closePanel).toHaveBeenCalledWith(7);
  });

  it("shows the notifications list when the bell opened it, reads Windows once, and tells the core when it goes", async () => {
    const list = {
      read: vi.fn(() =>
        Promise.resolve({
          made: 1,
          access: "allowed" as const,
          quiet: false,
          groups: [
            {
              app: "Timer",
              source: "timer" as const,
              items: [{ key: { from: "kaleo" as const, id: 3 }, title: "Timer done", body: "4 min timer.", age: "1h" }],
            },
          ],
        }),
      ),
      dismiss: vi.fn(),
      clearAll: vi.fn(),
      closed: vi.fn(),
      openSettings: vi.fn(),
      openAccess: vi.fn(),
    };
    const core = {
      ...fakeCore({ panel: { ...panel, kind: "notifications", tile: null } }),
      notifications: list,
    };
    const { unmount } = render(<Panel core={core} />);
    // The list's code is loaded when the bell first opens it.
    await screen.findByText("Timer done");
    const dialog = screen.getByRole("dialog", { name: "Notifications" });
    // One dialog: inside the panel the list is a group.
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    expect(dialog.classList.contains("kd-glass")).toBe(false);
    expect(dialog.querySelector(".note-list.kd-glass")?.getAttribute("role")).toBe("group");
    expect(list.read.mock.calls).toEqual([[true]]);
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(core.closePanel).toHaveBeenCalledWith(7);
    unmount();
    expect(list.closed).toHaveBeenCalledTimes(1);
  });

  it("tells a panel the room beside the dock, for a list to scroll inside (KD-081)", async () => {
    await mounted(fakeCore({ panel: { ...panel, room: 628 } }));
    expect(screen.getByRole("dialog", { name: "Control Center" }).style.getPropertyValue("--panel-room")).toBe("628px");
  });

  it("opened from the keyboard, the notifications list takes the focus once it is there (KD-086)", async () => {
    // Windows answers after the panel is on screen: the panel's own look
    // for a control has come and gone by then.
    let windowsAnswers: ((listed: object) => void) | undefined;
    const list = {
      read: vi.fn(() => new Promise<never>((done) => (windowsAnswers = done as (listed: object) => void))),
      dismiss: vi.fn(),
      clearAll: vi.fn(),
      closed: vi.fn(),
      setQuiet: vi.fn(),
      openSettings: vi.fn(),
      openAccess: vi.fn(),
    };
    const core = {
      ...fakeCore({ panel: { ...panel, kind: "notifications", tile: null, keyboard: true } }),
      notifications: list,
    };
    render(<Panel core={core} />);
    await act(async () => {
      await new Promise((done) => setTimeout(done, 20));
    });
    const dialog = screen.getByRole("dialog", { name: "Notifications" });
    // The switch is there from the first frame and takes it (KD-416).
    const first = document.activeElement;
    expect(dialog.contains(first)).toBe(true);
    expect(first?.getAttribute("role")).toBe("switch");
    await act(async () => {
      windowsAnswers?.({
        made: 1,
        access: "allowed",
        quiet: false,
        groups: [
          {
            app: "Timer",
            source: "timer",
            items: [{ key: { from: "kaleo", id: 3 }, title: "Timer done", body: "4 min timer.", age: "1h" }],
          },
        ],
      });
      await Promise.resolve();
    });
    await screen.findByText("Timer done");
    expect(document.activeElement).toBe(screen.getByRole("switch"));
  });

  it("shows the File shelf's flyout when its dock tile opened it, as a group in the one dialog", async () => {
    const shelf = {
      read: vi.fn(() =>
        Promise.resolve({
          items: [
            {
              path: "C:\\Downloads\\Pitch deck v3.pdf",
              name: "Pitch deck v3.pdf",
              size: "4.8 MB",
              detail: "PDF, 4.8 MB, Downloads",
              glyph: "text" as const,
              missing: false,
            },
          ],
          count: "1 file",
          total: "4.8 MB in 1 file",
          summary: "1 file here",
        }),
      ),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      remove: vi.fn(),
      clearAll: vi.fn(),
    };
    const core = { ...fakeCore({ panel: { ...panel, kind: "shelf", tile: null } }), shelf };
    render(<Panel core={core} />);
    await screen.findByText("Pitch deck v3.pdf");
    const dialog = screen.getByRole("dialog", { name: "File shelf" });
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    expect(dialog.querySelector(".shelf-flyout.kd-glass")?.getAttribute("role")).toBe("group");
    fireEvent.click(screen.getByRole("button", { name: /Clear all/ }));
    expect(shelf.clearAll).toHaveBeenCalledTimes(1);
  });

  it("opened from the keyboard, the File shelf's flyout takes the focus once it is loaded", async () => {
    const shelf = {
      read: vi.fn(() =>
        Promise.resolve({
          items: [
            {
              path: "C:\\Downloads\\Pitch deck v3.pdf",
              name: "Pitch deck v3.pdf",
              size: "4.8 MB",
              detail: "PDF, 4.8 MB, Downloads",
              glyph: "text" as const,
              missing: false,
            },
          ],
          count: "1 file",
          total: "4.8 MB in 1 file",
          summary: "1 file here",
        }),
      ),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      remove: vi.fn(),
      clearAll: vi.fn(),
    };
    const core = { ...fakeCore({ panel: { ...panel, kind: "shelf", tile: null, keyboard: true } }), shelf };
    render(<Panel core={core} />);
    await screen.findByText("Pitch deck v3.pdf");
    // The focus follows the row in an effect of its own, just after it is drawn.
    await waitFor(() => {
      expect(document.activeElement).toBe(screen.getByRole("button", { name: "Remove Pitch deck v3.pdf" }));
    });
  });

  it("shows the clock's flyout when the clock opened it, and Esc closes it", async () => {
    const core = fakeCore({ panel: { ...panel, kind: "clock", tile: "clock", keyboard: true } });
    await mounted(core);
    const dialog = screen.getByRole("dialog", { name: "Clock and calendar" });
    expect(dialog.classList.contains("cc-clock")).toBe(true);
    expect(screen.queryByText("Battery saver")).toBeNull();
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Previous month");
    fireEvent.keyDown(dialog, { key: "Escape" });
    expect(core.closePanel).toHaveBeenCalledWith(7);
  });

  it("gives the first tile the focus when opened from the keyboard", async () => {
    await mounted(fakeCore({ panel: { ...panel, keyboard: true } }));
    expect(document.activeElement?.textContent).toContain("Wi-Fi");
  });

  it("tells the core its size once laid out, and again when it changes", async () => {
    const core = fakeCore();
    const size = { width: 360, height: 412 };
    const rect = vi
      .spyOn(HTMLElement.prototype, "getBoundingClientRect")
      .mockImplementation(() => ({ ...size, x: 0, y: 0, top: 0, left: 0, right: size.width, bottom: size.height, toJSON: () => size }));
    await mounted(core);
    await frames(2);
    expect(core.panelDrawn.mock.calls).toEqual([[7, 360, 412, 0, panel.look]]);
    rect.mockRestore();
  });

  it("echoes the whole look it drew in, help too, so the core can show it", async () => {
    const helped = { ...panel, look: { dark: true, guard: 55, help: 30 } };
    const core = fakeCore({ panel: helped });
    const size = { width: 360, height: 412 };
    const rect = vi
      .spyOn(HTMLElement.prototype, "getBoundingClientRect")
      .mockImplementation(() => ({ ...size, x: 0, y: 0, top: 0, left: 0, right: size.width, bottom: size.height, toJSON: () => size }));
    try {
      await mounted(core);
      await frames(2);
      expect(core.panelDrawn.mock.calls).toEqual([[7, 360, 412, 0, { dark: true, guard: 55, help: 30 }]]);
    } finally {
      rect.mockRestore();
    }
  });

  it("says once more that it is drawn when the core gives it another look before it shows (KD-428)", async () => {
    let send: (next: PanelView | null) => void = () => undefined;
    const opening = { ...panel, stage: "prepare" as const, look: { dark: false, guard: 0 } };
    const core = {
      ...fakeCore({ panel: opening }),
      onPanel: vi.fn((listener: (next: PanelView | null) => void) => {
        send = listener;
        return Promise.resolve(() => undefined);
      }),
    };
    const size = { width: 360, height: 412 };
    const rect = vi
      .spyOn(HTMLElement.prototype, "getBoundingClientRect")
      .mockImplementation(() => ({ ...size, x: 0, y: 0, top: 0, left: 0, right: size.width, bottom: size.height, toJSON: () => size }));
    try {
      await mounted(core);
      await frames(2);
      expect(core.panelDrawn.mock.calls).toEqual([[7, 360, 412, 0, { dark: false, guard: 0 }]]);
      const dark = { dark: true, guard: 55 };
      act(() => {
        send({ ...opening, look: dark });
      });
      // Drawn in it by the time the core hears of it.
      expect(screen.getByRole("dialog", { name: "Control Center" }).dataset.tone).toBe("dark");
      expect(core.panelDrawn.mock.calls.slice(1)).toEqual([[7, 360, 412, 0, dark]]);
      // The same look once more, as it shows, is nothing new.
      act(() => {
        send({ ...opening, look: { ...dark }, stage: "show" });
      });
      await frames(2);
      expect(core.panelDrawn).toHaveBeenCalledTimes(2);
    } finally {
      rect.mockRestore();
    }
  });

  it("draws in the look it was given before it was measured, and says so once (KD-428)", async () => {
    let send: (next: PanelView | null) => void = () => undefined;
    const opening = { ...panel, stage: "prepare" as const, look: { dark: false, guard: 0 } };
    const core = {
      ...fakeCore({ panel: opening }),
      onPanel: vi.fn((listener: (next: PanelView | null) => void) => {
        send = listener;
        return Promise.resolve(() => undefined);
      }),
    };
    const size = { width: 360, height: 412 };
    const rect = vi
      .spyOn(HTMLElement.prototype, "getBoundingClientRect")
      .mockImplementation(() => ({ ...size, x: 0, y: 0, top: 0, left: 0, right: size.width, bottom: size.height, toJSON: () => size }));
    try {
      await mounted(core);
      const dark = { dark: true, guard: 55 };
      act(() => {
        send({ ...opening, look: dark });
      });
      await frames(3);
      expect(core.panelDrawn.mock.calls).toEqual([[7, 360, 412, 0, dark]]);
    } finally {
      rect.mockRestore();
    }
  });

  it("reports its laid-out size, not the smaller box it opens from", async () => {
    const core = fakeCore({ panel: { ...panel, stage: "prepare" } });
    // Opening, it is drawn at 98% of its size (ControlCenter.css).
    const drawn = { width: 360 * 0.98, height: 412 * 0.98 };
    const rect = vi
      .spyOn(HTMLElement.prototype, "getBoundingClientRect")
      .mockImplementation(() => ({ ...drawn, x: 0, y: 0, top: 0, left: 0, right: drawn.width, bottom: drawn.height, toJSON: () => drawn }));
    const opening = { transform: "matrix(0.98, 0, 0, 0.98, 0, 8)", getPropertyValue: () => "" };
    const style = vi.spyOn(window, "getComputedStyle").mockImplementation(() => opening as unknown as CSSStyleDeclaration);
    vi.stubGlobal(
      "DOMMatrixReadOnly",
      class {
        a: number;
        b: number;
        c: number;
        d: number;
        constructor(text: string) {
          [this.a, this.b, this.c, this.d] = (text.match(/[-\d.]+/g) ?? []).map(Number) as [number, number, number, number];
        }
      },
    );
    try {
      await mounted(core);
      await frames(2);
      expect(core.panelDrawn.mock.calls).toEqual([[7, 360, 412, 0, panel.look]]);
    } finally {
      vi.unstubAllGlobals();
      style.mockRestore();
      rect.mockRestore();
    }
  });

  it("a panel that changes size while it shows is held at the old one until the core has made room, then glides (KD-416)", async () => {
    const size = { width: 360, height: 412 };
    const rect = vi
      .spyOn(HTMLElement.prototype, "getBoundingClientRect")
      .mockImplementation(() => ({ ...size, x: 0, y: 0, top: 0, left: 0, right: size.width, bottom: size.height, toJSON: () => size }));
    let resized: () => void = () => undefined;
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(heard: () => void) {
          resized = heard;
        }
        observe = vi.fn();
        disconnect = vi.fn();
      },
    );
    const moving = { onfinish: null as (() => void) | null, pause: vi.fn(), play: vi.fn(), cancel: vi.fn() };
    const animate = vi.spyOn(Element.prototype, "animate").mockImplementation(() => moving as unknown as Animation);
    try {
      const core = fakeCore();
      await mounted(core);
      await frames(2);
      expect(core.panelDrawn.mock.calls).toEqual([[7, 360, 412, 0, panel.look]]);
      let made: () => void = () => undefined;
      core.panelDrawn.mockImplementationOnce(() => new Promise<void>((done) => (made = done)));
      size.height = 700;
      resized();
      const dialog = screen.getByRole("dialog", { name: "Control Center" });
      expect(animate.mock.calls[0]?.[0]).toEqual([{ height: "412px" }, { height: "700px" }]);
      expect(moving.pause).toHaveBeenCalledTimes(1);
      expect(dialog.hasAttribute("data-gliding")).toBe(true);
      expect(core.panelDrawn.mock.calls[1]?.slice(0, 3)).toEqual([7, 360, 700]);
      expect(core.panelDrawn.mock.calls[1]?.[3]).toBeGreaterThan(0);
      expect(moving.play).not.toHaveBeenCalled();
      made();
      await frames(1);
      expect(moving.play).toHaveBeenCalledTimes(1);
      // Its own steps are no new sizes; what came meanwhile is told at the end.
      size.height = 500;
      resized();
      expect(core.panelDrawn).toHaveBeenCalledTimes(2);
      moving.onfinish?.();
      expect(core.panelDrawn.mock.calls[2]?.slice(0, 3)).toEqual([7, 360, 500]);
      moving.onfinish?.();
      expect(dialog.hasAttribute("data-gliding")).toBe(false);
      expect(core.panelDrawn).toHaveBeenCalledTimes(3);
    } finally {
      vi.unstubAllGlobals();
      animate.mockRestore();
      rect.mockRestore();
    }
  });

  it("says nothing of its size until the page has the window it is drawn in, and stands at its foot (KD-416)", async () => {
    const size = { width: 360, height: 412 };
    const rect = vi
      .spyOn(HTMLElement.prototype, "getBoundingClientRect")
      .mockImplementation(() => ({ ...size, x: 0, y: 0, top: 0, left: 0, right: size.width, bottom: size.height, toJSON: () => size }));
    const was = window.innerHeight;
    try {
      const core = fakeCore({ panel: { ...panel, stage: "prepare", frame: { height: was + 100, foot: 24 } } });
      await mounted(core);
      await frames(2);
      expect(core.panelDrawn).not.toHaveBeenCalled();
      const frame = screen.getByRole("dialog", { name: "Control Center" }).parentElement;
      expect(frame?.style.height).toBe(`${String(was + 100)}px`);
      expect(frame?.style.getPropertyValue("--panel-foot")).toBe("24px");
      window.innerHeight = was + 100;
      fireEvent(window, new Event("resize"));
      await frames(2);
      expect(core.panelDrawn.mock.calls).toEqual([[7, 360, 412, 0, panel.look]]);
    } finally {
      window.innerHeight = was;
      rect.mockRestore();
    }
  });

  it("draws nothing of the Control Center until its reading is in, then draws it whole", async () => {
    let send: (control: ControlView | null) => void = () => undefined;
    const core = {
      ...fakeCore({ panel: { ...panel, stage: "prepare" }, control: null }),
      onControl: vi.fn((listener: (control: ControlView | null) => void) => {
        send = listener;
        return Promise.resolve(() => undefined);
      }),
    };
    const size = { width: 360, height: 412 };
    const rect = vi
      .spyOn(HTMLElement.prototype, "getBoundingClientRect")
      .mockImplementation(() => ({ ...size, x: 0, y: 0, top: 0, left: 0, right: size.width, bottom: size.height, toJSON: () => size }));
    await mounted(core);
    expect(screen.queryByRole("dialog")).toBeNull();
    await frames(2);
    expect(core.panelDrawn).not.toHaveBeenCalled();
    act(() => {
      send(control);
    });
    const dialog = screen.getByRole("dialog", { name: "Control Center" });
    expect(dialog.dataset.stage).toBe("prepare");
    expect(screen.getByRole("slider", { name: "Brightness" })).toBeDefined();
    await frames(2);
    expect(core.panelDrawn.mock.calls).toEqual([[7, 360, 412, 0, panel.look]]);
    rect.mockRestore();
  });

  it("is drawn without a reading that is late, and stays without it while open", async () => {
    vi.useFakeTimers();
    try {
      let send: (control: ControlView | null) => void = () => undefined;
      const core = {
        ...fakeCore({ panel: { ...panel, stage: "prepare" }, control: null }),
        onControl: vi.fn((listener: (control: ControlView | null) => void) => {
          send = listener;
          return Promise.resolve(() => undefined);
        }),
      };
      render(<Panel core={core} />);
      await act(async () => {
        await vi.advanceTimersByTimeAsync(0);
      });
      expect(screen.queryByRole("dialog")).toBeNull();
      await act(async () => {
        await vi.advanceTimersByTimeAsync(CONTROL_WITHIN_MS);
      });
      expect(screen.getByRole("dialog", { name: "Control Center" })).toBeDefined();
      act(() => {
        send(control);
      });
      // No brightness row grows the panel after it was drawn.
      expect(screen.queryByRole("slider", { name: "Brightness" })).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("fades by the core's stage and says when it has faded out", async () => {
    let send: (view: PanelView | null) => void = () => undefined;
    const core = {
      ...fakeCore(),
      onPanel: vi.fn((listener: (view: PanelView | null) => void) => {
        send = listener;
        return Promise.resolve(() => undefined);
      }),
    };
    await mounted(core);
    const dialog = screen.getByRole("dialog", { name: "Control Center" });
    expect(dialog.dataset.stage).toBe("show");
    act(() => {
      send({ ...panel, stage: "leave" });
    });
    expect(dialog.dataset.stage).toBe("leave");
    const end = new Event("transitionend", { bubbles: true });
    Object.assign(end, { propertyName: "opacity" });
    act(() => {
      dialog.dispatchEvent(end);
    });
    expect(core.panelLeft).toHaveBeenCalledWith(7);
  });

  it("starts each panel afresh: nothing of the last one is kept", async () => {
    let send: (view: PanelView | null) => void = () => undefined;
    const core = {
      ...fakeCore({ panel: { ...panel, kind: "clock", tile: "clock" } }),
      onPanel: vi.fn((listener: (view: PanelView | null) => void) => {
        send = listener;
        return Promise.resolve(() => undefined);
      }),
    };
    await mounted(core);
    const clock = screen.getByRole("dialog", { name: "Clock and calendar" });
    act(() => {
      send({ ...panel, seq: 8, stage: "prepare" });
    });
    const next = screen.getByRole("dialog", { name: "Control Center" });
    expect(next).not.toBe(clock);
    expect(next.dataset.stage).toBe("prepare");
  });
});

async function frames(count: number) {
  for (let i = 0; i < count; i++) {
    await act(async () => {
      await new Promise((done) => requestAnimationFrame(done));
    });
  }
}
