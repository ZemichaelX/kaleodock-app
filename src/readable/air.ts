// Whether the letters on a widget's crisp panels have air above and below
// them, and as much on both (KD-484): read off the font's own letters and the
// panels as they are drawn, and not off what panel.ts reckons with.
import type { Box } from "../glass/cover";
import { panelsOf, piecesOf } from "../glass/panel";

/** The least above and below a letter, and how much the two may differ, in DIP. */
const LEAST = 5;
const EVEN = 2;

interface Word extends Box {
  words: string;
}

const holds = (box: Box, one: Box) => (one.left + one.right) / 2 > box.left && (one.left + one.right) / 2 < box.right && (one.top + one.bottom) / 2 > box.top && (one.top + one.bottom) / 2 < box.bottom;

const brush = document.createElement("canvas").getContext("2d");

/** Each word `face` shows, as high as its letters are, from the face's corner. */
function wordsOf(face: HTMLElement): Word[] {
  const own = face.getBoundingClientRect();
  const found: Word[] = [];
  const range = document.createRange();
  const texts = document.createTreeWalker(face, NodeFilter.SHOW_TEXT);
  for (let node = texts.nextNode(); node; node = texts.nextNode()) {
    const element = node.parentElement;
    if (!element || !brush) continue;
    const style = getComputedStyle(element);
    if (style.visibility !== "visible") continue;
    const cuts: DOMRect[] = [];
    let gone = false;
    for (let at: Element | null = element; at && at !== face; at = at.parentElement) {
      const { overflow, opacity } = getComputedStyle(at);
      if (overflow !== "visible") cuts.push(at.getBoundingClientRect());
      if (Number(opacity) === 0) gone = true;
    }
    if (gone) continue;
    brush.font = `${style.fontStyle} ${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
    for (const { 0: word, index } of (node.textContent ?? "").matchAll(/\S+/g)) {
      range.setStart(node, index);
      range.setEnd(node, index + word.length);
      const rects = [...range.getClientRects()].filter(({ width }) => width > 1);
      const [rect] = rects;
      // A word broken over two lines is on no one of them.
      if (!rect || rects.length > 1) continue;
      if (cuts.some((cut) => rect.left < cut.left - 1 || rect.right > cut.right + 1 || rect.top < cut.top - 4 || rect.bottom > cut.bottom + 4)) continue;
      const shape = brush.measureText(style.textTransform === "uppercase" ? word.toUpperCase() : word);
      const foot = rect.top - own.top + (rect.height * shape.fontBoundingBoxAscent) / (shape.fontBoundingBoxAscent + shape.fontBoundingBoxDescent);
      found.push({ words: word, left: rect.left - own.left, right: rect.right - own.left, top: foot - shape.actualBoundingBoxAscent, bottom: foot + shape.actualBoundingBoxDescent });
    }
  }
  return found;
}

/** What is wrong with the air on `face`'s panels, and how many of them were looked at. */
export function airOn(face: HTMLElement, layer: HTMLElement): { seen: number; faults: string[] } {
  const { color } = getComputedStyle(layer);
  const words = wordsOf(face);
  const { pieces, grounds } = piecesOf(face, layer, color, 100, []);
  // What panel.ts takes for the words is what is asked here.
  const others = [...pieces, ...grounds].filter((piece) => !words.some((word) => holds(piece, word) && piece.bottom - piece.top < (word.bottom - word.top) * 1.8));
  const faults: string[] = [];
  let seen = 0;
  for (const panel of panelsOf(face, layer, color, 100, [])) {
    const on = words.filter((word) => holds(panel, word));
    if (on.length === 0) continue;
    seen += 1;
    const say = (value: number) => value.toFixed(1);
    for (const word of on) {
      const [above, below] = [word.top - panel.top, panel.bottom - word.bottom];
      if (Math.min(above, below) < LEAST) faults.push(`"${word.words}" has ${say(above)} px above it and ${say(below)} below on its panel, and needs ${String(LEAST)}`);
    }
    // A round one goes with its ring.
    if (panel.radius >= (panel.bottom - panel.top) / 2 && Math.abs(panel.right - panel.left - panel.bottom + panel.top) < 2) continue;
    const all = [...on, ...others.filter((piece) => holds(panel, piece))];
    const [above, below] = [Math.min(...all.map(({ top }) => top)) - panel.top, panel.bottom - Math.max(...all.map(({ bottom }) => bottom))];
    if (Math.abs(above - below) > EVEN) faults.push(`the panel with "${on[0]?.words ?? ""}" has ${say(above)} px above what is on it and ${say(below)} below`);
  }
  return { seen, faults };
}
