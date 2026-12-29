import { useEffect, useState } from "react";
import { followLatest } from "./latest";

/**
 * A value the core sends: every change, and what it is now, asked for once
 * the changes are listened to ([`followLatest`]).
 */
export function useCoreValue<T>(
  get: () => Promise<T | null>,
  on: (listener: (value: T | null) => void) => Promise<() => void>,
): T | null {
  const [value, setValue] = useState<T | null>(null);
  useEffect(() => followLatest(on, get, setValue), [get, on]);
  return value;
}
