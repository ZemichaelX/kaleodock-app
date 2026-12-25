// What Search asks and shows, also for Quick launcher's field.
import { useEffect, useState } from "react";
import type { Found, FoundKind, LocalCore, WebSearch } from "./core";
import type { GlyphName } from "./Glyph";
import type { Store } from "./store";

/** The things opened last, to open them again. */
const RECENT = 5;

export interface Searches {
  recent: readonly Found[];
  engine: WebSearch;
}

export const ENGINES: Readonly<Record<WebSearch, string>> = { google: "Google", bing: "Bing", duckDuckGo: "DuckDuckGo" };
const ORDER: readonly WebSearch[] = ["google", "bing", "duckDuckGo"];

export const nextEngine = (engine: WebSearch): WebSearch => ORDER[(ORDER.indexOf(engine) + 1) % ORDER.length] ?? "google";

export const KINDS: Readonly<Record<FoundKind, string>> = { app: "App", file: "File", folder: "Folder", setting: "Setting" };

export const foundIcon = ({ kind }: Pick<Found, "kind">): GlyphName => (kind === "app" ? "apps" : kind === "setting" ? "settings" : kind);

function isFound(value: unknown): value is Found {
  const { id, name, place, kind } = (value ?? {}) as Partial<Record<keyof Found, unknown>>;
  return typeof id === "string" && typeof name === "string" && (place === null || typeof place === "string") && typeof kind === "string" && Object.hasOwn(KINDS, kind);
}

export const searchStore: Store<Searches> = {
  prefix: "kd.search",
  fresh: () => ({ recent: [], engine: "google" }),
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { recent, engine } = value as Record<string, unknown>;
    return { recent: Array.isArray(recent) ? recent.filter(isFound).slice(0, RECENT) : [], engine: ORDER.find((one) => one === engine) ?? "google" };
  },
};

/** `found` opened just now. */
export const opened = (was: Searches, found: Found): Searches => ({
  ...was,
  recent: [found, ...was.recent.filter((one) => one.id !== found.id || one.kind !== found.kind)].slice(0, RECENT),
});

/** The search of the web, below what is on the PC. */
export interface WebRow {
  kind: "web";
}
export type Row = Found | WebRow;

export interface Section {
  title: string;
  rows: readonly Found[];
}

export const FILES = "Files";

/** With heads, for L. */
export function sections(found: readonly Found[]): Section[] {
  const of = (title: string, most: number, ...kinds: FoundKind[]) => ({ title, rows: found.filter((one) => kinds.includes(one.kind)).slice(0, most) });
  return [of("Apps", 3, "app"), of(FILES, 4, "file", "folder"), of("Settings", 3, "setting")].filter(({ rows }) => rows.length > 0);
}

/** One of each kind first, where there is only room for a few. */
export function fewOf(found: readonly Found[], room: number): Found[] {
  const heads = sections(found).flatMap(({ rows }) => rows.slice(0, 1));
  return [...heads, ...sections(found).flatMap(({ rows }) => rows.slice(1))].slice(0, room);
}

/** Typing goes on for this long before the files are asked for. */
const REST = 120;

export interface Results {
  found: Found[];
  /** The files haven't answered yet. */
  busy: boolean;
  /** Every file was looked at, so none is missing. */
  all: boolean;
}

/** What `query` finds: the apps and settings at once, the files as soon as they are read. */
export function useFound(core: Pick<LocalCore, "find">, query: string, fixed: Found[] | undefined): Results {
  const asked = query.trim();
  const [quick, setQuick] = useState<{ asked: string; found: Found[] }>({ asked: "", found: [] });
  const [files, setFiles] = useState<{ asked: string; found: Found[]; all: boolean }>({ asked: "", found: [], all: true });
  const from = core.find;
  useEffect(() => {
    if (fixed || !from || asked === "") return undefined;
    let gone = false;
    void from.quick(asked).then((found) => {
      if (!gone) setQuick({ asked, found });
    });
    const timer = window.setTimeout(() => {
      void from.files(asked).then(({ found, all }) => {
        if (!gone) setFiles({ asked, found, all });
      });
    }, REST);
    return () => {
      gone = true;
      window.clearTimeout(timer);
    };
  }, [from, fixed, asked]);
  if (fixed) return { found: fixed, busy: false, all: true };
  if (asked === "") return { found: [], busy: false, all: true };
  // The last answers stay until the next ones are there, so the rows don't blink.
  return { found: [...quick.found, ...files.found], busy: Boolean(from) && (quick.asked !== asked || files.asked !== asked), all: files.all };
}
