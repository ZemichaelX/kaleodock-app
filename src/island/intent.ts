// Hover intent (Figma "Island 2.0 motion" 730:78015; docs/island-2.md,
// section 4): the Island opens after 150 ms of steady hover and closes
// 250 ms after the pointer leaves. Coming back within that grace cancels
// the close, and a pointer that only passes over never opens it.
//
// A plain state machine, so the timings are tested without a clock: the
// caller starts the timer a state asks for and feeds its end back in.

export type Intent =
  /** Nothing on the Island. */
  | "idle"
  /** The pointer is on it, not yet for 150 ms. */
  | "waiting"
  /** Open, the pointer on it. */
  | "open"
  /** Open, the pointer gone for under 250 ms. */
  | "leaving";

export type IntentEvent =
  | "enter"
  | "leave"
  /** The timer the current state asked for (`timerFor`) ran out. */
  | "timer"
  /** A tap (touch or pen): the hover level at once. */
  | "tap"
  /** Closed from outside: nothing live, the window hidden, Esc. */
  | "reset";

export function nextIntent(intent: Intent, event: IntentEvent): Intent {
  if (event === "reset") return "idle";
  if (event === "tap") return "open";
  switch (intent) {
    case "idle":
      return event === "enter" ? "waiting" : "idle";
    case "waiting":
      if (event === "leave") return "idle";
      return event === "timer" ? "open" : "waiting";
    case "open":
      return event === "leave" ? "leaving" : "open";
    case "leaving":
      if (event === "enter") return "open";
      return event === "timer" ? "idle" : "leaving";
  }
}

/** How long `intent` waits before its "timer" event (ms), or null for no timer. */
export function timerFor(
  intent: Intent,
  times: { openAfter: number; closeGrace: number },
): number | null {
  if (intent === "waiting") return times.openAfter;
  if (intent === "leaving") return times.closeGrace;
  return null;
}

/** Whether the hover level shows. */
export function expanded(intent: Intent): boolean {
  return intent === "open" || intent === "leaving";
}
