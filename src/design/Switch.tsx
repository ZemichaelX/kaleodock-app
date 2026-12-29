import { off } from "../focus";
import "./switch.css";

/**
 * The on and off switch, the only one there is (Figma "Toggle" 59:11, 36 by
 * 22). What it switches is its `label`, or the text `labelledby` names.
 */
export function Switch({
  on,
  label,
  labelledby,
  describedby,
  disabled,
  off: still = false,
  onChange,
}: {
  on: boolean;
  label?: string;
  labelledby?: string;
  describedby?: string;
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
      aria-labelledby={labelledby}
      aria-describedby={describedby}
      disabled={disabled}
      {...off(still, () => {
        onChange(!on);
      })}
    >
      <span className="kd-toggle-knob" />
    </button>
  );
}
