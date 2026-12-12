import { useCallback, useEffect, useState } from "react";
import type { AppIcon, DockAppInfo, DockCore, IconSource } from "../ipc/core";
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

/**
 * Subscribes for as long as the component lives: `listen` first, then
 * `ask`, so nothing sent in between is missed. Returns the cleanup.
 */
function follow(listens: Promise<() => void>[], ask: () => void): () => void {
  let active = true;
  const stops: (() => void)[] = [];
  for (const listen of listens) {
    void listen.then((stop) => {
      if (active) stops.push(stop);
      else stop();
    });
  }
  ask();
  return () => {
    active = false;
    for (const stop of stops) stop();
  };
}

/** App icons by key, kept in sync with the core. */
export function useIcons(core: IconSource): ReadonlyMap<string, string> {
  const [icons, setIcons] = useState<ReadonlyMap<string, string>>(new Map());
  useEffect(() => {
    let active = true;
    const stop = follow(
      [
        core.onAppIcons((added) => {
          if (active) setIcons((current) => withIcons(current, added));
        }),
      ],
      () => {
        void core.getAppIcons().then((current) => {
          // Icons only ever arrive, so merge: what came by event wins.
          if (active)
            setIcons((known) => withIcons(new Map(current.map((icon) => [icon.key, icon.url])), toList(known)));
        });
      },
    );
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
  useEffect(() => {
    let active = true;
    // An event is newer than any answer still on its way.
    let heard = false;
    const stop = follow(
      [
        core.onApps((next) => {
          heard = true;
          if (active) setApps(next);
        }),
      ],
      () => {
        void core.getApps().then((current) => {
          if (active && !heard) setApps(current);
        });
      },
    );
    return () => {
      active = false;
      stop();
    };
  }, [core]);
  const move = useCallback((key: string, to: number) => {
    setApps((current) => reorder(current, key, to));
  }, []);
  return { apps, icons, move };
}
