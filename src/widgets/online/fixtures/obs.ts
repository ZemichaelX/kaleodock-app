// OBS in the middle of a stream and a recording, for the tests and the
// design shots: Figma's own figures. Typed as the command sends it.
import type { ObsStatus_Serialize as ObsStatus, ObsStream } from "../../../ipc/bindings";

/** 21 December 2026, 21:27:08 in Amsterdam. */
export const OBS_NOW = 1_797_884_828_000;

/** The minutes that dropped frames, of the last 30. */
const DROPS: Partial<Record<number, number>> = { 2: 1, 6: 9, 12: 38, 13: 3, 20: 1 };

export const stream: ObsStream = {
  startedMs: OBS_NOW - 5_048_000,
  reconnecting: false,
  kbps: 5820,
  curve: Array.from({ length: 60 }, (_, at) => 5820 + Math.round(110 * Math.sin(at / 3) + 60 * Math.sin(at * 1.7))),
  network: 38,
  encoder: 0,
  render: 0,
  frames: 302_880,
  drops: Array.from({ length: 30 }, (_, at) => DROPS[at] ?? 0),
  lately: 0,
  fps: 60,
};

export const status: ObsStatus = {
  stream,
  recording: {
    startedMs: OBS_NOW - 4_732_000,
    durationMs: 4_732_000,
    paused: false,
    bytes: 9.6 * 1024 ** 3,
    freeBytes: 212 * 1024 ** 3,
    diskBytes: 1000 * 1024 ** 3,
  },
  scene: "Fieldnote demo",
  video: "1080p 60",
  targetKbps: 6000,
  encoder: "NVENC",
  format: "MKV",
  disk: "C",
  longestMs: 5_048_000,
};
