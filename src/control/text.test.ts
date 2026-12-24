import { describe, expect, it } from "vitest";
import type { ControlView } from "../ipc/core";
import { batteryLine, duration, networkTile, outputLabels } from "./text";

const control: ControlView = {
  wifi: "on",
  bluetooth: "off",
  brightness: 70,
  batterySaver: false,
  minutesLeft: 310,
  minutesToFull: 45,
  micMuted: false,
  outputs: [],
  warmScreen: false,
};

describe("duration", () => {
  it("writes hours and minutes as the Control Center does", () => {
    expect(duration(310)).toBe("5 h 10 min");
    expect(duration(45)).toBe("45 min");
    expect(duration(120)).toBe("2 h");
    expect(duration(0)).toBe("1 min");
  });
});

describe("batteryLine", () => {
  it("gives the time left on battery, once Windows has one", () => {
    const battery = { percent: 82, charging: false, plugged: false };
    expect(batteryLine(battery, control)).toBe("About 5 h 10 min left");
    expect(batteryLine(battery, { ...control, minutesLeft: null })).toBe("Working out the time left");
    expect(batteryLine(battery, null)).toBe("Working out the time left");
  });

  it("gives the time to full while charging", () => {
    const battery = { percent: 60, charging: true, plugged: true };
    expect(batteryLine(battery, control)).toBe("About 45 min to full");
    expect(batteryLine(battery, { ...control, minutesToFull: null })).toBe("Charging");
  });

  it("says plugged in or fully charged on power, not charging", () => {
    expect(batteryLine({ percent: 80, charging: false, plugged: true }, control)).toBe("Plugged in");
    expect(batteryLine({ percent: 100, charging: false, plugged: true }, control)).toBe("Fully charged");
  });
});

describe("networkTile", () => {
  it("shows Ethernet while a wire is in use", () => {
    expect(networkTile({ state: "wired", link: "internet" }, "on")).toEqual({ kind: "ethernet", detail: "Connected" });
    expect(networkTile({ state: "wired", link: "local" }, "on")).toEqual({ kind: "ethernet", detail: "No internet" });
  });

  it("never says there is no connection while there is one", () => {
    const cellular = { state: "online", cellular: true } as const;
    const other = { state: "online", cellular: false } as const;
    // With Wi-Fi, its switch stays.
    expect(networkTile(cellular, "on")).toEqual({ kind: "wifi", on: true, detail: "Using cellular" });
    expect(networkTile(other, "on")).toEqual({ kind: "wifi", on: true, detail: "Not in use" });
    expect(networkTile(cellular, "off")).toEqual({ kind: "wifi", on: false, detail: "Off" });
    expect(networkTile(cellular, null)).toEqual({ kind: "online", name: "Cellular", detail: "Connected" });
    expect(networkTile(other, null)).toEqual({ kind: "online", name: "Internet", detail: "Connected" });
  });

  it("shows Wi-Fi's network, or why there is none", () => {
    expect(networkTile({ state: "connected", name: "Home", bars: 4 }, "on")).toEqual({
      kind: "wifi",
      on: true,
      detail: "Home",
    });
    expect(networkTile({ state: "connecting" }, "on")).toEqual({ kind: "wifi", on: true, detail: "Connecting" });
    expect(networkTile({ state: "disconnected" }, "on")).toEqual({ kind: "wifi", on: true, detail: "Not connected" });
    expect(networkTile({ state: "off" }, "off")).toEqual({ kind: "wifi", on: false, detail: "Off" });
  });

  it("falls back on the tray while the radio isn't read yet", () => {
    expect(networkTile({ state: "connected", name: "Home", bars: 4 }, null).kind).toBe("wifi");
    expect(networkTile({ state: "off" }, null)).toEqual({ kind: "wifi", on: false, detail: "Off" });
  });
});

describe("outputLabels", () => {
  it("names each device by its kind, or by its own name when two share one", () => {
    const speakers = { id: "a", name: "Realtek Speakers", headphones: false, default: true };
    const headset = { id: "b", name: "WH-1000XM5", headphones: true, default: false };
    const monitor = { id: "c", name: "DELL U2723QE", headphones: false, default: false };
    expect(outputLabels([speakers, headset])).toEqual(["Speakers", "Headphones"]);
    expect(outputLabels([speakers, headset, monitor])).toEqual(["Realtek Speakers", "Headphones", "DELL U2723QE"]);
  });
});
