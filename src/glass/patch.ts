// The soft patch right behind each text that doesn't read on the glass alone
// (KD-484): where a tone picked by hand goes against the wallpaper, Clear
// stays clear and the text gets the rest of the glass's own colour right
// behind it (kaleo_core::glass, TextLook::help). A shade that followed the
// letters was a quarter of what it was asked for, at most: a thin letter
// blurred is next to nothing.
import type { Box } from "./cover";

/** A line that needs no patch: left, top, right and bottom in the surface's own px. */
export type Line = readonly [number, number, number, number];

/**
 * How far a patch reaches past the letters, beside and above and below, and
 * how round it is. It is blurred (styles/legible.css), and has to be whole
 * where a letter's edge is read against it: 5 px off it.
 */
const BESIDE = 12;
const ABOVE = 8;
const RADIUS = 14;
/** The same for a sign, which has air of its own around it. */
const SIGN = 10;
/** The signs. A ring, a line or a sparkline keeps the shade that follows it: it is no text. */
export const SIGNS = ".kd-icon, .kd-on-logo, .kd-on-signal";
/** A song's bars in the Island are a sign too, and no icon: beside the words' patch they stood on the bare glass (KD-543). */
const BARS = ".island-bars";
/** A clock's hands are read as a text is: its whole face is one patch. */
export const FACES = ".kd-clock-face";
const FACE = 4;
/** From here on a ground of its own is all its text stands on. */
const SOLID = 0.9;
/** The same colour, in each part of 255. */
const NEAR = 4;

/**
 * Patches on one line, this near each other, are one: a calendar's days and
 * the hours of a forecast are a row, not so many spots. As high as each other
 * and as low, but for so much.
 */
const JOIN = 24;
const EVEN = 3;

/** These carry their own ground. */
export const OPAQUE = "img, canvas, .kd-np-art, .kl-cover, .island-card, .island-tile";
/** The layer the patches are in. */
export const PATCHES = "kd-patches";
/** The layer of what covers an icon's name behind them (named.ts). */
export const NAMED = "kd-named";
/** And what it is called too where they are crisp panels (panel.ts). */
export const PANELS = "kd-panels";

type Colour = readonly [number, number, number, number];

/**
 * As the browser says a colour: `rgb()`, or `color(srgb …)` for one that was
 * worked out. Of one mixed in another way (`oklab()`) only how opaque it is.
 */
export function colourOf(css: string): Colour | null {
  const [, kind, inner = ""] = /^(\w+)\(([^)]*)\)$/.exec(css) ?? [];
  if (!kind) return null;
  const [red = 0, green = 0, blue = 0, alpha = 1] = (inner.match(/-?(?<![a-z])[\d.]+(?:e-?\d+)?/g) ?? []).map(Number);
  if (kind !== "color" && !kind.startsWith("rgb")) return [NaN, NaN, NaN, alpha];
  const full = kind === "color" ? 255 : 1;
  return [red * full, green * full, blue * full, alpha];
}

/** Whether what `style` lays under a text does what a patch of `help` percent in `guard` would. */
export function grounds(style: CSSStyleDeclaration, guard: Colour | null, help: number): boolean {
  if (style.backgroundImage !== "none") return true;
  const own = colourOf(style.backgroundColor);
  if (!own || own[3] === 0) return false;
  if (own[3] >= SOLID) return true;
  return guard !== null && [0, 1, 2].every((at) => Math.abs((own[at] ?? 0) - (guard[at] ?? 0)) <= NEAR) && own[3] * 100 >= help;
}

/** Whether every line known where `box` is reads without one. */
export const reads = (box: Box, alone: readonly Line[]) =>
  alone.some(([left, top, right, bottom]) => box.left >= left - 1 && box.top >= top - 1 && box.right <= right + 1 && box.bottom <= bottom + 1);

/** What a field is drawn with that says where its words are. */
const SET = ["font", "letterSpacing", "textAlign", "textIndent", "padding", "border", "boxSizing", "wordBreak", "overflowWrap", "lineHeight"] as const;

/** Where the words typed in `field` stand on the screen, which a browser doesn't say: the same words, set again unseen in `layer`. */
export function typed(field: HTMLInputElement | HTMLTextAreaElement, layer: HTMLElement): Box[] {
  const words = field.value || field.placeholder;
  if (!words.trim()) return [];
  const style = getComputedStyle(field);
  const again = field.ownerDocument.createElement("div");
  for (const one of SET) again.style[one] = style[one];
  const lines = field instanceof HTMLTextAreaElement;
  Object.assign(again.style, { position: "absolute", left: "0", top: "0", width: `${String(field.offsetWidth)}px`, visibility: "hidden", borderColor: "transparent", whiteSpace: lines ? "pre-wrap" : "pre" });
  again.textContent = words;
  layer.append(again);
  const own = again.getBoundingClientRect();
  const rect = field.getBoundingClientRect();
  const range = field.ownerDocument.createRange();
  range.selectNodeContents(again);
  // A field of one line has it in its middle.
  const down = rect.top - own.top + (lines ? -field.scrollTop : (rect.height - own.height) / 2);
  const across = rect.left - own.left - field.scrollLeft;
  const found = [...range.getClientRects()].map(({ left, top, right, bottom }) => ({ left: left + across, top: top + down, right: right + across, bottom: bottom + down }));
  again.remove();
  return found;
}

interface Patch extends Box {
  radius: number;
}

/** A patch, or (`own`) where one would be if its text didn't stand on a ground of its own, like today in a calendar. */
interface Spot extends Patch {
  own: boolean;
}

/** `spots` with those of a row as one. A row goes on behind what has its own ground, and doesn't end with it. */
function rows(spots: readonly Spot[]): Patch[] {
  const found: Spot[][] = [];
  for (const spot of [...spots].sort((one, other) => one.left - other.left)) {
    const row = found.find((row) =>
      row.every(({ top, bottom, right, radius }, at) => Math.max(radius, spot.radius) <= RADIUS && Math.abs(top - spot.top) <= EVEN && Math.abs(bottom - spot.bottom) <= EVEN && (at < row.length - 1 || spot.left - right <= JOIN)),
    );
    if (row) row.push(spot);
    else found.push([spot]);
  }
  return found.flatMap((row) => {
    const bare = row.filter(({ own }) => !own);
    const [first] = bare;
    if (!first) return [];
    const { left, radius } = first;
    return [{ left, radius, top: Math.min(...bare.map(({ top }) => top)), right: Math.max(...bare.map(({ right }) => right)), bottom: Math.max(...bare.map(({ bottom }) => bottom)) }];
  });
}

/** What is drawn in a surface: a line of words, a sign or a clock's face, and how much of it is seen. */
type Found = (rect: Box, clip: Box, own: boolean, kind: "words" | "sign" | "face", element: Element) => void;

/** Finds the texts and the signs of `surface`, on the screen. `carries`: what has a ground of its own, whose words are nobody's here; `grounded`: a ground that does it for the words on it; `marks`: what is no icon and has to be seen all the same. */
export function walkWords(surface: HTMLElement, layer: HTMLElement, carries: string, grounded: (style: CSSStyleDeclaration) => boolean, found: Found, marks?: string): void {
  const frame = surface.getBoundingClientRect();
  const scale = frame.width / surface.offsetWidth || 1;
  const range = surface.ownerDocument.createRange();
  /** A line of words `size` high, without the air above and below its letters. */
  const words = (line: Box, size: number, clip: Box, own: boolean, element: Element) => {
    const air = Math.max(0, (line.bottom - line.top - size) / 2);
    found({ left: line.left, top: line.top + air, right: line.right, bottom: line.bottom - air }, clip, own, "words", element);
  };
  const walk = (element: Element, outside: Box, under = false) => {
    if (element.classList.contains(PATCHES) || element.classList.contains(NAMED) || element.matches(carries)) return;
    const style = getComputedStyle(element);
    if (style.display === "none" || Number(style.opacity) === 0) return;
    const own = under || grounded(style);
    const rect = element.getBoundingClientRect();
    const shown = style.visibility === "visible";
    if (element instanceof SVGElement) {
      if (shown && element.matches(SIGNS)) found(rect, outside, own, "sign", element);
      if (shown && element.matches(FACES)) found(rect, outside, own, "face", element);
      return;
    }
    if (marks && element.matches(marks)) {
      if (shown) found(rect, outside, own, "sign", element);
      return;
    }
    // In the screen's px, as the lines are.
    const size = parseFloat(style.fontSize) * scale;
    const clip =
      style.overflow === "visible"
        ? outside
        : {
            left: Math.max(outside.left, rect.left),
            top: Math.max(outside.top, rect.top - 4),
            right: Math.min(outside.right, rect.right),
            bottom: Math.min(outside.bottom, rect.bottom + 4),
          };
    if (element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement) {
      if (shown && !own && element.type !== "range") for (const line of typed(element, layer)) words(line, size, clip, own, element);
      return;
    }
    for (const node of element.childNodes) {
      if (node instanceof Element) walk(node, clip, own);
      else if (shown && node.nodeType === Node.TEXT_NODE && node.textContent?.trim()) {
        range.selectNodeContents(node);
        for (const line of range.getClientRects()) words(line, size, clip, own, element);
      }
    }
  };
  for (const child of surface.children) walk(child, frame);
}

/** The patches `surface` needs, from its own left top corner. */
export function patchesOf(surface: HTMLElement, layer: HTMLElement, guard: string, help: number, alone: readonly Line[]): Patch[] {
  const frame = surface.getBoundingClientRect();
  // Picked up or arriving it may be drawn at another size.
  const scale = frame.width / surface.offsetWidth || 1;
  const colour = colourOf(guard);
  const found: Spot[] = [];
  const add = (rect: Box, clip: Box, own: boolean, beside: number, above: number, radius = RADIUS) => {
    const box = {
      left: (Math.max(rect.left, clip.left) - frame.left) / scale,
      top: (Math.max(rect.top, clip.top) - frame.top) / scale,
      right: (Math.min(rect.right, clip.right) - frame.left) / scale,
      bottom: (Math.min(rect.bottom, clip.bottom) - frame.top) / scale,
    };
    if (box.right - box.left <= 1 || box.bottom - box.top <= 1 || reads(box, alone)) return;
    const [left, top] = [Math.round(box.left - beside), Math.round(box.top - above)];
    const [right, bottom] = [Math.round(box.right + beside), Math.round(box.bottom + above)];
    found.push({ left, top, right, bottom, radius: Math.min(radius, (bottom - top) / 2), own });
  };
  walkWords(surface, layer, OPAQUE, (style) => grounds(style, colour, help), (rect, clip, own, kind) => {
    if (kind === "words") add(rect, clip, own, BESIDE, ABOVE);
    else if (kind === "sign") add(rect, clip, own, SIGN, SIGN);
    else add(rect, clip, own, FACE, FACE, Infinity);
  }, BARS);
  return rows(found);
}

/** Draws `surface`'s patches into `layer`, where they are not what it shows already. */
export function drawPatches(surface: HTMLElement, layer: HTMLElement, alone: readonly Line[]): void {
  const style = getComputedStyle(layer);
  const boxes = patchesOf(surface, layer, style.color, parseFloat(style.getPropertyValue("--kd-help")) || 0, alone);
  const say = boxes.map(({ left, top, right, bottom }) => [left, top, right, bottom].join(" ")).join(", ");
  if (layer.dataset.drawn === say) return;
  layer.dataset.drawn = say;
  layer.replaceChildren(
    ...boxes.map(({ left, top, right, bottom, radius }) => {
      const box = surface.ownerDocument.createElement("i");
      Object.assign(box.style, {
        left: `${String(left)}px`,
        top: `${String(top)}px`,
        width: `${String(right - left)}px`,
        height: `${String(bottom - top)}px`,
        borderRadius: `${String(radius)}px`,
      });
      return box;
    }),
  );
}
