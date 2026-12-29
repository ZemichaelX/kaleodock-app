import { useMemo } from "react";
import { evaluate, marksOf } from "../local/calc";
import { useKept } from "./keep";
import { firstMoney, isMoney } from "./money";
import type { Money } from "./money";

/** What the widget keeps; the dock's tile follows it from another window. */
export function useMoney(id: number, locale: string): [Money, (money: Money) => void] {
  const first = useMemo(() => firstMoney(locale), [locale]);
  const [money, change] = useKept(id, isMoney, first);
  return [
    money,
    (next) => {
      change(() => next);
    },
  ];
}

/** The amount typed, a sum too; 0 while it can't be read. */
export function typedAmount(text: string, locales: string[]): number {
  return Math.min(1e12, Math.max(0, evaluate(text, marksOf(locales)) ?? 0));
}
