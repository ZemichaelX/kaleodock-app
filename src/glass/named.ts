// Behind a line of the Island's words, where an icon's name really runs
// behind that very line (KD-570): a soft patch in the colour the glass shows
// at that place. So the name is gone there and nothing else is seen. Where
// nothing lies behind a line, it has none. What runs there is the core's to
// say, piece by piece (kaleo_core::glass, Named).
//
// It was one solid box behind each block of words, wherever an icon's place
// touched the Island: a second pill with a hard edge, over bare wallpaper.
import type { IconBehind } from "../ipc/bindings";
import type { Box } from "./cover";
import { colourOf, NAMED, walkWords } from "./patch";

/** How far a patch reaches past the letters, before its soft edge: the letters are read against what is 5 px off them. */
const BY = 7;
/** Past a mark, which has air of its own. */
const MARK = 4;
/** A widget's bars, each drawn by what is first in it. */
const TRACKS = ".kd-np-track, .kd-mem-bar, .kd-mem-app-track, .kd-cpu-meter-track, .kd-cpu-core-track, .kl-bar, .kd-on-gauge, .kd-on-span, .kd-weather-day-bar";
/** In the row under a song only the line itself has help, and the times no more than their digits: a wider one was a cloud over a picture. */
const FINE = [
  { of: `.island-track > b, ${TRACKS}`, by: 2.5 },
  { of: ".island-row .island-figure, .kd-np-times > span", by: 3 },
] as const;
/** A name this near a line is behind it. */
const NEAR = 3;
/** The patch follows the colour of the glass along the line in steps so wide. */
const STEP = 12;
const RADIUS = 10;
/** How far it reaches past a name's own upper and lower edge, where its soft edge ends. */
const EDGE = 4;
/** A name that goes on past the line is not cut through its letters, where so much more covers it. */
const MORE = 12;
/** From here on a ground of its own is all its words stand on. */
const SOLID = 0.9;
/** These carry their own ground. A tile's well doesn't, nor does the place of a cover there is none for: what lies behind it shows through. */
const CARRIES = "img, canvas, .kd-np-art:not(.kd-np-art-none), .kl-cover, .island-card";

/** Signs too: the bars of a song, and how far it is. */
const MARKS = `.island-bars, .island-track > b, ${TRACKS}`;

/** Words in a drawing: a compass's letters. */
const LETTERS = "svg text";

/** What a text has to have against its ground, and a sign. */
const READS = { words: 4.5, face: 4.5, sign: 3 } as const;

const light = (colour: readonly number[]) => {
  const [red = 0, green = 0, blue = 0] = colour.map((part) => (part <= 10.31475 ? part / 255 / 12.92 : ((part / 255 + 0.055) / 1.055) ** 2.4));
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
};

type Rgba = readonly [number, number, number, number];

/** `top` over `ground`. */
const laid = ([red, green, blue, alpha]: Rgba, ground: readonly number[]) => [red, green, blue].map((part, nth) => part * alpha + (ground[nth] ?? 0) * (1 - alpha));

/** The thin grounds between the surface's glass and what `element` draws, the lowest first: a button's, a chip's, a bar's. */
function thin(element: Element, surface: Element): Rgba[] {
  const found: Rgba[] = [];
  for (let at: Element | null = element; at && at !== surface; at = at.parentElement) {
    const { backgroundImage, backgroundColor } = getComputedStyle(at);
    const grounds = [...gradients(backgroundImage).map(([first]) => first), backgroundColor];
    for (const ground of grounds) {
      const colour = ground === undefined ? null : colourOf(ground);
      if (colour && colour[3] > 0) found.unshift(colour);
    }
  }
  return found;
}

/** Whether what `element` draws reads on `glass`, with the grounds in between. A mark is drawn by what is in it. */
function readsOn(element: Element, glass: readonly number[], between: readonly Rgba[], least: number): boolean {
  const drawn = element.matches(MARKS) ? element.querySelector("i, span") : element;
  if (!drawn) return true;
  const style = getComputedStyle(drawn);
  const [red, green, blue, alpha] = colourOf(drawn !== element ? style.backgroundColor : drawn.matches(LETTERS) ? style.fill : style.color) ?? [NaN, NaN, NaN, 1];
  const ground = between.reduce<readonly number[]>((under, one) => laid(one, under), glass);
  const ink = light(laid([red, green, blue, alpha], ground));
  const on = light(ground);
  // A colour that can't be told doesn't read.
  return (Math.max(ink, on) + 0.05) / (Math.min(ink, on) + 0.05) >= least;
}

/** The colours of each gradient of `image`, the upper one first. */
function gradients(image: string): string[][] {
  const layers = image.match(/gradient\((?:[^()]|\([^()]*\))*\)/g) ?? [];
  return layers.map((layer) => layer.slice("gradient(".length).match(/[a-z]+\([^()]*\)/g) ?? []);
}

/** Whether `style` lays a ground of its own under its words, that nothing shows through: a chip's is a thin one, drawn as a gradient. */
function solid({ backgroundImage, backgroundColor }: CSSStyleDeclaration): boolean {
  if ((colourOf(backgroundColor)?.[3] ?? 0) >= SOLID || backgroundImage.includes("url(")) return true;
  return gradients(backgroundImage).some((colours) => colours.length > 0 && colours.every((colour) => (colourOf(colour)?.[3] ?? 0) >= SOLID));
}

/** A name or a picture behind a line, and how much of the glass's colour that line needs over it. */
type Behind = IconBehind & { needed?: number };

/** A picture's patch goes up by so much until the line reads, and no further. */
const MORE_COLOUR = 10;
/** What it is worked out to has a little to spare: at the ends of a line the patch is already softer. */
const SPARE = 1.1;

/** `name` as `element` needs it behind it; none where it reads on the picture as it is. */
function neededBy(element: Element, surface: Element, least: number) {
  let between: Rgba[] | null = null;
  return (name: IconBehind): Behind[] => {
    const { seen, colour, strength } = name;
    if (!seen) return [name];
    const on = (between ??= thin(element, surface));
    const reads = (share: number, limit: number) => seen.every((ground) => readsOn(element, laid([...colour, share / 100], ground), on, limit));
    if (reads(0, least)) return [];
    let needed = strength;
    while (needed < 100 && !reads(needed, least * SPARE)) needed += MORE_COLOUR;
    return [{ ...name, needed: Math.min(100, needed) }];
  };
}

export interface NamePatch extends Box {
  /** Along the line, as CSS says them. */
  colours: string[];
  /** With a narrow edge. */
  fine?: boolean;
  /** Not past this circle, a clock's face: beside it an icon stays whole (KD-595). */
  round?: { x: number; y: number; radius: number };
}

const over = (one: Box, other: Box) => Math.max(0, Math.min(one.right, other.right) - Math.max(one.left, other.left)) * Math.max(0, Math.min(one.bottom, other.bottom) - Math.max(one.top, other.top));

/** What a line of words at `line` needs behind it, where `names` run behind it: a patch for each stretch of them, no higher than they are, and with `exact` no wider either. */
export function behindLine(line: Box, names: readonly Behind[], by = BY, exact = false): NamePatch[] {
  // A name goes whole, a picture only in part: each has patches of its own.
  const strengths = [...new Set(names.map(({ strength }) => strength))].sort((one, other) => one - other);
  return strengths.flatMap((strength) => alike(line, names.filter((name) => name.strength === strength), by, exact));
}

function alike(line: Box, names: readonly Behind[], by: number, exact: boolean): NamePatch[] {
  const near = { left: line.left - NEAR, top: line.top - NEAR, right: line.right + NEAR, bottom: line.bottom + NEAR };
  const here = names.filter((name) => over(name, near) > 0);
  if (here.length === 0) return [];
  const [from, to] = [line.left - by, line.right + by];
  const steps = Math.max(1, Math.round((to - from) / STEP));
  const wide = (to - from) / steps;
  const seen = Array.from({ length: steps }, (_, nth) => {
    const part = { ...near, left: from + nth * wide, right: from + (nth + 1) * wide };
    let most: { name: Behind; share: number } | null = null;
    for (const name of here) {
      const share = over(name, part);
      if (share > (most?.share ?? 0)) most = { name, share };
    }
    return most ? `rgb(${most.name.colour.join(" ")} / ${String(most.name.needed ?? most.name.strength)}%)` : null;
  });
  const whole = here.filter((name) => name.strength === 100);
  const reach = (past: number) => (past > 0 && past <= MORE ? past : 0);
  const top = Math.max(line.top - by, Math.min(...here.map((name) => name.top)) - EDGE);
  const bottom = Math.min(line.bottom + by, Math.max(...here.map((name) => name.bottom)) + EDGE);
  const up = Math.max(0, ...whole.map((name) => reach(line.top - by - name.top)));
  const down = Math.max(0, ...whole.map((name) => reach(name.bottom - line.bottom - by)));
  const found: NamePatch[] = [];
  seen.forEach((colour, nth) => {
    if (colour === null) return;
    const last = found.at(-1);
    if (last && nth > 0 && seen[nth - 1] !== null) {
      last.colours.push(colour);
      last.right = from + (nth + 1) * wide;
    } else found.push({ left: from + nth * wide, right: from + (nth + 1) * wide, top: top - up, bottom: bottom + down, colours: [colour] });
  });
  if (!exact) return found;
  // A step reaches past the picture it is for: seen as a pale dash beside it under a song's line (KD-590).
  return found.map((patch) => {
    const under = here.filter((name) => name.left < patch.right && name.right > patch.left);
    return { ...patch, left: Math.max(patch.left, Math.min(...under.map((name) => name.left))), right: Math.min(patch.right, Math.max(...under.map((name) => name.right))) };
  });
}

/** The patches of `surface`, from its own left top corner, which is at `left` in the window the `names` are in. */
export function namedOf(surface: HTMLElement, layer: HTMLElement, names: readonly IconBehind[], left: number): NamePatch[] {
  if (names.length === 0) return [];
  const frame = surface.getBoundingClientRect();
  const scale = frame.width / surface.offsetWidth || 1;
  const behind = names.map((name) => ({ ...name, left: name.left - left, right: name.right - left }));
  const found: NamePatch[] = [];
  const behindOne = (rect: Box, clip: Box, own: boolean, kind: keyof typeof READS, element: Element) => {
    if (own) return;
    const line = {
      left: (Math.max(rect.left, clip.left) - frame.left) / scale,
      top: (Math.max(rect.top, clip.top) - frame.top) / scale,
      right: (Math.min(rect.right, clip.right) - frame.left) / scale,
      bottom: (Math.min(rect.bottom, clip.bottom) - frame.top) / scale,
    };
    if (line.right - line.left <= 1 || line.bottom - line.top <= 1) return;
    // A picture stays as it is behind what reads on it.
    const needs = behind.flatMap(neededBy(element, surface, READS[kind]));
    const fine = FINE.find(({ of }) => element.matches(of));
    if (fine) found.push(...behindLine(line, needs, fine.by, element.matches(MARKS)).map((patch) => ({ ...patch, fine: true })));
    else if (kind === "face") {
      const [x, y] = [(rect.left + rect.right) / 2 - frame.left, (rect.top + rect.bottom) / 2 - frame.top];
      const round = { x: x / scale, y: y / scale, radius: (rect.right - rect.left) / 2 / scale };
      found.push(...behindLine(line, needs).map((patch) => ({ ...patch, round })));
    } else found.push(...behindLine(line, needs, element.matches(MARKS) ? MARK : BY));
  };
  walkWords(surface, layer, CARRIES, solid, behindOne, MARKS);
  for (const letter of surface.querySelectorAll(LETTERS)) {
    if (getComputedStyle(letter).display !== "none") behindOne(letter.getBoundingClientRect(), frame, false, "words", letter);
  }
  return found;
}

const px = (value: number) => `${String(Math.round(value * 100) / 100)}px`;

/** What shows of `patch`: the circle, with a soft edge. */
const roundOf = ({ left, top }: NamePatch, { x, y, radius }: NonNullable<NamePatch["round"]>) => `radial-gradient(circle at ${px(x - left)} ${px(y - top)}, black ${px(radius - 2)}, transparent ${px(radius + 1)})`;

/** Draws them into `layer`, where they are not what it shows already. */
export function drawNamed(surface: HTMLElement, layer: HTMLElement, names: readonly IconBehind[], left: number): void {
  const patches = namedOf(surface, layer, names, left);
  const say = JSON.stringify(patches);
  if (layer.dataset.drawn === say) return;
  layer.dataset.drawn = say;
  layer.replaceChildren(
    ...patches.map((patch) => {
      const box = surface.ownerDocument.createElement("i");
      const [first = "transparent"] = patch.colours;
      box.toggleAttribute("data-fine", patch.fine === true);
      Object.assign(box.style, {
        left: px(patch.left),
        top: px(patch.top),
        width: px(patch.right - patch.left),
        height: px(patch.bottom - patch.top),
        borderRadius: px(Math.min(RADIUS, (patch.bottom - patch.top) / 2)),
        maskImage: patch.round ? roundOf(patch, patch.round) : "",
        background: patch.colours.length > 1 ? `linear-gradient(90deg, ${patch.colours.join(", ")})` : first,
      });
      return box;
    }),
  );
}

export { NAMED };
