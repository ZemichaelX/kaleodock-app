import type { MouseEvent, ReactNode, Ref } from "react";
import { useId } from "react";
import { off } from "../focus";
import { Icon } from "../design/Icon";
import { Switch } from "../design/Switch";
import type { KitIconName } from "./KitIcon";
import { KitIcon } from "./KitIcon";

export function PageHead({ title, text }: { title: string; text: string }) {
  return (
    <header className="kd-set-head">
      <h1 className="kd-set-title">{title}</h1>
      <p className="kd-set-lead">{text}</p>
    </header>
  );
}

/** What stays on this PC, beside a lock. */
export function Private({ children }: { children: string }) {
  return (
    <p className="kd-set-private">
      <Icon name="lock" size={16} />
      <span>{children}</span>
    </p>
  );
}

/** Consecutive rows, one hairline between each and one at both ends. */
export function Rows({ children }: { children: ReactNode }) {
  return <div className="kd-set-rows">{children}</div>;
}

/**
 * A setting's row (Figma 762:31409): its name, what it does as it is set
 * now, and its control, which the name and the text describe.
 */
export function Row({
  title,
  text,
  live = false,
  control,
}: {
  title: string;
  text: string;
  /** The text answers what the control was asked, so it is read out. */
  live?: boolean;
  control: (names: { labelledby: string; describedby: string }) => ReactNode;
}) {
  const id = useId();
  const names = { labelledby: `${id}-title`, describedby: `${id}-text` };
  return (
    <div className="kd-set-row">
      <div className="kd-set-row-text">
        <p className="kd-set-row-title" id={names.labelledby}>
          {title}
        </p>
        <p
          className="kd-set-caption"
          id={names.describedby}
          role={live ? "status" : undefined}
        >
          {text}
        </p>
      </div>
      {control(names)}
    </div>
  );
}

/** A row whose control is a toggle (Figma 59:11, hit area 44 by 32). */
export function ToggleRow({
  title,
  text,
  on,
  onChange,
}: {
  title: string;
  text: string;
  on: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <Row
      title={title}
      text={text}
      control={({ labelledby, describedby }) => (
        <Switch on={on} labelledby={labelledby} describedby={describedby} onChange={onChange} />
      )}
    />
  );
}

interface SegmentsProps<T extends string> {
  options: readonly { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
}

/** A set of segments (Figma 59:103, Accent), native radios underneath. */
export function Segments<T extends string>({
  options,
  value,
  onChange,
  label,
  labelledby,
  describedby,
}: SegmentsProps<T> & {
  label?: string;
  labelledby?: string;
  describedby?: string;
}) {
  const name = useId();
  return (
    <div
      className="kd-set-segments"
      role="radiogroup"
      aria-label={label}
      aria-labelledby={labelledby}
      aria-describedby={describedby}
    >
      {options.map((option) => (
        <label key={option.value} className="kd-set-segment">
          <input
            type="radio"
            name={name}
            checked={option.value === value}
            onChange={() => {
              onChange(option.value);
            }}
          />
          <span>{option.label}</span>
        </label>
      ))}
    </div>
  );
}

/** A row whose control is a set of segments. */
export function ChoiceRow<T extends string>({
  title,
  text,
  ...segments
}: SegmentsProps<T> & { title: string; text: string }) {
  return (
    <Row
      title={title}
      text={text}
      control={(names) => <Segments {...segments} {...names} />}
    />
  );
}

/** A text button, 32 tall (Figma 59:44). */
export function Button({
  ref,
  children,
  icon,
  primary = false,
  disabled = false,
  off: still = false,
  label,
  describedby,
  onClick,
}: {
  ref?: Ref<HTMLButtonElement>;
  children: ReactNode;
  icon?: KitIconName;
  primary?: boolean;
  disabled?: boolean;
  /** It takes no press for now, and keeps the focus. */
  off?: boolean;
  /** What Narrator reads instead of the button's own text. */
  label?: string;
  describedby?: string;
  onClick: (event: MouseEvent) => void;
}) {
  return (
    <button
      ref={ref}
      type="button"
      className="kd-set-button"
      data-primary={primary || undefined}
      disabled={disabled}
      aria-label={label}
      aria-describedby={describedby}
      {...off(still, onClick)}
    >
      {icon && <KitIcon name={icon} />}
      {children}
    </button>
  );
}

/**
 * A row that asks for a screen edge (Figma 475:30120): a small screen for
 * each with the dock drawn on that edge, native radios underneath.
 */
export function EdgeRow<T extends string>({
  title,
  text,
  options,
  value,
  onChange,
}: SegmentsProps<T> & { title: string; text: string }) {
  const name = useId();
  return (
    <Row
      title={title}
      text={text}
      control={({ labelledby, describedby }) => (
        <div
          className="kd-set-edges"
          role="radiogroup"
          aria-labelledby={labelledby}
          aria-describedby={describedby}
        >
          {options.map((option) => (
            <label key={option.value} className="kd-set-edge" data-edge={option.value}>
              <input
                type="radio"
                name={name}
                checked={option.value === value}
                onChange={() => {
                  onChange(option.value);
                }}
              />
              <span className="kd-set-screen" aria-hidden="true" />
              <span>{option.label}</span>
            </label>
          ))}
        </div>
      )}
    />
  );
}
