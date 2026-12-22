// Which icons the start-up script draws. The dock, the popups and the
// Island load src/main.tsx at start; the desktop widgets, Settings and the
// local widgets' dock tiles load their code later, and with it every other
// icon (src/design/allIcons.ts).
//
// Follows the imports from src/main.tsx. A module loaded later counts as
// start-up code too, unless it brings all the icons along itself. An icon is
// drawn if its name stands in quotes anywhere in those files: too many at
// worst, never too few.
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

const STATIC = /^(?:import|export)\s(?!type\b)[^;]*?\sfrom\s+"(\.[^"]+)"|^import\s+"(\.[^"]+)"/gm;
const LATER = /\bimport\("(\.[^"]+)"\)/g;
const ALL = join("src", "design", "allIcons.ts");
/** Lists of names, not uses of them. */
const LISTS = [join("src", "design", "icons.ts"), join("src", "design", "onlineIcons.ts"), join("src", "ipc", "bindings.ts")];

function script(from, path) {
  const base = resolve(dirname(from), path);
  return ["", ".ts", ".tsx"].map((end) => base + end).find((file) => /\.tsx?$/.test(file) && existsSync(file));
}

/** A file, and everything it imports at once. */
function together(entry) {
  const found = new Map();
  const next = [entry];
  while (next.length > 0) {
    const file = next.pop();
    if (found.has(file)) continue;
    const text = readFileSync(file, "utf8");
    found.set(file, text);
    for (const [, from, bare] of text.matchAll(STATIC)) {
      const path = script(file, from ?? bare);
      if (path) next.push(path);
    }
  }
  return found;
}

/** The names out of `names` that the start-up script draws. */
export function startIcons(root, names) {
  const all = join(root, ALL);
  const files = new Map();
  const seen = new Set();
  const entries = [join(root, "src", "main.tsx")];
  while (entries.length > 0) {
    const entry = entries.pop();
    if (seen.has(entry)) continue;
    seen.add(entry);
    const group = together(entry);
    if (group.has(all)) {
      if (entry.endsWith("main.tsx")) throw new Error(`${ALL} is imported by the start-up script: every page would carry every icon`);
      continue;
    }
    for (const [file, text] of group) {
      files.set(file, text);
      for (const [, later] of text.matchAll(LATER)) {
        const path = script(file, later);
        if (path) entries.push(path);
      }
    }
  }
  const lists = new Set(LISTS.map((file) => join(root, file)));
  const used = new Set();
  for (const [file, text] of files) {
    if (lists.has(file)) continue;
    for (const [, word] of text.matchAll(/["'`]([a-z0-9-]+)["'`]/g)) if (names.has(word)) used.add(word);
  }
  return used;
}
