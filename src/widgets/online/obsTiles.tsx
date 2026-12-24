import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";
import { Small } from "../../dock/Small";
import type { ObsStatus_Serialize as ObsStatus } from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import { useTick } from "../local/ticker";
import { spanText } from "../local/when";
import type { Reading } from "./core";
import { clock, mbps, recorded, share, useObs, without } from "./obs";
import type { ObsIcon } from "./obs";
import { Figure } from "./tile";
import type { TileProps } from "./tile";

/** A tile with one word on it: OBS isn't set up, isn't open, or has nothing going. */
function word(icon: ObsIcon, label: string, said: string): { label: string; children: ReactNode } {
  return {
    label,
    children: (
      <>
        <Icon name={icon} size={20} />
        <span className="dock-w-label">{said}</span>
        {said !== "" && <Small forms={[said, "Off"]} />}
      </>
    ),
  };
}

/**
 * OBS behind a tile, or the tile to draw instead. The dock has no field to
 * type a password in, so the tile says where to.
 */
function useTile(
  { core: { obs } }: TileProps,
  icon: ObsIcon,
  name: string,
): { reading: Reading<ObsStatus> | null; instead: { label: string; children: ReactNode } } {
  const account = useCoreValue(obs.account, obs.onAccount);
  const on = account?.state === "in";
  const reading = useObs(obs, on);
  if (!account) return { reading: null, instead: word(icon, name, "") };
  if (!on) {
    return { reading: null, instead: word(icon, `${name}. Set up OBS on a desktop widget`, "Set up OBS") };
  }
  const idle = icon === "record" ? "Not recording" : "Not live";
  const said = reading === null || reading.health === "waiting" ? "" : reading.value ? idle : "OBS closed";
  return { reading, instead: word(icon, `${name}. ${without(reading, idle)}`, said) };
}

export function LiveTimerTile(props: TileProps) {
  const { reading, instead } = useTile(props, "broadcast", "Live timer");
  const stream = reading?.value?.stream;
  const now = useTick(stream ? "second" : null, props.now);
  if (!stream) return props.frame(instead);
  return props.frame({
    label: stream.reconnecting ? "Live timer, reconnecting" : "Live timer, live",
    children: (
      <>
        <Small icon="broadcast" />
        <span className="dock-w-dot kd-on-dot-live" data-slow={stream.reconnecting ? "" : undefined} />
        <Figure value={clock(now - (stream.startedMs ?? now))} short={[spanText(now - (stream.startedMs ?? now))]} unit="live" />
      </>
    ),
  });
}

export function BitrateTile(props: TileProps) {
  const { reading, instead } = useTile(props, "upload", "Bitrate");
  const stream = reading?.value?.stream;
  if (!stream) return props.frame(instead);
  const value = mbps(stream.kbps, undefined);
  return props.frame({
    label: `Bitrate, ${value} Mbps`,
    children: (
      <>
        <Icon name="upload" size={20} />
        <Figure value={value} unit="Mbps" />
      </>
    ),
  });
}

export function DroppedFramesTile(props: TileProps) {
  const { reading, instead } = useTile(props, "alert-triangle", "Dropped frames");
  const stream = reading?.value?.stream;
  if (!stream) return props.frame(instead);
  const value = `${share(stream, undefined)}%`;
  return props.frame({
    label: `Dropped frames, ${value}`,
    children: (
      <>
        <Icon name="alert-triangle" size={20} />
        <Figure value={value} unit="dropped" />
      </>
    ),
  });
}

export function RecordingTile(props: TileProps) {
  const { reading, instead } = useTile(props, "record", "Recording");
  const recording = reading?.value?.recording;
  const now = useTick(recording && !recording.paused ? "second" : null, props.now);
  if (!recording) return props.frame(instead);
  const state = recording.paused ? "Paused" : "Rec";
  return props.frame({
    label: recording.paused ? "Recording, paused" : "Recording now",
    children: (
      <>
        <Small icon="record" />
        <span className="dock-w-dot kd-on-dot-live" data-slow={recording.paused ? "" : undefined} />
        <span className="dock-w-label kd-on-ink">{state}</span>
        <Figure value={clock(recorded(recording, now))} short={[spanText(recorded(recording, now))]} />
      </>
    ),
  });
}
