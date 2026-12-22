// Breathing (Figma 274:30607): four seconds in, six out, for one, three or
// five minutes.
import { useEffect, useState } from "react";
import type { Store } from "./store";
import { useStore } from "./store";
import { useTick } from "./ticker";
import { MINUTE, midnight } from "./when";

export const IN = 4;
export const OUT = 6;
export const LENGTHS = [1, 3, 5] as const;
export type Length = (typeof LENGTHS)[number];

/** Between Start and the first breath, for the circle to come in. */
const READY = 1000;

export interface Breath {
  minutes: Length;
  /** Today's sessions that were seen through. */
  done: readonly { at: number; minutes: number }[];
}

export const breathStore: Store<Breath> = {
  prefix: "kd.breath",
  fresh: () => ({ minutes: 1, done: [] }),
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { minutes, done } = value as Record<string, unknown>;
    const length = LENGTHS.find((one) => one === minutes);
    const all = (Array.isArray(done) ? done : []) as Partial<Breath["done"][number]>[];
    const read = all.flatMap((one) => (typeof one.at === "number" && typeof one.minutes === "number" ? [{ at: one.at, minutes: one.minutes }] : []));
    return length === undefined ? null : { minutes: length, done: read };
  },
};

export interface Session {
  /** The first breath, on a whole second so the words change with the circle. */
  from: number;
  to: number;
}

export function begin(minutes: number, at: number): Session {
  const from = Math.ceil(at / 1000) * 1000 + READY;
  return { from, to: from + minutes * MINUTE };
}

export function phase({ from }: Session, now: number): "ready" | "in" | "out" {
  if (now < from) return "ready";
  return Math.floor((now - from) / 1000) % (IN + OUT) < IN ? "in" : "out";
}

export const WORDS = { ready: "Get ready", in: "Breathe in", out: "Breathe out" } as const;

/** One log for every Breathing widget; a session belongs to the one it was started on. */
export function useBreath(fixed: Breath | undefined, fixedSession: Session | undefined, fixedNow: number | undefined) {
  const [breath, set] = useStore(breathStore, 0, fixed);
  const [started, setSession] = useState<Session | null>(null);
  const session = fixedSession ?? started;
  const now = useTick(session ? "second" : "minute", fixedNow);
  useEffect(() => {
    if (!started) return undefined;
    const timer = window.setTimeout(() => {
      setSession(null);
      set((was, at) => ({ ...was, done: [...was.done.filter((one) => one.at >= midnight(at)), { at: started.from, minutes: (started.to - started.from) / MINUTE }] }));
    }, started.to - Date.now());
    return () => {
      window.clearTimeout(timer);
    };
  }, [started, set]);
  return {
    breath,
    set,
    now,
    session,
    press: () => {
      setSession((was) => (was ? null : begin(breath.minutes, Date.now())));
    },
  };
}
