import { useState } from "react";
import type { LocalCore } from "./core";

// No button here: the dock's tiles load this file too (OpenAppButton.tsx is the cards').

/** Only what is asked at a press: the Start menu's list, and one app opened from it. */
export type AppsCore = Pick<NonNullable<LocalCore["apps"]>, "list" | "open"> | undefined;

/**
 * Apps a card can open for the user when it has nothing to show, the
 * wanted one first: parts of Windows' own id for them (lower case,
 * src-tauri/src/local/launch.rs), or of their name for the ones whose id
 * is a path.
 */
export const APPS = {
  // Media Player comes with Windows 11, so there is always one there.
  music: {
    words: "Open music app",
    short: "Open music",
    none: "No music app on this PC.",
    find: ["spotify", "applemusic", "apple music", "tidal", "deezer", "amazon music", "amazonmusic", "youtube music", "qobuz", "musicbee", "foobar2000", "itunes", "zunemusic", "windows.mediaplayer32", "windows media player", "vlc"],
  },
  store: {
    words: "Open game store",
    short: "Open store",
    none: "No game store on this PC.",
    find: ["valve.steam", "steam", "epic games launcher", "gog galaxy", "microsoft.gamingapp", "microsoft.xboxapp"],
  },
  steam: { words: "Open Steam", short: "Open Steam", none: "Steam isn’t on this PC.", find: ["valve.steam", "steam"] },
  docker: { words: "Start Docker", short: "Start Docker", none: "Docker isn’t on this PC.", find: ["docker desktop"] },
  snip: { words: "Take one", short: "Take one", none: "Snipping Tool isn’t on this PC.", find: ["microsoft.screensketch"] },
} as const;

export type AppWanted = keyof typeof APPS;

/** The id of the first of them that is on this PC, or null. */
export async function findApp(core: NonNullable<AppsCore>, wanted: AppWanted): Promise<string | null> {
  const all = (await core.list().catch(() => null)) ?? [];
  const names = all.map(({ id, name }) => ({ id, text: `${id.replace(/^aumid:/, "")}\n${name}`.toLowerCase() }));
  for (const part of APPS[wanted].find) {
    // From the start of the id, of a word in it, or of the name: "steam" isn't "Steamworks help".
    const found = names.find(({ text }) => text.split("\n").some((one) => one === part || one.startsWith(`${part}.`) || (part.length > 5 && one.includes(part))));
    if (found) return found.id;
  }
  return null;
}

/** Opens it; `missing` once a press found none. */
export function useOpenApp(core: AppsCore, wanted: AppWanted): { open: (() => void) | undefined; missing: string | null } {
  const [missing, setMissing] = useState(false);
  return {
    open: core
      ? () => {
          void findApp(core, wanted).then((id) => {
            setMissing(id === null);
            if (id !== null) core.open(id);
          });
        }
      : undefined,
    missing: missing ? APPS[wanted].none : null,
  };
}
