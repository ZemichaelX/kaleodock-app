import { useEffect, useState } from "react";

// The tray's input language (Figma "Tray language" 462:27428, "Language
// flyout" 462:27482): what the tile and the list ask of the core. The
// core reads the installed keyboard layouts from Windows when Windows
// says a window came to the front or the language changed; this page only
// shows them and passes a pick on.

/** One installed keyboard layout. */
export interface Layout {
  id: number;
  /** "ENG": the tile's first line. */
  short: string;
  /** "US": the tile's second line, or empty. */
  region: string;
  /** "EN": the list's badge. */
  badge: string;
  /** "English (United States)". */
  name: string;
  /** "US keyboard". */
  keyboard: string;
}

/** The installed layouts, in Windows' order, and the active one. */
export interface LanguageView {
  layouts: Layout[];
  active?: number | null;
}

/** What the tile needs. */
export interface LanguageCore {
  read: () => Promise<LanguageView | null>;
  listen: (hear: (view: LanguageView) => void) => Promise<() => void>;
}

/** What the list needs on top. */
export interface LanguageListCore extends LanguageCore {
  /** A layout was picked: the app the user came from is asked to type in it. */
  pick: (id: number) => Promise<void> | void;
  /** Windows' own language settings. */
  openSettings: () => Promise<void> | void;
}

const NOTHING: LanguageView = { layouts: [] };

/** The layouts, read once and then heard. */
export function useLanguage(core: LanguageCore): LanguageView {
  const [view, setView] = useState<LanguageView>(NOTHING);
  useEffect(() => {
    let gone = false;
    let heard = false;
    let stop: (() => void) | undefined;
    void core
      .listen((next) => {
        heard = true;
        if (!gone) setView(next);
      })
      .then((unlisten) => {
        if (gone) unlisten();
        else stop = unlisten;
      });
    // What was heard meanwhile is newer than this answer.
    void core.read().then((first) => {
      if (first !== null && !gone && !heard) setView(first);
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, [core]);
  return view;
}

/**
 * The layout the tile names: the active one, or the first while Windows
 * names none. `null` with one layout or none: there is nothing to choose,
 * and the tile is not there.
 */
export function currentLayout(view: LanguageView): Layout | null {
  if (view.layouts.length < 2) return null;
  return view.layouts.find((layout) => layout.id === view.active) ?? view.layouts[0] ?? null;
}

/** "English (United States), US keyboard". */
export function layoutLabel(layout: Layout): string {
  return layout.keyboard ? `${layout.name}, ${layout.keyboard}` : layout.name;
}
