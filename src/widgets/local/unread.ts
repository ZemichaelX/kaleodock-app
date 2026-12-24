import { useEffect, useState } from "react";
import type { KeptList, LocalCore } from "./core";

/** On a dock tile, and what a screen reader says there. */
export const CANT_READ = "Can't read";
export const CANT_READ_LABEL = "can't be read right now";

/**
 * Whether another program held a list's file at the start, so this run goes
 * without it (src-tauri/src/local/kept.rs). Asked again with each `news`: at
 * the first one the core may not have begun to read.
 */
export function useUnread(core: Pick<LocalCore, "unread">, list: KeptList, news: unknown, fixed?: boolean): boolean {
  const ask = core.unread;
  const [unread, setUnread] = useState(false);
  useEffect(() => {
    if (fixed !== undefined || !ask) return undefined;
    let gone = false;
    void ask(list).then((next) => {
      if (!gone) setUnread(next);
    });
    return () => {
      gone = true;
    };
  }, [ask, list, news, fixed]);
  return fixed ?? unread;
}
