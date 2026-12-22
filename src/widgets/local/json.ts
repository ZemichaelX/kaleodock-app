// The JSON formatter's reading (Figma 268:28820). It works on the text
// itself, so numbers, escapes and repeated keys come out as they went in,
// which JSON.parse and back would change.

export interface GoodJson {
  ok: true;
  pretty: string;
  mini: string;
  /** Keys of the outer object, or items of the outer list. */
  count: number;
  outer: "object" | "list" | "value";
}

export interface BadJson {
  ok: false;
  line: number;
  column: number;
  /** What should have been there. */
  wanted: string;
}

const SPACE = /[ \t\n\r]*/y;
const STRING = /"(?:[^"\\]|\\(?:["\\/bfnrt]|u[0-9a-fA-F]{4}))*"/y;
const NUMBER = /-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?/y;
const WORD = /true|false|null/y;

type Next = "value" | "value or ]" | "key" | "key or }" | "colon" | "after" | "end";

const WANTED: Record<Next, string> = {
  value: "a value",
  "value or ]": "a value or ]",
  key: "a name in quotes",
  "key or }": "a name in quotes or }",
  colon: "a colon",
  after: "a comma",
  end: "nothing more",
};

/** Line breaks and the like have to be written as escapes. */
const hasControl = (text: string): boolean => {
  for (let at = 0; at < text.length; at += 1) if (text.charCodeAt(at) < 32) return true;
  return false;
};

/** Null for text with nothing in it. */
export function readJson(source: string): GoodJson | BadJson | null {
  const text = source.replace(/^\uFEFF/, "");
  let at = 0;
  const take = (pattern: RegExp): string | null => {
    pattern.lastIndex = at;
    const found = pattern.exec(text)?.[0] ?? null;
    if (found !== null) at += found.length;
    return found;
  };
  const string = (): string | null => {
    const found = take(STRING);
    if (found === null || !hasControl(found)) return found;
    at -= found.length;
    return null;
  };
  const pretty: string[] = [];
  const mini: string[] = [];
  const open: ("{" | "[")[] = [];
  let next: Next = "value";
  let count = 0;
  let outer: GoodJson["outer"] = "value";
  const put = (part: string) => {
    pretty.push(part);
    mini.push(part);
  };
  const line = () => pretty.push(`\n${"  ".repeat(open.length)}`);

  take(SPACE);
  if (at === text.length) return null;
  for (; at < text.length; take(SPACE)) {
    const sign = text[at] ?? "";
    const top = open.at(-1);
    if (next === "colon" && sign === ":") {
      mini.push(":");
      pretty.push(": ");
      at += 1;
      next = "value";
    } else if (next === "after" && sign === ",") {
      put(",");
      line();
      at += 1;
      next = top === "{" ? "key" : "value";
    } else if ((sign === "}" && top === "{" && (next === "after" || next === "key or }")) || (sign === "]" && top === "[" && (next === "after" || next === "value or ]"))) {
      open.pop();
      if (next === "after") line();
      put(sign);
      at += 1;
      next = open.length > 0 ? "after" : "end";
    } else if (next === "key" || next === "key or }") {
      const key = string();
      if (key === null) break;
      if (next === "key or }") line();
      if (open.length === 1) count += 1;
      put(key);
      next = "colon";
    } else if (next === "value" || next === "value or ]") {
      const first = next === "value or ]";
      const opens = sign === "{" || sign === "[";
      const part = opens ? sign : (string() ?? take(NUMBER) ?? take(WORD));
      if (part === null) break;
      if (first) line();
      if (open.length === 1 && top === "[") count += 1;
      put(part);
      if (opens) {
        if (open.length === 0) outer = sign === "{" ? "object" : "list";
        open.push(sign);
        at += 1;
        next = sign === "{" ? "key or }" : "value or ]";
      } else {
        next = open.length > 0 ? "after" : "end";
      }
    } else {
      break;
    }
  }
  if (next === "end" && at === text.length) return { ok: true, pretty: pretty.join(""), mini: mini.join(""), count, outer };
  const before = text.slice(0, at).split(/\r\n|\n|\r/);
  const wanted = next === "after" ? `${WANTED.after} or ${open.at(-1) === "{" ? "}" : "]"}` : WANTED[next];
  return { ok: false, line: before.length, column: Array.from(before.at(-1) ?? "").length + 1, wanted };
}

/** "6 keys", "1 item", "One value". */
export function countText({ count, outer }: GoodJson): string {
  if (outer === "value") return "One value";
  const word = outer === "object" ? "key" : "item";
  return `${String(count)} ${word}${count === 1 ? "" : "s"}`;
}

/** "139 B", "12.4 KB", as Windows writes them. */
export function sizeText(text: string): string {
  const bytes = new TextEncoder().encode(text).length;
  if (bytes < 1024) return `${String(bytes)} B`;
  const kilo = bytes / 1024;
  return kilo < 1024 ? `${kilo < 100 ? kilo.toFixed(1) : String(Math.round(kilo))} KB` : `${(kilo / 1024).toFixed(1)} MB`;
}

export type Colour = "key" | "text" | "word";

/** A line cut into the parts that have a colour and the ones that don't. */
export function coloured(line: string): { part: string; colour: Colour | null }[] {
  const out: { part: string; colour: Colour | null }[] = [];
  const parts = /("(?:[^"\\]|\\.)*"?)(\s*:)?|(-?[0-9][0-9.eE+-]*|true|false|null)/g;
  let from = 0;
  for (const found of line.matchAll(parts)) {
    const [, text, colon, word] = found;
    if (found.index > from) out.push({ part: line.slice(from, found.index), colour: null });
    const part = text ?? word ?? "";
    out.push({ part, colour: text === undefined ? "word" : colon === undefined ? "text" : "key" });
    from = found.index + part.length;
  }
  if (from < line.length) out.push({ part: line.slice(from), colour: null });
  return out;
}

/** The first `room` lines, the last of them saying what is left out. */
export function preview(json: GoodJson, room: number): { lines: string[]; more: string | null } {
  const all = json.pretty.split("\n", room + 1);
  if (all.length <= room) return { lines: all, more: null };
  const lines = all.slice(0, room - 1);
  const shown = lines.filter((line) => /^ {2}[^ \]}]/.test(line)).length;
  const left = json.count - shown;
  const word = json.outer === "object" ? "key" : "item";
  return { lines, more: left > 0 ? `  + ${String(left)} more ${word}${left === 1 ? "" : "s"}` : "  + more" };
}
