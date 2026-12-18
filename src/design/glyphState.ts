import type { TrayView } from "../ipc/core";
import type { GlyphName } from "./glyphs";

type Battery = NonNullable<TrayView["battery"]>;
type Network = NonNullable<TrayView["wifi"]>;
type Sound = NonNullable<TrayView["sound"]>;

/**
 * The battery glyph (system glyphs README, "Picking the state"): the level
 * to the nearest 10; 20 and 10 are the low and critical drawings; while
 * charging the charging drawings, with no warning colour; battery saver
 * on (and not charging) the saver drawing.
 */
export function batteryGlyph(battery: Battery, saver = false): GlyphName {
  const level = Math.min(100, Math.max(0, Math.round(battery.percent / 10) * 10));
  if (battery.charging) return `battery-charging-${String(level)}` as GlyphName;
  if (saver) return "battery-saver";
  if (level === 20) return "battery-20-low";
  if (level === 10) return "battery-10-critical";
  return `battery-${String(level)}` as GlyphName;
}

/** Wi-Fi's bars (1 to 4 while connected, 1 while joining, none while searching), off, or the wired glyph. */
export function networkGlyph(network: Network): GlyphName {
  switch (network.state) {
    case "wired":
      return "ethernet-connected";
    case "off":
      return "wi-fi-off";
    case "disconnected":
      return "wi-fi-0";
    case "connecting":
      return "wi-fi-1";
    case "connected":
      return `wi-fi-${String(Math.min(4, Math.max(1, network.bars)))}` as GlyphName;
  }
}

/** The speaker's waves by volume (none at 0, one to 49%, two from 50%), mute, or headphones. */
export function soundGlyph(sound: Sound): GlyphName {
  if (sound.muted) return "speaker-mute";
  if (sound.headphones) return "headphones-default";
  if (sound.volume <= 0) return "speaker-0";
  return sound.volume < 50 ? "speaker-1" : "speaker-2";
}
