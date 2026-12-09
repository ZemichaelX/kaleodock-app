import { useEffect, useState } from "react";
import type { AppIcon, DockAppInfo, DockCore } from "../ipc/core";

export interface Apps {
  apps: DockAppInfo[];
  /** Icon `data:` URLs by app key. */
  icons: ReadonlyMap<string, string>;
}

function withIcons(current: ReadonlyMap<string, string>, added: AppIcon[]): ReadonlyMap<string, string> {
  const next = new Map(current);
  for (const icon of added) next.set(icon.key, icon.url);
  return next;
}

function toList(icons: ReadonlyMap<string, string>): AppIcon[] {
  return [...icons].map(([key, url]) => ({ key, url }));
}

/**
 * The dock's apps and their icons, kept in sync with the core. Listens
 * first, then asks, so nothing sent in between is missed.
 */
export function useApps(core: DockCore): Apps {
  const [apps, setApps] = useState<DockAppInfo[]>([]);
  const [icons, setIcons] = useState<ReadonlyMap<string, string>>(new Map());

  useEffect(() => {
    let active = true;
    // An event is newer than any answer still on its way.
    let heard = false;
    const stops: (() => void)[] = [];
    const keep = (stop: () => void) => {
      if (active) stops.push(stop);
      else stop();
    };
    void core
      .onApps((next) => {
        heard = true;
        if (active) setApps(next);
      })
      .then(keep);
    void core
      .onAppIcons((added) => {
        if (active) setIcons((current) => withIcons(current, added));
      })
      .then(keep);
    void core.getApps().then((current) => {
      if (active && !heard) setApps(current);
    });
    void core.getAppIcons().then((current) => {
      // Icons only ever arrive, so merge: what came by event wins.
      if (active) setIcons((known) => withIcons(new Map(current.map((icon) => [icon.key, icon.url])), toList(known)));
    });
    return () => {
      active = false;
      for (const stop of stops) stop();
    };
  }, [core]);

  return { apps, icons };
}
