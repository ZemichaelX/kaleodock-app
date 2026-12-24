import { useEffect, useState } from "react";
import { useZone } from "../zone/zone";
import { sameDay, today, untilMidnight } from "./calendar";
import type { Day } from "./calendar";

/** Today, moving on at midnight (one timer a day, no polling). */
export function useToday(fixed: Day | undefined): Day {
  const [day, setDay] = useState<Day>(() => fixed ?? today());
  // In another time zone it may be another day, and midnight another moment.
  const zone = useZone();
  useEffect(() => {
    if (fixed) return undefined;
    let timer = 0;
    const read = () => {
      setDay((was) => (sameDay(was, today()) ? was : today()));
    };
    const next = () => {
      read();
      timer = window.setTimeout(next, untilMidnight());
    };
    next();
    // The PC slept through midnight: the timer fires late, but a page that
    // comes back visible checks at once.
    const wake = () => {
      if (document.visibilityState === "visible") read();
    };
    document.addEventListener("visibilitychange", wake);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", wake);
    };
  }, [fixed, zone]);
  return fixed ?? day;
}
