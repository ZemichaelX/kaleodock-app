import { useEffect, useState } from "react";

/**
 * A value the core sends: asked for once, then every change. A change heard
 * before the first answer arrives wins over it, as the newer.
 */
export function useCoreValue<T>(
  get: () => Promise<T | null>,
  on: (listener: (value: T | null) => void) => Promise<() => void>,
): T | null {
  const [value, setValue] = useState<T | null>(null);
  useEffect(() => {
    let active = true;
    let heard = false;
    let stop: (() => void) | undefined;
    void on((next) => {
      heard = true;
      if (active) setValue(next);
    }).then((unlisten) => {
      if (active) stop = unlisten;
      else unlisten();
    });
    void get().then((current) => {
      if (active && !heard) setValue(current);
    });
    return () => {
      active = false;
      stop?.();
    };
  }, [get, on]);
  return value;
}
