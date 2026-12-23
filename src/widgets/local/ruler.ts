// Ruler (Figma 261:27629): how large something on the screen is.
import type { Measure } from "./core";

/** Up to here a ratio is one people know, like 16:9. */
const KNOWN = 21;

function common(a: number, b: number): number {
  return b === 0 ? a : common(b, a % b);
}

/** "16:9", or "2.1:1" and "1:2.1" when the exact one says nothing. */
export function ratioWords({ width, height }: Measure): string {
  const by = common(width, height);
  if (by === 0) return "";
  const [across, down] = [width / by, height / by];
  if (across <= KNOWN && down <= KNOWN) return `${String(across)}:${String(down)}`;
  const round = (ratio: number) => String(ratio < 10 ? Math.round(ratio * 10) / 10 : Math.round(ratio));
  return width >= height ? `${round(width / height)}:1` : `1:${round(height / width)}`;
}

export const sizeWords = ({ width, height }: Measure): string => `${String(width)} x ${String(height)}`;

/** The measured box, as large as fits in so much room; a thin one can still be seen. */
export function boxIn({ width, height }: Measure, room: Measure): Measure {
  const scale = Math.min(room.width / width, room.height / height);
  const side = (length: number) => Math.max(4, Math.round(length * scale));
  return { width: side(width), height: side(height) };
}
