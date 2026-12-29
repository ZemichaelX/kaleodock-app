import { curvePath } from "./StarsWidget";

/** A steady stream should look steady: the chart spans a tenth of the bitrate at least. */
const LEAST = 0.1;

/** The bitrate over the last ten minutes. */
export function Chart({ curve, width, height, words }: { curve: number[]; width: number; height: number; words: string }) {
  const { line, area } = curvePath(curve, width, height, Math.max(...curve, 1) * LEAST);
  return (
    <svg
      className="kd-on-curve"
      width={width}
      height={height}
      viewBox={`0 0 ${String(width)} ${String(height)}`}
      role="img"
      aria-label={words}
    >
      <path className="kd-on-curve-area" d={area} />
      <path className="kd-on-curve-line" d={line} />
    </svg>
  );
}
