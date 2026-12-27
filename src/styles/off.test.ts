// Words on switched-off buttons were 1.8 to 2.7 to 1 on test Windows (KD-546):
// each button was faded as a whole, its ground too. 3 to 1 is what they need,
// as the screen shows them.
import { globSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

type Colour = readonly [number, number, number];

const plain = (file: string) => readFileSync(file, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const tokens = plain("src/styles/tokens.css");
const legible = plain("src/styles/legible.css");

function light(colour: Colour) {
  const [red = 0, green = 0, blue = 0] = colour.map((value) => {
    const part = value / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

function contrast(one: Colour, other: Colour) {
  const [low = 0, high = 0] = [light(one), light(other)].sort((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
}

const mix = (top: Colour, under: Colour, share: number) =>
  top.map((part, at) => part * share + (under[at] ?? 0) * (1 - share)) as unknown as Colour;

const [LIGHT, DARK] = [...tokens.matchAll(/--kd-ink-primary: #(\w\w)(\w\w)(\w\w);/g)].map(
  (ink) => [1, 2, 3].map((part) => Number.parseInt(ink[part] ?? "", 16)) as unknown as Colour,
);
if (!LIGHT || !DARK) throw new Error("no ink of each tone");

/** The grey on which `ink` just has the 4.5 to 1 that the glass sees to. */
function hardest(ink: Colour): Colour {
  const greys = Array.from({ length: 256 }, (_, grey) => [grey, grey, grey] as const);
  const read = greys.filter((grey) => contrast(ink, grey) >= 4.5);
  return read.reduce((worst, grey) => (contrast(ink, grey) < contrast(ink, worst) ? grey : worst));
}

/** What a thin letter keeps of its contrast on the screen, the least seen. */
const DRAWN = 0.86;

const share = (block: string, name: string) => Number(new RegExp(`${name}: ([\\d.]+)%`).exec(block)?.[1] ?? NaN) / 100;
const rule = (selector: string) => {
  const at = legible.indexOf(`${selector} {`);
  return at < 0 ? "" : legible.slice(at, legible.indexOf("}", at));
};

/** Its ink on its own quiet ground, both let through by as much, over `under`. */
function off(ink: Colour, under: Colour, ground: number, shown: number) {
  const button = mix(ink, under, ground);
  return contrast(mix(ink, under, shown), mix(button, under, shown));
}

describe("a switched-off button", () => {
  const ground = Number(/--kd-off-ground: rgb\(from var\(--kd-ink-primary\) r g b \/ (\d+)%\)/.exec(legible)?.[1] ?? NaN) / 100;

  it.each([["Light", LIGHT], ["Dark", DARK]] as const)("reads on glass, %s", (_, ink) => {
    const under = hardest(ink);
    expect(off(ink, under, ground, share(legible, "--kd-off-words")) * DRAWN, "words").toBeGreaterThanOrEqual(3);
    expect(off(ink, under, ground, share(legible, "--kd-off-signs")), "a sign").toBeGreaterThanOrEqual(3);
  });

  // The windows behind these on test Windows, the worst of each tone.
  it.each([["Light", LIGHT, [196, 197, 195]], ["Dark", DARK, [48, 50, 53]]] as const)("reads in Settings and the license window, %s", (_, ink, under) => {
    const shown = share(rule(".kd-set-button,\n.kd-lic-action,\n.kd-lic-secondary"), "--kd-off-words");
    expect(off(ink, under, ground, shown) * DRAWN).toBeGreaterThanOrEqual(3);
    expect(shown, "and is told from one that works").toBeLessThanOrEqual(0.75);
  });

  const rules = globSync("src/**/*.css").flatMap((file) =>
    [...plain(file).matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(([, selector = "", body = ""]) => ({ file, selector: selector.trim(), body })),
  );
  // A switch has no words; Undo has a test of its own (edit/undo.test.ts).
  // The lighter half of an icon is no button.
  const others = [".kd-toggle", ".edit-undo", ".kd-icon path"];
  const faded = rules.filter(({ selector, body }) => {
    const asks = selector.replace(/:not\([^()]*(?:\([^()]*\)[^()]*)*\)/g, "");
    return /:disabled|\[aria-disabled/.test(asks) && /(?:^|[\s;])opacity:/.test(body) && !others.some((one) => selector.includes(one));
  });

  it("is found in every sheet", () => {
    expect(faded.length).toBeGreaterThanOrEqual(10);
  });

  it.each(faded.map(({ file, selector, body }) => [`${file}: ${selector.replace(/\s+/g, " ")}`, body]))("has the shared strength, %s", (_, body) => {
    expect(body).toMatch(/opacity: (?:1(?: !important)?|var\(--kd-off-(?:words|signs)\));/);
  });

  it.each([".kd-wbtn", ".kd-ibtn", ".kd-set-button", ".kd-lic-action", ".kd-lic-secondary", ".shelf-button", ".kl-chip-button", ".island-round", ".island-pill-button"])(
    "has the quiet ground in place of its own: %s",
    (button) => {
      const [, listed = ""] = /:root:root\s+:is\(([^{}]*)\):is\(:disabled, \[aria-disabled="true"\]\) \{[^}]*background: var\(--kd-off-ground\);[^}]*color: var\(--kd-ink-primary\);/.exec(legible) ?? [];
      expect(listed.split(/,\s*/).map((one) => one.trim())).toContain(button);
    },
  );
});

// Settings' "Keep" kept its accent while it was off: a rule in a sheet that
// loads later weighed as much (KD Tester, #524).
describe("the quiet ground of a switched-off button", () => {
  const parts = (list: string) => {
    const found: string[] = [];
    let [deep, from] = [0, 0];
    for (let at = 0; at < list.length; at += 1) {
      const letter = list.charAt(at);
      if ("([".includes(letter)) deep += 1;
      if (")]".includes(letter)) deep -= 1;
      if (letter === "," && deep === 0) {
        found.push(list.slice(from, at).trim());
        from = at + 1;
      }
    }
    return [...found, list.slice(from).trim()];
  };

  /** How much a selector without ids weighs: a class counts 100, an element 1. */
  function weight(selector: string): number {
    let more = 0;
    let rest = selector;
    for (;;) {
      const at = /:(is|not|where|has)\(/.exec(rest);
      if (!at) break;
      const start = at.index + at[0].length;
      let [deep, end] = [1, start];
      for (; deep > 0 && end < rest.length; end += 1) deep += rest[end] === "(" ? 1 : rest[end] === ")" ? -1 : 0;
      if (at[1] !== "where") more += Math.max(...parts(rest.slice(start, end - 1)).map(weight));
      rest = `${rest.slice(0, at.index)}${rest.slice(end)}`;
    }
    const classes = rest.match(/\[[^\]]*\]|\.[\w-]+|(?<!:):[\w-]+(?:\([^)]*\))?/g) ?? [];
    const elements = rest.replace(/\[[^\]]*\]|\.[\w-]+|(?<!:):[\w-]+(?:\([^)]*\))?/g, " ").match(/::[\w-]+|(?<![\w-])[a-z][\w-]*/g) ?? [];
    return more + classes.length * 100 + elements.length;
  }

  it("weighs selectors as a browser does", () => {
    expect(weight(".kd-set .kd-set-button[data-primary]")).toBe(300);
    expect(weight(':root :is(.a, button.b[data-c]):is(:disabled, [aria-disabled="true"])')).toBe(401);
    expect(weight("button:where(.a.b):not(:hover)::after")).toBe(102);
  });

  const sheets = globSync("src/**/*.css").filter((file) => !file.endsWith("forced.css"));
  const rules = sheets.flatMap((file) =>
    [...plain(file).matchAll(/([^{}]+)\{([^{}]*)\}/g)].flatMap(([, list = "", body = ""]) => parts(list.trim()).map((selector) => ({ file, selector, body }))),
  );
  const [shared] = rules.filter(({ body }) => body.includes("background: var(--kd-off-ground);"));
  const least = shared ? weight(shared.selector) : 0;
  const buttons = parts(/:is\((.*)\):is\(:disabled/s.exec(shared?.selector ?? "")?.[1] ?? "");

  it("knows its buttons", () => {
    expect(buttons).toHaveLength(9);
  });

  it.each(buttons)("isn't painted over by another rule: %s", (button) => {
    const named = new RegExp(`${button.replace(".", "\\.")}(?![\\w-])`);
    const over = rules.filter(({ selector, body }) => {
      // What the last part of it is about, and not a rule that leaves out what is off.
      const own = selector.replace(/\s+(?![^(]*\))/g, "\n").split("\n").pop() ?? "";
      if (selector === shared?.selector || !named.test(own) || own.includes("::") || /:not\([^)]*:disabled/.test(own)) return false;
      const paints = [...body.matchAll(/(?:^|[\s;])(?:background(?:-color|-image)?|color|box-shadow): ([^;]+);/g)].map(([, value]) => value);
      return weight(selector) >= least && paints.some((value) => value !== "var(--kd-ink-primary)");
    });
    expect(over.map(({ file, selector }) => `${file}: ${selector}`)).toEqual([]);
  });
});
