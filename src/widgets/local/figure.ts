// Which display style a figure takes in the room it has. Funnel Display's
// digits are about 0.56 em wide and its marks half that.
const STYLES = [
  { name: "xl", px: 48 },
  { name: "l", px: 36 },
  { name: "m", px: 26 },
  { name: "s", px: 18 },
] as const;

export type DisplayStyle = (typeof STYLES)[number]["name"];

const em = (text: string) => Array.from(text).reduce((sum, ch) => sum + (/[.,'’:°\s]/.test(ch) ? 0.28 : ch === "%" ? 0.8 : 0.58), 0);

/** `text` in letters of its usual width: a Chinese, Japanese, Korean or Ethiopic one takes the room of two, a mark none. */
export const letters = (text: string): number =>
  Array.from(text).reduce((sum, ch) => sum + (/\p{Cf}/u.test(ch) ? 0 : /[\u1100-\u137f\u2e80-\uffdc]/u.test(ch) ? 2 : 1), 0);

/** About how wide a line of words is in Funnel Display, a little too wide rather than too narrow. */
export const wordsWidth = (text: string, px: number): number =>
  Array.from(text).reduce((sum, ch) => sum + (/[mwMW]/.test(ch) ? 0.9 : /[ijltfrI1'’.,\-\s]/.test(ch) ? 0.36 : /\p{Lu}/u.test(ch) ? 0.7 : 0.58), 0) * px;

/** How many lines `text` takes in the title style, in a room `room` px wide. */
export function linesIn(text: string, room: number): number {
  let [count, used] = [1, 0];
  for (const word of text.split(" ")) {
    const width = wordsWidth(word, 14);
    const more = used === 0 ? width : used + wordsWidth(" ", 14) + width;
    if (more > room && used > 0) count += 1;
    used = more > room ? width : more;
  }
  return count;
}

/** The largest style from `top` down that keeps `text` within `room` px; null when even the smallest doesn't. */
export function fitted(text: string, room: number, top: DisplayStyle): DisplayStyle | null {
  const from = STYLES.findIndex((style) => style.name === top);
  return STYLES.slice(from).find((style) => em(text) * style.px <= room)?.name ?? null;
}

/** The class of a figure that has to stay within `room` px: `fitted`, then the smaller text styles (KD-682). */
export function figureLook(text: string, room: number, top: DisplayStyle): string {
  const style = fitted(text, room, top);
  if (style) return `kd-w-display-${style}`;
  return em(text) * 14 <= room ? "kd-w-title" : "kd-w-label";
}
