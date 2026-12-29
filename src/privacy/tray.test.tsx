import { act, render } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { MirroredIcon, TrayCore, TrayView } from "../ipc/core";
import { fakeIconCore } from "../test/fakeIcons";
import { Tray } from "../tray/Tray";

// KD-098: on a full dock a call's dots must not push the clock or the bell
// off it. The dock gives the tray its room first and lets the apps and
// other programs' tray icons give way (src/dock, "More apps"). It
// measures the tray as one box, the clock in it, and watches that box for
// a change of size. So the dots, the language tile and the bell are
// measured with the clock for as long as they are the tray's own
// children, and they are never taken for one of the icons that give way.

const desk: TrayView = {
  battery: { percent: 82, charging: false, plugged: false },
  wifi: { state: "connected", name: "Home", bars: 4 },
  sound: { volume: 64, muted: false, headphones: false },
  clock: { locale: "en-GB", hour12: false, seconds: false },
  week: { firstDay: 0, firstWeek: 2 },
  quiet: { on: false, windows: true, pending: false },
  order: ["battery", "wifi", "sound", "clock"],
};

/** Another program's tray icon, in the dock. `behind` is the More apps change's field: with room for it, not behind. */
const icon = (id: number, name: string) => ({ id, name, picture: null, hidden: false, behind: false }) as MirroredIcon;

function trayCore(): TrayCore {
  const done = () => Promise.resolve();
  const hears = () => Promise.resolve(() => undefined);
  return {
    ...fakeIconCore([icon(1, "Steam"), icon(2, "Discord")]).core,
    getTray: vi.fn(() => Promise.resolve(desk)),
    onTray: vi.fn(hears),
    setVolume: vi.fn(done),
    setMuted: vi.fn(done),
    openTile: vi.fn(done),
    getPanel: vi.fn(() => Promise.resolve(null)),
    onPanel: vi.fn(hears),
    openClockMenu: vi.fn(done),
    showTooltip: vi.fn(done),
    hideTooltip: vi.fn(done),
    setTrayOrder: vi.fn(done),
    showIconTooltip: vi.fn(done),
    openHiddenIcons: vi.fn(done),
    bell: { read: () => Promise.resolve({ unread: 2 }), listen: hears },
    openBell: vi.fn(done),
    privacy: {
      read: () =>
        Promise.resolve({
          rows: [
            { sensor: "camera" as const, apps: "Google Meet" },
            { sensor: "microphone" as const, apps: "Google Meet" },
          ],
        }),
      listen: hears,
      showFlyout: vi.fn(done),
      openSettings: vi.fn(done),
    },
    language: {
      read: () =>
        Promise.resolve({
          layouts: [
            { id: 1, short: "ENG", region: "US", badge: "EN", name: "English (United States)", keyboard: "US keyboard" },
            { id: 2, short: "FRA", region: "FR", badge: "FR", name: "French (France)", keyboard: "AZERTY" },
          ],
          active: 1,
        }),
      listen: hears,
    },
    openLanguage: vi.fn(done),
  };
}

describe("the tray's own tiles on a full dock (KD-098)", () => {
  it("are the tray's own children, so the dock measures them with the clock and gives them their room", async () => {
    const { container } = render(<Tray core={trayCore()} />);
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    const tray = container.querySelector(".tray");
    expect(tray).not.toBeNull();
    for (const tile of [".tile-privacy", ".tile-language", ".tile-bell", ".tile-clock"]) {
      const found = container.querySelector(tile);
      expect(found, tile).not.toBeNull();
      expect(found?.parentElement, tile).toBe(tray);
    }
  });

  it("are never taken for another program's tray icon, which is what gives way", async () => {
    const { container } = render(<Tray core={trayCore()} />);
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    // The dock drops elements marked as tray icons, last first.
    const givesWay = [...container.querySelectorAll("[data-icon-id]")];
    expect(givesWay).toHaveLength(2);
    for (const tile of [".tile-privacy", ".tile-language", ".tile-bell", ".tile-clock"]) {
      const found = container.querySelector(tile);
      expect(found?.closest("[data-icon-id]"), tile).toBeNull();
      expect(found?.querySelector("[data-icon-id]"), tile).toBeNull();
    }
    // The dots come first and the bell last, with the icons that give way between the dots and the language tile.
    const order = [...(container.querySelector(".tray")?.children ?? [])].map((child) => child.className.split(" ").at(-1));
    expect(order.indexOf("tile-privacy")).toBe(0);
    expect(order.indexOf("tile-language")).toBeGreaterThan(order.indexOf("mirrors"));
    expect(order.indexOf("tile-bell")).toBeGreaterThan(order.indexOf("tile-clock"));
  });
});
