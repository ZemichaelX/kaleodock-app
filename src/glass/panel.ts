// The crisp panels behind a widget's texts (KD-484): where a tone picked by
// hand goes against the wallpaper, Clear stays clear and each block of texts
// that needs it stands on a plain rounded panel in the glass's own colour, as
// thin as they need (kaleo_core::glass, TextLook::help). One a block, however
// many lines it has: a line that reads by itself has none under it unless it
// belongs to a block with one that doesn't.
import type { Box, Cover } from "./cover";
import type { Line } from "./patch";
import { FACES, OPAQUE, PATCHES, SIGNS, colourOf, grounds, reads, typed } from "./patch";

/** Something a block is made of, from the widget's own left top corner. */
export interface Piece extends Box {
  /** What shares a line is one block, a value at the right end too. */
  part: object | null;
  /** It can't be read without a panel. */
  needs: boolean;
  /** A button with a ground of its own: beside a larger one it is as that one is, and in no block. */
  button?: boolean;
}

/** What a panel may not lie under: a well, a picture, a round button. */
export interface Ground extends Box {
  /** A ring or a dial with what is in it: its panel is round, and all of it stands on it. */
  round?: boolean;
  /** A well, which its neighbour is as high as. */
  well?: boolean;
}

/** The air round what stands on a panel, beside and above and below. */
const BESIDE = 10;
const ABOVE = 8;
/** The least of it, where something else is near. */
const LEAST = 4;
/** What a panel keeps clear of the widget's edge, and of a ground beside it. */
const EDGE = 7;
const GAP = 4;
const RADIUS = 14;
/** What lies in one row this high is one line, also one of two lines and a picture. */
const LINE = 48;
/** What has a ground of its own and is no higher is a chip or a bar in its line, and higher a well. */
const CHIP = 32;
/** How far a round panel reaches past its ring. */
const RIM = 3;
/** From this size on a circle is a face or a ring, and not a sign. */
const FACE = 44;
/** Ends this near are on one line. */
const COLUMN = 3;
/** Words of one row this near are one. */
const ROW = 64;
/** Texts under each other this near are one block. */
const STACK = 28;
/** An empty thing with a ground of its own that is narrower is a bar of a graph, a sample or a sign, and wider a well. */
const BAR = 64;
/** From this size on a figure's own height shows. */
const LARGE = 24;
/** A button from this height on is a ground of its own, and lower it is a sign or a day. */
const BUTTON = 26;

/** Lines and squares that say something: they need their ground as a text does. */
const GRAPHS = ".kd-spark, .kd-batt-gauge, .kd-on-curve, .kd-on-squares, .kl-wave";
/** These have their own ground, and stand beside a block and not in it. */
const PRESSED = "button, a, input, textarea, [role='button']";
/** What these draw may be all in their pseudo-elements. */
const DRAWN = "input[type='range'], [role='slider'], [role='progressbar'], [role='switch']";

const joined = (one: Box, other: Box): Box => ({
  left: Math.min(one.left, other.left),
  top: Math.min(one.top, other.top),
  right: Math.max(one.right, other.right),
  bottom: Math.max(one.bottom, other.bottom),
});
const grown = ({ left, top, right, bottom }: Box, beside: number, above: number): Box => ({ left: left - beside, top: top - above, right: right + beside, bottom: bottom + above });
const cross = (one: Box, other: Box) => one.left < other.right && other.left < one.right && one.top < other.bottom && other.top < one.bottom;
const holds = (one: Box, other: Box) => one.left <= other.left && one.top <= other.top && one.right >= other.right && one.bottom >= other.bottom;

interface Block extends Box {
  needs: boolean;
}

/** How much of `both` is behind neither. */
const waste = (one: Box, other: Box) => {
  const area = ({ left, top, right, bottom }: Box) => (right - left) * (bottom - top);
  const shared = Math.max(0, Math.min(one.right, other.right) - Math.max(one.left, other.left)) * Math.max(0, Math.min(one.bottom, other.bottom) - Math.max(one.top, other.top));
  return area(joined(one, other)) - area(one) - area(other) + shared;
};
/** Two names of one row, like those under a row of pictures: one may have two lines. */
const row = (one: Box, other: Box) =>
  Math.abs(one.top - other.top) <= COLUMN &&
  (Math.abs(one.bottom - other.bottom) <= COLUMN || Math.max(one.bottom - one.top, other.bottom - other.top) <= LINE) &&
  Math.max(one.left, other.left) - Math.min(one.right, other.right) <= ROW;
/** The roundest corner of `box` that takes nothing from `letters`, where they have little air. */
const roundest = (box: Box, letters: Box) => {
  const beside = Math.max(0, Math.min(letters.left - box.left, box.right - letters.right));
  const above = Math.max(0, Math.min(letters.top - box.top, box.bottom - letters.bottom));
  return beside + above + Math.sqrt(2 * beside * above);
};

/**
 * `pieces` as blocks: first what shares a line, then what is near, those
 * first that leave the least empty between them. None goes round a ground
 * that isn't in one of its own lines.
 */
function blocksOf(pieces: readonly Piece[], grounds: readonly Ground[]): Block[] {
  const lines = new Map<object, Block>();
  for (const piece of pieces) {
    const { left, top, right, bottom, needs } = piece;
    const key = piece.part ?? piece;
    const before = lines.get(key);
    lines.set(key, before ? { ...joined(before, piece), needs: before.needs || needs } : { left, top, right, bottom, needs });
  }
  const clear = (box: Box) => !grounds.some((ground) => cross(box, ground));
  // A line with a well in it goes round nothing: its parts stand beside the well.
  const blocks = [...lines].flatMap(([key, line]) => (clear(line) ? [line] : pieces.filter((piece) => (piece.part ?? piece) === key).map(({ left, top, right, bottom, needs }) => ({ left, top, right, bottom, needs }))));
  /** What would lie under a panel round these two: with them all or not at all. */
  const all = (one: Block, other: Block): Block => {
    let both = { ...joined(one, other), needs: one.needs || other.needs };
    for (let before = -1; before !== both.left + both.top + both.right + both.bottom;) {
      before = both.left + both.top + both.right + both.bottom;
      for (const third of blocks) if (cross(both, third)) both = { ...joined(both, third), needs: both.needs || third.needs };
    }
    return both;
  };
  const near = (one: Box, other: Box) => cross(grown(one, BESIDE + GAP / 2, STACK / 2), grown(other, BESIDE + GAP / 2, STACK / 2)) || row(one, other);
  for (;;) {
    let best: { both: Block; cost: number } | null = null;
    for (const [at, one] of blocks.entries()) {
      for (const other of blocks.slice(at + 1)) {
        if (!near(one, other)) continue;
        const both = all(one, other);
        if (!clear(both) && clear(one) && clear(other)) continue;
        const cost = waste(one, other);
        if (!best || cost < best.cost) best = { both, cost };
      }
    }
    if (!best) return blocks;
    const { both } = best;
    blocks.splice(0, blocks.length, ...blocks.filter((block) => !holds(both, block)), both);
  }
}

/** `box` with less air on the side `other` is on: a gap stays between them, or half of one each where `both` have a panel. */
function apart(box: Box, letters: Box, other: Box, both: boolean): Box {
  if (!cross(grown(box, GAP + BESIDE, GAP + ABOVE), other)) return box;
  const room: [keyof Box, number][] = [
    ["left", letters.left - other.right],
    ["right", other.left - letters.right],
    ["top", letters.top - other.bottom],
    ["bottom", other.top - letters.bottom],
  ];
  const [side, space] = room.reduce((most, one) => (one[1] > most[1] ? one : most));
  // They lie on each other, as a word on a picture does.
  if (space < 0) return box;
  const air = both ? Math.max(0, (space - (space < 3 * GAP ? GAP / 2 : GAP)) / 2) : Math.max(space / 2, space - GAP);
  const at = side === "left" || side === "top" ? Math.max(box[side], letters[side] - air) : Math.min(box[side], letters[side] + air);
  return { ...box, [side]: at };
}

/** `box` ends where the well right beside it does, if there is room: the two are a pair. */
function level(box: Box, letters: Box, taken: readonly Box[], wells: readonly Ground[]): Box {
  const beside = wells.find(
    (well) => well.well && Math.max(well.left - box.right, box.left - well.right) <= BESIDE && !cross(well, letters) && letters.bottom <= well.bottom - LEAST && letters.bottom > well.top && letters.top < well.bottom,
  );
  if (!beside) return box;
  const both = { ...box, top: letters.top >= beside.top + LEAST ? beside.top : box.top, bottom: beside.bottom };
  return taken.some((other) => cross(grown(both, 0, GAP), other)) ? box : both;
}

/** The panels behind `pieces` on a widget `width` by `height`. */
export function panels(all: readonly Piece[], wells: readonly Ground[], width: number, height: number): Cover[] {
  const discs: Cover[] = [];
  const beside = (piece: Piece) =>
    piece.button && piece.part !== null && wells.some((well) => all.some((other) => other.part === piece.part && cross(joined(other, piece), well)));
  const grounds: Ground[] = [...wells, ...all.filter(beside).map(({ left, top, right, bottom }) => ({ left, top, right, bottom }))];
  const free = all.filter((piece) => !beside(piece));
  for (const ground of grounds) {
    if (!ground.round) continue;
    const inside = free.filter((piece) => holds(ground, piece));
    for (const piece of inside) free.splice(free.indexOf(piece), 1);
    if (inside.some(({ needs }) => needs)) discs.push({ ...grown(ground, 0, 0), radius: (ground.right - ground.left) / 2 });
  }
  const blocks = blocksOf(free, grounds);
  const needing = blocks.filter(({ needs }) => needs);
  const drawn = needing.map((block) => {
    let box = grown(block, BESIDE, ABOVE);
    for (const ground of grounds) if (!cross(ground, block)) box = apart(box, block, ground, false);
    for (const other of blocks) if (other !== block) box = apart(box, block, other, other.needs);
    box = level(box, block, [...grounds, ...blocks].filter((other) => other !== block), grounds);
    return {
      left: Math.max(EDGE, box.left),
      top: Math.max(EDGE, box.top),
      right: Math.min(width - EDGE, box.right),
      bottom: Math.min(height - EDGE, box.bottom),
    };
  });
  // Panels over each other end on one line where they nearly do.
  for (const side of ["left", "right"] as const) {
    for (const box of drawn) {
      const near = drawn.filter((other) => Math.abs(other[side] - box[side]) <= COLUMN).map((other) => other[side]);
      box[side] = side === "left" ? Math.min(...near) : Math.max(...near);
    }
  }
  const round = (box: Box, letters: Box | undefined) => Math.min(RADIUS, (box.bottom - box.top) / 2, letters ? roundest(box, letters) : RADIUS);
  return [...discs, ...drawn.map((box, nth) => ({ ...box, radius: round(box, needing[nth]) }))].map(({ left, top, right, bottom, radius }) => ({
    left: Math.round(left),
    top: Math.round(top),
    right: Math.round(right),
    bottom: Math.round(bottom),
    radius,
  }));
}

/** What `widget` shows, and the grounds of its own on it. */
export function piecesOf(widget: HTMLElement, layer: HTMLElement, guard: string, help: number, alone: readonly Line[]): { pieces: Piece[]; grounds: Ground[] } {
  const frame = widget.getBoundingClientRect();
  // Picked up or arriving it may be drawn at another size.
  const scale = frame.width / widget.offsetWidth || 1;
  const colour = colourOf(guard);
  const pieces: Piece[] = [];
  const wells: Ground[] = [];
  const within = (rect: Box, clip: Box): Box | null => {
    const box = {
      left: (Math.max(rect.left, clip.left) - frame.left) / scale,
      top: (Math.max(rect.top, clip.top) - frame.top) / scale,
      right: (Math.min(rect.right, clip.right) - frame.left) / scale,
      bottom: (Math.min(rect.bottom, clip.bottom) - frame.top) / scale,
    };
    return box.right - box.left > 1 && box.bottom - box.top > 1 ? box : null;
  };
  const add = (rect: Box, clip: Box, part: object | null, own: boolean, button = false) => {
    const box = within(rect, clip);
    if (box) pieces.push({ ...box, part, needs: !own && !reads(box, alone), button });
  };
  const ground = (rect: Box, clip: Box, more: Pick<Ground, "round" | "well"> = {}) => {
    const box = within(rect, clip);
    if (box) wells.push({ ...box, ...more });
  };
  const range = widget.ownerDocument.createRange();
  /** A line of words `size` high, without the air above and below its letters: a large figure has some in its own height too. */
  const words = (line: Box, size: number, clip: Box, part: object | null, own: boolean) => {
    const air = Math.max(0, (line.bottom - line.top - size) / 2) + (size >= LARGE * scale ? size * 0.12 : 0);
    add({ left: line.left, top: line.top + air, right: line.right, bottom: line.bottom - Math.max(0, (line.bottom - line.top - size) / 2) }, clip, part, own);
  };
  const walk = (element: Element, outside: Box, whole: object | null, under: boolean) => {
    if (element.classList.contains(PATCHES)) return;
    const style = getComputedStyle(element);
    if (style.display === "none" || Number(style.opacity) === 0) return;
    const rect = element.getBoundingClientRect();
    const shown = style.visibility === "visible";
    const low = rect.height > 0 && rect.height <= CHIP * scale;
    const part = whole ?? (rect.height > 0 && rect.height <= LINE * scale ? element : null);
    if (element.matches(OPAQUE)) {
      if (shown) {
        if (low || rect.width <= BAR * scale) add(rect, outside, part, true);
        else ground(rect, outside);
      }
      return;
    }
    if (element instanceof SVGElement) {
      if (!shown) return;
      const ring = element.querySelector("circle")?.getBoundingClientRect();
      if (element.matches(FACES) || (ring && rect.width >= FACE * scale && ring.width >= rect.width * 0.7)) {
        const [x, y, r] = [(rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2, rect.width / 2 + RIM * scale];
        ground({ left: x - r, top: y - r, right: x + r, bottom: y + r }, outside, { round: true });
        add(rect, outside, null, under);
      } else if (element.matches(SIGNS) || element.matches(GRAPHS)) add(rect, outside, part, under);
      else if (low) add(rect, outside, part, true);
      else ground(rect, outside);
      return;
    }
    const clip =
      style.overflow === "visible"
        ? outside
        : {
            left: Math.max(outside.left, rect.left),
            top: Math.max(outside.top, rect.top - 4),
            right: Math.min(outside.right, rect.right),
            bottom: Math.min(outside.bottom, rect.bottom + 4),
          };
    const own = under || grounds(style, colour, help);
    const paints = own ? !under : (colourOf(style.backgroundColor)?.[3] ?? 0) > 0;
    if (shown && paints) {
      // A chip or a bar is a part of its line. A well is a ground of its own.
      const pressed = element.closest(PRESSED) !== null;
      const bar = !pressed && rect.width <= BAR * scale && !element.textContent.trim();
      if (bar || (low && !(whole === null && rect.height >= BUTTON * scale && pressed))) add(rect, outside, part, true, pressed);
      else ground(rect, outside, { well: !pressed && parseFloat(style.borderTopLeftRadius) * scale < rect.height / 2 });
    } else if (shown && (element.matches(DRAWN) || (parseFloat(style.borderTopWidth) > 0 && parseFloat(style.borderLeftWidth) > 0 && element.parentElement !== widget))) add(rect, outside, part, true);
    if (own && !under) return;
    const size = parseFloat(style.fontSize) * scale;
    if (element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement) {
      if (shown && element.type !== "range") for (const line of typed(element, layer)) words(line, size, clip, part, own);
      return;
    }
    for (const node of element.childNodes) {
      if (node instanceof Element) walk(node, clip, part, own);
      else if (shown && node.nodeType === Node.TEXT_NODE && node.textContent?.trim()) {
        range.selectNodeContents(node);
        for (const line of range.getClientRects()) words(line, size, clip, part, own);
      }
    }
  };
  for (const child of widget.children) walk(child, frame, null, false);
  return { pieces, grounds: wells };
}

/** The panels `widget` needs. */
export function panelsOf(widget: HTMLElement, layer: HTMLElement, guard: string, help: number, alone: readonly Line[]): Cover[] {
  const { pieces, grounds: wells } = piecesOf(widget, layer, guard, help, alone);
  return panels(pieces, wells, widget.offsetWidth, widget.offsetHeight);
}

/** Draws `widget`'s panels into `layer`, where they are not what it shows already. */
export function drawPanels(widget: HTMLElement, layer: HTMLElement, alone: readonly Line[]): void {
  const style = getComputedStyle(layer);
  const boxes = panelsOf(widget, layer, style.color, parseFloat(style.getPropertyValue("--kd-help")) || 0, alone);
  const say = boxes.map(({ left, top, right, bottom }) => [left, top, right, bottom].join(" ")).join(", ");
  if (layer.dataset.drawn === say) return;
  layer.dataset.drawn = say;
  layer.replaceChildren(
    ...boxes.map(({ left, top, right, bottom, radius }) => {
      const box = widget.ownerDocument.createElement("i");
      Object.assign(box.style, {
        // From inside the widget's own edge, as the layer is.
        left: `${String(left - widget.clientLeft)}px`,
        top: `${String(top - widget.clientTop)}px`,
        width: `${String(right - left)}px`,
        height: `${String(bottom - top)}px`,
        borderRadius: `${String(radius)}px`,
      });
      return box;
    }),
  );
}
