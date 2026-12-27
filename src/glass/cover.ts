// The boxes that cover a desktop icon and its name behind a widget's texts
// (KD-462, styles/legible.css `data-backed`): one plain rounded box behind
// each block of what the widget draws, and clear glass between them.

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** One thing the widget draws, from its own left top corner, in its own px. */
export interface Thing extends Box {
  /** Things that share a line, or a part that is always one box. */
  part: object | null;
  /** A clock's face or a ring: its cover is round and joins no other. */
  round: boolean;
}

export interface Cover extends Box {
  radius: number;
}

/** How far a box reaches past what lies in it, across and down. */
const BESIDE = 9;
const ABOVE = 6;
/** What a box keeps clear of the widget's edge. */
const EDGE = 6;
const RADIUS = 14;
/** Two boxes this near leave a slit and no gap: they are one. */
const SLIT = 4;
/** What lies in one row this high is one line, its value at the right end too. */
const LINE = 32;
/** From this size on a circle is a face or a ring, and not a sign. */
const FACE = 44;

const joined = (one: Box, other: Box): Box => ({
  left: Math.min(one.left, other.left),
  top: Math.min(one.top, other.top),
  right: Math.max(one.right, other.right),
  bottom: Math.max(one.bottom, other.bottom),
});
const touch = (one: Box, other: Box) =>
  one.left <= other.right + SLIT &&
  other.left <= one.right + SLIT &&
  one.top <= other.bottom + SLIT &&
  other.top <= one.bottom + SLIT;
const holds = (one: Box, other: Box) =>
  one.left <= other.left && one.top <= other.top && one.right >= other.right && one.bottom >= other.bottom;

/** A name this near what the widget draws is behind it. */
const NEAR = 3;

/** Left, top, right and bottom of an icon's picture or its name, as the app says them. */
export type Place = readonly [number, number, number, number];

/** Whether one of `places` lies behind `box`. */
const lies = (places: readonly Place[], box: Box) =>
  places.some(([left, top, right, bottom]) => left < box.right + NEAR && right > box.left - NEAR && top < box.bottom + NEAR && bottom > box.top - NEAR);

/** Whether one of `places` lies behind what `surface` draws, its left edge being at `left` among them (KD-576). */
export const isOver = (surface: HTMLElement, places: readonly Place[], left = 0) => {
  const own = shifted(places, left);
  return thingsOf(surface).some((thing) => lies(own, thing));
};

const shifted = (places: readonly Place[], by: number) =>
  by === 0 ? places : places.map(([left, top, right, bottom]): Place => [left - by, top, right - by, bottom]);

/**
 * The covers behind `things` on a widget `width` by `height`. With `places`,
 * where the icons' pictures and names are: only the blocks one of them lies
 * behind (KD-576).
 */
export function covers(things: readonly Thing[], width: number, height: number, places?: readonly Place[]): Cover[] {
  const rounds: Cover[] = things
    .filter(({ round }) => round)
    .map((face) => ({
      left: face.left - EDGE,
      top: face.top - EDGE,
      right: face.right + EDGE,
      bottom: face.bottom + EDGE,
      radius: (face.right - face.left) / 2 + EDGE,
    }));
  const parts = new Map<object, Box>();
  for (const thing of things) {
    if (thing.round || rounds.some((round) => holds(round, thing))) continue;
    const key = thing.part ?? thing;
    const { left, top, right, bottom } = thing;
    const before = parts.get(key);
    parts.set(key, before ? joined(before, thing) : { left, top, right, bottom });
  }
  let boxes = [...parts.values()].map(({ left, top, right, bottom }) => ({
    left: left - BESIDE,
    top: top - ABOVE,
    right: right + BESIDE,
    bottom: bottom + ABOVE,
  }));
  // Boxes that touch are one, and that one may touch another.
  for (let before = -1; before !== boxes.length;) {
    before = boxes.length;
    boxes = boxes.reduce<Box[]>((all, box) => {
      const at = all.findIndex((one) => touch(one, box));
      const other = all[at];
      if (!other) return [...all, box];
      return all.with(at, joined(other, box));
    }, []);
  }
  const wanted = (block: Box) => !places || things.some((thing) => holds(block, thing) && lies(places, thing));
  return [
    ...rounds.filter(wanted),
    ...boxes
      .filter(wanted)
      .map((box) => ({
        left: Math.round(Math.max(EDGE, box.left)),
        top: Math.round(Math.max(EDGE, box.top)),
        right: Math.round(Math.min(width - EDGE, box.right)),
        bottom: Math.round(Math.min(height - EDGE, box.bottom)),
      }))
      .filter((box) => box.right > box.left && box.bottom > box.top)
      .map((box) => ({ ...box, radius: Math.min(RADIUS, (box.bottom - box.top) / 2) })),
  ];
}

/** Always one box: a song's words, its bar and its buttons. */
const ONE = ".kd-np-side, .island-text";
/** Nothing shows through these. */
const OPAQUE = "img, canvas, .kd-np-art, .kl-cover, .island-card, .island-tile";
/** What these draw may be all in their pseudo-elements. */
const DRAWN = "input, textarea, [role='slider'], [role='progressbar'], [role='switch']";
/** The layer the covers are in. */
export const LAYER = "kd-covers";
/** What lies behind the texts, this or patch.ts's, is nothing the widget draws. */
const LAYERS = `.${LAYER}, .kd-patches`;

const painted = (style: CSSStyleDeclaration) =>
  style.backgroundImage !== "none" || !/^(?:transparent|rgba\(.*, 0\)|.*\/ 0\))$/.test(style.backgroundColor);

/** What `widget` draws. */
export function thingsOf(widget: HTMLElement): Thing[] {
  const frame = widget.getBoundingClientRect();
  // Picked up or arriving it may be drawn at another size.
  const scale = frame.width / widget.offsetWidth || 1;
  const things: Thing[] = [];
  const add = (rect: Box, clip: Box, part: object | null, round = false) => {
    const box = {
      left: (Math.max(rect.left, clip.left) - frame.left) / scale,
      top: (Math.max(rect.top, clip.top) - frame.top) / scale,
      right: (Math.min(rect.right, clip.right) - frame.left) / scale,
      bottom: (Math.min(rect.bottom, clip.bottom) - frame.top) / scale,
    };
    if (box.right - box.left > 1 && box.bottom - box.top > 1) things.push({ ...box, part, round });
  };
  const range = widget.ownerDocument.createRange();
  const walk = (element: Element, outside: Box, whole: object | null) => {
    if (element.matches(LAYERS) || element.matches(OPAQUE)) return;
    const style = getComputedStyle(element);
    if (style.display === "none" || Number(style.opacity) === 0) return;
    const rect = element.getBoundingClientRect();
    const shown = style.visibility === "visible";
    const line = rect.height > 0 && rect.height <= LINE * scale;
    const part = whole ?? (element.matches(ONE) || line ? element : null);
    if (element instanceof SVGElement) {
      const circle = element.querySelector("circle")?.getBoundingClientRect();
      const round = rect.width >= FACE * scale && circle !== undefined && circle.width >= rect.width * 0.8;
      if (shown) add(rect, outside, round ? null : part, round);
      return;
    }
    const cut = style.overflow !== "visible";
    const clip = cut
      ? {
          left: Math.max(outside.left, rect.left),
          top: Math.max(outside.top, rect.top - 4),
          right: Math.min(outside.right, rect.right),
          bottom: Math.min(outside.bottom, rect.bottom + 4),
        }
      : outside;
    if (shown && (painted(style) || element.matches(DRAWN))) add(rect, outside, part);
    for (const node of element.childNodes) {
      if (node instanceof Element) walk(node, clip, part);
      else if (shown && node.nodeType === Node.TEXT_NODE && node.textContent?.trim()) {
        range.selectNodeContents(node);
        add(range.getBoundingClientRect(), clip, part);
      }
    }
  };
  for (const child of widget.children) walk(child, frame, null);
  return things;
}

/** Draws `widget`'s covers into `layer`, where they are not what it shows already: over `places` alone, its left edge being at `left` among them. */
export function drawCovers(widget: HTMLElement, layer: HTMLElement, places?: readonly Place[], left = 0): void {
  const drawn = covers(thingsOf(widget), widget.offsetWidth, widget.offsetHeight, places && shifted(places, left));
  const say = drawn.map(({ left, top, right, bottom, radius }) => [left, top, right, bottom, radius].join(" ")).join(", ");
  if (layer.dataset.drawn === say) return;
  layer.dataset.drawn = say;
  layer.replaceChildren(
    ...drawn.map(({ left, top, right, bottom, radius }) => {
      const box = widget.ownerDocument.createElement("i");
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
