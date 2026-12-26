// What a widget's text is drawn in and on, read from the page as the browser
// draws it: each text's own colour, and everything the widget paints between
// it and its glass, folded into one colour. The glass and what is behind it
// are left out, so both can be put under it afterwards.

/** Red, green, blue (0 to 255) and alpha (0 to 1). */
export type Rgba = readonly [number, number, number, number];

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface Text {
  words: string;
  /** A mark in the accent, a ring or a bar: it needs 3:1, not a text's 4.5:1. */
  mark?: boolean;
  /** The text over the glass, and what is around it. */
  ink: Rgba;
  ground: Rgba;
  /** Where it is, and where longer words would reach to, from the surface's corner. */
  at: readonly Box[];
  /** From where to where across the words show: a longer text is cut (`.kd-cut`, a widget's padding). */
  shown: readonly [left: number, right: number];
  /** A picture or a gradient lies under it: its colours are not in `ground`. */
  pictured: boolean;
}

const CLEAR: Rgba = [0, 0, 0, 0];

/** `top` over `under`. */
export function over(top: Rgba, under: Rgba): Rgba {
  const alpha = top[3] + under[3] * (1 - top[3]);
  if (alpha === 0) return CLEAR;
  const mix = (at: 0 | 1 | 2) => (top[at] * top[3] + under[at] * under[3] * (1 - top[3])) / alpha;
  return [mix(0), mix(1), mix(2), alpha];
}

const faded = (colour: Rgba, opacity: number): Rgba => [colour[0], colour[1], colour[2], colour[3] * opacity];

const canvas = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
const known = new Map<string, Rgba>();

/** Any CSS colour, `color-mix()` included. */
export function parse(css: string): Rgba {
  const plain = /^rgba?\((\d+), (\d+), (\d+)(?:, ([\d.]+))?\)$/.exec(css);
  if (plain) return [Number(plain[1]), Number(plain[2]), Number(plain[3]), plain[4] === undefined ? 1 : Number(plain[4])];
  const srgb = /^color\(srgb ([\d.e-]+) ([\d.e-]+) ([\d.e-]+)(?: \/ ([\d.e-]+))?\)$/.exec(css);
  if (srgb) return [Number(srgb[1]) * 255, Number(srgb[2]) * 255, Number(srgb[3]) * 255, srgb[4] === undefined ? 1 : Number(srgb[4])];
  let colour = known.get(css);
  if (!colour && canvas) {
    canvas.clearRect(0, 0, 1, 1);
    canvas.fillStyle = css;
    canvas.fillRect(0, 0, 1, 1);
    const [r = 0, g = 0, b = 0, a = 0] = canvas.getImageData(0, 0, 1, 1).data;
    colour = [r, g, b, a / 255];
    known.set(css, colour);
  }
  return colour ?? CLEAR;
}

/** An element's fade among `inside` its surface, but not what fades the text too. */
function fade(element: Element, surface: Element, text: Element): number {
  let opacity = 1;
  for (let at: Element | null = element; at && at !== surface; at = at.parentElement) {
    if (!at.contains(text)) opacity *= Number(getComputedStyle(at).opacity);
  }
  return opacity;
}

/** One layer of a background at `down` (0 at its top, 1 at its bottom), or null for one that isn't a plain or a vertical fill. */
function layer(css: string, down: number): Rgba | null {
  const inner = /^linear-gradient\((.+)\)$/.exec(css)?.[1];
  if (inner === undefined) return null;
  const stops = [...inner.matchAll(/((?:rgba?|color)\([^)]+\))(?: ([\d.]+)%)?/g)].map(([, colour = "", at], nth, all) => ({
    colour: parse(colour),
    at: at === undefined ? nth / Math.max(1, all.length - 1) : Number(at) / 100,
  }));
  const [first] = stops;
  if (!first) return null;
  // Without an angle it runs from top to bottom; any other one is only known if it is all one colour.
  if (/^(?:to|[\d.-]+deg)/.test(inner) && stops.some(({ colour }) => colour.join() !== first.colour.join())) return null;
  const after = stops.findIndex(({ at }) => at >= down);
  const next = stops[after] ?? stops.at(-1) ?? first;
  const last = stops[after - 1] ?? next;
  const share = next.at === last.at ? 1 : (down - last.at) / (next.at - last.at);
  // Mixed as the browser does, each by its alpha.
  const alpha = last.colour[3] * (1 - share) + next.colour[3] * share;
  if (alpha === 0) return CLEAR;
  const mix = (at: 0 | 1 | 2) => (last.colour[at] * last.colour[3] * (1 - share) + next.colour[at] * next.colour[3] * share) / alpha;
  return [mix(0), mix(1), mix(2), alpha];
}

/** The gradients of a background folded into one, or null if there is any other image. */
function layers(css: string, down: number): Rgba | null {
  let fill: Rgba = CLEAR;
  for (const part of css.split(/, (?=(?:repeating-)?(?:linear|radial|conic)-gradient\(|url\(|none$)/)) {
    if (part === "none") continue;
    const one = layer(part, down);
    if (!one) return null;
    fill = over(fill, one);
  }
  return fill;
}

function painted(element: Element, y: number): { fill: Rgba; pictured: boolean } {
  const style = getComputedStyle(element);
  if (element instanceof SVGElement && !(element instanceof SVGSVGElement)) {
    const fill = style.fill === "none" ? CLEAR : faded(parse(style.fill), Number(style.fillOpacity));
    return { fill, pictured: false };
  }
  const box = element.getBoundingClientRect();
  const image = layers(style.backgroundImage, Math.min(1, Math.max(0, (y - box.top) / Math.max(1, box.height))));
  const pictured = !image || element instanceof HTMLImageElement || element instanceof HTMLCanvasElement || element instanceof HTMLVideoElement;
  return { fill: over(image ?? CLEAR, parse(style.backgroundColor)), pictured };
}

/**
 * What is painted at a point, the topmost first, each thing once: where it is
 * itself. A ring or a shade drawn over what a thing holds is found under the
 * thing's own name, before what it holds, and isn't its ground.
 */
export function piled(x: number, y: number): Element[] {
  const all = document.elementsFromPoint(x, y);
  return all.filter((element, at) => !all.includes(element, at + 1));
}

/** `holder`'s ink at a point, over what is painted under it; `drawn`: the holder's own fill is the ink (a mark), not its ground. */
function look(surface: Element, holder: Element, ink: Rgba, x: number, y: number, drawn = false): { ink: Rgba; ground: Rgba; pictured: boolean } | null {
  const stack = piled(x, y);
  const first = stack.indexOf(holder);
  if (first < 0) return null;
  let ground: Rgba = CLEAR;
  let text = ink;
  let pictured = false;
  for (const element of stack.slice(first)) {
    if (element === surface) break;
    if (!surface.contains(element) || (element === holder && (drawn || element instanceof SVGElement))) continue;
    // A mark's parts lie on the card, not on each other: an arrow's dot on its line is one glyph.
    if (drawn && element instanceof SVGElement && !(element instanceof SVGSVGElement)) continue;
    const paint = painted(element, y);
    const fill = faded(paint.fill, fade(element, surface, holder));
    pictured ||= paint.pictured;
    ground = over(ground, fill);
    text = over(text, fill);
    if (element.contains(holder)) {
      const opacity = Number(getComputedStyle(element).opacity);
      ground = faded(ground, opacity);
      text = faded(text, opacity);
    }
  }
  return { ink: text, ground, pictured };
}

function visible(element: Element, surface: Element): boolean {
  for (let at: Element | null = element; at && at !== surface.parentElement; at = at.parentElement) {
    const style = getComputedStyle(at);
    if (style.visibility !== "visible" || style.opacity === "0" || style.clipPath === "inset(50%)") return false;
  }
  return true;
}

/** No text to read: WCAG leaves out what can't be used now. */
const OFF = "style, title, option, :disabled, [aria-disabled='true']";

/** Every text `surface` shows, or those `within` a part of it. Pointer events must be on for all of it. */
export function texts(surface: Element, within = surface): Text[] {
  const corner = surface.getBoundingClientRect();
  const found: Text[] = [];
  const add = (holder: Element, words: string, rects: Iterable<DOMRect>, colour: string) => {
    if (!visible(holder, surface)) return;
    let [first, last] = [-Infinity, Infinity];
    for (let at: Element | null = holder; at && at !== surface; at = at.parentElement) {
      if (at instanceof SVGElement || getComputedStyle(at).overflowX === "visible") continue;
      const cut = at.getBoundingClientRect();
      [first, last] = [Math.max(first, cut.left), Math.min(last, cut.right)];
    }
    // Longer words would reach as far as their box does.
    const own = holder instanceof SVGElement || getComputedStyle(holder).display === "inline" ? null : holder.getBoundingClientRect();
    for (const rect of rects) {
      if (rect.width < 2 || rect.height < 2) continue;
      const [left, right] = [Math.min(rect.left, own?.left ?? rect.left), Math.max(rect.right, own?.right ?? rect.right)];
      const y = rect.top + rect.height / 2;
      for (const share of [0.02, 0.5, 0.98]) {
        const seen = look(surface, holder, parse(colour), rect.left + rect.width * share, y);
        if (seen) {
          const from = (x: number, width: number) => ({ x: x - corner.left, y: rect.top - corner.top, width, height: rect.height });
          found.push({ words, ...seen, at: [from(rect.left, rect.width), from(left, right - left)], shown: [Math.max(rect.left, first) - corner.left, Math.min(rect.right, last) - corner.left] });
        }
      }
    }
  };
  const walker = document.createTreeWalker(within, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const words = (node.textContent ?? "").trim();
    const holder = node.parentElement;
    if (!words || !holder || holder.closest(OFF)) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    const style = getComputedStyle(holder);
    add(holder, words, range.getClientRects(), holder instanceof SVGElement ? style.fill : style.color);
  }
  for (const field of within.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>("input, textarea")) {
    if (["range", "checkbox", "radio", "color"].includes(field.type)) continue;
    const empty = field.value === "";
    if ((empty && !field.placeholder) || field.closest(OFF)) continue;
    add(field, empty ? field.placeholder : field.value, [field.getBoundingClientRect()], getComputedStyle(field, empty ? "::placeholder" : null).color);
  }
  return found;
}

/** What is drawn in a mark's paint: its stroke and fill, or an element's background. */
function paintsOfMark(element: Element): Rgba[] {
  const style = getComputedStyle(element);
  if (element instanceof SVGElement) {
    if (element instanceof SVGSVGElement || element.closest("defs, clipPath, mask, title, style")) return [];
    const found: Rgba[] = [];
    if (style.stroke !== "none" && !style.stroke.startsWith("url(") && Number.parseFloat(style.strokeWidth) > 0) found.push(faded(parse(style.stroke), Number(style.strokeOpacity)));
    if (style.fill !== "none" && !style.fill.startsWith("url(") && !element.matches("line")) found.push(faded(parse(style.fill), Number(style.fillOpacity)));
    return found;
  }
  // A bar or a dot: an element with no words of its own.
  return element.textContent.trim() === "" ? [parse(style.backgroundColor)] : [];
}

/** How opaque a mark is drawn, at least. */
const SOLID = 0.9;

const near = (one: Rgba, other: Rgba) => [0, 1, 2].every((at) => Math.abs((one[at] ?? 0) - (other[at] ?? 0)) <= 2);

/**
 * Every mark `surface` draws in its accent (`--kd-accent-mark`): a ring, a
 * bar, a dot. It is read like a text, what it is drawn in and on, so the
 * glass can be made thick enough for it as well (WCAG 1.4.11, KD-324).
 */
export function marks(surface: Element): Text[] {
  const accent = parse(getComputedStyle(surface).getPropertyValue("--kd-accent-mark").trim());
  if (accent[3] === 0) return [];
  const corner = surface.getBoundingClientRect();
  const found: Text[] = [];
  for (const element of surface.querySelectorAll("*")) {
    if (!visible(element, surface)) continue;
    // The accent itself, not a soft wash of it: a track's tint or a fill at 55% is a surface, not a mark.
    const paint = paintsOfMark(element).find((colour) => colour[3] >= SOLID && near(colour, accent));
    if (!paint) continue;
    const box = element.getBoundingClientRect();
    if (box.width < 1 || box.height < 1) continue;
    // A point the mark is painted at: a ring is hollow, a bar may be thin.
    const [x, y, w, h] = [box.left, box.top, box.width, box.height];
    const points: [number, number][] = [
      [x + w / 2, y + h / 2],
      [x + w / 2, y + Math.min(1.5, h / 2)],
      [x + Math.min(1.5, w / 2), y + h / 2],
      [x + w / 2, y + h - Math.min(1.5, h / 2)],
      [x + w - Math.min(1.5, w / 2), y + h / 2],
    ];
    for (const [px, py] of points) {
      const seen = look(surface, element, paint, px, py, true);
      if (!seen) continue;
      // Faded as a whole (a battery's liquid at 42%), it is a wash too.
      if (seen.ink[3] < SOLID) break;
      const at = { x: x - corner.left, y: y - corner.top, width: w, height: h };
      // Its name stands for its words, to say which.
      const name = (element.getAttribute("class") ?? "").trim().split(/\s+/).filter(Boolean).map((one) => `.${one}`).join("") || element.tagName.toLowerCase();
      found.push({ words: name, mark: true, ...seen, at: [at, at], shown: [at.x, at.x + w] });
      break;
    }
  }
  return found;
}
