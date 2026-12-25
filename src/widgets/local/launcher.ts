// Which apps Quick launcher shows: the ones added by hand, then the most
// used ones, then the dock's pinned ones.
import { useEffect, useState } from "react";
import type { AppName, LocalCore, Usage } from "./core";
import type { Store } from "./store";
import { appsUsed, useUsage } from "./usage";
import { midnight } from "./when";

/** Two rows of four. */
export const MOST = 8;

export interface Launch {
  /** In the order they were added. */
  added: readonly string[];
  /** Used often, but not wanted here. */
  hidden: readonly string[];
}

const texts = (value: unknown): string[] => (Array.isArray(value) ? value.filter((one) => typeof one === "string") : []);

export const launchStore: Store<Launch> = {
  prefix: "kd.launcher",
  fresh: () => ({ added: [], hidden: [] }),
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { added, hidden } = value as Record<string, unknown>;
    return { added: texts(added).slice(0, MOST), hidden: texts(hidden) };
  },
};

export type ListedApp = AppName & { pinned: boolean };

/** Today's use only counts from tomorrow, so the apps don't change places while someone reaches for one. */
export function shownApps({ added, hidden }: Launch, list: readonly ListedApp[], usage: Usage | null, now: number): AppName[] {
  const used = usage ? appsUsed(usage, 0, midnight(now)) : [];
  const known = new Map<string, AppName>([...used, ...list].map((app) => [app.id, app]));
  const wanted = [...added, ...[...used, ...list.filter((app) => app.pinned)].map((app) => app.id).filter((id) => !hidden.includes(id))];
  return [...new Set(wanted)].flatMap((id) => known.get(id) ?? []).slice(0, MOST);
}

/** A press on `id` in the list of apps: shown or not. */
export function turned(was: Launch, id: string, shown: boolean): Launch {
  if (shown) return { added: was.added.filter((one) => one !== id), hidden: [...was.hidden.filter((one) => one !== id), id] };
  if (was.added.length >= MOST) return was;
  return { added: [...was.added, id], hidden: was.hidden.filter((one) => one !== id) };
}

export interface FixedApps {
  list: ListedApp[];
  usage: Usage | null;
}

/** The apps on this PC and how much they were used; null until they are read. */
export function useApps(core: Pick<LocalCore, "apps" | "readUsage">, fixed: FixedApps | undefined, fixedNow: number | undefined): { list: ListedApp[] | null; usage: Usage | null; now: number } {
  const [list, setList] = useState<ListedApp[] | null>(null);
  const { usage, now } = useUsage(core, fixed?.usage ?? undefined, fixedNow);
  const from = core.apps;
  // New ones are looked for with each new day, and when the list is opened.
  const day = midnight(now);
  useEffect(() => {
    if (fixed || !from) return undefined;
    let gone = false;
    void from.list().then((next) => {
      if (!gone) setList(next);
    });
    return () => {
      gone = true;
    };
  }, [from, fixed, day]);
  return { list: fixed?.list ?? list, usage, now };
}

/** An app's name under its icon: "Microsoft Edge" has no room for its maker, and the icon says it. */
export const shortName = (name: string): string => name.replace(/^(?:Adobe|Google|Microsoft|Mozilla) (?=\S)/, "");
