import { useEffect, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, PointerEvent, ReactNode } from "react";
import { off } from "../../focus";
import { Glyph } from "./Glyph";
import type { GlyphName } from "./Glyph";
import { halfFirst } from "./when";
import type { TimeParts } from "./when";
// All the widgets' styles, in one order (KD-145).
import "../styles.css";
import "./tiles.css";

/** The widget's header (docs/widget-layout-rules.md): icon and title, and at most one thing on the right. */
export function Head({ icon, title, big, children }: { icon: GlyphName; title: ReactNode; big?: boolean; children?: ReactNode }) {
  return (
    <span className="kl-head">
      <span className="kl-title kd-w-label">
        <Glyph name={icon} size={big ? 20 : 16} />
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
  plain,
  children,
}: {
  icon?: GlyphName;
  state?: "ok" | "warn" | "low";
  accent?: boolean;
  /** Only the words, without the dot. */
  plain?: boolean;
  children: ReactNode;
}) {
  return (
    <span className="kd-chip kd-w-label" data-state={state} data-accent={accent ? "" : undefined}>
      {icon ? <Glyph name={icon} size={12} /> : plain ? null : <span className="kd-chip-dot" />}
      {children}
    </span>
  );
}

/** A chip that is pressed (Figma 101:1315, "Quick start"); with no words it is a round icon with a `label`. */
export function ChipButton({
  icon,
  label,
  pressed,
  accent,
  disabled,
  off: still = false,
  children,
  onClick,
}: {
  icon: GlyphName;
  label?: string;
  /** For one of a set: the one that is on stands out. */
  pressed?: boolean;
  /** Stands out as a pressed one does. */
  accent?: boolean;
  disabled?: boolean;
  /** At work: it takes no press, and keeps the focus. */
  off?: boolean;
  children?: ReactNode;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      className="kd-chip kd-w-label kl-chip-button"
      data-round={children === undefined ? "" : undefined}
      data-accent={pressed || accent ? "" : undefined}
      aria-label={label}
      aria-pressed={pressed}
      disabled={disabled}
      {...off(still, onClick)}
    >
      <Glyph name={icon} size={12} />
      {children}
    </button>
  );
}

/** A text button (Figma 59:44). */
export function TextButton({
  icon,
  label,
  primary,
  wide,
  disabled,
  off: still = false,
  children,
  onClick,
}: {
  icon?: GlyphName;
  /** What it does, where its word alone does not say. */
  label?: string;
  primary?: boolean;
  wide?: boolean;
  disabled?: boolean;
  /** At work: it takes no press, and keeps the focus. */
  off?: boolean;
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
      aria-label={label}
      title={label}
      {...off(still, onClick)}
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
  off: still = false,
  onClick,
}: {
  icon: GlyphName;
  label: string;
  big?: boolean;
  accent?: boolean;
  disabled?: boolean;
  /** At work: it takes no press, and keeps the focus. */
  off?: boolean;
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
      {...off(still, onClick)}
    >
      <Glyph name={icon} size={big ? 20 : 16} />
    </button>
  );
}

/** The on and off switch (Figma "Toggle", 36x22). */
export function Toggle({
  on,
  label,
  disabled,
  off: still = false,
  onChange,
}: {
  on: boolean;
  label: string;
  disabled?: boolean;
  /** At work: it takes no press, and keeps the focus. */
  off?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      className="kd-toggle"
      aria-checked={on}
      aria-label={label}
      disabled={disabled}
      {...off(still, () => {
        onChange(!on);
      })}
    >
      <span className="kd-toggle-knob" />
    </button>
  );
}

/** Slider steps for the arrow keys, and for Page Up and Down, as the Control Center's. */
const STEP = 2;
const PAGE = 10;
/** The knob's width. */
const KNOB = 16;

/**
 * A slider from 0 to 100 (Figma 211:1368): dragged, clicked, turned with
 * the wheel or moved with the arrow keys. While it is held it shows where
 * the pointer is, so the knob never jumps back to an older reading.
 */
export function Slider({ value, label, warm, onSet }: { value: number; label: string; warm?: boolean; onSet: (percent: number) => void }) {
  const [held, setHeld] = useState<number | null>(null);
  const track = useRef<HTMLSpanElement>(null);
  const shown = held ?? value;
  const set = (percent: number) => {
    const next = Math.min(100, Math.max(0, Math.round(percent)));
    if (next !== shown) onSet(next);
    return next;
  };
  const under = ({ clientX }: PointerEvent) => {
    const rect = track.current?.getBoundingClientRect();
    // The knob stays within the track, so its middle goes from 8 px in to 8 px in.
    return rect && rect.width > KNOB ? ((clientX - rect.left - KNOB / 2) / (rect.width - KNOB)) * 100 : shown;
  };
  const release = () => {
    setHeld(null);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const to: Record<string, number> = {
      ArrowRight: shown + STEP,
      ArrowUp: shown + STEP,
      ArrowLeft: shown - STEP,
      ArrowDown: shown - STEP,
      PageUp: shown + PAGE,
      PageDown: shown - PAGE,
      Home: 0,
      End: 100,
    };
    const next = to[event.key];
    if (next === undefined) return;
    event.preventDefault();
    set(next);
  };
  return (
    <span
      ref={track}
      className="kl-slider"
      data-warm={warm ? "" : undefined}
      role="slider"
      tabIndex={0}
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={shown}
      aria-valuetext={`${String(shown)}%`}
      style={{ "--kl-level": String(shown / 100) } as CSSProperties}
      onKeyDown={onKeyDown}
      onWheel={({ deltaY }) => {
        if (deltaY !== 0) set(shown + (deltaY < 0 ? STEP : -STEP));
      }}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        setHeld(set(under(event)));
      }}
      onPointerMove={(event) => {
        if (held !== null) setHeld(set(under(event)));
      }}
      onPointerUp={release}
      onLostPointerCapture={release}
    >
      <span className="kl-slider-knob" />
    </span>
  );
}

/** A 6 px bar, `share` of it in the accent. */
export function Bar({ share, state }: { share: number; state?: "ok" | "warn" | "low" }) {
  return (
    <span className="kl-bar kl-bar-wide" data-state={state} aria-hidden="true">
      <span style={{ width: `${String(Math.min(1, Math.max(0, share)) * 100)}%` }} />
    </span>
  );
}

/** A name and its figure, at the two ends of a line. */
export function Row({ word, value, hint }: { word: string; value: string; hint?: string | undefined }) {
  return (
    <span className="kl-between kl-fill" title={hint}>
      <span className="kd-w-label">{word}</span>
      <span className="kd-w-label kl-ink kl-digits">{value}</span>
    </span>
  );
}

/** A line over the time up to now, in a box 100 wide and `height` tall; `second` is a quieter one. */
export function Chart({ line, area, second, height, from }: { line: string; area: string; second?: string; height: number; from?: string }) {
  return (
    <span className="kl-stack kl-trace">
      <svg className="kd-spark" viewBox={`0 0 100 ${String(height)}`} preserveAspectRatio="none" height={height} aria-hidden="true">
        <path d={area} className="kd-spark-area" />
        {second ? <path d={second} className="kl-trace-up" vectorEffect="non-scaling-stroke" /> : null}
        <path d={line} className="kd-spark-line" vectorEffect="non-scaling-stroke" />
      </svg>
      {from === undefined ? null : (
        <span className="kl-between kl-fill kd-w-caption">
          <span>{from}</span>
          <span>Now</span>
        </span>
      )}
    </span>
  );
}

/** A big figure, with "pm" beside it on a 12 hour clock, on the side where the language has it. */
export function Time({ look, ...time }: TimeParts & { look: "hero" | "display-xl" | "display-l" | "display-s" }) {
  const { clock, half } = time;
  const first = halfFirst(time);
  const small = half === "" ? null : <span className="kd-w-title">{half}</span>;
  return (
    <span className="kl-time">
      {first ? small : null}
      <span className={`kd-w-${look} kl-digits`}>{clock}</span>
      {first ? null : small}
    </span>
  );
}

/** Three figures side by side in wells, "days / hours / min". */
export function Trio({ look, above, items }: { look: "display-xl" | "display-l" | "display-m" | "display-s" | "title"; above?: boolean; items: readonly { word: string; figure: string }[] }) {
  return (
    <span className="kl-trio" data-above={above ? "" : undefined} data-look={look}>
      {items.map(({ word, figure }) => (
        <Well key={word}>
          {above ? <span className="kd-w-label">{word}</span> : null}
          <span className={`kd-w-${look} kl-digits`}>{figure}</span>
          {above ? null : <span className="kd-w-caption">{word}</span>}
        </Well>
      ))}
    </span>
  );
}

/** A field in a form, with its name for Narrator; `placeholder` is what the eye reads. */
export function Field({
  label,
  value,
  type = "text",
  most = type === "number" ? 99 : 40,
  onChange,
  autoFocus,
}: {
  label: string;
  value: string;
  most?: number;
  type?: "text" | "date" | "time" | "number";
  onChange: (value: string) => void;
  autoFocus?: boolean;
}) {
  return (
    <input
      className="kl-field kd-w-label"
      type={type}
      aria-label={label}
      title={type === "text" ? undefined : label}
      placeholder={label}
      maxLength={type === "text" ? most : undefined}
      min={type === "number" ? 0 : undefined}
      max={type === "date" ? "9999-12-31" : type === "number" ? most : undefined}
      autoFocus={autoFocus}
      spellCheck={false}
      value={value}
      onChange={(event) => {
        onChange(event.target.value);
      }}
    />
  );
}

/** A question in a form on one line: its words, and a small field or a switch at the end. */
export function Asked({ words, children }: { words: string; children: ReactNode }) {
  return (
    <span className="kl-ask">
      <span className="kd-w-label">{words}</span>
      {children}
    </span>
  );
}

/** Figures with their names over them, beside a ring at L. */
export function Facts({ facts }: { facts: readonly { word: string; figure: string }[] }) {
  return (
    <span className="kl-stack kl-gap-8">
      {facts.map(({ word, figure }) => (
        <span key={word} className="kl-stack">
          <span className="kd-w-caption">{word}</span>
          <span className="kd-w-title kl-digits">{figure}</span>
        </span>
      ))}
    </span>
  );
}

/** A big figure with its words beside it. */
export function Hero({ figure, words, look = "display-l", tight }: { figure: string; words: string; look?: "display-l" | "display-xl"; tight?: boolean }) {
  return (
    <span className="kl-time">
      <span className={`kd-w-${look} kl-digits`}>{figure}</span>
      <span className={tight ? "kd-w-label" : "kd-w-title kl-quiet"}>{words}</span>
    </span>
  );
}

/** One block per hour or glass, `filled` ones in the accent. */
export function Blocks({ filled, tall }: { filled: readonly boolean[]; tall?: number }) {
  return (
    <span className="kl-blocks" style={tall === undefined ? undefined : { height: tall }} aria-hidden="true">
      {filled.map((one, at) => (
        <span key={at} data-on={one ? "" : undefined} />
      ))}
    </span>
  );
}

/** Words over several lines, in a form or as the widget's own text. */
export function Area({
  label,
  value,
  className = "kl-field kl-area kd-w-label",
  most = 2000,
  lines,
  autoFocus,
  onFocus,
  onChange,
}: {
  label: string;
  value: string;
  className?: string;
  most?: number;
  /** One thing on each line: Enter starts the next instead of saving. */
  lines?: boolean;
  autoFocus?: boolean;
  onFocus?: () => void;
  onChange: (value: string) => void;
}) {
  return (
    <textarea
      className={className}
      dir="auto"
      aria-label={label}
      placeholder={label}
      maxLength={most}
      autoFocus={autoFocus}
      spellCheck={false}
      value={value}
      onFocus={onFocus}
      onChange={(event) => {
        onChange(event.target.value);
      }}
      onKeyDown={(event) => {
        // In a form, Enter saves; Shift and Enter is a new line.
        const { form } = event.currentTarget;
        if (lines || event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing || !form) return;
        event.preventDefault();
        form.requestSubmit();
      }}
    />
  );
}

/** Save, Cancel and perhaps Remove under a widget's fields. Enter saves, Escape leaves. */
export function Form({
  save = "Save",
  ready,
  takeKeyboard,
  onSave,
  onCancel,
  removes = "Remove",
  removeIcon = "trash",
  small,
  onRemove,
  children,
}: {
  save?: string;
  ready: boolean;
  takeKeyboard: () => void;
  onSave: () => void;
  onCancel: () => void;
  /** What the bin does, if not that, and its icon. */
  removes?: string | undefined;
  removeIcon?: GlyphName;
  /** At S there is no room for three buttons with words. */
  small?: boolean;
  onRemove?: (() => void) | undefined;
  children: ReactNode;
}) {
  useEffect(() => {
    takeKeyboard();
  }, [takeKeyboard]);
  return (
    <form
      className="kl-form kl-edit"
      onSubmit={(event) => {
        event.preventDefault();
        if (ready) onSave();
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") onCancel();
      }}
    >
      <span className="kl-form-fields">{children}</span>
      <span className="kl-actions" data-small={small ? "" : undefined}>
        <button type="submit" className="kd-wbtn kd-w-title kl-small" data-primary="" disabled={!ready}>
          {save}
        </button>
        {small && onRemove ? (
          <GlyphButton icon="close" label="Cancel" onClick={onCancel} />
        ) : (
          <button type="button" className="kd-wbtn kd-w-title kl-small" onClick={onCancel}>
            Cancel
          </button>
        )}
        {onRemove ? <GlyphButton icon={removeIcon} label={removes} onClick={onRemove} /> : null}
      </span>
    </form>
  );
}
