// Lines over time, as paths for the widgets' charts (parts.tsx `Chart`).
import type { Past } from "./core";

/**
 * `points` over the last `span` milliseconds, between `low` at the bottom
 * and `high` at the top of a box 100 wide and `height` tall, now on the
 * right. Before `span` has passed the line starts part way across.
 */
export function drawn(points: readonly Past[], span: number, low: number, high: number, height: number): { line: string; area: string } {
  const shown = points.filter(({ ago }) => ago <= span);
  const first = shown[0];
  if (!first) return { line: "", area: "" };
  const x = (ago: number) => (100 - (ago / span) * 100).toFixed(2);
  // 2 px at the top keep the highest point's line inside the box.
  const y = (value: number) => (height - ((Math.min(high, Math.max(low, value)) - low) / (high - low)) * (height - 2)).toFixed(2);
  const line = `M${shown.map(({ ago, value }) => `${x(ago)},${y(value)}`).join("L")}`;
  return { line, area: `${line}L${x(shown.at(-1)?.ago ?? 0)},${String(height)}L${x(first.ago)},${String(height)}Z` };
}
