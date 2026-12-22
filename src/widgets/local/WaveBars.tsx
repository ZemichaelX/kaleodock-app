import { useRef } from "react";
import type { LocalCore } from "./core";
import { useWave, wavePath } from "./wave";
import type { WaveBox } from "./wave";

const EMPTY: readonly number[] = [];

/** The moving bars, for the widget and the tile. */
export function Wave({ core, on, box, levels }: { core: Pick<LocalCore, "wave">; on: boolean; box: WaveBox; levels?: readonly number[] | undefined }) {
  const path = useRef<SVGPathElement>(null);
  const { wide, high, thick } = box;
  useWave(core, on, box, path, levels);
  return (
    <svg className="kl-wave" data-still={on ? undefined : ""} width={wide} height={high} viewBox={`0 0 ${String(wide)} ${String(high)}`} aria-hidden="true">
      <path ref={path} d={wavePath(levels ?? EMPTY, box)} strokeWidth={thick} />
    </svg>
  );
}
