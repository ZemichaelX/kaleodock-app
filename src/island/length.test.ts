import { readFileSync, readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { lengthText } from "./length";

describe("a length of time in words (KD-255)", () => {
  it("is minutes under an hour", () => {
    expect(lengthText(20)).toBe("20 min");
    expect(lengthText(1)).toBe("1 min");
    expect(lengthText(59)).toBe("59 min");
    expect(lengthText(0)).toBe("0 min");
  });

  it("is hours and minutes from an hour", () => {
    expect(lengthText(60)).toBe("1h");
    expect(lengthText(74)).toBe("1h 14m");
    expect(lengthText(100)).toBe("1h 40m");
    expect(lengthText(120)).toBe("2h");
    expect(lengthText(340)).toBe("5h 40m");
  });

  it("takes whole minutes, and nothing below zero", () => {
    expect(lengthText(59.6)).toBe("1h");
    expect(lengthText(19.4)).toBe("19 min");
    expect(lengthText(-5)).toBe("0 min");
    expect(lengthText(Number.NaN)).toBe("0 min");
  });
});

// KD-277: the Island had the one way and the rest of the app each had its
// own ("5 h 10 min" in the Control Center, "In 2 h 5 min" in the agenda,
// "43m" on Focus, Keep awake and Deploys). They all call `lengthText` now,
// and this keeps the next one from writing its own.
describe("a length of time is written in one place", () => {
  /** Every script under `dir`, with forward slashes on every system. */
  function scripts(dir: string): string[] {
    return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
      const path = `${dir}/${entry.name}`;
      if (entry.isDirectory()) return scripts(path);
      return /\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) ? [path] : [];
    });
  }

  // A stopwatch reading is not a length in words: a build that took
  // "2m 10s" or "1h 04m" counts seconds and keeps its two digits. Those
  // lines, in that file, and nothing else of it.
  const STOPWATCH = "src/widgets/online/words.ts";
  const stopwatch = (file: string, line: string) => file === STOPWATCH && line.includes("two(");

  const BY_HAND: readonly [RegExp, string][] = [
    [/\} h\b/, 'hours with a space, as in "2 h"'],
    [/["'`] h["'`]/, 'hours with a space, as in "2 h"'],
    [/\d h["'`]/, 'hours with a space, as in "2 h"'],
    [/\}m[`"']/, 'minutes as a bare "m", as in "43m"'],
    [/\}m \$\{/, 'minutes as a bare "m", as in "43m"'],
  ];

  it("nothing outside length.ts writes hours with a space or minutes as a bare m", () => {
    const found: string[] = [];
    for (const file of scripts("src")) {
      if (file === "src/island/length.ts" || file.includes("/fixtures/")) continue;
      readFileSync(file, "utf8")
        .split("\n")
        .forEach((line, index) => {
          if (stopwatch(file, line)) return;
          for (const [pattern, what] of BY_HAND) {
            if (pattern.test(line)) found.push(`${file}:${String(index + 1)}: ${what}`);
          }
        });
    }
    expect(found).toEqual([]);
  });

  it("the stopwatch's file still has its reading, or it leaves the list above", () => {
    expect(readFileSync(STOPWATCH, "utf8")).toMatch(/\}m \$\{two\(/);
  });
});
