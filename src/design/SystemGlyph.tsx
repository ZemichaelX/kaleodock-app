import { REGULAR_16, REGULAR_20, TRAY_20 } from "./glyphs";
import type { GlyphName } from "./glyphs";
import "./glyph.css";

interface SystemGlyphProps {
  name: GlyphName;
  /** 20 by default; 16 only in the Regular weight. */
  size?: 16 | 20;
  /** The Tray weight, for the dock's tray tiles only. */
  tray?: boolean;
  className?: string;
}

/**
 * One of Kaleo's system glyphs (design/system-glyphs, Figma 910:3603),
 * drawn inline so its layers take their colours from CSS (glyph.css): ink
 * and dim follow `color`, so the tone rule colours them; warn and crit
 * the state tokens, or `--glyph-warn` and `--glyph-crit` where a surface
 * sets its own (the dock's battery tile).
 */
export function SystemGlyph({ name, size = 20, tray = false, className }: SystemGlyphProps) {
  const set = tray ? TRAY_20 : size === 16 ? REGULAR_16 : REGULAR_20;
  const px = tray ? 20 : size;
  return (
    <svg
      className={className ? `kd-glyph ${className}` : "kd-glyph"}
      data-glyph={name}
      width={px}
      height={px}
      viewBox={`0 0 ${String(px)} ${String(px)}`}
      aria-hidden="true"
      focusable="false"
    >
      {set[name].map(([layer, d]) => (
        <path key={d} data-layer={layer} d={d} />
      ))}
    </svg>
  );
}
