import { useEffect, useState } from "react";
import { today, untilMidnight } from "./calendar";
import type { Day } from "./calendar";

/** Today, moving on at midnight (one timer a day, no polling). */
export function useToday(fixed: Day | undefined): Day {
  const [day, setDay] = useState<Day>(() => fixed ?? today());
  useEffect(() => {
    if (fixed) return undefined;
    let timer = 0;
    const next = () => {
      setDay(today());
      timer = window.setTimeout(next, untilMidnight());
    };
    timer = window.setTimeout(next, untilMidnight());
    // The PC slept through midnight: the timer fires late, but a page that
    // comes back visible checks at once.
    const wake = () => {
      if (document.visibilityState === "visible") setDay(today());
    };
    document.addEventListener("visibilitychange", wake);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", wake);
    };
  }, [fixed]);
  return fixed ?? day;
}
