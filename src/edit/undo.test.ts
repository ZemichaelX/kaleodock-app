import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const css = readFileSync("src/edit/EditPanel.css", "utf8");
const tokens = readFileSync("src/styles/tokens.css", "utf8");

type Colour = [number, number, number];

function light(colour: Colour) {
  const [red, green, blue] = colour.map((value) => {
    const part = value / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  }) as Colour;
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

function contrast(one: Colour, other: Colour) {
  const [low = 0, high = 0] = [light(one), light(other)].sort((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
}

/** The third ink of each tone, light first, as tokens.css has it. */
const inks = [...tokens.matchAll(/--kd-ink-tertiary: #(\w\w)(\w\w)(\w\w);/g)].map(
  (ink) => [1, 2, 3].map((part) => Number.parseInt(ink[part] ?? "", 16)) as Colour,
);

describe("Undo while there is nothing to undo", () => {
  // The panel behind it on test Windows, the worst of each tone, and how much
  // of a colour's contrast the screen gave there (KD-540).
  it.each([
    ["Light over a dark window", 0, [196, 197, 195], 0.86],
    ["Light over a dark wallpaper", 0, [198, 201, 206], 0.9],
    ["Light over a light window", 0, [250, 250, 248], 0.85],
    ["Dark over a light window", 1, [48, 50, 53], 0.89],
    ["Dark over a dark window", 1, [21, 21, 25], 0.85],
  ] as const)("still reads at 3 to 1: %s", (_, tone, panel, seen) => {
    const off = /\.edit-undo\[aria-disabled\] \{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(off).toContain("var(--kd-ink-tertiary)");
    const share = Number(/opacity: ([\d.]+)/.exec(off)?.[1] ?? 1);
    const ink = inks[tone];
    if (!ink) throw new Error("no third ink");
    const drawn = ink.map((part, at) => part * share + (panel[at] ?? 0) * (1 - share)) as Colour;
    expect(contrast(drawn, [...panel]) * seen).toBeGreaterThanOrEqual(3);
  });
});
