// The Calculator widget's sums (Figma 103:2335): + - × ÷, brackets and
// percent, read with the regional format's marks. `%` is a percentage:
// 1,240 × 15% is 186, and 200 + 10% is 220, as on a desk calculator.
// Nothing is ever run as code.

export interface Marks {
  decimal: string;
  group: string;
}

export function marksOf(locales: string[]): Marks {
  const parts = new Intl.NumberFormat(locales).formatToParts(12345.6);
  return {
    decimal: parts.find((part) => part.type === "decimal")?.value ?? ".",
    group: parts.find((part) => part.type === "group")?.value ?? ",",
  };
}

type Token = { kind: "number"; value: number } | { kind: "sign"; sign: string };

const LONGEST = 200;
const DEEPEST = 32;
/** Significant digits a result is rounded to, so 0.1 + 0.2 is 0.3. */
const SIGNIFICANT = 12;

function scan(text: string, marks: Marks): Token[] | null {
  const tokens: Token[] = [];
  let at = 0;
  while (at < text.length) {
    const ch = text.charAt(at);
    if (/\s/.test(ch)) {
      at += 1;
      continue;
    }
    if (/\d/.test(ch) || ch === marks.decimal || ch === ".") {
      let digits = "";
      while (at < text.length) {
        const next = text.charAt(at);
        if (/\d/.test(next)) digits += next;
        else if (next === marks.decimal || (next === "." && marks.group !== ".")) digits += ".";
        // A mark between thousands only counts with a digit after it.
        else if (!((next === marks.group || (/\s/.test(marks.group) && /\s/.test(next))) && /\d/.test(text.charAt(at + 1)))) break;
        at += 1;
      }
      const value = Number(digits);
      if (digits === "" || digits === "." || Number.isNaN(value)) return null;
      tokens.push({ kind: "number", value });
      continue;
    }
    const sign = ({ "*": "×", x: "×", "/": "÷", "-": "−" } as Record<string, string>)[ch] ?? ch;
    if (!"+−×÷%()".includes(sign)) return null;
    tokens.push({ kind: "sign", sign });
    at += 1;
  }
  return tokens;
}

/** A value, and whether it is a bare percentage ("15%"), which + and − take of what is before it. */
interface Value {
  value: number;
  percent: boolean;
}

/** The result of `text`, or null when it isn't a whole sum or has no result. */
export function evaluate(text: string, marks: Marks): number | null {
  if (text.length > LONGEST) return null;
  const tokens = scan(text, marks);
  if (!tokens || tokens.length === 0) return null;
  let at = 0;
  let depth = 0;
  const sign = () => {
    const token = tokens[at];
    return token?.kind === "sign" ? token.sign : null;
  };
  const atom = (): Value | null => {
    depth += 1;
    if (depth > DEEPEST) return null;
    const token = tokens[at];
    let made: Value | null = null;
    if (token?.kind === "number") {
      at += 1;
      made = { value: token.value, percent: false };
    } else if (sign() === "(") {
      at += 1;
      const inside = sum();
      if (inside === null || sign() !== ")") return null;
      at += 1;
      made = { value: inside, percent: false };
    } else if (sign() === "−" || sign() === "+") {
      const minus = sign() === "−";
      at += 1;
      const rest = atom();
      if (!rest) return null;
      depth -= 1;
      return { value: minus ? -rest.value : rest.value, percent: rest.percent };
    }
    while (made && sign() === "%") {
      at += 1;
      made = { value: made.value / 100, percent: true };
    }
    depth -= 1;
    return made;
  };
  const product = (): Value | null => {
    let left = atom();
    for (let op = sign(); left && (op === "×" || op === "÷"); op = sign()) {
      at += 1;
      const right = atom();
      if (!right) return null;
      left = { value: op === "×" ? left.value * right.value : left.value / right.value, percent: false };
    }
    return left;
  };
  function sum(): number | null {
    const first = product();
    if (!first) return null;
    let total = first.value;
    for (let op = sign(); op === "+" || op === "−"; op = sign()) {
      at += 1;
      const right = product();
      if (!right) return null;
      const amount = right.percent ? total * right.value : right.value;
      total = op === "+" ? total + amount : total - amount;
    }
    return total;
  }
  const result = sum();
  if (result === null || at !== tokens.length || !Number.isFinite(result)) return null;
  return Number(result.toPrecision(SIGNIFICANT));
}

/** A result as it is shown: grouped, with up to 10 decimals, or in powers of ten when it is too long. */
export function show(value: number, locales: string[]): string {
  const size = Math.abs(value);
  if (size !== 0 && (size >= 1e12 || size < 1e-6)) {
    return new Intl.NumberFormat(locales, { notation: "scientific", maximumSignificantDigits: 6 }).format(value);
  }
  return new Intl.NumberFormat(locales, { maximumFractionDigits: 10, maximumSignificantDigits: SIGNIFICANT }).format(value);
}

/** The sum as it is written out: "1,240 × 15%". What can't be read stays as it was typed. */
export function pretty(text: string, marks: Marks, locales: string[]): string {
  const signs = text.replaceAll("*", "×").replaceAll("/", "÷").replaceAll("-", "−");
  const number = new RegExp(`\\d+(\\${marks.decimal}\\d*)?`, "g");
  const format = new Intl.NumberFormat(locales, { maximumFractionDigits: 0 });
  return signs
    .replaceAll(marks.group, "")
    .replace(/\s+/g, "")
    .replace(number, (digits: string) => {
      const [whole = "", rest] = digits.split(marks.decimal);
      const grouped = whole.length > 15 ? whole : format.format(Number(whole));
      return rest === undefined ? grouped : `${grouped}${marks.decimal}${rest}`;
    })
    .replace(/(?<=[\d%)])([+−×÷])/g, " $1 ")
    .trimEnd();
}

/** How many brackets are still open. */
export function unclosed(text: string): number {
  return text.split("(").length - text.split(")").length;
}

/** What a key does to the sum being typed. */
export function pressKey(text: string, key: string, marks: Marks): string {
  const end = text.at(-1) ?? "";
  if ("+−×÷".includes(key)) {
    if (text === "") return key === "−" ? key : text;
    return "+−×÷".includes(end) ? text.slice(0, -1) + key : text + key;
  }
  if (key === "%") return /[\d%)]/.test(end) || end === marks.decimal ? text + key : text;
  if (key === marks.decimal) {
    const number = text.split(/[+−×÷%()]/).at(-1) ?? "";
    return number.includes(marks.decimal) ? text : text + (number === "" ? `0${key}` : key);
  }
  if (key === "( )") {
    const open = unclosed(text);
    return open > 0 && /[\d%)]/.test(end) ? `${text})` : `${text}(`;
  }
  return text.length < LONGEST ? text + key : text;
}
