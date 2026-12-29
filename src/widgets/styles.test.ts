import { globSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { describe, expect, it } from "vitest";

const ENTRY = "src/widgets/styles.css";
const parts = [...readFileSync(ENTRY, "utf8").matchAll(/^@import "(.+)";$/gm)].map(([, path = ""]) => resolve(dirname(ENTRY), path));

/** The order those four are in holds only if nothing brings one in by itself (KD-145). */
describe("the widgets' stylesheets", () => {
  it("come with the entry file alone", () => {
    expect(parts).toHaveLength(4);
    const others = globSync("src/**/*.{ts,tsx,css}")
      .filter((file) => resolve(file) !== resolve(ENTRY))
      .flatMap((file) => [...readFileSync(file, "utf8").matchAll(/import "([^"]+\.css)"/g)].map(([, path = ""]) => [file, resolve(dirname(file), path)] as const));
    expect(others.length).toBeGreaterThan(20);
    expect(others.filter(([, path]) => parts.includes(path))).toEqual([]);
  });
});
