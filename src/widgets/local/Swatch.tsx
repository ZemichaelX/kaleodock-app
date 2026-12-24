import type { Hex } from "./colour";
import "./tiles.css";

export function Swatch({ hex, className, label, onClick }: { hex: Hex; className: string; label?: string; onClick?: () => void }) {
  if (!onClick) return <span className={`kl-swatch ${className}`} style={{ background: hex }} data-side="glyph" aria-hidden="true" />;
  return <button type="button" className={`kl-swatch ${className}`} style={{ background: hex }} aria-label={label} title={label} onClick={onClick} />;
}
