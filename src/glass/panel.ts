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
/** The least of it: where there is less room the panel takes in what is near. */
const LEAST = 6.5;
/** What a panel keeps clear of the widget's edge, and of what is beside it. */
const EDGE = 4;
/** Nearer than that only for letters that would have less than this above or below them. */
const RIMMED = 3;
const LEFT = 5.5;
const GAP = 3;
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
/** Panels under each other whose ends are this near end on one line, where there is room. */
const LINED = 12;
/** A well this near beside a block is a pair with it. */
const PAIR = 14;
/** Words of one row this near are one. */
const ROW = 64;
/** Texts under each other this near are one block. */
const STACK = 28;
/** An empty thing with a ground of its own that is narrower is a bar of a graph, a sample or a sign, and wider a well. */
const BAR = 64;
/** From this size on a figure's own height shows. */
const LARGE = 15;
/** Where in a line's height its letters stand, and how high its capitals and its tall letters are to its size: Funnel's own, for where a font can't be asked. */
const FUNNEL = { foot: 0.8, capital: 0.69, tall: 0.73 };
/** Taller than a capital. */
const TALL = /[bdfhkl]/;
/** These reach under the line. */
const TAILED = /[gjpqyQ,;()]/;
/** How far in from the closed Island's edge its panel is. */
const PILL = 4;
/** A button from this height on is a ground of its own, and lower it is a sign or a day. */
const BUTTON = 26;

/** Lines and squares that say something: they need their ground as a text does. */
const GRAPHS = ".kd-spark, .kd-batt-gauge, .kd-on-curve, .kd-on-squares, .kl-wave";
/** These have their own ground, and stand beside a block and not in it. */
const PRESSED = "button, a, input, textarea, [role='button']";
/** A circle that breathes. */
const ORBS = ".kl-breath";
/** What these draw may be all in their pseudo-elements. */
const DRAWN = "input[type='range'], [role='slider'], [role='progressbar'], [role='switch'], .kd-on-bar, .kl-month-event";

const joined = (one: Box, other: Box): Box => ({
  left: Math.min(one.left, other.left),
  top: Math.min(one.top, other.top),
  right: Math.max(one.right, other.right),
  bottom: Math.max(one.bottom, other.bottom),
});
const grown = ({ left, top, right, bottom }: Box, beside: number, above: number): Box => ({ left: left - beside, top: top - above, right: right + beside, bottom: bottom + above });
const cross = (one: Box, other: Box) => one.left < other.right && other.left < one.right && one.top < other.bottom && other.top < one.bottom;
const holds = (one: Box, other: Box) => one.left <= other.left && one.top <= other.top && one.right >= other.right && one.bottom >= other.bottom;

const fonts = new Map<string, typeof FUNNEL>();
let brush: CanvasRenderingContext2D | null | undefined;
/** The same of the font in `style`: a code's letters stand elsewhere in their line than Funnel's. Asked once for each font. */
function fontOf({ fontFamily, fontWeight }: CSSStyleDeclaration): typeof FUNNEL {
  const name = `${fontWeight} 100px ${fontFamily}`;
  const known = fonts.get(name);
  if (known) return known;
  if (!(document.fonts as FontFaceSet | undefined)?.check(name)) return FUNNEL;
  brush ??= document.createElement("canvas").getContext("2d");
  if (!brush) return FUNNEL;
  brush.font = name;
  const { fontBoundingBoxAscent: up, fontBoundingBoxDescent: down, actualBoundingBoxAscent: capital } = brush.measureText("H");
  const { actualBoundingBoxAscent: tall } = brush.measureText("b");
  const font = up + down > 0 ? { foot: up / (up + down), capital: capital / 100, tall: tall / 100 } : FUNNEL;
  fonts.set(name, font);
  return font;
}

/** Scripts whose letters come from another font than Funnel, and stand higher and lower than its do. */
const OTHER = /[\u0250-\u1fff\u2300-\uffff]/;
/** How far the letters of `words` reach over and under their line's foot, in the font that has them, for a letter of 1 px. */
function reach(words: string, { fontFamily, fontWeight }: CSSStyleDeclaration): { over: number; under: number } | null {
  if (!(document.fonts as FontFaceSet | undefined)) return null;
  brush ??= document.createElement("canvas").getContext("2d");
  if (!brush) return null;
  brush.font = `${fontWeight} 100px ${fontFamily}`;
  const { actualBoundingBoxAscent: over, actualBoundingBoxDescent: under } = brush.measureText(words);
  return { over: over / 100, under: under / 100 };
}

/** The lines `node` is drawn in, each with the words that are in it. */
function linesOf(node: Text, range: Range): { line: Box; words: string }[] {
  range.selectNodeContents(node);
  const lines = [...range.getClientRects()];
  const [only, ...more] = lines;
  if (!only) return [];
  if (more.length === 0) return [{ line: only, words: node.data }];
  const said = lines.map((line) => ({ line, words: "" }));
  for (const { 0: word, index } of node.data.matchAll(/\S+/g)) {
    range.setStart(node, index);
    range.setEnd(node, index + word.length);
    // One that is broken belongs to each line it is in.
    for (const { top, bottom } of range.getClientRects()) {
      const at = said.find(({ line }) => (top + bottom) / 2 > line.top && (top + bottom) / 2 < line.bottom);
      if (at) at.words += ` ${word}`;
    }
  }
  return said;
}

/** Where a switch is drawn: the edge round it is only there to be hit. */
const painted = (rect: Box, style: CSSStyleDeclaration): Box => {
  if (style.backgroundClip !== "content-box") return rect;
  const [above, beside] = [parseFloat(style.borderTopWidth) || 0, parseFloat(style.borderLeftWidth) || 0];
  return { left: rect.left + beside, top: rect.top + above, right: rect.right - beside, bottom: rect.bottom - above };
};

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
    for (let more = true; more;) {
      more = false;
      for (const third of blocks) {
        if (!cross(both, third)) continue;
        more ||= !holds(both, third);
        both = { ...joined(both, third), needs: both.needs || third.needs };
      }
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

/** How far apart two are, across and down; less than 0 where they share some of it. */
const between = (one: Box, other: Box) => ({
  across: Math.max(one.left - other.right, other.left - one.right),
  down: Math.max(one.top - other.bottom, other.top - one.bottom),
});

interface Card extends Block {
  /** What it has taken in. */
  grounds: Ground[];
}

/** What needs a panel, each with all that is too near for one of its own to have air. */
function cardsOf(blocks: readonly Block[], grounds: readonly Ground[]): Card[] {
  const cards: Card[] = blocks.map((block) => ({ ...block, grounds: [] }));
  /** Too near for a panel round the one that ends beside the other, with `room` between them. */
  const crowds = (one: Box, other: Box, room: number) => {
    const { across, down } = between(one, other);
    return across < room && down < room;
  };
  const pair = (card: Card, well: Ground) => {
    const { across, down } = between(card, well);
    return well.well === true && across >= 0 && across <= PAIR && down < 0 && card.bottom - card.top <= well.bottom - well.top + 2 * COLUMN;
  };
  for (;;) {
    let more = false;
    for (const card of cards) {
      if (!card.needs) continue;
      for (const ground of grounds) {
        if (card.grounds.includes(ground) || !(crowds(card, ground, LEAST + GAP) || pair(card, ground))) continue;
        Object.assign(card, joined(card, ground));
        card.grounds.push(ground);
        more = true;
      }
      const other = cards.find((one) => one !== card && crowds(card, one, one.needs ? 2 * LEAST + GAP : LEAST + GAP));
      if (!other) continue;
      Object.assign(card, joined(card, other));
      card.grounds.push(...other.grounds.filter((ground) => !card.grounds.includes(ground)));
      cards.splice(cards.indexOf(other), 1);
      more = true;
      break;
    }
    if (!more) return cards;
  }
}

/** The air `card` has above and below, as much on both, and on its left and right, beside `others`. */
function airOf(card: Card, others: readonly (Box & { needs?: boolean })[], width: number, height: number): { left: number; right: number; above: number } {
  const room = Math.min(card.top, height - card.bottom);
  const air = { left: Math.min(BESIDE, card.left - EDGE), right: Math.min(BESIDE, width - EDGE - card.right), above: Math.min(ABOVE, Math.max(room - EDGE, Math.min(room - RIMMED, LEFT))) };
  for (const other of others) {
    const { across, down } = between(card, other);
    if (across >= BESIDE + GAP + BESIDE || down >= ABOVE + GAP + ABOVE) continue;
    // Each has half of what is between them, or what stands there has none.
    const room = (space: number) => (other.needs === true ? (space - GAP) / 2 : space - GAP);
    if (down >= across) air.above = Math.min(air.above, room(down));
    else if (other.right <= card.left) air.left = Math.min(air.left, room(across));
    else air.right = Math.min(air.right, room(across));
  }
  return { left: Math.max(0, air.left), right: Math.max(0, air.right), above: Math.max(0, air.above) };
}

/** The panels behind `pieces` on a widget `width` by `height`. */
export function panels(all: readonly Piece[], wells: readonly Ground[], width: number, height: number): Cover[] {
  const beside = (piece: Piece) =>
    piece.button && piece.part !== null && wells.some((well) => all.some((other) => other.part === piece.part && cross(joined(other, piece), well)));
  const grounds: Ground[] = [...wells, ...all.filter(beside).map(({ left, top, right, bottom }) => ({ left, top, right, bottom }))];
  const free = all.filter((piece) => !beside(piece));
  const discs: { ground: Ground; needs: boolean }[] = [];
  for (const ground of grounds) {
    if (!ground.round) continue;
    const inside = free.filter((piece) => holds(ground, piece));
    for (const piece of inside) free.splice(free.indexOf(piece), 1);
    discs.push({ ground, needs: inside.some(({ needs }) => needs) });
  }
  const cards = cardsOf(blocksOf(free, grounds), grounds);
  const needing = cards.filter(({ needs }) => needs);
  const around = (card: Card) => [...grounds.filter((ground) => !card.grounds.includes(ground)), ...cards.filter((other) => other !== card)];
  const drawn = needing.map((card) => {
    const { left, right, above } = airOf(card, around(card), width, height);
    return { left: card.left - left, top: card.top - above, right: card.right + right, bottom: card.bottom + above };
  });
  // Panels over each other end on one line where they nearly do.
  for (const side of ["left", "right"] as const) {
    for (const [nth, box] of drawn.entries()) {
      const card = needing[nth];
      const near = drawn.map((other) => other[side]).filter((at) => Math.abs(at - box[side]) <= LINED);
      const at = side === "left" ? Math.min(...near) : Math.max(...near);
      const wider = { ...box, [side]: at };
      const free = (other: Box) => !cross(grown(wider, GAP, 0), other);
      if (card && around(card).every(free) && drawn.every((other) => other === box || free(other))) box[side] = at;
    }
  }
  // To a tenth: a whole px would take air on one side and give it on the other.
  const fine = (value: number) => Math.round(value * 10) / 10;
  const whole = ({ left, top, right, bottom }: Box, radius: number): Cover => ({ left: fine(left), top: fine(top), right: fine(right), bottom: fine(bottom), radius: fine(radius) });
  return [
    ...discs.filter(({ ground, needs }) => needs && !needing.some((card) => card.grounds.includes(ground))).map(({ ground }) => whole(ground, (ground.right - ground.left) / 2)),
    ...drawn.map((box, nth) => whole(box, Math.min(RADIUS, (box.bottom - box.top) / 2, roundest(box, needing[nth] ?? box)))),
  ];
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
  /** A line of `letters` `size` high, from the top of its capitals. */
  const words = (line: Box, size: number, style: CSSStyleDeclaration, letters: string, clip: Box, part: object | null, own: boolean) => {
    const { foot: at, capital, tall } = fontOf(style);
    const foot = line.top + (line.bottom - line.top) * at;
    const far = OTHER.test(letters) ? reach(letters, style) : null;
    if (far) {
      add({ left: line.left, top: foot - size * far.over, right: line.right, bottom: foot + size * far.under }, clip, part, own);
      return;
    }
    // A small letter's tail is within the air below it, and a large one's would touch the edge.
    const tailed = TAILED.test(letters);
    const tail = size < LARGE * scale ? (tailed ? 0.13 : 0.06) : tailed ? 0.2 : 0;
    add({ left: line.left, top: foot - size * (TALL.test(letters) ? tall : capital), right: line.right, bottom: foot + size * tail }, clip, part, own);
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
    if (shown && element.matches(ORBS) && element instanceof HTMLElement) {
      // It grows and shrinks: its panel is as large as it gets.
      const [x, y, r] = [(rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2, (element.offsetWidth / 2 + RIM) * scale];
      const most = { left: x - r, top: y - r, right: x + r, bottom: y + r };
      ground(most, outside, { round: true });
      add(most, outside, null, under);
      return;
    }
    const own = under || grounds(style, colour, help);
    const paints = own ? !under : (colourOf(style.backgroundColor)?.[3] ?? 0) > 0;
    if (shown && paints) {
      // A chip or a bar is a part of its line. A well is a ground of its own.
      const pressed = element.closest(PRESSED) !== null;
      const bar = !pressed && rect.width <= BAR * scale && !element.textContent.trim();
      // How full a bar is has to be seen against the glass too.
      if (bar || (low && !(whole === null && rect.height >= BUTTON * scale && pressed))) add(painted(rect, style), outside, part, element.textContent.trim() !== "" || pressed, pressed);
      else ground(rect, outside, { well: !pressed && parseFloat(style.borderTopLeftRadius) * scale < rect.height / 2 });
    } else if (shown && (element.matches(DRAWN) || (parseFloat(style.borderTopWidth) > 0 && parseFloat(style.borderLeftWidth) > 0 && element.parentElement !== widget))) add(painted(rect, style), outside, part, true);
    if (own && !under) return;
    const size = parseFloat(style.fontSize) * scale;
    if (element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement) {
      if (shown && element.type !== "range") for (const line of typed(element, layer)) words(line, size, style, element.value, clip, part, own);
      return;
    }
    for (const node of element.childNodes) {
      if (node instanceof Element) walk(node, clip, part, own);
      else if (shown && node instanceof Text && node.data.trim()) {
        for (const { line, words: letters } of linesOf(node, range)) words(line, size, style, letters, clip, part, own);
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

/** Draws `widget`'s panels into `layer`. */
export function drawPanels(widget: HTMLElement, layer: HTMLElement, alone: readonly Line[]): void {
  const style = getComputedStyle(layer);
  show(widget, layer, panelsOf(widget, layer, style.color, parseFloat(style.getPropertyValue("--kd-help")) || 0, alone));
}

/** The closed Island has one line: its panel is as round as the pill, the same way in from its edge all round. */
export function drawPill(pill: HTMLElement, layer: HTMLElement): void {
  const [right, bottom] = [pill.offsetWidth - PILL, pill.offsetHeight - PILL];
  show(pill, layer, right > PILL && bottom > PILL ? [{ left: PILL, top: PILL, right, bottom, radius: (bottom - PILL) / 2 }] : []);
}

/** `boxes` in `layer`, where they are not what it shows already. */
function show(widget: HTMLElement, layer: HTMLElement, boxes: readonly Cover[]): void {
  const say = boxes.map(({ left, top, right, bottom, radius }) => [left, top, right, bottom, radius].join(" ")).join(", ");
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
