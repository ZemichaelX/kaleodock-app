import { describe, expect, it } from "vitest";
import { ICONS as START } from "./icons";
import { MORE } from "./moreIcons";
import { batteryIcon, networkIcon, soundIcon } from "./iconState";

const ICONS = { ...START, ...MORE };

const battery = (percent: number, charging = false) => ({ percent, charging, plugged: charging });

describe("tray icon states (mapping.json tray_states)", () => {
  it("gives the battery its level drawing, with low and critical in the state colours", () => {
    expect(batteryIcon(battery(100))).toEqual({ name: "battery-full" });
    expect(batteryIcon(battery(88))).toEqual({ name: "battery-full" });
    expect(batteryIcon(battery(82))).toEqual({ name: "battery-high" });
    expect(batteryIcon(battery(60))).toEqual({ name: "battery-high" });
    expect(batteryIcon(battery(44))).toEqual({ name: "battery-half" });
    expect(batteryIcon(battery(31))).toEqual({ name: "battery-quarter" });
    expect(batteryIcon(battery(22))).toEqual({ name: "battery-low", tone: "warn" });
    expect(batteryIcon(battery(8))).toEqual({ name: "battery-low", tone: "down" });
    expect(batteryIcon(battery(3))).toEqual({ name: "battery" });
  });

  it("charges without the warning colour, and shows saver", () => {
    expect(batteryIcon(battery(18, true))).toEqual({ name: "battery-charging" });
    expect(batteryIcon(battery(60), true)).toEqual({ name: "battery-saver" });
    expect(batteryIcon(battery(60, true), true)).toEqual({ name: "battery-charging" });
  });

  it("gives Wi-Fi its bars, off, searching, joining and the wire", () => {
    expect(networkIcon({ state: "connected", name: "Home", bars: 4 })).toBe("wifi");
    expect(networkIcon({ state: "connected", name: "Cafe", bars: 3 })).toBe("wifi-3");
    expect(networkIcon({ state: "connected", name: "Cafe", bars: 2 })).toBe("wifi-2");
    expect(networkIcon({ state: "connected", name: "x", bars: 9 })).toBe("wifi");
    expect(networkIcon({ state: "connected", name: "x", bars: 0 })).toBe("wifi-1");
    expect(networkIcon({ state: "connecting" })).toBe("wifi-1");
    expect(networkIcon({ state: "disconnected" })).toBe("wifi-no-internet");
    expect(networkIcon({ state: "off" })).toBe("wifi-off");
    expect(networkIcon({ state: "wired", link: "internet" })).toBe("router");
    expect(networkIcon({ state: "online", cellular: true })).toBe("globe");
  });

  it("gives the speaker its waves by volume", () => {
    const sound = (volume: number, muted = false, headphones = false) => ({ volume, muted, headphones });
    expect(soundIcon(sound(0))).toBe("volume-none");
    expect(soundIcon(sound(1))).toBe("volume-low");
    expect(soundIcon(sound(33))).toBe("volume-low");
    expect(soundIcon(sound(34))).toBe("volume-medium");
    expect(soundIcon(sound(66))).toBe("volume-medium");
    expect(soundIcon(sound(67))).toBe("volume-high");
    expect(soundIcon(sound(50, true))).toBe("volume-off");
    expect(soundIcon(sound(50, false, true))).toBe("headphones");
  });

  it("draws live levels in twotone and everything else in line", () => {
    expect(ICONS["wifi-2"].style).toBe("twotone");
    expect(ICONS["volume-low"].style).toBe("twotone");
    expect(ICONS.wifi.style).toBe("line");
    expect(ICONS["volume-high"].style).toBe("line");
    for (let p = 0; p <= 100; p += 10) expect(ICONS[batteryIcon(battery(p)).name as keyof typeof ICONS].style).toBe("line");
  });
});
