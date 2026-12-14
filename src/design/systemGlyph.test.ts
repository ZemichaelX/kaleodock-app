import { describe, expect, it } from "vitest";
import { REGULAR_16, REGULAR_20, TRAY_20 } from "./glyphs";
import { batteryGlyph, networkGlyph, soundGlyph } from "./systemGlyph";

const battery = (percent: number, charging = false) => ({ percent, charging, plugged: charging });

describe("system glyph states", () => {
  it("rounds the battery to the nearest 10, with the low and critical drawings", () => {
    expect(batteryGlyph(battery(82))).toBe("battery-80");
    expect(batteryGlyph(battery(100))).toBe("battery-100");
    expect(batteryGlyph(battery(22))).toBe("battery-20-low");
    expect(batteryGlyph(battery(8))).toBe("battery-10-critical");
    expect(batteryGlyph(battery(3))).toBe("battery-0");
  });

  it("charges without the warning colour, and shows saver", () => {
    expect(batteryGlyph(battery(18, true))).toBe("battery-charging-20");
    expect(batteryGlyph(battery(60), true)).toBe("battery-saver");
    expect(batteryGlyph(battery(60, true), true)).toBe("battery-charging-60");
  });

  it("gives Wi-Fi its bars, off, searching, joining and the wire", () => {
    expect(networkGlyph({ state: "connected", name: "Home", bars: 4 })).toBe("wi-fi-4");
    expect(networkGlyph({ state: "connected", name: "Cafe", bars: 2 })).toBe("wi-fi-2");
    expect(networkGlyph({ state: "connected", name: "x", bars: 9 })).toBe("wi-fi-4");
    expect(networkGlyph({ state: "connecting" })).toBe("wi-fi-1");
    expect(networkGlyph({ state: "disconnected" })).toBe("wi-fi-0");
    expect(networkGlyph({ state: "off" })).toBe("wi-fi-off");
    expect(networkGlyph({ state: "wired", link: "internet" })).toBe("ethernet-connected");
  });

  it("gives the speaker its waves by volume", () => {
    const sound = (volume: number, muted = false, headphones = false) => ({ volume, muted, headphones });
    expect(soundGlyph(sound(0))).toBe("speaker-0");
    expect(soundGlyph(sound(30))).toBe("speaker-1");
    expect(soundGlyph(sound(50))).toBe("speaker-2");
    expect(soundGlyph(sound(50, true))).toBe("speaker-mute");
    expect(soundGlyph(sound(50, false, true))).toBe("headphones-default");
  });

  it("names only glyphs the handoff has, in every set", () => {
    const names = [
      ...[0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100].flatMap((p) => [
        batteryGlyph(battery(p)),
        batteryGlyph(battery(p, true)),
      ]),
      ...[1, 2, 3, 4].map((bars) => networkGlyph({ state: "connected", name: "", bars })),
    ];
    for (const name of names) {
      expect(TRAY_20[name].length, name).toBeGreaterThan(0);
      expect(REGULAR_20[name].length, name).toBeGreaterThan(0);
      expect(REGULAR_16[name].length, name).toBeGreaterThan(0);
    }
  });
});
