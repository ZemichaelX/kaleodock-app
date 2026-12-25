// How a face is laid out: its header, its big number, its chips and the ends
// of its lines, read from the page as the browser draws it. The rules are
// docs/widget-layout-rules.md's; scripts/layout.mjs says which face breaks one.

import { parse } from "./measure";

/** One rule broken: which, and what is there. */
export type Fault = readonly [rule: "header" | "number" | "chip" | "gap" | "tabs" | "lone" | "cut" | "tall" | "tails" | "hover" | "press", what: string];

/** Words of someone else's: a song, a file, a city. Those may be cut, and say the whole in their title. */
const THEIRS = "[dir='auto'], [title]";
/** The line of every header, from the widget's corner, and how much a browser may round. */
const TITLE = 20;
const ICON = 16;
const ROUND = 1;
/** From here on it is a big number. */
const BIG = 34;

interface Line {
  words: string;
  holder: Element;
  size: number;
  top: number;
  bottom: number;
  left: number;
  right: number;
}

function shown(element: Element, face: Element): boolean {
  for (let at: Element | null = element; at && at !== face; at = at.parentElement) {
    const style = getComputedStyle(at);
    if (style.visibility !== "visible" || style.opacity === "0" || style.clipPath === "inset(50%)") return false;
  }
  return true;
}

function lines(face: Element): Line[] {
  const corner = face.getBoundingClientRect();
  const found: Line[] = [];
  const walker = document.createTreeWalker(face, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const words = (node.textContent ?? "").trim();
    const holder = node.parentElement;
    if (!words || !holder || holder.closest("style, title, option") || !shown(holder, face)) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    const box = range.getBoundingClientRect();
    if (box.width < 2) continue;
    found.push({ words, holder, size: Number.parseFloat(getComputedStyle(holder).fontSize), top: box.top - corner.top, bottom: box.bottom - corner.top, left: box.left - corner.left, right: box.right - corner.left });
  }
  return found;
}

const px = (value: number) => `${String(Math.round(value * 10) / 10)} px`;

/** The title beside its icon at the top, if there is one. */
function titleOf(face: Element, all: readonly Line[]): { title: Line; icon: DOMRect; sign: string | null } | null {
  const corner = face.getBoundingClientRect();
  for (const mark of face.querySelectorAll("svg, img")) {
    const icon = mark.getBoundingClientRect();
    if (icon.width < 10 || icon.width > 24 || icon.left - corner.left > 24 || icon.top - corner.top > 40 || !shown(mark, face)) continue;
    const middle = (icon.top + icon.bottom) / 2 - corner.top;
    const title = all.find((line) => mark.parentElement?.contains(line.holder) && line.left - (icon.right - corner.left) < 10 && line.left > icon.left - corner.left && Math.abs((line.top + line.bottom) / 2 - middle) < 4);
    if (title) return { title, icon, sign: mark.getAttribute("data-icon") };
  }
  return null;
}

/** Whether it has a title beside an icon at its top. */
export const titled = (face: Element): boolean => titleOf(face, lines(face)) !== null;

/** A widget's title and the name of the sign beside it. A picture of the user's, as an app's icon, has no name. */
export function signOf(face: Element): readonly [title: string, sign: string] | null {
  const header = titleOf(face, lines(face));
  return header?.sign ? [header.title.words, header.sign] : null;
}

/** What a widget at S, M or L breaks. */
export function laid(face: Element): Fault[] {
  const all = lines(face);
  const faults: Fault[] = [];
  const header = titleOf(face, all);
  if (header) {
    const { title, icon } = header;
    if (Math.abs(title.top - TITLE) > ROUND) faults.push(["header", `"${title.words}" stands at ${px(title.top)}, every other title at ${px(TITLE)}`]);
    if (Math.abs(icon.width - ICON) > 0.5) faults.push(["header", `the icon beside "${title.words}" is ${px(icon.width)}, every other one ${px(ICON)}`]);
  }
  const numbers = all.filter((line) => line.size >= BIG && line.left < 24);
  for (const number of numbers) {
    // Under a line of its own, as a calculation or a place, it is the second row.
    const above = all.some((line) => line !== number && line !== header?.title && line.top < number.top && line.bottom > TITLE + ICON && line.left < number.right && line.right > number.left);
    if (header && !above && number.top > header.title.bottom + 6) faults.push(["number", `"${number.words}" stands ${px(number.top - header.title.bottom)} under the header's line, not right under it`]);
    for (const chip of face.querySelectorAll(".kd-chip")) {
      const box = chip.getBoundingClientRect();
      const corner = face.getBoundingClientRect();
      const [top, left] = [box.top - corner.top, box.left - corner.left];
      if (Math.abs(left - number.left) < 4 && top > number.top && top < number.bottom + 7 && shown(chip, face)) faults.push(["chip", `"${chip.textContent}" is ${px(top - number.bottom)} under "${number.words}", not 8`]);
    }
  }
  for (const list of face.querySelectorAll("ul, ol")) {
    const boxes = [...list.children].filter((row) => shown(row, face)).map((row) => row.getBoundingClientRect());
    const near = boxes.map((box, at) => (at === 0 ? 0 : box.top - (boxes[at - 1]?.bottom ?? 0))).find((gap) => gap > 0.1 && gap < 3.9);
    if (near !== undefined) faults.push(["gap", `the rows of .${list.className.replaceAll(" ", ".")} are ${px(near)} apart, and the scale is 0, 4, 8`]);
  }
  for (const bar of face.querySelectorAll("[role='group'], [role='tablist'], [role='radiogroup']")) {
    const [box, end, first] = [bar.getBoundingClientRect(), bar.lastElementChild?.getBoundingClientRect(), bar.firstElementChild?.getBoundingClientRect()];
    // Only a bar that is drawn as one.
    if (!end || !first || parse(getComputedStyle(bar).backgroundColor)[3] === 0) continue;
    const [before, after] = [first.left - box.left, box.right - end.right];
    if (after - before > 4 && shown(bar, face)) faults.push(["tabs", `"${bar.getAttribute("aria-label") ?? bar.textContent}" ends ${px(after)} before its bar does`]);
  }
  return faults;
}

/** The words of `element` by the line they are on. */
function rows(element: Element): string[][] {
  const found: { top: number; words: string[] }[] = [];
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    // Only for Narrator.
    if (node.parentElement && !shown(node.parentElement, element.parentElement ?? element)) continue;
    for (const word of (node.textContent ?? "").matchAll(/\S+/g)) {
      const range = document.createRange();
      range.setStart(node, word.index);
      range.setEnd(node, word.index + word[0].length);
      const box = [...range.getClientRects()].at(-1);
      if (!box) continue;
      const row = found.find(({ top }) => Math.abs(top - box.top) < 4);
      if (row) row.words.push(word[0]);
      else found.push({ top: box.top, words: [word[0]] });
    }
  }
  return found.map(({ words }) => words);
}

/** A word of this length, an address say, may have a line of its own. */
const LONG = 14;

const holdsWords = (element: Element) => [...element.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent?.trim());

/** What a letter needs beside the capitals' height, in parts of its size: the tails of g and p under it, the stems of b and l over it. */
const TAIL = 0.2;
const STEM = 0.12;

/** How far a line trimmed to its capitals may be drawn over and under them before its own box cuts it, in parts of its size. */
function over(style: CSSStyleDeclaration): [above: number, below: number] {
  const size = Number.parseFloat(style.fontSize);
  return [Number.parseFloat(style.paddingTop) / size, Number.parseFloat(style.paddingBottom) / size];
}

/** Our own words in any face: none alone on the last line, none cut, and no line taller than its box. */
export function worded(face: Element): Fault[] {
  const faults: Fault[] = [];
  for (const element of face.querySelectorAll<HTMLElement>("*")) {
    if (element instanceof SVGElement || !shown(element, face)) continue;
    const style = getComputedStyle(element);
    if (element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement) {
      const room = element.clientHeight - Number.parseFloat(style.paddingTop) - Number.parseFloat(style.paddingBottom);
      // A figure's field is as high as its capitals, and lets its line hang over.
      const least = style.height === "1cap" || element.matches(".kl-amount[class*='kd-w-display']") ? 0 : Number.parseFloat(style.lineHeight) || Number.parseFloat(style.fontSize) * 1.2;
      if (element.clientHeight > 0 && element.type !== "range" && room < least - 0.5) faults.push(["tall", `"${element.value || element.placeholder}" has ${px(room)} for a line of ${px(least)}`]);
      continue;
    }
    if (!holdsWords(element) || style.display === "inline") continue;
    const words = element.textContent.trim().replaceAll(/\s+/g, " ");
    if (!element.closest(THEIRS) && !element.querySelector(THEIRS)) {
      if (style.overflowX !== "visible" && element.scrollWidth > element.clientWidth + 1 && element.clientWidth > 0) faults.push(["cut", `"${words}" has ${px(element.clientWidth)} of the ${px(element.scrollWidth)} it needs`]);
      if (style.webkitLineClamp !== "none" && element.scrollHeight > element.clientHeight + 4) faults.push(["cut", `"${words}" needs more lines than it has`]);
      const written = rows(element).filter((words) => words.length > 0);
      if (written.length > 1 && written.flat().length > 2 && written.at(-1)?.length === 1 && (written.at(-1)?.[0]?.length ?? 0) < LONG) faults.push(["lone", `"${written.at(-1)?.[0] ?? ""}" alone on the last line of "${words}"`]);
    }
    // Anyone's words: a place, a note.
    if (style.getPropertyValue("text-box-trim") === "trim-both" && style.overflowY !== "visible" && /\p{L}/u.test(words)) {
      const [above, below] = over(style);
      if (above < STEM || below < TAIL) faults.push(["tails", `"${words}" is cut at its capitals, with ${px(above * Number.parseFloat(style.fontSize))} over and ${px(below * Number.parseFloat(style.fontSize))} under them`]);
    }
    const button = element.closest("button, [role='button']");
    if (button) {
      const range = document.createRange();
      range.selectNodeContents(element);
      const [text, box] = [range.getBoundingClientRect(), button.getBoundingClientRect()];
      // A line's box may hang over a trimmed one by its tails.
      if (style.webkitLineClamp === "none" && rows(element).length > 1 && (text.top < box.top - 0.5 || text.bottom > box.bottom + 0.5)) faults.push(["tall", `"${words}" is ${px(text.height)} high in a button of ${px(box.height)}`]);
    }
  }
  return faults;
}
