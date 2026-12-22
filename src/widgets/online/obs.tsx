// What the four OBS widgets share: the core they ask
// (src-tauri/src/online/obs.rs), and the figures' words.
// All of it stays on this PC.
import type { IconName } from "../../design/icons";
import type {
  CalendarView,
  ObsAccount_Serialize as ObsAccount,
  ObsAction,
  ObsRecording_Serialize as ObsRecording,
  ObsStatus_Serialize as ObsStatus,
  ObsStream,
  WidgetSize,
} from "../../ipc/bindings";
import { useOnline } from "./core";
import type { Reading } from "./core";

export type { ObsAccount, ObsStatus };

/** The OBS widgets' commands. Every function stays the same one, so hooks can depend on it. */
export interface ObsCore {
  account: () => Promise<ObsAccount>;
  onAccount: (listener: (account: ObsAccount) => void) => Promise<() => void>;
  connect: (port: number, password: string) => void;
  /** Forgets OBS and its password. */
  disconnect: () => void;
  status: () => Promise<Reading<ObsStatus>>;
  /** Presses a button in OBS; whether OBS did it. */
  act: (action: ObsAction) => Promise<boolean>;
}

export interface ObsWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: ObsCore;
  takeKeyboard: () => void;
  /** For tests and the design shots: the time now. */
  now?: number | undefined;
}

/** OBS is on this PC: a look every two seconds while it is live is nothing. */
const SOONEST = 1_000;

/** OBS doesn't depend on the network, so it coming back changes nothing. */
const nothing = () => Promise.resolve();

export function useObs(core: ObsCore, on = true): Reading<ObsStatus> | null {
  return useOnline(on ? core.status : null, nothing, SOONEST);
}

/** What a widget says while there is nothing to measure. */
export function without(reading: Reading<ObsStatus> | null, idle: string): string {
  if (reading?.value) return idle;
  switch (reading?.health) {
    case undefined:
    case "waiting":
      return "Looking for OBS";
    default:
      return "OBS is not open.";
  }
}

/** "1:24:08", "4:08". */
export function clock(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  const two = (value: number) => String(value).padStart(2, "0");
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${String(minutes)}:${two(seconds % 60)}`;
  return `${String(Math.floor(minutes / 60))}:${two(minutes % 60)}:${two(seconds % 60)}`;
}

/** The share of the stream's frames the network dropped: "0.01". */
export function share(stream: ObsStream, locale: string | undefined): string {
  const part = stream.frames === 0 ? 0 : (stream.network / stream.frames) * 100;
  const digits = part >= 10 ? 1 : 2;
  // Whole zero reads as none, not as a measurement.
  if (stream.network === 0) return "0";
  return new Intl.NumberFormat(locale, { minimumFractionDigits: digits, maximumFractionDigits: digits }).format(part);
}

/** "5.8" from 5,820 kbps. */
export function mbps(kbps: number, locale: string | undefined): string {
  return new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(kbps / 1000);
}

const GB = 1024 ** 3;

/** "9.6 GB", "212 GB", "850 MB", as Explorer counts them. */
export function bytes(count: number, locale: string | undefined): string {
  const format = (value: number, digits: number) =>
    new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(value);
  if (count < GB) return `${format(count / 1024 ** 2, 0)} MB`;
  if (count < 1000 * GB) return `${format(count / GB, count < 100 * GB ? 1 : 0)} GB`;
  return `${format(count / (1024 * GB), 1)} TB`;
}

/** How the stream does over the last minute: a chip's word and tone. */
export function doing(stream: ObsStream, good: string): { word: string; tone: "up" | "warn" | "down" } {
  if (stream.reconnecting) return { word: "Retrying", tone: "down" };
  const lately = stream.lately ?? 0;
  if (lately >= 0.05) return { word: "Dropping", tone: "down" };
  if (lately >= 0.01) return { word: "Dropping", tone: "warn" };
  return { word: good, tone: "up" };
}

/** A figure with its name, on a well (Figma's stat). */
export function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="kd-on-stat kd-on-stat-low">
      <span className="kd-w-label kd-on-clip">{label}</span>
      {/* A well has room for "5.8 Mbps". */}
      <span className={value.length > 8 ? "kd-w-title kd-on-clip" : "kd-w-display-s kd-on-clip"}>{value}</span>
    </div>
  );
}

/** A large figure and its unit, on one line. */
export function Figure({ value, unit, big }: { value: string; unit?: string; big?: boolean }) {
  return (
    <span className="kd-on-figure">
      <span className={big ? "kd-w-display-xl" : "kd-w-display-l"}>{value}</span>
      {unit !== undefined && <span className="kd-w-title">{unit}</span>}
    </span>
  );
}

export type ObsIcon = Extract<IconName, "broadcast" | "upload" | "alert-triangle" | "record">;

/** The recording's own time: it stands still while paused. */
export const recorded = (recording: ObsRecording, now: number): number =>
  recording.paused ? (recording.durationMs ?? 0) : now - (recording.startedMs ?? now);
