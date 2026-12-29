// OBS' levels, as Mic level and its tile draw them.
import { useCallback, useEffect, useRef, useState } from "react";
import type { MixView } from "../../ipc/bindings";
import { readAgain, useReading } from "../useReading";
import type { LocalCore } from "./core";

export const SOURCES = ["mic", "desktop", "other"] as const;
export type MixPart = (typeof SOURCES)[number];

const nothing = () => Promise.resolve(null);
const both = () => null;
/** With less motion asked for, the meters move once a second. */
const SLOW = 10;

/** How many here can be seen, or the tile. */
let seen = 0;

/** Fills a meter to `lit` of 100, in whole segments. */
function fill(bar: HTMLElement, lit: number): void {
  const parts = Number(bar.dataset.parts);
  bar.style.transform = `scaleX(${String(Math.round((lit / 100) * parts) / parts)})`;
}

/** The same but for how far the meters go, which React isn't asked to draw. */
function same(a: MixView | null | undefined, b: MixView | null): boolean {
  if (!a || !b) return a === b;
  return SOURCES.every((part) => {
    const [one, two] = [a[part], b[part]];
    if (!one || !two) return one === two;
    return one.name === two.name && one.muted === two.muted && one.db === two.db && one.clips === two.clips;
  });
}

export interface Mix {
  /** Undefined until OBS was asked, null while it isn't open. */
  mix: MixView | null | undefined;
  /** Where the meter of `part` is drawn. */
  bar: (part: MixPart) => (element: HTMLElement | null) => void;
}

/** OBS' levels while `on`; the meters move ten times a second, the figures twice. */
export function useMix(core: Pick<LocalCore, "mixer">, on: boolean, fixed: MixView | null | undefined): Mix {
  const [heard, setHeard] = useState<MixView | null | undefined>(undefined);
  const latest = useRef<MixView | null | undefined>(fixed);
  const bars = useRef<Partial<Record<MixPart, HTMLElement>>>({});
  const { mixer } = core;
  // Asking again on the widgets' shared timer keeps the core listening.
  useReading(on && fixed === undefined && mixer ? mixer.watch : nothing, null, both, undefined);
  useEffect(() => {
    if (!on || fixed !== undefined || !mixer) return undefined;
    let gone = false;
    let stop: (() => void) | undefined;
    let steps = 0;
    const still = typeof window.matchMedia === "function" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    void mixer
      .listen((next) => {
        latest.current = next;
        steps += 1;
        if (!still || steps % SLOW === 0) {
          for (const part of SOURCES) {
            const bar = bars.current[part];
            if (bar) fill(bar, next?.[part]?.lit ?? 0);
          }
        }
        setHeard((was) => (same(was, next) ? was : next));
      })
      .then((unlisten) => {
        if (gone) {
          unlisten();
          return;
        }
        stop = unlisten;
        // The core tells whoever asks what it last heard.
        readAgain(mixer.watch);
      });
    const turned = () => {
      if (document.visibilityState === "visible") readAgain(mixer.watch);
      else mixer.leave();
    };
    seen += 1;
    document.addEventListener("visibilitychange", turned);
    window.addEventListener("pagehide", mixer.leave);
    return () => {
      gone = true;
      stop?.();
      document.removeEventListener("visibilitychange", turned);
      window.removeEventListener("pagehide", mixer.leave);
      seen -= 1;
      if (seen === 0) mixer.leave();
    };
  }, [mixer, on, fixed]);
  const bar = useCallback(
    (part: MixPart) => (element: HTMLElement | null) => {
      if (!element) {
        // eslint-disable-next-line @typescript-eslint/no-dynamic-delete -- three known names
        delete bars.current[part];
        return;
      }
      bars.current[part] = element;
      fill(element, latest.current?.[part]?.lit ?? 0);
    },
    [],
  );
  return { mix: fixed === undefined ? heard : fixed, bar };
}

/** "-12 dB", or that it is muted. */
export function levelText({ muted, db }: { muted: boolean; db: number }): string {
  return muted ? "Muted" : `${String(db)} dB`;
}
