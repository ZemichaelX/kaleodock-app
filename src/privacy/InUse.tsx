import { SENSOR_NAME, inUseLabel } from "./privacyCore";
import type { InUseRow } from "./privacyCore";
import "./privacy.css";

/** The flyout's last line: what a click on the dots does. */
export const IN_USE_HINT = "Click to open privacy settings";

/**
 * "In use now" (Figma "Privacy flyout" 462:27415), shown over the tray's
 * dots while the pointer rests on them: each sensor in use, its dot, and
 * the app that uses it. It takes no pointer; the click it speaks of is on
 * the dots.
 */
export function InUse({ rows }: { rows: readonly InUseRow[] }) {
  return (
    <div className="in-use kd-glass" role="tooltip" aria-label={`${inUseLabel(rows)} ${IN_USE_HINT}`}>
      <span className="in-use-title">In use now</span>
      {rows.map((row) => (
        <span key={row.sensor} className="in-use-row" data-sensor={row.sensor}>
          <span className="privacy-dot" />
          <span className="in-use-sensor">{SENSOR_NAME[row.sensor]}</span>
          <span className="in-use-app">{row.apps}</span>
        </span>
      ))}
      <span className="in-use-hint">{IN_USE_HINT}</span>
    </div>
  );
}
