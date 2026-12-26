import { describe, expect, it } from "vitest";
import { firstOf, matching } from "./list";

const tiles = (...names: string[]) => names.map((name) => ({ id: name, name, inDock: false }));
const names = (list: { name: string }[]) => list.map(({ name }) => name);

describe("the panel's search", () => {
  it("puts names with a word that begins so before those with it inside a word", () => {
    const all = tiles("Calculator Pre", "Firefox", "Remote Desktop", "Store", "Voice Recorder", "Relay Chat");
    expect(names(matching(all, "re"))).toEqual(["Remote Desktop", "Voice Recorder", "Relay Chat", "Calculator Pre", "Firefox", "Store"]);
  });

  it("asks for every word, in any order and without accents", () => {
    const all = tiles("Remote Desktop", "Desktop Notes", "Café Desk Remote");
    expect(names(matching(all, "desk rem"))).toEqual(["Remote Desktop", "Café Desk Remote"]);
    expect(names(matching(all, "cafe"))).toEqual(["Café Desk Remote"]);
  });

  it("finds a name with a sign in front of what was typed", () => {
    expect(names(matching(tiles("Old-Reliable", "7-Zip", "C++"), "c++"))).toEqual(["C++"]);
    expect(names(matching(tiles("Afar", "(Re)mix"), "re"))).toEqual(["(Re)mix"]);
  });
});

it("puts the widgets that were in the dock first, as they stand there", () => {
  const [front, rest] = firstOf(tiles("Date", "CPU", "Weather", "Timer"), ["Weather", "Date", "gone"]);
  expect(names(front)).toEqual(["Weather", "Date"]);
  expect(names(rest)).toEqual(["CPU", "Timer"]);
});
