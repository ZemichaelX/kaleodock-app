import type { TrayView } from "../ipc/core";
import type { IconName } from "./icons";

type Battery = NonNullable<TrayView["battery"]>;
type Network = NonNullable<TrayView["wifi"]>;
type Sound = NonNullable<TrayView["sound"]>;

/** An icon and, for battery low and critical, its state colour. */
export interface IconState {
  name: IconName;
  tone?: "warn" | "down";
}

/**
 * The battery icon (design/kitset/mapping.json, tray_states.battery): the
 * level to the nearest 10, full from 90, high from 60, half from 40,
 * quarter at 30, low at 20 (state/warn) and 10 (state/down), empty at 0.
 * Charging shows the charging drawing with no warning colour; battery
 * saver on (and not charging) the saver drawing.
 */
export function batteryIcon(battery: Battery, saver = false): IconState {
  const level = Math.min(100, Math.max(0, Math.round(battery.percent / 10) * 10));
  if (battery.charging) return { name: "battery-charging" };
  if (saver) return { name: "battery-saver" };
  if (level >= 90) return { name: "battery-full" };
  if (level >= 60) return { name: "battery-high" };
  if (level >= 40) return { name: "battery-half" };
  if (level === 30) return { name: "battery-quarter" };
  if (level === 20) return { name: "battery-low", tone: "warn" };
  if (level === 10) return { name: "battery-low", tone: "down" };
  return { name: "battery" };
}

/** Wi-Fi bars (tray_states.wifi) as their icon: four is the full line drawing. */
export function wifiBars(bars: number): IconName {
  const count = Math.min(4, Math.max(1, Math.round(bars)));
  if (count === 4) return "wifi";
  if (count === 3) return "wifi-3";
  return count === 2 ? "wifi-2" : "wifi-1";
}

/**
 * The network icon (tray_states.wifi): Wi-Fi's bars while connected, one
 * bar while joining, "no internet" while searching with no network, off,
 * the router for a wired connection, or the globe for any other.
 */
export function networkIcon(network: Network): IconName {
  switch (network.state) {
    case "wired":
      return "router";
    case "off":
      return "wifi-off";
    case "disconnected":
      return "wifi-no-internet";
    case "connecting":
      return "wifi-1";
    case "connected":
      return wifiBars(network.bars);
    case "online":
      return "globe";
  }
}

/**
 * The speaker icon (tray_states.volume): high above 66%, medium from 34%,
 * low from 1%, none at 0 (not muted); muted; headphones when the output is
 * headphones.
 */
export function soundIcon(sound: Sound): IconName {
  if (sound.muted) return "volume-off";
  if (sound.headphones) return "headphones";
  if (sound.volume <= 0) return "volume-none";
  if (sound.volume <= 33) return "volume-low";
  return sound.volume <= 66 ? "volume-medium" : "volume-high";
}
