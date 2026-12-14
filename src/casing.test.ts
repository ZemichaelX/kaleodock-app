import { readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

/** Every file under `dir`, relative to the repository. */
function files(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory() ? files(join(dir, entry.name)) : [join(dir, entry.name)],
  );
}

describe("file names", () => {
  // Windows' file system ignores case: two names that differ only in it
  // are one file there, and the Windows build fails. Scripts are imported
  // without their extension, so `Foo.tsx` and `foo.ts` clash too.
  it("never differ only in case", () => {
    const seen = new Map<string, string>();
    const clashes: string[] = [];
    for (const file of files("src")) {
      const key = file.toLowerCase().replace(/\.(ts|tsx)$/, "");
      const other = seen.get(key);
      if (other !== undefined && other !== file) clashes.push(`${other} and ${file}`);
      seen.set(key, file);
    }
    expect(clashes).toEqual([]);
  });
});
