import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";

/** Every file `from` loads with it: not its types, nor what it imports on demand. */
function loaded(from: string, found = new Set<string>()): Set<string> {
  if (found.has(from)) return found;
  found.add(from);
  if (from.endsWith(".css")) return found;
  for (const [, types, path = ""] of readFileSync(from, "utf8").matchAll(/^(?:import|export)( type)? ?(?:[^"';]*? from )?"(\.[^"]+)";/gm)) {
    if (types) continue;
    const file = join(dirname(from), path);
    const real = [file, `${file}.ts`, `${file}.tsx`].find((one) => /\.\w+$/.test(one) && existsSync(one));
    if (!real) throw new Error(`${from}: no file for ${path}`);
    loaded(real, found);
  }
  return found;
}

const names = (from: string) => [...loaded(`src/widgets/local/${from}`)].map((file) => file.replace("src/widgets/", ""));
const heavy = (file: string) => /Widget\.tsx$|parts\.tsx$|(?:local|widgets|styles)\.css$/i.test(file);

describe("dock.tsx", () => {
  it("loads nothing at start: the tiles come with the first one in the dock", () => {
    // And what has the words wait until the tiles are here (FirstWords.tsx).
    expect(names("dock.tsx")).toEqual(["local/dock.tsx", "FirstWords.tsx", "firstWords.css"]);
  });
});

describe("tiles.tsx", () => {
  it("loads no widget, so a tile in the dock stays small", () => {
    const files = names("tiles.tsx");
    expect(files).toContain("local/tiles.css");
    expect(files).toContain("local/alarms.ts");
    expect(files.filter(heavy)).toEqual([]);
  });

  it("would see one", () => {
    expect(names("registry.tsx").filter(heavy)).toContain("local/TimerWidget.tsx");
    expect(names("registry.tsx").filter(heavy)).toContain("styles.css");
  });
});
