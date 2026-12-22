import { useEffect, useState } from "react";
import type { LocalCore } from "./core";

/** Icons already read; none is kept for an app that has none yet. */
const icons = new Map<string, string>();

/** An app's own icon, once it is read. */
export function useIcon(core: Pick<LocalCore, "apps">, id: string): string | null {
  const [, setRead] = useState(0);
  const from = core.apps;
  useEffect(() => {
    if (!from || icons.has(id)) return undefined;
    let gone = false;
    void from.icon(id).then((url) => {
      if (url !== null) icons.set(id, url);
      if (!gone) setRead((count) => count + 1);
    });
    return () => {
      gone = true;
    };
  }, [from, id]);
  return icons.get(id) ?? null;
}

/** For tests. */
export function forgetIcons(): void {
  icons.clear();
}
