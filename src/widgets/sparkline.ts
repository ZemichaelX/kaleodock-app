/** Readings the sparkline has room for (a minute, one every 2 s). */
export const HISTORY = 30;

/**
 * The sparkline's line and the area under it, in a box `height` tall and
 * 100 wide, newest reading on the right. Before a minute has passed the
 * line starts part way across.
 */
export function sparkline(history: readonly number[], height: number): { line: string; area: string } {
  const points = history.slice(-HISTORY);
  if (points.length === 0) return { line: "", area: "" };
  const step = 100 / (HISTORY - 1);
  const first = 100 - step * (points.length - 1);
  // A 2 px margin at the top keeps a full load's line inside the box.
  const y = (load: number) => (height - (Math.min(100, Math.max(0, load)) / 100) * (height - 2)).toFixed(2);
  const xy = points.map((load, index) => `${(first + step * index).toFixed(2)},${y(load)}`);
  const line = `M${xy.join("L")}`;
  return { line, area: `${line}L100,${String(height)}L${first.toFixed(2)},${String(height)}Z` };
}
