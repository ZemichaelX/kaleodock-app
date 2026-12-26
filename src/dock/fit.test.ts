import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { fitApps, KEPT_APPS, KEPT_ICONS, LEAST_TILE_PX, SMALL_DOCK } from "./fit";
import type { Room } from "./fit";

/** What the apps take along the dock once fitted, "More apps" included. */
function taken(room: Room) {
  const { scale, shown } = fitApps(room);
  const slots = 2 + shown + (shown < room.apps ? 1 : 0);
  return scale * (slots * room.slot + (slots - 1) * room.gap);
}

const medium = { slot: 44, gap: 6, least: SMALL_DOCK, icons: 0, icon: 48, tray: 0, tile: 40 };

describe("fitting the apps", () => {
  it("keeps full size while there is room", () => {
    expect(fitApps({ ...medium, free: 1200, apps: 16 })).toEqual({ scale: 1, shown: 16, icons: 0, tray: 1 });
  });

  it("shrinks the slots before it hides any app", () => {
    const { scale, shown } = fitApps({ ...medium, free: 750, apps: 16 });
    expect(shown).toBe(16);
    expect(scale).toBeCloseTo(750 / (18 * 44 + 17 * 6));
  });

  it("never takes more room than there is, at any size, scale and number of apps", () => {
    for (const slot of [34, 44, 54]) {
      for (let free = 34 * 3 + 5 * 2; free <= 2000; free += 7) {
        for (let apps = 0; apps <= 60; apps += 3) {
          const room = { slot, gap: slot / 11, least: Math.min(1, 34 / slot), icons: 0, icon: 48, tray: 0, tile: 40, free, apps };
          expect(taken(room), JSON.stringify(room)).toBeLessThanOrEqual(free + 0.001);
          expect(fitApps(room).scale * slot).toBeGreaterThanOrEqual(34 - 0.001);
        }
      }
    }
  });

  // KD-072: 1920 x 1080 at 150% leaves a side dock 720 px, less the tray.
  it("has room for the tray and the clock with 16 apps on a side dock at 150%", () => {
    const room = { ...medium, free: 720 - 32 - 20 - 236, apps: 16 };
    const { shown } = fitApps(room);
    expect(shown).toBeLessThan(16);
    expect(shown).toBeGreaterThan(6);
    expect(taken(room)).toBeLessThanOrEqual(room.free + 0.001);
    // Half size, the rule before, ran past it.
    expect(0.5 * (18 * 44 + 17 * 6)).toBeGreaterThan(room.free);
  });

  // KD-336: with 17 pins on a side of a 150% screen the icons were 16 px.
  it("never shows a slot smaller than on an S dock, and an S dock shrinks none", () => {
    // The size stands in Apps.css as well; the two have to say the same.
    const appsCss = readFileSync("src/dock/Apps.css", "utf8");
    expect(/data-size="s"\] \{\s*--app-k: ([\d.]+)/.exec(appsCss)?.[1]).toBe(SMALL_DOCK.toFixed(4));
    for (const k of [SMALL_DOCK, 1, 76 / 62]) {
      const least = SMALL_DOCK / k;
      for (let free = 120; free <= 1900; free += 10) {
        const fit = fitApps({ ...medium, slot: 44 * k, gap: 6 * k, least, free, apps: 17 });
        expect(fit.scale * k, JSON.stringify({ k, free, ...fit })).toBeGreaterThanOrEqual(SMALL_DOCK - 1e-9);
      }
    }
    // Room for 11 of an S dock's slots: Start, Search, eight pins and the button.
    expect(fitApps({ ...medium, free: 432, apps: 17 }).shown).toBe(8);
  });

  it("hides more than one app or none: the button takes one's place", () => {
    for (let free = 200; free <= 900; free += 1) {
      const { shown } = fitApps({ ...medium, free, apps: 20 });
      expect(shown).not.toBe(19);
    }
  });

  it("shows every app and icon where nothing has a size", () => {
    expect(fitApps({ slot: 0, gap: 0, least: 1, free: 0, apps: 5, icons: 3, icon: 0, tray: 0, tile: 0 })).toEqual({
      scale: 1,
      shown: 5,
      icons: 3,
      tray: 1,
    });
  });
});

// KD-084: the clock went off the glass with 8 icons on a side dock at 150%
// and with 24 on the bottom one.
describe("other programs' tray icons", () => {
  /** What the arrow, the four tiles and the clock take with `icons` tray icons before them. */
  const tray = (icons: number) => 48 + icons * 48 + 3 * 48 + 40 + 24;
  const dock = (long: number, apps: number, icons: number): Room => ({
    ...medium,
    free: long - 20 - tray(icons),
    apps,
    icons,
    tray: tray(icons),
  });

  it("keeps the arrow, the tray and the clock on the glass, whatever there is", () => {
    for (const long of [416, 656, 1216, 1856]) {
      for (let apps = 0; apps <= 40; apps += 4) {
        for (let icons = 0; icons <= 30; icons += 1) {
          const room = dock(long, apps, icons);
          const fit = fitApps(room);
          const all = taken(room) + tray(fit.icons) + 20;
          expect(all, JSON.stringify({ long, ...room, ...fit })).toBeLessThanOrEqual(long + 0.001);
        }
      }
    }
  });

  it("gives up room in order: slots, icons over four, apps over three, the last four icons, the last three apps", () => {
    // Slots shrink before any icon goes.
    const slots = fitApps(dock(1216, 12, 6));
    expect(slots).toMatchObject({ shown: 12, icons: 6 });
    expect(slots.scale).toBeLessThan(1);
    // Then icons, down to four, before any app does.
    const icons = fitApps(dock(1216, 16, 12));
    expect(icons.shown).toBe(16);
    expect(icons.icons).toBeLessThan(12);
    expect(icons.icons).toBeGreaterThanOrEqual(KEPT_ICONS);
    // Then apps, with four icons left.
    const apps = fitApps(dock(800, 16, 8));
    expect(apps.icons).toBe(KEPT_ICONS);
    expect(apps.shown).toBeLessThan(16);
    expect(apps.shown).toBeGreaterThan(KEPT_APPS);
    // Then the last four, with three apps left.
    const four = fitApps(dock(540, 16, 8));
    expect(four.shown).toBe(KEPT_APPS);
    expect(four.icons).toBeLessThan(KEPT_ICONS);
    // Then the last three.
    const three = fitApps(dock(400, 16, 8));
    expect(three.shown).toBeLessThan(KEPT_APPS);
    expect(three.icons).toBe(0);
  });

  it("keeps three apps in sight while a tray icon is, whatever there is", () => {
    for (let long = 380; long <= 1216; long += 4) {
      for (const apps of [1, 2, 3, 4, 10, 40]) {
        for (const icons of [0, 2, 4, 9, 24]) {
          const fit = fitApps(dock(long, apps, icons));
          const at = JSON.stringify({ long, apps, with: icons, ...fit });
          if (fit.icons > 0) expect(fit.shown, at).toBeGreaterThanOrEqual(Math.min(apps, KEPT_APPS));
          // Icons over four are gone before the first app is.
          if (fit.shown < apps) expect(fit.icons, at).toBeLessThanOrEqual(KEPT_ICONS);
        }
      }
    }
  });

  it("hides no more than it takes", () => {
    const room = dock(1216, 16, 12);
    const { icons } = fitApps(room);
    const least = SMALL_DOCK;
    const one = 18 * room.slot + 17 * room.gap;
    // With one more icon the slots would be smaller than on an S dock.
    expect(room.free + (12 - icons - 1) * room.icon).toBeLessThan(least * one);
  });

  // KD-098: a video call's dots pushed the clock off. Three sensors on a
  // side dock take 94 px, the language and the bell 48 each.
  it("shrinks the tray itself only where it is longer than the dock alone", () => {
    const calls = 102 + 48 + 48;
    const long = (icons: number) => tray(icons) + calls;
    const on = (glass: number, apps: number, icons: number) =>
      fitApps({ ...dock(glass - calls, apps, icons), tray: long(icons) });
    for (const glass of [508, 540, 720, 1216]) {
      for (const apps of [0, 1, 16, 60]) {
        for (const icons of [0, 1, 8, 24]) {
          const fit = on(glass, apps, icons);
          const slots = 2 + fit.shown + (fit.shown < apps ? 1 : 0);
          const all = fit.scale * (slots * 44 + (slots - 1) * 6) + fit.tray * long(fit.icons) + 20;
          const at = JSON.stringify({ glass, apps, with: icons, ...fit });
          expect(all, at).toBeLessThanOrEqual(glass + 0.001);
          expect(fit.tray * 40, at).toBeGreaterThanOrEqual(LEAST_TILE_PX);
          // Every app and icon goes behind its button first.
          if (fit.tray < 1) expect([fit.shown, fit.icons], at).toEqual([0, 0]);
        }
      }
    }
    expect(on(508, 16, 8).tray).toBeLessThan(1);
    expect(on(720, 16, 8).tray).toBe(1);
  });
});
