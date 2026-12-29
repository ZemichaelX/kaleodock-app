import { useEffect, useState } from "react";
import type { Watch } from "./stopwatch";
import { keyOf, load, save } from "./stopwatch";

/** Widget `id`'s stopwatch, kept in storage and in step with the dock's tile of it. */
export function useWatch(id: number, fixed: Watch | undefined): [Watch, (change: (watch: Watch) => Watch) => void] {
  const [watch, setWatch] = useState<Watch>(() => load(id));
  useEffect(() => {
    if (fixed !== undefined) return undefined;
    const key = keyOf(id);
    const heard = (event: StorageEvent) => {
      if (event.key === key) setWatch(load(id));
    };
    window.addEventListener("storage", heard);
    return () => {
      window.removeEventListener("storage", heard);
    };
  }, [id, fixed]);
  const change = (next: (watch: Watch) => Watch) => {
    setWatch((was) => {
      const now = next(was);
      save(id, now);
      return now;
    });
  };
  return [fixed ?? watch, change];
}
