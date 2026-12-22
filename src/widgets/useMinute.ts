import { useEffect, useState } from "react";

/** The time now, again at each minute while the widgets can be seen. */
export function useMinute(fixed: number | undefined): number {
  const [now, setNow] = useState(() => fixed ?? Date.now());
  useEffect(() => {
    if (fixed !== undefined) return undefined;
    let timer: number | undefined;
    const go = () => {
      window.clearTimeout(timer);
      timer = undefined;
      if (document.visibilityState !== "visible") return;
      const at = Date.now();
      setNow(at);
      timer = window.setTimeout(go, 60_000 - (at % 60_000));
    };
    go();
    document.addEventListener("visibilitychange", go);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", go);
    };
  }, [fixed]);
  return fixed ?? now;
}
