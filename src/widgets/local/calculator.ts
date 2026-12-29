// The Calculator widget's state (Figma 103:2335): the sum being typed, and
// the one before it.
import type { Marks } from "./calc";
import { evaluate, pressKey, pretty, show, unclosed } from "./calc";
import type { Store } from "./store";

export interface Sum {
  /** As typed. */
  text: string;
  /** `=` was pressed: the next digit starts a new sum. */
  done: boolean;
  /** "86.40 + 99.60 = 186", or empty. */
  before: string;
}

export const EMPTY: Sum = { text: "", done: false, before: "" };

export const sumStore: Store<Sum> = {
  prefix: "kd.sum",
  fresh: () => EMPTY,
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { text, done, before } = value as Record<string, unknown>;
    return typeof text === "string" && typeof done === "boolean" && typeof before === "string" ? { text, done, before } : null;
  },
};

/** What the sum comes to; while one is half typed, what it comes to without its last sign or open bracket. */
export function resultOf(sum: Sum, marks: Marks): number | null {
  const whole = evaluate(sum.text, marks);
  if (whole !== null || sum.done) return whole;
  let rest = sum.text;
  while (/[+−×÷(]$/.test(rest)) rest = rest.slice(0, -1);
  return evaluate(rest + ")".repeat(Math.max(0, unclosed(rest))), marks);
}

/** A value as digits the sum can go on from. */
function plain(value: number, marks: Marks): string {
  return new Intl.NumberFormat("en-US", { useGrouping: false, maximumFractionDigits: 12 })
    .format(value)
    .replace("-", "−")
    .replace(".", marks.decimal);
}

export type Key = string;

export function pressSum(was: Sum, key: Key, marks: Marks, locales: string[]): Sum {
  if (key === "C") return was.text === "" ? EMPTY : { ...EMPTY, before: was.before };
  if (key === "Del") return was.done ? { ...was, done: false } : { ...was, text: was.text.slice(0, -1) };
  if (key === "=") return was.text === "" || was.done ? was : { ...was, done: true };
  if (!was.done) return { ...was, text: pressKey(was.text, key, marks) };
  // After `=`: a sign goes on from the result, anything else starts again.
  const result = resultOf(was, marks);
  const before = result === null ? was.before : `${pretty(was.text, marks, locales)} = ${show(result, locales)}`;
  const from = result !== null && /[+−×÷%]/.test(key) ? plain(result, marks) : "";
  return { text: pressKey(from, key, marks), done: false, before };
}

/** The key a keyboard press stands for, or null. */
export function keyFor(pressed: string, marks: Marks): Key | null {
  if (/^\d$/.test(pressed)) return pressed;
  if (pressed === marks.decimal || pressed === "." || pressed === ",") return marks.decimal;
  const keys: Record<string, Key> = {
    "+": "+",
    "-": "−",
    "*": "×",
    x: "×",
    "/": "÷",
    "%": "%",
    "(": "( )",
    ")": "( )",
    "=": "=",
    Enter: "=",
    Backspace: "Del",
    Delete: "C",
    Escape: "C",
  };
  return keys[pressed] ?? null;
}
