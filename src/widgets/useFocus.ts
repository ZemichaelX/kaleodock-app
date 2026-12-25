import { useEffect, useState } from "react";
import type { Focus } from "./focus";
import { keyOf, load, save } from "./focus";

/** Widget `id`'s timer, kept in storage and in step with the dock's tile of it. */
export function useFocus(
  id: number,
  fixed: Focus | undefined,
): [Focus, (change: (focus: Focus, now: number) => Focus) => void] {
  const [focus, setFocus] = useState<Focus>(
    () => fixed ?? load(id, Date.now()),
  );
  useEffect(() => {
    if (fixed !== undefined) return undefined;
    const key = keyOf(id);
    const heard = (event: StorageEvent) => {
      if (event.key === key) setFocus(load(id, Date.now()));
    };
    window.addEventListener("storage", heard);
    return () => {
      window.removeEventListener("storage", heard);
    };
  }, [id, fixed]);
  const change = (next: (focus: Focus, now: number) => Focus) => {
    setFocus((was) => {
      const now = next(was, Date.now());
      save(id, now);
      return now;
    });
  };
  return [fixed ?? focus, change];
}
