import { useCallback, useEffect, useLayoutEffect, useState } from "react";
import { dockFilled } from "../glass/follow";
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

/** The same map where nothing in it is new, so nothing is drawn again for it. */
function withIcons(current: ReadonlyMap<string, string>, added: AppIcon[]): ReadonlyMap<string, string> {
  if (added.every(({ key, url }) => current.get(key) === url)) return current;
  const next = new Map(current);
  for (const icon of added) next.set(icon.key, icon.url);
  return next;
}

/** App icons by key, kept in sync with the core. */
export function useIcons(core: IconSource): ReadonlyMap<string, string> {
  const [icons, setIcons] = useState<ReadonlyMap<string, string>>(new Map());
  useEffect(() => {
    let active = true;
    // Icons only ever arrive, so merge: what came by event wins.
    const ask = () => {
      void core.getAppIcons().then((current) => {
        if (active) setIcons((known) => withIcons(known, current.filter(({ key }) => !known.has(key))));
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

/** A picture that can't be drawn doesn't hold the others up. */
async function ready(picture: HTMLImageElement): Promise<void> {
  try {
    await picture.decode();
  } catch {
    // Nothing to wait for.
  }
}

/** The dock's apps and their icons, kept in sync with the core. */
export function useApps(core: DockCore): Apps {
  const [apps, setApps] = useState<DockAppInfo[]>([]);
  const icons = useIcons(core);
  useEffect(() => followLatest(core.onApps, core.getApps, setApps, { early: true }), [core]);
  // The dock comes with them (glass/follow.ts), drawn and not only named: a
  // picture is read by the page itself before it shows.
  useLayoutEffect(() => {
    if (!apps.length) return;
    const pictures = document.querySelectorAll<HTMLImageElement>("img.app-icon");
    void Promise.all(Array.from(pictures, ready)).then(() => {
      dockFilled(icons.size);
    });
  }, [apps, icons]);
  const move = useCallback((key: string, to: number) => {
    setApps((current) => reorder(current, key, to));
  }, []);
  return { apps, icons, move };
}
