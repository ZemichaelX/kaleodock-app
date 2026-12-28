// The quote and the word of the day: a list each, one a day in its order,
// turning at 06:00. The lists are read on the PC and only when used.
import { useWaits } from "../FirstWords";
import { useEffect, useState } from "react";
import type { Store } from "./store";
import { HOUR, midnight } from "./when";

/** The hour the next one comes, local time. */
export const TURNS = 6;

/** The day whose quote and word show at `now`: until 06:00 it is still yesterday's. */
export function dayShown(now: number): number {
  const early = new Date(now).getHours() < TURNS;
  return midnight(now, early ? -1 : 0);
}

/** When the next one comes. */
export function nextTurn(now: number): number {
  const day = new Date(dayShown(now));
  return new Date(day.getFullYear(), day.getMonth(), day.getDate() + 1, TURNS).getTime();
}

/** The place in a list of `length` for the day of `now`, `skipped` further on. */
export function placeFor(now: number, length: number, skipped = 0): number {
  const day = new Date(dayShown(now));
  const count = Math.round(Date.UTC(day.getFullYear(), day.getMonth(), day.getDate()) / (24 * HOUR));
  return (((count + skipped) % length) + length) % length;
}

export interface Quote {
  text: string;
  author: string;
  /** The book, or the essay in it. */
  work: string;
}

export interface Word {
  word: string;
  part: string;
  /** Said as "PET-ri-kor", the loud part in capitals. */
  said: string;
  meaning: string;
  sentence: string;
  origin: string;
}

interface QuoteFile {
  works: [author: string, work: string][];
  quotes: [text: string, work: number][];
}
type WordRow = [word: string, part: string, said: string, meaning: string, sentence: string, origin: string];

const PARTS: Record<string, string> = { n: "noun", v: "verb", a: "adjective", d: "adverb" };

export function quotesFrom({ works, quotes }: QuoteFile): Quote[] {
  return quotes.map(([text, at]) => {
    const [author, work] = works[at] ?? ["", ""];
    return { text, author, work };
  });
}

export function wordsFrom(rows: readonly WordRow[]): Word[] {
  return rows.map(([word, part, said, meaning, sentence, origin]) => ({ word, part: PARTS[part] ?? part, said, meaning, sentence, origin }));
}

/** A list read once, when the first widget asks. */
function once<T>(read: () => Promise<readonly T[]>): () => Promise<readonly T[]> {
  let reading: Promise<readonly T[]> | undefined;
  return () => (reading ??= read());
}

export const loadQuotes = once(() => import("./quotes.json").then((file) => quotesFrom(file.default as unknown as QuoteFile)));
export const loadWords = once(() => import("./words.json").then((file) => wordsFrom(file.default as unknown as WordRow[])));

/** The list, or null until it is read. */
export function useList<T>(load: () => Promise<readonly T[]>, fixed: readonly T[] | undefined): readonly T[] | null {
  const [list, setList] = useState<readonly T[] | null>(null);
  const waits = useWaits();
  useEffect(() => {
    if (fixed) return undefined;
    let live = true;
    void waits(load()).then((read) => {
      if (live) setList(read);
    });
    return () => {
      live = false;
    };
  }, [load, fixed, waits]);
  return fixed ?? list;
}

/** How many quotes the user has asked to skip past. */
export const skipStore: Store<number> = {
  prefix: "kd.quote",
  fresh: () => 0,
  read: (value) => (typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : null),
};

/** A quote's first clause for the dock, if it stands in a few words; else the quote, for the tile to cut. */
export function shortQuote(text: string): string {
  return /^(.{8,20}?)[,;:.](?= )/.exec(text)?.[1] ?? text;
}
