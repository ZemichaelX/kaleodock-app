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

/** The largest style from `top` down that keeps `text` within `room` px; null when even the smallest doesn't. */
export function fitted(text: string, room: number, top: DisplayStyle): DisplayStyle | null {
  const from = STYLES.findIndex((style) => style.name === top);
  return STYLES.slice(from).find((style) => em(text) * style.px <= room)?.name ?? null;
}
