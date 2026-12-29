// Latency: what the widget keeps, and what it works out of the pings.
import type {
  LatencyFound,
  LatencySample_Serialize as LatencySample,
  LatencyTrend_Serialize as LatencyTrend,
} from "../../ipc/bindings";
import { useMemo } from "react";
import { useOnline } from "./core";
import type { Reading } from "./core";
import { useKept } from "./keep";

export type { LatencySample, LatencyTrend };

/** The way to the pings (src-tauri/src/online/latency.rs). */
export interface LatencyCore {
  trend: (host: string) => Promise<Reading<LatencyTrend>>;
  find: (address: string) => Promise<LatencyFound>;
  backOnline: () => Promise<unknown>;
}

/** The server a widget follows; "" before there is one. */
export interface Server {
  host: string;
}

export const NO_SERVER: Server = { host: "" };

export const isServer = (value: unknown): value is Server =>
  typeof value === "object" && value !== null && "host" in value && typeof value.host === "string";

export function useLatency(id: number, core: LatencyCore) {
  const [{ host }, change] = useKept(id, isServer, NO_SERVER);
  const read = useMemo(() => (host === "" ? null : () => core.trend(host)), [host, core]);
  return { host, change, reading: useOnline(read, core.backOnline) };
}

export interface Line {
  /** The latest answer; null when the last ping had none. */
  now: number | null;
  /** How much one answer differs from the one before it, on average. */
  jitter: number | null;
  /** The share of pings without an answer, in percent. */
  loss: number;
  slowest: number | null;
  /** The answers, oldest first. */
  answers: number[];
}

export function lineOf(samples: readonly LatencySample[]): Line {
  const answers = samples.flatMap(({ ms }) => (ms === null ? [] : [ms]));
  const steps = answers.slice(1).map((ms, at) => Math.abs(ms - (answers[at] ?? ms)));
  return {
    now: samples.at(-1)?.ms ?? null,
    jitter: steps.length === 0 ? null : Math.round(steps.reduce((sum, step) => sum + step, 0) / steps.length),
    loss: samples.length === 0 ? 0 : Math.round((100 * (samples.length - answers.length)) / samples.length),
    slowest: answers.length === 0 ? null : Math.max(...answers),
    answers,
  };
}

/** How it feels in a game or a call: by the usual answer, not the latest one, and by what is lost. */
export function quality({ answers, loss }: Line): { word: string; tone: "up" | "warn" | "down"; bars: number } {
  if (answers.length === 0) return { word: "No answer", tone: "down", bars: 0 };
  const usual = [...answers].sort((a, b) => a - b)[Math.floor(answers.length / 2)] ?? 0;
  if (usual >= 150 || loss >= 10) return { word: "Poor", tone: "down", bars: 1 };
  if (usual >= 80 || loss >= 3) return { word: "Fair", tone: "warn", bars: 2 };
  return { word: "Good", tone: "up", bars: usual >= 40 ? 3 : 4 };
}

/** Windows measures whole milliseconds: 0 is less than one. */
export const figure = (ms: number | null): string => (ms === null ? "–" : ms === 0 ? "<1" : String(ms));
