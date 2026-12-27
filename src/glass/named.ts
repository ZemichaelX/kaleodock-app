// Behind a line of the Island's words, where an icon's name really runs
// behind that very line (KD-570): a soft patch in the colour the glass shows
// at that place. So the name is gone there and nothing else is seen. Where
// nothing lies behind a line, it has none. What runs there is the core's to
// say, piece by piece (kaleo_core::glass, Named).
//
// It was one solid box behind each block of words, wherever an icon's place
// touched the Island: a second pill with a hard edge, over bare wallpaper.
import type { IslandName } from "../ipc/bindings";
import type { Box } from "./cover";
import { colourOf, NAMED, walkWords } from "./patch";

/** How far a patch reaches past the letters, before its soft edge: the letters are read against what is 5 px off them. */
const BY = 7;
/** A name this near a line is behind it. */
const NEAR = 3;
/** The patch follows the colour of the glass along the line in steps so wide. */
const STEP = 12;
const RADIUS = 10;
/** From here on a ground of its own is all its words stand on. */
const SOLID = 0.9;
/** These carry their own ground. A tile's well doesn't: what lies behind it shows through. */
const CARRIES = "img, canvas, .kd-np-art, .kl-cover, .island-card";

export interface NamePatch extends Box {
  /** Along the line, as CSS says them. */
  colours: string[];
}

const over = (one: Box, other: Box) => Math.max(0, Math.min(one.right, other.right) - Math.max(one.left, other.left)) * Math.max(0, Math.min(one.bottom, other.bottom) - Math.max(one.top, other.top));

/** What a line of words at `line` needs behind it, where `names` run behind it: a patch for each stretch of them. */
export function behindLine(line: Box, names: readonly IslandName[]): NamePatch[] {
  const near = { left: line.left - NEAR, top: line.top - NEAR, right: line.right + NEAR, bottom: line.bottom + NEAR };
  const here = names.filter((name) => over(name, near) > 0);
  if (here.length === 0) return [];
  const [from, to] = [line.left - BY, line.right + BY];
  const steps = Math.max(1, Math.round((to - from) / STEP));
  const wide = (to - from) / steps;
  const seen = Array.from({ length: steps }, (_, nth) => {
    const part = { ...near, left: from + nth * wide, right: from + (nth + 1) * wide };
    // A name covers all of itself, a picture only a part: the most of either.
    let most: { name: IslandName; share: number } | null = null;
    for (const name of here) {
      const share = over(name, part);
      if (share > 0 && (!most || name.strength > most.name.strength || (name.strength === most.name.strength && share > most.share))) most = { name, share };
    }
    return most ? `rgb(${most.name.colour.join(" ")} / ${String(most.name.strength)}%)` : null;
  });
  const found: NamePatch[] = [];
  seen.forEach((colour, nth) => {
    if (colour === null) return;
    const last = found.at(-1);
    if (last && nth > 0 && seen[nth - 1] !== null) {
      last.colours.push(colour);
      last.right = from + (nth + 1) * wide;
    } else found.push({ left: from + nth * wide, right: from + (nth + 1) * wide, top: line.top - BY, bottom: line.bottom + BY, colours: [colour] });
  });
  return found;
}

/** The patches of `surface`, from its own left top corner, which is at `left` in the window the `names` are in. */
export function namedOf(surface: HTMLElement, layer: HTMLElement, names: readonly IslandName[], left: number): NamePatch[] {
  if (names.length === 0) return [];
  const frame = surface.getBoundingClientRect();
  const scale = frame.width / surface.offsetWidth || 1;
  const behind = names.map((name) => ({ ...name, left: name.left - left, right: name.right - left }));
  const signs = behind.filter((name) => name.signs);
  const solid = (style: CSSStyleDeclaration) => style.backgroundImage !== "none" || (colourOf(style.backgroundColor)?.[3] ?? 0) >= SOLID;
  const found: NamePatch[] = [];
  walkWords(surface, layer, CARRIES, solid, (rect, clip, own, kind) => {
    if (own) return;
    const line = {
      left: (Math.max(rect.left, clip.left) - frame.left) / scale,
      top: (Math.max(rect.top, clip.top) - frame.top) / scale,
      right: (Math.min(rect.right, clip.right) - frame.left) / scale,
      bottom: (Math.min(rect.bottom, clip.bottom) - frame.top) / scale,
    };
    if (line.right - line.left <= 1 || line.bottom - line.top <= 1) return;
    found.push(...behindLine(line, kind === "words" ? behind : signs));
  });
  return found;
}

const px = (value: number) => `${String(Math.round(value * 100) / 100)}px`;

/** Draws them into `layer`, where they are not what it shows already. */
export function drawNamed(surface: HTMLElement, layer: HTMLElement, names: readonly IslandName[], left: number): void {
  const patches = namedOf(surface, layer, names, left);
  const say = JSON.stringify(patches);
  if (layer.dataset.drawn === say) return;
  layer.dataset.drawn = say;
  layer.replaceChildren(
    ...patches.map((patch) => {
      const box = surface.ownerDocument.createElement("i");
      const [first = "transparent"] = patch.colours;
      Object.assign(box.style, {
        left: px(patch.left),
        top: px(patch.top),
        width: px(patch.right - patch.left),
        height: px(patch.bottom - patch.top),
        borderRadius: px(Math.min(RADIUS, (patch.bottom - patch.top) / 2)),
        background: patch.colours.length > 1 ? `linear-gradient(90deg, ${patch.colours.join(", ")})` : first,
      });
      return box;
    }),
  );
}

export { NAMED };
