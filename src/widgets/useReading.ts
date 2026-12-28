import { useWaits } from "./FirstWords";
import { useEffect, useState } from "react";

/** How often the system widgets read again while they can be seen, ms. */
export const READ_EVERY = 2000;
/** Lands just after the boundary, with the clocks' tick (local/ticker.ts), so both change in one frame. */
const LATE_MS = 15;

function untilBeat(now: number, every: number): number {
  return every - ((now - LATE_MS) % every);
}

type Show<T> = (view: T) => void;

/**
 * One reading loop per read function, shared by every widget that uses it:
 * three Memory widgets make one read every READ_EVERY, not three, and all
 * three change in the same frame. Reads land just after whole multiples
 * of READ_EVERY, so the CPU and Memory widgets change together too.
 */
interface Loop<A, T> {
  read: (arg: A) => Promise<T | null>;
  join: (a: A, b: A) => A;
  /** It reads on every so many beats of READ_EVERY. */
  beats: number;
  /** `answered` once there was an answer, also one with nothing in it. */
  watchers: Map<number, { arg: A; show: Show<T>; answered: () => void }>;
  timer: number | undefined;
  busy: boolean;
  again: boolean;
  /** The argument the last reading was asked with. */
  asked: A | undefined;
  last: T | null;
  onVisibility: () => void;
}

const loops = new Map<unknown, unknown>();
let nextWatcher = 0;

function joined<A, T>(loop: Loop<A, T>): A | undefined {
  let arg: A | undefined;
  for (const watcher of loop.watchers.values()) arg = arg === undefined ? watcher.arg : loop.join(arg, watcher.arg);
  return arg;
}

function tick<A, T>(loop: Loop<A, T>): void {
  window.clearTimeout(loop.timer);
  loop.timer = undefined;
  if (loop.busy) {
    loop.again = true;
    return;
  }
  const arg = joined(loop);
  if (arg === undefined || document.visibilityState !== "visible") return;
  loop.busy = true;
  loop.again = false;
  loop.asked = arg;
  void loop
    .read(arg)
    .then((view) => {
      if (view === null) return;
      loop.last = view;
      for (const watcher of loop.watchers.values()) watcher.show(view);
    })
    .finally(() => {
      loop.busy = false;
      for (const watcher of loop.watchers.values()) watcher.answered();
      if (loop.watchers.size === 0) return;
      if (loop.again) {
        tick(loop);
      } else if (document.visibilityState === "visible") {
        loop.timer = window.setTimeout(
          () => {
            tick(loop);
          },
          untilBeat(Date.now(), READ_EVERY * loop.beats),
        );
      }
    });
}

function watch<A, T>(
  read: (arg: A) => Promise<T | null>,
  join: (a: A, b: A) => A,
  beats: number,
  arg: A,
  show: Show<T>,
  answered: () => void,
): () => void {
  let loop = loops.get(read) as Loop<A, T> | undefined;
  if (!loop) {
    const made: Loop<A, T> = {
      read,
      join,
      beats,
      watchers: new Map(),
      timer: undefined,
      busy: false,
      again: false,
      asked: undefined,
      last: null,
      onVisibility: () => {
        if (made.timer === undefined) tick(made);
      },
    };
    document.addEventListener("visibilitychange", made.onVisibility);
    loops.set(read, made);
    loop = made;
  }
  const id = nextWatcher++;
  loop.watchers.set(id, { arg, show, answered });
  const running = loop.busy || loop.timer !== undefined;
  // A widget that needs more than the last reading asked for reads now;
  // one that needs no more shows the last reading at once.
  if (!running || joined(loop) !== loop.asked) {
    tick(loop);
  } else if (loop.last !== null) {
    show(loop.last);
    answered();
  }
  const owner = loop;
  return () => {
    owner.watchers.delete(id);
    if (owner.watchers.size > 0) return;
    window.clearTimeout(owner.timer);
    owner.timer = undefined;
    document.removeEventListener("visibilitychange", owner.onVisibility);
    loops.delete(read);
  };
}

/**
 * Reads now, then every READ_EVERY while the page can be seen; nothing
 * while it is hidden. Widgets with the same `read` share one reading,
 * asked with every widget's `arg` put together by `join` (the most apps
 * any of them lists, say). `read` and `join` should keep their identity
 * between renders. `fixed` is a reading for tests and the design shots,
 * used as is. `beats` is for what changes less often: a reading every so
 * many times READ_EVERY, still on the same beat as the others.
 */
export function useReading<A, T>(
  read: (arg: A) => Promise<T | null>,
  arg: A,
  join: (a: A, b: A) => A,
  fixed: T | undefined,
  beats = 1,
): T | null {
  const [reading, setReading] = useState<T | null>(null);
  const waits = useWaits();
  useEffect(() => {
    if (fixed !== undefined) return undefined;
    let answered: () => void = () => undefined;
    void waits(
      new Promise<void>((settle) => {
        answered = settle;
      }),
    );
    const stop = watch(read, join, beats, arg, setReading, () => {
      answered();
    });
    return () => {
      stop();
      answered();
    };
  }, [read, arg, join, fixed, beats, waits]);
  return fixed ?? reading;
}

/** Reads `read` again now, for the widgets watching it: something said it changed. */
export function readAgain(read: unknown): void {
  const loop = loops.get(read) as Loop<unknown, unknown> | undefined;
  if (loop) tick(loop);
}
