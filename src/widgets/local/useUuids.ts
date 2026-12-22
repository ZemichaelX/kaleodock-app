import { useState } from "react";
import type { LocalCore } from "./core";
import { settle, useStore } from "./store";
import { useCopied } from "./useCopied";
import type { Uuids } from "./uuids";
import { uuidStore } from "./uuids";

/** The widget's UUIDs; `copy` puts the one shown on the clipboard and notes when. */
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
  return { uuids, set, copy, copied };
}
