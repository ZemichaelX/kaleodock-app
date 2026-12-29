// What the user copied last (the Clipboard history widget and its tile).
// It stays in the core's memory: nothing here is saved.
import { useWaits } from "../FirstWords";
import { useEffect, useState } from "react";
import { localesOf } from "../../tray/clock";
import type { Clips, LocalCore } from "./core";
import type { GlyphName } from "./Glyph";

/** The clips with the words of `search`, kept up to date by the core's own word. */
export function useClips({ clips: from }: Pick<LocalCore, "clips">, search: string, fixed: Clips | undefined): Clips | null {
  const [clips, setClips] = useState<Clips | null>(null);
  const waits = useWaits();
  useEffect(() => {
    if (fixed !== undefined || !from) return undefined;
    let gone = false;
    let asked = 0;
    let stop: (() => void) | undefined;
    const read = () => {
      const turn = ++asked;
      void waits(from.read(search)).then((next) => {
        // An older answer may come after a newer one.
        if (!gone && turn === asked) setClips(next);
      });
    };
    void from.listen(read).then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    });
    read();
    return () => {
      gone = true;
      stop?.();
    };
  }, [from, search, fixed, waits]);
  return fixed ?? clips;
}

/** What a clip is, told from its text alone. */
export type ClipKind = { icon: GlyphName; words: string } | { colour: string; words: string };

const COLOUR = /^#(?:[0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i;
const LINK = /^(?:https?:\/\/|www\.)[^\s/]+\S*$/i;

/** Its icon or colour, and its words on one line. */
export function clipOf(text: string): ClipKind {
  const words = text.replace(/\s+/g, " ").trim();
  if (COLOUR.test(words)) return { colour: words, words };
  if (LINK.test(words))
    return {
      icon: "link",
      words: words
        .replace(/^https?:\/\//i, "")
        .replace(/^www\./i, "")
        .replace(/\/$/, ""),
    };
  return { icon: "clipboard-list", words };
}

export const countText = (count: number, locale: string) => (count === 1 ? "1 clip" : `${new Intl.NumberFormat(localesOf(locale)).format(count)} clips`);
