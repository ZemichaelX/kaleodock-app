import { expect, it } from "vitest";

const files = import.meta.glob<string>(["./*.tsx", "./local/*.tsx", "!./**/*.test.tsx"], { query: "?raw", import: "default", eager: true });

// KD-278: one thing, one sign. A length that runs down has the hourglass.
it("only Stopwatch has the stopwatch as its sign", () => {
  const worn = Object.entries(files).filter(([, source]) => /(?:icon|name)=(?:"timer"|\{[^}]*"timer"[^}]*\})/.test(source)).map(([file]) => file);
  expect(worn).toEqual(["./StopwatchWidget.tsx"]);
});

it("nor does the dock's list of what has no room give it to another", () => {
  const [list] = Object.values(import.meta.glob<string>("../dock/MoreWidgets.tsx", { query: "?raw", import: "default", eager: true }));
  expect(list?.match(/\w+(?=: "timer")/g)).toEqual(["stopwatch"]);
});
