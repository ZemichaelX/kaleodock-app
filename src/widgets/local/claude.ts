// What Claude Code used on this PC, added up by the day and the week.
import type { ClaudeUse, LocalCore, Tokens } from "./core";
import { useReading } from "../useReading";
import { midnight, weekday } from "./when";

const nothing = () => Promise.resolve(null);
const both = () => null;

export const useClaude = (core: Pick<LocalCore, "readClaude">, fixed: ClaudeUse | undefined): ClaudeUse | null => useReading<null, ClaudeUse>(core.readClaude ?? nothing, null, both, fixed);

/** "840", "640K", "1.4M", in every language's own digits. */
export function countText(locale: string, tokens: number): string {
  const [size, unit] = tokens < 999.5 ? [tokens, ""] : tokens < 999_500 ? [tokens / 1e3, "K"] : tokens < 999.5e6 ? [tokens / 1e6, "M"] : [tokens / 1e9, "B"];
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: unit !== "" && size < 10 ? 1 : 0 }).format(size)}${unit}`;
}

function sum({ quarters }: ClaudeUse, from: number, to: number): Tokens {
  const all = { tokens: 0, cached: 0 };
  for (const { at, tokens, cached } of quarters) {
    if (at < from || at >= to) continue;
    all.tokens += tokens;
    all.cached += cached;
  }
  return all;
}

export interface ClaudeSums {
  today: Tokens;
  week: number;
  lastWeek: number;
  /** The last seven days, today last. */
  days: readonly { name: string; tokens: number }[];
}

/** `firstDay` is Windows' (0 is Monday). */
export function sumsOf(use: ClaudeUse, now: number, locale: string, firstDay: number): ClaudeSums {
  const start = midnight(now, -((new Date(now).getDay() + 6 - firstDay + 7) % 7));
  return {
    today: sum(use, midnight(now), midnight(now, 1)),
    week: sum(use, start, midnight(start, 7)).tokens,
    lastWeek: sum(use, midnight(start, -7), start).tokens,
    days: Array.from({ length: 7 }, (_, at) => {
      const day = midnight(now, at - 6);
      return { name: weekday(locale, day, "short"), tokens: sum(use, day, midnight(day, 1)).tokens };
    }),
  };
}
