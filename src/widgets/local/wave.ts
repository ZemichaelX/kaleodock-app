// The shape of the PC's sound, as Waveform and its tile draw it.
import { useEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import { useReading } from "../useReading";
import type { LocalCore, WaveParts } from "./core";

export interface WaveBox {
  wide: number;
  high: number;
  bars: number;
  /** One bar's width; Figma's touch each other in the widgets. */
  thick: number;
}

/** The line of every bar, from the oldest at the left: one path, so a step changes one attribute. */
export function wavePath(levels: readonly number[], { wide, high, bars, thick }: WaveBox): string {
  const pitch = (wide - thick) / (bars - 1);
  return Array.from({ length: bars }, (_, at) => {
    const level = levels[levels.length - bars + at] ?? 0;
    const half = Math.max(0.01, ((high * level) / 100 - thick) / 2);
    const x = thick / 2 + at * pitch;
    return `M${x.toFixed(1)} ${(high / 2 - half).toFixed(2)}v${(2 * half).toFixed(2)}`;
  }).join("");
}

const nothing = () => Promise.resolve(null);
const both = () => null;
/** The most bars any size has. */
const MOST = 46;
/** With less motion asked for, the shape moves on once a second. */
const SLOW = 12;

/** Draws each step into `path` while `on`; the shape stays when the music stops. */
export function useWave(core: Pick<LocalCore, "wave">, on: boolean, box: WaveBox, path: RefObject<SVGPathElement | null>, fixed: readonly number[] | undefined): void {
  const levels = useRef<number[]>([]);
  const { wave } = core;
  // Asking again on the widgets' shared timer keeps the core listening; it
  // stops by itself once nobody asks.
  useReading(on && !fixed && wave ? wave.watch : nothing, null, both, undefined);
  useEffect(() => {
    if (!on || fixed || !wave) return undefined;
    let gone = false;
    let stop: (() => void) | undefined;
    let steps = 0;
    const still = typeof window.matchMedia === "function" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    void wave
      .listen(({ level }) => {
        levels.current = [...levels.current, level].slice(-MOST);
        steps += 1;
        if (!still || steps % SLOW === 0) path.current?.setAttribute("d", wavePath(levels.current, box));
      })
      .then((unlisten) => {
        if (gone) unlisten();
        else stop = unlisten;
      });
    return () => {
      gone = true;
      stop?.();
    };
  }, [wave, on, box, path, fixed]);
}

/** The bands and the beat, once a second. */
export function useWaveParts(core: Pick<LocalCore, "wave">, on: boolean, fixed: WaveParts | undefined): WaveParts | null {
  const [parts, setParts] = useState<WaveParts | null>(null);
  const { wave } = core;
  useEffect(() => {
    if (!on || fixed || !wave) return undefined;
    let gone = false;
    let stop: (() => void) | undefined;
    void wave
      .listen((step) => {
        if (step.parts && !gone) setParts(step.parts);
      })
      .then((unlisten) => {
        if (gone) unlisten();
        else stop = unlisten;
      });
    return () => {
      gone = true;
      stop?.();
    };
  }, [wave, on, fixed]);
  return fixed ?? parts;
}

/** "92 BPM, bass-heavy mix". */
export function mixText({ bass, mid, treble, beat }: WaveParts): string {
  if (Math.max(bass, mid, treble) === 0) return "Silent";
  const mix = bass - mid >= 10 ? "bass-heavy mix" : treble - mid >= -8 ? "bright mix" : "even mix";
  return beat === null ? mix.charAt(0).toUpperCase() + mix.slice(1) : `${String(beat)} BPM, ${mix}`;
}
