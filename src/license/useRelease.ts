import { useCallback, useState } from "react";
import type { MouseEvent } from "react";
import type { FreeOutcome } from "../ipc/bindings";

/**
 * "Release this PC" asks once before it does it, where the button is: a slip
 * there can stop the dock (owner, 2026-12-24).
 */
export function useRelease(
  free: () => Promise<FreeOutcome>,
  /** It is released: what shows it takes this away. */
  onReleased?: () => void,
) {
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<Exclude<
    FreeOutcome,
    "done"
  > | null>(null);
  const [kept, setKept] = useState(false);
  // The keyboard goes with the question: to the answer that changes nothing,
  // and back to the button it came from.
  const focusKeep = useCallback((button: HTMLButtonElement | null) => {
    button?.focus();
  }, []);
  const focusAsk = useCallback(
    (button: HTMLButtonElement | null) => {
      if (kept) button?.focus();
    },
    [kept],
  );
  return {
    asking,
    busy,
    failed,
    focusAsk,
    focusKeep,
    ask: () => {
      setFailed(null);
      setAsking(true);
    },
    keep: () => {
      setKept(true);
      setAsking(false);
    },
    release: (event: MouseEvent) => {
      // The second half of a double click on "Release this PC" is no answer.
      if (event.detail > 1) return;
      setBusy(true);
      void free()
        .catch((): FreeOutcome => "offline")
        .then((outcome) => {
          setBusy(false);
          setKept(true);
          setAsking(false);
          setFailed(outcome === "done" ? null : outcome);
          if (outcome === "done") onReleased?.();
        });
    },
  };
}
