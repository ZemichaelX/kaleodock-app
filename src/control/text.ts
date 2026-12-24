import type { ControlView, TrayView } from "../ipc/core";

type Battery = NonNullable<TrayView["battery"]>;
type Network = TrayView["wifi"];

/** Minutes as the Control Center writes them (Figma 882:43124): "5 h 10 min". */
export function duration(minutes: number): string {
  const hours = Math.floor(minutes / 60);
  const rest = Math.round(minutes % 60);
  if (hours === 0) return `${String(Math.max(1, rest))} min`;
  return rest === 0 ? `${String(hours)} h` : `${String(hours)} h ${String(rest)} min`;
}

/** The line beside the charge: time left, time to full, or the power state. */
export function batteryLine(battery: Battery, control: ControlView | null): string {
  if (battery.charging) {
    const toFull = control?.minutesToFull;
    return toFull ? `About ${duration(toFull)} to full` : "Charging";
  }
  if (battery.plugged) return battery.percent >= 100 ? "Fully charged" : "Plugged in";
  const left = control?.minutesLeft;
  return left ? `About ${duration(left)} left` : "Working out the time left";
}

/**
 * The first tile: Wi-Fi, or Ethernet while a wired connection is in use. A
 * PC without Wi-Fi that is online some other way says that; one with Wi-Fi
 * keeps its switch.
 */
export type NetworkTile =
  | { kind: "online"; name: string; detail: string }
  | { kind: "ethernet"; detail: string }
  | { kind: "wifi"; on: boolean; detail: string };

export function networkTile(network: Network, wifi: ControlView["wifi"]): NetworkTile {
  if (network?.state === "wired") {
    const detail = { internet: "Connected", local: "No internet", none: "Not connected" }[network.link];
    return { kind: "ethernet", detail };
  }
  if (network?.state === "online" && wifi === null) {
    return { kind: "online", name: network.cellular ? "Cellular" : "Internet", detail: "Connected" };
  }
  const on = wifi === "on" || (wifi === null && network !== null && network.state !== "off");
  if (!on) return { kind: "wifi", on: false, detail: "Off" };
  switch (network?.state) {
    case "connected":
      return { kind: "wifi", on, detail: network.name || "Connected" };
    case "connecting":
      return { kind: "wifi", on, detail: "Connecting" };
    case "online":
      return { kind: "wifi", on, detail: network.cellular ? "Using cellular" : "Not in use" };
    default:
      return { kind: "wifi", on, detail: "Not connected" };
  }
}

/** A playback device's segment: its kind, or its own name when two share one. */
export function outputLabels(outputs: ControlView["outputs"]): string[] {
  const kinds = outputs.map((output) => (output.headphones ? "Headphones" : "Speakers"));
  return outputs.map((output, at) =>
    kinds.filter((kind) => kind === kinds[at]).length > 1 ? output.name : (kinds[at] ?? output.name),
  );
}
