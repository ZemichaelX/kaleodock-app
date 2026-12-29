import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";

/** Every file `from` loads with it: not its types, nor what it imports on demand. */
function loaded(from: string, found = new Set<string>()): Set<string> {
  if (found.has(from)) return found;
  found.add(from);
  if (/\.(?:css|json)$/.test(from)) return found;
  for (const [, types, path = ""] of readFileSync(from, "utf8").matchAll(/^(?:import|export)( type)? ?(?:[^"';]*? from )?"(\.[^"]+)";/gm)) {
    if (types) continue;
    const file = join(dirname(from), path);
    const real = [file, `${file}.ts`, `${file}.tsx`].find((one) => /\.\w+$/.test(one) && existsSync(one));
    if (!real) throw new Error(`${from}: no file for ${path}`);
    loaded(real, found);
  }
  return found;
}

const names = (from: string) => [...loaded(`src/widgets/online/${from}`)].map((file) => file.replace("src/widgets/", ""));
/** The full widgets, what frames them, their Connect cards and made-up readings. */
const heavy = (file: string) =>
  /^online\/(?:\w+(?:Widget|Frame|Parts)|parts|Connect|With\w+|sample)\.tsx?$|(?:online|styles)\.css$|fixtures\//.test(file);

describe("tiles.tsx", () => {
  it("loads no online widget, so the dock stays small", () => {
    const files = names("tiles.tsx");
    expect(files).toContain("online/tiles.css");
    expect(files).toContain("online/githubTiles.tsx");
    expect(files.filter(heavy)).toEqual([]);
  });

  it("would see one", () => {
    expect(names("registry.tsx").filter(heavy)).toEqual(expect.arrayContaining(["online/StreakWidget.tsx", "styles.css"]));
  });
});

describe("tauri.ts and kinds.ts", () => {
  it("load no widget and no tile", () => {
    expect(names("tauri.ts").filter((file) => file.startsWith("online/"))).toEqual(["online/tauri.ts"]);
    expect(names("kinds.ts")).toEqual(["online/kinds.ts"]);
  });
});
