import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { describe, expect, it } from "vitest";

// What each page loads before anything is asked for. The dock, the Island
// and the popups are pages of their own with one process for all: what one
// import too many brings along is paid for in each (5 MB once, when a
// button of the player brought every widget's styles into the dock).

const SRC = resolve("src");
const IMPORTED = /^(?:import|export)\s+(?!type\b)(?:[^"';]*?from\s+)?"(\.[^"]+)"/gm;

/** Every file `entry` brings along, each with the one that asked for it. */
function loads(entry: string): Map<string, string | null> {
  const seen = new Map<string, string | null>();
  const next: [string, string | null][] = [[join(SRC, entry), null]];
  for (let at = next.shift(); at; at = next.shift()) {
    const [file, from] = at;
    if (seen.has(file)) continue;
    seen.set(file, from);
    if (!/\.tsx?$/.test(file)) continue;
    for (const [, path = ""] of readFileSync(file, "utf8").matchAll(IMPORTED)) {
      const base = resolve(dirname(file), path);
      const found = [base, `${base}.ts`, `${base}.tsx`].find((one) => existsSync(one) && statSync(one).isFile());
      if (found) next.push([found, file]);
    }
  }
  return seen;
}

/** The files only the desktop's page needs that `entry` loads, with the way there. */
function tooMuch(entry: string): string[] {
  const seen = loads(entry);
  const short = (file: string) => relative(SRC, file).split(sep).join("/");
  return [...seen.keys()]
    .filter((file) => /^widgets\/(?:styles\.css|(?:local\/|online\/)?(?:parts|\w+Widget|AnalogClock)\.tsx)$/.test(short(file)))
    .map((file) => {
      const way = [];
      for (let at: string | null = file; at; at = seen.get(at) ?? null) way.push(short(at));
      return way.join(" < ");
    });
}

describe("what a page loads at its start", () => {
  it.each(["main.tsx", "island/Island.tsx"])("%s leaves the desktop widgets and their styles out", (entry) => {
    expect(tooMuch(entry)).toEqual([]);
  });

  it("follows the imports at all", () => {
    expect(loads("main.tsx").size).toBeGreaterThan(100);
    expect(tooMuch("widgets/Desktop.tsx").length).toBeGreaterThan(20);
  });
});
