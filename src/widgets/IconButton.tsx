import { Icon } from "../design/Icon";
import type { IconName } from "../design/icons";

/**
 * Round icon button (Figma 59:81): 32 with a 16 icon, or 40 with a 20 icon
 * for the main action; the main action in the Scene accent.
 */
export function IconButton({
  icon,
  label,
  big,
  accent,
  disabled,
  onClick,
}: {
  icon: IconName;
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
      <Icon name={icon} size={big ? 20 : 16} />
    </button>
  );
}
