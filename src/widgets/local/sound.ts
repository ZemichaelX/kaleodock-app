// The PC's sound, as Volume, Audio output, Mini player and their tiles read, change and name it.
import { useReading } from "../useReading";
import type { Device, Level, LocalCore, OutputBy, SoundOutput, Sounds } from "./core";
import type { GlyphName } from "./Glyph";
import { useAsked } from "./useAsked";
import { useHeard } from "./useHeard";

const nothing = () => Promise.resolve(null);
/** One widget that shows the mixer reads it for all. */
const either = (a: boolean, b: boolean) => a || b;

/** The PC's volume, and ways to change it. Raising it also unmutes, as in Windows. */
export function useVolume(core: Pick<LocalCore, "volume">, fixed: Level | undefined): { level: Level | null; set: (percent: number) => void; mute: (muted: boolean) => void } {
  const [level, ask] = useAsked(useHeard(core.volume, fixed));
  return {
    level,
    set: (percent) => {
      core.volume?.set(percent);
      ask({ volume: percent, muted: percent === 0 && (level?.muted ?? false) });
    },
    mute: (muted) => {
      core.volume?.mute(muted);
      if (level) ask({ ...level, muted });
    },
  };
}

/** The devices, and the mixer when `apps` asks for it. */
export function useSounds(
  core: Pick<LocalCore, "readSounds" | "setAppVolume" | "setOutput">,
  apps: boolean,
  fixed: Sounds | undefined,
): { sounds: Sounds | null; setApp: (id: number, percent: number) => void; switchTo: (output: SoundOutput) => void } {
  const [sounds, ask] = useAsked(useReading(core.readSounds ?? nothing, apps, either, fixed));
  return {
    sounds,
    setApp: (id, percent) => {
      core.setAppVolume?.(id, percent);
      if (sounds) ask({ ...sounds, apps: sounds.apps.map((app) => (app.id === id ? { ...app, percent } : app)) });
    },
    switchTo: ({ id }) => {
      core.setOutput?.(id);
      if (sounds) ask({ ...sounds, outputs: sounds.outputs.map((one) => ({ ...one, main: one.id === id })) });
    },
  };
}

export const volumeText = (level: Level | null): string => (level === null ? "–" : level.muted ? "Muted" : `${String(level.volume)}%`);

export function volumeIcon(level: Level | null): GlyphName {
  if (level === null) return "volume-medium";
  if (level.muted) return "volume-off";
  if (level.volume === 0) return "volume-none";
  return level.volume < 34 ? "volume-low" : level.volume < 67 ? "volume-medium" : "volume-high";
}

export const outputIcon = ({ kind }: SoundOutput): GlyphName => (kind === "headphones" ? "headphones" : kind === "screen" ? "monitor" : "volume-medium");

export const mainOutput = (sounds: Sounds | null): SoundOutput | undefined => sounds?.outputs.find(({ main }) => main) ?? sounds?.outputs[0];

/** The one after the device in use, for a press that goes round. */
export function nextOutput({ outputs }: Sounds): SoundOutput | undefined {
  const at = outputs.findIndex(({ main }) => main);
  const next = outputs[(at + 1) % outputs.length];
  return next?.main ? undefined : next;
}

const BY: Record<OutputBy, string> = {
  bluetooth: "Bluetooth",
  usb: "USB",
  screen: "HDMI or DisplayPort",
  builtIn: "Built-in",
  socket: "Headphone socket",
  digital: "Digital out",
  virtual: "Virtual",
};

/** "Bluetooth, 66%": the battery is the paired device's of the same name. */
export function outputWords(output: SoundOutput, devices: readonly Device[] | undefined): { by: string; battery: number | null } {
  const has = (a: string, b: string) => a.toLowerCase().includes(b.toLowerCase());
  const device =
    output.by === "bluetooth" ? devices?.find(({ name, connected }) => connected && name !== "" && (has(name, output.name) || has(output.name, name))) : undefined;
  return { by: BY[output.by], battery: device?.battery ?? null };
}
