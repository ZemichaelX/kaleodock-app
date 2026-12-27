import { useCallback, useEffect, useState } from "react";
import type { AppIcon, DockAppInfo, DockCore, IconSource } from "../ipc/core";
import { followLatest, whenListening } from "../ipc/latest";
import { reorder } from "./drag";

export interface Apps {
  apps: DockAppInfo[];
  /** Icon `data:` URLs by app key. */
  icons: ReadonlyMap<string, string>;
  /** Shows an app at its new place at once; the core's list confirms it. */
  move: (key: string, to: number) => void;
}

function withIcons(current: ReadonlyMap<string, string>, added: AppIcon[]): ReadonlyMap<string, string> {
  const next = new Map(current);
  for (const icon of added) next.set(icon.key, icon.url);
  return next;
}

function toList(icons: ReadonlyMap<string, string>): AppIcon[] {
  return [...icons].map(([key, url]) => ({ key, url }));
}

/** App icons by key, kept in sync with the core. */
export function useIcons(core: IconSource): ReadonlyMap<string, string> {
  const [icons, setIcons] = useState<ReadonlyMap<string, string>>(new Map());
  useEffect(() => {
    let active = true;
    // Icons only ever arrive, so merge: what came by event wins.
    const ask = () => {
      void core.getAppIcons().then((current) => {
        if (active) setIcons((known) => withIcons(new Map(current.map((icon) => [icon.key, icon.url])), toList(known)));
      });
    };
    const stop = whenListening(
      [
        core.onAppIcons((added) => {
          if (active) setIcons((current) => withIcons(current, added));
        }),
      ],
      ask,
    );
    ask();
    return () => {
      active = false;
      stop();
    };
  }, [core]);
  return icons;
}

/** The dock's apps and their icons, kept in sync with the core. */
export function useApps(core: DockCore): Apps {
  const [apps, setApps] = useState<DockAppInfo[]>([]);
  const icons = useIcons(core);
  useEffect(() => followLatest(core.onApps, core.getApps, setApps, { early: true }), [core]);
  const move = useCallback((key: string, to: number) => {
    setApps((current) => reorder(current, key, to));
  }, []);
  return { apps, icons, move };
}
