import { execFileSync } from "node:child_process";
import { describe, expect, it } from "vitest";
import { ICONS } from "./icons";
import { MORE } from "./moreIcons";

describe("The two icon files", () => {
  // An icon newly drawn by the dock, the Island or a popup has to move to
  // icons.ts, or it would be missing there until a widget loads.
  it("are up to date with the code (pnpm kitset)", () => {
    expect(() => execFileSync(process.execPath, ["scripts/gen-kitset.mjs", "--check"], { stdio: "pipe" })).not.toThrow();
  });

  it("hold each icon once", () => {
    const start = new Set(Object.keys(ICONS));
    expect(Object.keys(MORE).filter((name) => start.has(name))).toEqual([]);
    expect(Object.keys(MORE).length).toBeGreaterThan(0);
  });
});
