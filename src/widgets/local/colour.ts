// Colours for Colour picker, Colour codes, Palette and Contrast checker:
// reading them from text, writing them every way, and how they read together.

/** "#C2562A", always six capitals. */
export type Hex = string;

export interface Named {
  hex: Hex;
  name: string;
}

type Triple = readonly [number, number, number];

const clamp = (value: number, most: number): number => Math.min(most, Math.max(0, value));

const toHex = (rgb: Triple): Hex => `#${rgb.map((part) => Math.round(clamp(part, 255)).toString(16).padStart(2, "0")).join("").toUpperCase()}`;

export function rgbOf(hex: Hex): Triple {
  const all = Number.parseInt(hex.slice(1), 16);
  return [(all >> 16) & 255, (all >> 8) & 255, all & 255];
}

function fromHsl(hue: number, s: number, l: number): Triple {
  const reach = s * Math.min(l, 1 - l);
  const part = (at: number) => {
    const step = (at + hue / 30) % 12;
    return 255 * (l - reach * Math.max(-1, Math.min(step - 3, 9 - step, 1)));
  };
  return [part(0), part(8), part(4)];
}

/** Red, green and blue each count by themselves; the hue goes round. */
export function hslOf(hex: Hex): Triple {
  const [r, g, b] = rgbOf(hex).map((part) => part / 255) as [number, number, number];
  const most = Math.max(r, g, b);
  const least = Math.min(r, g, b);
  const range = most - least;
  const l = (most + least) / 2;
  if (range === 0) return [0, 0, Math.round(l * 100)];
  const s = range / (1 - Math.abs(2 * l - 1));
  const turn = most === r ? ((g - b) / range + 6) % 6 : most === g ? (b - r) / range + 2 : (r - g) / range + 4;
  return [Math.round(turn * 60) % 360, Math.round(s * 100), Math.round(l * 100)];
}

const linear = (part: number): number => {
  const share = part / 255;
  return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
};

function labOf(hex: Hex): Triple {
  const [r, g, b] = rgbOf(hex).map(linear) as [number, number, number];
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s];
}

export function oklchOf(hex: Hex): readonly [string, string, string] {
  const [l, a, b] = labOf(hex);
  const chroma = Math.hypot(a, b);
  // Greys have no hue, only rounding.
  const hue = chroma < 0.002 ? 0 : (Math.atan2(b, a) * 180) / Math.PI;
  return [l.toFixed(2), chroma.toFixed(2), String(Math.round((hue + 360) % 360) % 360)];
}

export interface Code {
  name: "HEX" | "RGB" | "HSL" | "OKLCH";
  shown: string;
  /** As a stylesheet takes it. */
  copied: string;
}

export function codesOf(hex: Hex): readonly [Code, Code, Code, Code] {
  const rgb = rgbOf(hex).join(", ");
  const [hue, s, l] = hslOf(hex);
  const hsl = `${String(hue)}, ${String(s)}%, ${String(l)}%`;
  const oklch = oklchOf(hex).join(" ");
  return [
    { name: "HEX", shown: hex, copied: hex },
    { name: "RGB", shown: rgb, copied: `rgb(${rgb})` },
    { name: "HSL", shown: hsl, copied: `hsl(${hsl})` },
    { name: "OKLCH", shown: oklch, copied: `oklch(${oklch})` },
  ];
}

function fromDigits(digits: string): Hex | null {
  const all = digits.length < 6 ? Array.from(digits, (one) => one + one).join("") : digits;
  // The see-through part is left out.
  return all.length === 6 || all.length === 8 ? `#${all.slice(0, 6).toUpperCase()}` : null;
}

function fromNumbers(words: string, isHsl: boolean): Hex | null {
  const parts = words.match(/-?[0-9.]+%?/g);
  if (!parts || parts.length < 3) return null;
  const [a, b, c] = parts.map(Number.parseFloat) as [number, number, number];
  if ([a, b, c].some((part) => !Number.isFinite(part))) return null;
  if (isHsl) return toHex(fromHsl(((a % 360) + 360) % 360, clamp(b, 100) / 100, clamp(c, 100) / 100));
  const most = parts[0].endsWith("%") ? 100 : 255;
  return toHex([(a * 255) / most, (b * 255) / most, (c * 255) / most]);
}

/** A colour in a line of text and what is left as its name: "#1F3A5F Ink", "--ink: #1f3a5f;", "rgb(31 58 95)", "31, 58, 95". */
export function readColour(line: string): { hex: Hex; name: string } | null {
  const forms: [RegExp, (found: string) => Hex | null][] = [
    [/#([0-9a-f]{8}|[0-9a-f]{6}|[0-9a-f]{3,4})(?![0-9a-z])/i, fromDigits],
    [/rgba?\(([^)]*)\)/i, (words) => fromNumbers(words, false)],
    [/hsla?\(([^)]*)\)/i, (words) => fromNumbers(words, true)],
    [/(?<![0-9a-z])([0-9a-f]{6})(?![0-9a-z])/i, fromDigits],
    [/^\s*([0-9a-f]{3})\s*$/i, fromDigits],
    [/^\s*([0-9.]+\s*,\s*[0-9.]+%\s*,\s*[0-9.]+%)\s*$/, (words) => fromNumbers(words, true)],
    [/^\s*([0-9.]+[\s,]+[0-9.]+[\s,]+[0-9.]+)\s*$/, (words) => fromNumbers(words, false)],
  ];
  for (const [form, read] of forms) {
    const found = form.exec(line);
    const hex = found?.[1] === undefined ? null : read(found[1]);
    if (!found || hex === null) continue;
    const name = `${line.slice(0, found.index)} ${line.slice(found.index + found[0].length)}`.replace(/["'`:;,=]/g, " ").replace(/\s--?|^--?/g, " ").replace(/\s+/g, " ").trim();
    return { hex, name: name.slice(0, 24) };
  }
  return null;
}

const NAMES: readonly (readonly [Hex, string])[] = [
  ["#101214", "Black"], ["#3A3D42", "Charcoal"], ["#808387", "Grey"], ["#C6C8CB", "Silver"], ["#EBECED", "Mist"], ["#FAFAFA", "White"],
  ["#F4EFE6", "Paper"], ["#EADCC2", "Cream"], ["#E9B872", "Sand"], ["#C9A66B", "Tan"], ["#7A5230", "Brown"], ["#4A2C1A", "Coffee"],
  ["#D92D27", "Red"], ["#8E1B2C", "Wine"], ["#C2562A", "Rust"], ["#E0734A", "Clay"], ["#F28C28", "Orange"], ["#F6BE3B", "Amber"], ["#F7E34B", "Yellow"],
  ["#7D8B2F", "Olive"], ["#A6D93B", "Lime"], ["#2E9E4F", "Green"], ["#17503A", "Forest"], ["#8FB3A5", "Sage"], ["#A8E6CF", "Mint"],
  ["#159A9C", "Teal"], ["#36C5D8", "Cyan"], ["#9CCBF0", "Sky"], ["#2C6BE0", "Blue"], ["#1F3A5F", "Navy"], ["#4B3FC2", "Indigo"],
  ["#8A5BE0", "Purple"], ["#C9B6F2", "Lavender"], ["#5B2A6E", "Plum"], ["#D14FC0", "Magenta"], ["#F39AB5", "Pink"], ["#F7CFC0", "Peach"],
];

const apart = (one: Triple, two: Triple): number => Math.hypot(one[0] - two[0], one[1] - two[1], one[2] - two[2]);

/** The nearest everyday name. */
export function nameOf(hex: Hex): string {
  const lab = labOf(hex);
  let best = "";
  let near = Infinity;
  for (const [known, name] of NAMES) {
    const far = apart(lab, labOf(known));
    if (far < near) [near, best] = [far, name];
  }
  return best;
}

export const named = ({ hex, name }: Named): Named => ({ hex, name: name === "" ? nameOf(hex) : name });

/** The colours of a list, one on each line; lines without one are left out. */
export function readColours(text: string, most: number): Named[] {
  return text
    .split(/[\n;]+/)
    .flatMap((line) => {
      const found = readColour(line);
      return found ? [named(found)] : [];
    })
    .slice(0, most);
}

export const lineFor = ({ hex, name }: Named): string => `${hex} ${name}`;

function light(hex: Hex): number {
  const [r, g, b] = rgbOf(hex).map(linear) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG contrast, 1 to 21. */
export function contrast(one: Hex, two: Hex): number {
  const [a, b] = [light(one), light(two)];
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

/** Rounded down: 4.49 isn't 4.5. */
export const ratioText = (ratio: number): string => (Math.floor(ratio * 10 + 1e-9) / 10).toFixed(1);

export interface Grade {
  /** For a chip. */
  name: string;
  /** In a sentence. */
  words: string;
  state: "ok" | "warn" | "low";
}

export function gradeOf(ratio: number): Grade {
  if (ratio >= 7) return { name: "AAA", words: "AAA", state: "ok" };
  if (ratio >= 4.5) return { name: "AA", words: "AA", state: "ok" };
  if (ratio >= 3) return { name: "Large text only", words: "large text only", state: "warn" };
  return { name: "Too low", words: "too low for text", state: "low" };
}

/** The colours a picture is made of, most of it first, by eye apart from each other. */
export function coloursOf(pixels: ArrayLike<number>, most: number): Hex[] {
  const bins = new Map<number, [count: number, r: number, g: number, b: number]>();
  for (let at = 0; at + 3 < pixels.length; at += 4) {
    const [r = 0, g = 0, b = 0, solid = 0] = [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]];
    if (solid < 128) continue;
    const key = ((r >> 4) << 8) | ((g >> 4) << 4) | (b >> 4);
    const bin = bins.get(key) ?? [0, 0, 0, 0];
    bins.set(key, [bin[0] + 1, bin[1] + r, bin[2] + g, bin[3] + b]);
  }
  const found = Array.from(bins.values(), ([count, r, g, b]) => {
    const hex = toHex([r / count, g / count, b / count]);
    return { hex, count, lab: labOf(hex) };
  });
  const taken: typeof found = [];
  while (taken.length < most) {
    let best: (typeof found)[number] | null = null;
    let top = 0;
    for (const one of found) {
      const far = Math.min(0.4, ...taken.map(({ lab }) => apart(one.lab, lab)));
      const worth = far < 0.08 ? 0 : Math.sqrt(one.count) * far;
      if (worth > top) [best, top] = [one, worth];
    }
    if (!best) break;
    taken.push(best);
  }
  return taken.map(({ hex }) => hex);
}
