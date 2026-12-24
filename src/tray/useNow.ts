import { useEffect, useState } from "react";
import { lookAtZone, useZone } from "../zone/zone";
import { untilNextTick } from "./clock";

/**
 * The time now, changing on the next whole minute (or second, with
 * `seconds`), so a clock redraws only when what it shows changes.
 */
export function useNow(seconds: boolean): Date {
  const [now, setNow] = useState(() => new Date());
  // Set by Windows, the clock moves on at once.
  const zone = useZone();
  useEffect(() => {
    let timer = 0;
    const tick = () => {
      const date = new Date();
      setNow(date);
      // Should Windows' word of a new time zone have been missed.
      if (date.getSeconds() === 0) lookAtZone();
      timer = window.setTimeout(tick, untilNextTick(date, seconds));
    };
    tick();
    return () => {
      window.clearTimeout(timer);
    };
  }, [seconds, zone]);
  return now;
}
