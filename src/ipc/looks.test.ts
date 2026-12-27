import { expect, it } from "vitest";
import bindings from "./bindings.ts?raw";
import core from "./core.ts?raw";

// A page that is told its look and never asks for it keeps the wrong one for
// good where it was told before it listened: the core tells the same look only
// once (KD-571).
const looks = [...bindings.matchAll(/^\t(\w+Look): makeEvent</gm)].map((found) => found[1] ?? "");

it("knows the looks that are told by an event", () => {
  expect(looks).toEqual(expect.arrayContaining(["islandLook", "toastLook"]));
});

it.each(looks)("asks for %s beside listening for it", (look) => {
  const listens = core.indexOf(`events.${look}.listen(`);
  expect(listens).toBeGreaterThan(0);
  expect(core.slice(listens, listens + 200)).toContain(`getLook: () => commands.${look}(),`);
});

const pages = Object.entries(
  import.meta.glob<string>(["../**/*.ts", "../**/*.tsx", "!../**/*.test.*"], { query: "?raw", import: "default", eager: true }),
).filter(([, source]) => /\bonLook\b[^:?]*[,(]/.test(source) && source.includes("useEffect"));

it("follows it by listening first and asking then, on every page", () => {
  expect(pages.map(([name]) => name)).toEqual(["../island/Island.tsx", "../notifications/look.ts"]);
  for (const [, source] of pages) expect(source).toMatch(/followLatest<\w+ \| null>\(onLook, getLook,/);
});
