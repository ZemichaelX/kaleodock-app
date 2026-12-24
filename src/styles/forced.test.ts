import { globSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const read = (path: string) => readFileSync(path, "utf8").replaceAll(/\/\*[\s\S]*?\*\//g, "");
const files = globSync("src/**/*.{css,tsx,ts}").map((path) => path.replaceAll("\\", "/"));
const forced = read("src/styles/forced.css");
/** What each token is, `var()`s followed. */
const values = new Map([...read("src/styles/tokens.css").matchAll(/(--[\w-]+):\s*([^;]+);/g)].map(([, name = "", value = ""]) => [name, value]));
const colour = (value = ""): boolean => /#[\da-f]{3,8}\b|rgba?\(/i.test(value) || [...value.matchAll(/var\((--[\w-]+)\)/g)].some(([, name = ""]) => colour(values.get(name)));

/** Windows' high contrast (KD-146): what scripts/forced.mjs measures holds only with these. */
describe("forced.css", () => {
  it("gives every colour the app is drawn in one of Windows' own", () => {
    const used = new Set(
      files
        .filter((path) => !/\.test\.|styles\/(?:tokens|forced)\.css$|\/bench\/|\/readable\//.test(path))
        .flatMap((path) => [...read(path).matchAll(/var\((--(?:kd|level)-[\w-]+)/g)].map(([, name = ""]) => name))
        .filter((name) => colour(values.get(name))),
    );
    // Only what a rim is made of, which has its own line.
    for (const name of ["--kd-rim-prism-side", "--kd-rim-prism-bottom"]) used.delete(name);
    expect(used.size).toBeGreaterThan(30);
    expect([...used].filter((name) => !forced.includes(`${name}: `)).sort()).toEqual([]);
  });

  it("is the one place for it, and names no colour of ours", () => {
    const others = files.filter((path) => path.endsWith(".css") && !path.endsWith("styles/forced.css"));
    expect(others.filter((path) => /(?<!not )\(forced-colors: active\)|forced-color-adjust/.test(read(path)))).toEqual([]);
    expect(forced).not.toMatch(/#[\da-f]{3,8}\b|rgba?\(/i);
  });

  it("comes with every window", () => {
    expect(read("src/main.tsx")).toContain('import "./styles/forced.css";');
  });
});
