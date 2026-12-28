import { useWaits } from "../FirstWords";
import { useEffect, useState } from "react";

/**
 * What `read` says, asked when the widget is first seen and again whenever
 * `turn` changes: for things that move over minutes or months, where the
 * shared two second loop (../useReading.ts) would ask far too often. The
 * last answer stays until there is a new one.
 */
export function useRarely<A, T>(read: ((arg: A) => Promise<T | null>) | undefined, arg: A, turn: number, fixed: T | undefined): T | null {
  const [value, setValue] = useState<T | null>(null);
  const waits = useWaits();
  useEffect(() => {
    if (fixed !== undefined || !read) return undefined;
    let gone = false;
    waits(read(arg)).then(
      (next) => {
        if (!gone && next !== null) setValue(next);
      },
      () => undefined,
    );
    return () => {
      gone = true;
    };
  }, [read, arg, turn, fixed, waits]);
  return fixed ?? value;
}
