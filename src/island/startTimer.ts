import { keyOf, load, save, settle, skip, start } from "../widgets/focus";
import { loadQuick, quickDone, quickResume, QUICK_KEY, saveQuick } from "./quickTimer";
import { runningEntry, startQuick } from "./timer";
import type { FocusTimers } from "./timer";

// A Scene that starts with a timer (Focus and Create, 25 minutes) asks for
// it as the Scene comes on. Scenes are switched in the core, and one can
// come on by itself, so the ask is an event; the Island's page hears it,
// because it is the page that is always there.

/** What a Scene asks for when it comes on. */
export interface StartTimer {
  /** How long, for a timer of the Island's own. */
  minutes: number;
  /**
   * That Scene's Focus widget, by its id: the timer is that widget's, so
   * the widget on the desk and the Island count the same one. `null` when
   * the user took the widget off: the Island's own timer then.
   */
  focusWidget: number | null;
}

/** What came of an ask: for the log line and the tests. */
export type Started = "already" | "focus" | "quick";

/** Says so in this window too: the browser tells only the others. */
function tell(key: string) {
  window.dispatchEvent(new StorageEvent("storage", { key }));
}

/**
 * Starts the timer a Scene asked for.
 *
 * - A timer that already runs is left alone, whichever it is: a switch of
 *   Scene never throws a running one away.
 * - With the Scene's Focus widget: that widget's timer starts where it
 *   stands. A round that was paused goes on with the time it had left. A
 *   break that was waiting is ended first, so what starts is focus: the
 *   Scene promises a focus timer. The widget keeps its own round length;
 *   `minutes` is not used for it.
 * - Without one: the Island's own timer, `minutes` long. One the user had
 *   paused goes on from where it was instead, so nothing of theirs is
 *   thrown away.
 *
 * Leaving the Scene stops nothing: the timer is the user's from then on.
 */
export function startSceneTimer(ask: StartTimer, timers: FocusTimers | undefined, now: number): Started {
  if (runningEntry(timers, now) !== null) return "already";
  const id = ask.focusWidget;
  if (id !== null && Number.isInteger(id)) {
    // Nothing is stored for a widget that was never started: `load`
    // gives it a fresh first round.
    const was = settle(load(id, now), now);
    save(id, start(was.phase === "focus" ? was : skip(was, now), now));
    tell(keyOf(id));
    return "focus";
  }
  const paused = loadQuick(now);
  if (paused && !quickDone(paused, now)) saveQuick(quickResume(paused, now));
  else startQuick(Math.max(1, Math.round(ask.minutes)), now);
  tell(QUICK_KEY);
  return "quick";
}
