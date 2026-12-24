import { expect, it } from "vitest";

const files = import.meta.glob<string>(["./*.{ts,tsx}", "./local/*.{ts,tsx}", "../control/*.{ts,tsx}", "!./**/*.test.{ts,tsx}", "!../**/*.test.{ts,tsx}"], { query: "?raw", import: "default", eager: true });

// KD-255: "20 min", "1h 40m", "2h", written by src/island/length.ts alone.
it("no widget, nor Control Center, writes a length of time in a way of its own", () => {
  const own = /\$\{[^{}]*\}(?:m| h| m)(?![\w/])|"\d+ h"/;
  expect(Object.entries(files).flatMap(([file, source]) => source.split("\n").filter((line) => own.test(line)).map((line) => `${file}: ${line.trim()}`))).toEqual([]);
});
