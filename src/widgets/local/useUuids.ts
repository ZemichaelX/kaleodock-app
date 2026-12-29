import { useState } from "react";
import type { LocalCore } from "./core";
import { settle, useStore } from "./store";
import { useCopied } from "./useCopied";
import type { Uuids } from "./uuids";
import { another, uuidStore } from "./uuids";

/**
 * The widget's UUIDs; `copy` puts the one shown on the clipboard and notes
 * when. `copyFresh` never gives the same one twice: the dock tile, which has
 * no New.
 */
export function useUuids(id: number, copyText: LocalCore["copyText"], fixed: Uuids | undefined) {
  useState(() => {
    if (fixed === undefined) settle(uuidStore, id);
  });
  const [uuids, set] = useStore(uuidStore, id, fixed);
  const [copied, copyId] = useCopied(async (text) => {
    await copyText(text);
    set((was, at) => ({ ...was, copied: at }));
  });
  const copy = () => {
    copyId(uuids.id);
  };
  const copyFresh = () => {
    if (uuids.copied === null) {
      copy();
      return;
    }
    const next = another(uuids, Date.now());
    set(() => next);
    copyId(next.id);
  };
  return { uuids, set, copy, copyFresh, copied };
}
