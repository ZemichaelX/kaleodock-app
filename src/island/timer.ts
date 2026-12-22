import { runningTimer, type Focus } from "../widgets/focus";

// The Focus timer as the Island shows it and acts on it (Figma Level=Hover,
// State=Timer 728:113282: +1 min and pause).
//
// The timers are lane 2's (src/widgets/focus.ts), and so is their storage:
// the Island never reads or writes it itself. What it needs comes in as
// `FocusTimers`, through `IslandControls.timers`: lane 2's own typed
// functions, handed over by the app (asked of lane 2 in
// docs/island-hover.md). Without them the Island shows the running timer
// through lane 2's `runningTimer`, as part 1 does, and its hover level
// has no buttons.

/** One Focus widget's timer. */
export interface IslandTimer {
  /** The Focus widget it belongs to. */
  id: number;
  focus: Focus;
}

/** The Focus timers, read and acted on. Lane 2 provides these. */
export interface FocusTimers {
  /** The timer that runs at `now` (the one that ends first), or null. */
  runningEntry: (now: number) => IslandTimer | null;
  /** Widget `id`'s timer at `now`, running or paused, or null when it is gone. */
  entry: (id: number, now: number) => IslandTimer | null;
  /** One more minute on widget `id`'s timer. */
  addMinute: (id: number, now: number) => void;
  /** Pauses widget `id`'s timer, or starts it again. */
  toggle: (id: number, now: number) => void;
}

/** What the Island reads of the timers. */
export type TimerReader = Pick<FocusTimers, "runningEntry" | "entry">;

/**
 * The reader the Island uses: lane 2's when it is given, else the running
 * timer alone. That one names no widget, so it cannot be acted on, and a
 * paused timer is not seen.
 */
export function readerOf(timers: FocusTimers | undefined): TimerReader {
  if (timers) return timers;
  return {
    runningEntry: (now) => {
      const focus = runningTimer(now);
      return focus ? { id: 0, focus } : null;
    },
    entry: () => null,
  };
}
