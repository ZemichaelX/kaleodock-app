import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";
import type { IconName } from "../../design/icons";
import type { WidgetSize } from "../../ipc/bindings";

/** A widget's heading: a logo or icon and its label; a press opens what is behind it. */
export function Head({
  mark,
  label,
  name = label,
  opens,
  onOpen,
  children,
}: {
  mark: ReactNode;
  label: string;
  /** For Narrator, where the mark stands alone. */
  name?: string;
  /** What a press does, for Narrator. */
  opens: string;
  onOpen: () => void;
  children?: ReactNode;
}) {
  return (
    <div className="kd-on-head">
      <button type="button" className="kd-on-change" aria-label={`${name}. ${opens}`} onClick={onOpen}>
        {mark}
        {label !== "" && <span className="kd-w-label">{label}</span>}
      </button>
      {children}
    </div>
  );
}

/** A chip (Figma 59:118) with a 12 px icon or a dot. */
export function Chip({
  icon,
  dot,
  tone,
  accent,
  children,
}: {
  icon?: IconName;
  dot?: boolean;
  tone?: "up" | "down" | "warn" | undefined;
  accent?: boolean;
  children: ReactNode;
}) {
  return (
    <span className="kd-chip kd-w-label kd-on-chip" data-tone-ink={tone} data-accent={accent ? "" : undefined}>
      {icon && <Icon name={icon} size={12} />}
      {dot && <span className="kd-chip-dot" />}
      <span className="kd-on-clip">{children}</span>
    </span>
  );
}

/** Segmented tabs (Figma 59:103). */
export function Tabs<T extends string>({
  label,
  tabs,
  picked,
  onPick,
}: {
  label: string;
  tabs: readonly (readonly [T, string])[];
  picked: T;
  onPick: (tab: T) => void;
}) {
  const at = tabs.findIndex(([tab]) => tab === picked);
  return (
    <div
      className="kd-on-tabs"
      role="radiogroup"
      aria-label={label}
      onKeyDown={(event) => {
        const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
        const next = tabs[(at + step + tabs.length) % tabs.length];
        if (step === 0 || !next) return;
        event.preventDefault();
        onPick(next[0]);
        const buttons = event.currentTarget.querySelectorAll("button");
        buttons[tabs.indexOf(next)]?.focus();
      }}
    >
      {tabs.map(([tab, name]) => (
        <button
          key={tab}
          type="button"
          role="radio"
          aria-checked={tab === picked}
          tabIndex={tab === picked ? 0 : -1}
          className="kd-on-tab kd-w-label"
          onClick={() => {
            onPick(tab);
          }}
        >
          {name}
        </button>
      ))}
    </div>
  );
}

/** A widget with only words in it: its first reading is on the way, or didn't come. */
export function Quiet({ size, head, foot, children }: { size: WidgetSize; head: ReactNode; foot?: ReactNode; children: ReactNode }) {
  return (
    <div className="kd-on" data-size={size}>
      {head}
      <span className="kd-w-label kd-on-wrap" role="status">
        {children}
      </span>
      {foot}
    </div>
  );
}

/** One list to pick from: a repository, a branch, a project. */
export function Choices<T>({
  label,
  items,
  keyOf,
  nameOf,
  picked,
  onPick,
}: {
  label: string;
  items: readonly T[];
  keyOf: (item: T) => string;
  nameOf: (item: T) => string;
  picked: string | undefined;
  onPick: (item: T) => void;
}) {
  return (
    <div className="kd-on-list" role="listbox" aria-label={label}>
      {items.map((item) => (
        <button
          key={keyOf(item)}
          type="button"
          role="option"
          aria-selected={keyOf(item) === picked}
          className="kd-on-pick kd-w-label"
          title={keyOf(item)}
          onClick={() => {
            onPick(item);
          }}
        >
          <span className="kd-on-clip">{nameOf(item)}</span>
          {keyOf(item) === picked && <Icon name="check" size={16} />}
        </button>
      ))}
    </div>
  );
}
