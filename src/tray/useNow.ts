import { useEffect, useState } from "react";
import { untilNextTick } from "./clock";

/**
 * The time now, changing on the next whole minute (or second, with
 * `seconds`), so a clock redraws only when what it shows changes.
 */
export function useNow(seconds: boolean): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    let timer = 0;
    const tick = () => {
      const date = new Date();
      setNow(date);
      timer = window.setTimeout(tick, untilNextTick(date, seconds));
    };
    tick();
    return () => {
      window.clearTimeout(timer);
    };
  }, [seconds]);
  return now;
}
