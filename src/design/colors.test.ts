import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

// Product rule: the UI never uses pure white.
// (The CSS property `white-space` is not a colour.)
const pureWhite = /#fff(f{3})?\b|#ffffff[0-9a-f]{2}\b|\bwhite\b(?!-space)|rgba?\(\s*255\s*,\s*255\s*,\s*255/i;

function sourceFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return sourceFiles(path);
    return /\.(css|tsx?)$/.test(name) && !name.endsWith(".test.ts") ? [path] : [];
  });
}

describe("colours", () => {
  it("never uses #FFFFFF in the UI", () => {
    const offenders = sourceFiles(join(import.meta.dirname, "..")).filter((file) =>
      pureWhite.test(readFileSync(file, "utf8")),
    );
    expect(offenders).toEqual([]);
  });
});
