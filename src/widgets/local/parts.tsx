import type { ReactNode } from "react";
import { Glyph } from "./Glyph";
import type { GlyphName } from "./Glyph";
import "./local.css";

/** The widget's header (docs/widget-layout-rules.md): icon and title, and at most one thing on the right. */
export function Head({ icon, title, children }: { icon: GlyphName; title: string; children?: ReactNode }) {
  return (
    <span className="kl-head">
      <span className="kl-title kd-w-label">
        <Glyph name={icon} size={16} />
        <span>{title}</span>
      </span>
      {children}
    </span>
  );
}

/** A chip (Figma 59:118): an icon or the status dot, and a label. */
export function Chip({
  icon,
  state,
  accent,
  children,
}: {
  icon?: GlyphName;
  state?: "ok" | "warn" | "low";
  accent?: boolean;
  children: ReactNode;
}) {
  return (
    <span className="kd-chip kd-w-label" data-state={state} data-accent={accent ? "" : undefined}>
      {icon ? <Glyph name={icon} size={12} /> : <span className="kd-chip-dot" />}
      {children}
    </span>
  );
}

/** A chip that is pressed (Figma 101:1315, "Quick start"); with no words it is a round icon with a `label`. */
export function ChipButton({ icon, label, children, onClick }: { icon: GlyphName; label?: string; children?: ReactNode; onClick: () => void }) {
  return (
    <button type="button" className="kd-chip kd-w-label kl-chip-button" data-round={children === undefined ? "" : undefined} aria-label={label} onClick={onClick}>
      <Glyph name={icon} size={12} />
      {children}
    </button>
  );
}

/** A text button (Figma 59:44). */
export function TextButton({
  icon,
  primary,
  wide,
  disabled,
  children,
  onClick,
}: {
  icon?: GlyphName;
  primary?: boolean;
  wide?: boolean;
  disabled?: boolean;
  children: ReactNode;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      className="kd-wbtn kd-w-title kl-button"
      data-primary={primary ? "" : undefined}
      data-wide={wide ? "" : undefined}
      disabled={disabled}
      onClick={onClick}
    >
      {icon ? <Glyph name={icon} size={16} /> : null}
      {children}
    </button>
  );
}

/** Tabs of the calm kind (Figma "Segmented tabs", Emphasis=Calm): the picked one filled in the accent. */
export function Tabs<K extends string>({
  label,
  tabs,
  picked,
  onPick,
}: {
  label: string;
  tabs: readonly { key: K; name: string }[];
  picked: K;
  onPick: (key: K) => void;
}) {
  return (
    <span className="kl-tabs" role="group" aria-label={label}>
      {tabs.map((tab) => (
        <button
          key={tab.key}
          type="button"
          className="kl-tab kd-w-label"
          aria-pressed={tab.key === picked}
          onClick={() => {
            onPick(tab.key);
          }}
        >
          {tab.name}
        </button>
      ))}
    </span>
  );
}

/** A ring: `share` of it in the accent, clockwise from the top, with a value in the middle. */
export function Ring({ px, stroke, share, children }: { px: number; stroke: number; share: number; children: ReactNode }) {
  const radius = (px - stroke) / 2;
  const round = 2 * Math.PI * radius;
  const drawn = Math.min(1, Math.max(0, share));
  const centre = px / 2;
  return (
    <span className="kl-ring" style={{ width: px, height: px }}>
      <svg width={px} height={px} viewBox={`0 0 ${String(px)} ${String(px)}`} aria-hidden="true">
        <circle className="kl-ring-track" cx={centre} cy={centre} r={radius} strokeWidth={stroke} />
        {drawn > 0 ? (
          <circle
            className="kl-ring-part"
            cx={centre}
            cy={centre}
            r={radius}
            strokeWidth={stroke}
            strokeDasharray={`${String(round * drawn)} ${String(round)}`}
            transform={`rotate(-90 ${String(centre)} ${String(centre)})`}
          />
        ) : null}
      </svg>
      <span className="kl-ring-middle">{children}</span>
    </span>
  );
}

/** A row in the well (Figma: fill/well, radius 12). */
export function Well({ children, className }: { children: ReactNode; className?: string }) {
  return <span className={className ? `kl-well ${className}` : "kl-well"}>{children}</span>;
}

/** Round icon button (Figma 59:81), as IconButton is, with this folder's icons too. */
export function GlyphButton({
  icon,
  label,
  big,
  accent,
  disabled,
  onClick,
}: {
  icon: GlyphName;
  label: string;
  big?: boolean;
  accent?: boolean;
  disabled?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      className="kd-ibtn"
      data-big={big ? "" : undefined}
      data-accent={accent ? "" : undefined}
      aria-label={label}
      disabled={disabled}
      onClick={onClick}
    >
      <Glyph name={icon} size={big ? 20 : 16} />
    </button>
  );
}
