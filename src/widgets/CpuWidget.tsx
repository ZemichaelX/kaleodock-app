import { useMemo } from "react";
import type { CSSProperties } from "react";
import { Icon } from "../design/Icon";
import type { CpuView, WidgetSize } from "../ipc/bindings";
import { localesOf } from "../tray/clock";
import { useReading } from "./useReading";

/** Readings the sparkline has room for (a minute, one every 2 s). */
export const HISTORY = 30;

interface CpuWidgetProps {
  size: WidgetSize;
  locale: string;
  /** The processor now; `apps` asks for the busiest app too. */
  read: (apps: boolean) => Promise<CpuView | null>;
  /** For tests and the design shots: a fixed reading. */
  reading?: CpuView;
}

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

function Sparkline({ history, height }: { history: readonly number[]; height: number }) {
  const { line, area } = sparkline(history, height);
  return (
    <svg
      className="kd-spark"
      viewBox={`0 0 100 ${String(height)}`}
      preserveAspectRatio="none"
      height={height}
      aria-hidden="true"
    >
      <path d={area} className="kd-spark-area" />
      <path d={line} className="kd-spark-line" vectorEffect="non-scaling-stroke" />
    </svg>
  );
}

/** A label, its value, and a thin bar under them (Figma 64:703). A long `name` before the value is shortened, the value never. */
function Meter({ label, name, value, share }: { label: string; name?: string | undefined; value: string; share: number }) {
  return (
    <div className="kd-cpu-meter">
      <span className="kd-cpu-meter-text">
        <span className="kd-w-label">{label}</span>
        <span className="kd-cpu-meter-value kd-w-title" title={name}>
          {name === undefined ? null : <span>{name}</span>}
          <span>{value}</span>
        </span>
      </span>
      <span className="kd-cpu-meter-track" aria-hidden="true">
        <span style={{ "--kd-share": Math.min(1, Math.max(0, share)) } as CSSProperties} />
      </span>
    </div>
  );
}

function useFigures(locale: string) {
  return useMemo(() => {
    const one = new Intl.NumberFormat(localesOf(locale), { minimumFractionDigits: 1, maximumFractionDigits: 1 });
    const whole = new Intl.NumberFormat(localesOf(locale), { maximumFractionDigits: 0 });
    return {
      /** "3.6 GHz", or nothing when Windows doesn't say. */
      speed: (mhz: number | null) => (mhz ? `${one.format(mhz / 1000)} GHz` : ""),
      /** "9.8 of 16 GB", "212 of 512 GB"; `short` leaves out a total of four figures, which M has no room for. */
      memory: (view: CpuView, short: boolean) => {
        const used = (view.memoryInUseMb >= 100 * 1024 ? whole : one).format(view.memoryInUseMb / 1024);
        const total = Math.round(view.memoryInstalledMb / 1024);
        return short && total >= 1000 ? `${used} GB` : `${used} of ${whole.format(total)} GB`;
      },
    };
  }, [locale]);
}

function Heading({ detail }: { detail: string }) {
  return (
    <span className="kd-cpu-head">
      <span className="kd-mem-title kd-w-label">
        <Icon name="cpu" size={16} />
        <span>CPU</span>
      </span>
      <span className="kd-w-label">{detail}</span>
    </span>
  );
}

/** One bar per core, the busiest one's label in primary ink (Figma 78:3168). */
function Cores({ view }: { view: CpuView }) {
  const per = Math.max(1, view.coresPerBar);
  // From 100 cores up two bars are as narrow as one label.
  const named = view.coreCount >= 100 ? 2 : 1;
  const busiest = view.peak ? Math.floor((view.peak.core - 1) / per) : -1;
  return (
    <div className="kd-cpu-cores" aria-hidden="true">
      {view.cores.map((load, index) => (
        <span key={index * per} className="kd-cpu-core" data-peak={index === busiest ? "" : undefined}>
          <span className="kd-cpu-core-track">
            <span style={{ "--kd-share": load / 100 } as CSSProperties} />
          </span>
          <span className="kd-w-caption">{index % named === 0 ? String(index * per + 1) : "\u00a0"}</span>
        </span>
      ))}
    </div>
  );
}

/** Widgets sharing a reading: the busiest app if any of them shows it. */
const either = (a: boolean, b: boolean): boolean => a || b;

/**
 * CPU (Figma 64:1362): the processor's load with a sparkline of the last
 * minute. M adds memory, the GPU and the busiest app; L adds a bar per
 * core. Read from Windows' performance counters on the PC, every two
 * seconds while it can be seen.
 */
export function CpuWidget({ size, locale, read, reading: fixed }: CpuWidgetProps) {
  const apps = size !== "S";
  const view = useReading(read, apps, either, fixed);
  const { speed, memory } = useFigures(locale);
  const waiting = view ? undefined : "";
  const percent = view ? `${String(view.percent)}%` : "";
  const history = view?.history ?? [];
  const gpu = view?.gpu ?? null;
  const gpuMeter = <Meter label="GPU" value={!view ? "" : gpu === null ? "Not reported" : `${String(gpu)}%`} share={(gpu ?? 0) / 100} />;
  const memoryMeter = (
    <Meter label="Memory" value={view ? memory(view, size === "M") : ""} share={(view?.memoryPercent ?? 0) / 100} />
  );

  if (size === "S") {
    return (
      <div className="kd-cpu kd-cpu-s" data-waiting={waiting}>
        <Heading detail={speed(view?.mhz ?? null)} />
        <span className="kd-cpu-figure">
          <span className="kd-w-display-l">{percent}</span>
        </span>
        <Sparkline history={history} height={36} />
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kd-cpu kd-cpu-m" data-waiting={waiting}>
        <Heading detail="" />
        <div className="kd-cpu-m-body">
          <span className="kd-cpu-m-load">
            <span className="kd-w-display-l">{percent}</span>
            <Sparkline history={history} height={36} />
          </span>
          <span className="kd-cpu-meters">
            {memoryMeter}
            {gpuMeter}
            <Meter
              label="Top app"
              name={view?.top?.name}
              value={view?.top ? `${String(view.top.percent)}%` : ""}
              share={(view?.top?.percent ?? 0) / 100}
            />
          </span>
        </div>
      </div>
    );
  }

  const cores = view ? `${String(view.coreCount)} ${view.coreCount === 1 ? "core" : "cores"}` : "";
  const detail = [cores, speed(view?.mhz ?? null)].filter(Boolean).join(", ");
  return (
    <div className="kd-cpu kd-cpu-l" data-waiting={waiting}>
      <Heading detail={detail} />
      <div className="kd-cpu-l-body">
        <span className="kd-cpu-l-load">
          <span className="kd-w-display-xl">{percent}</span>
          {view?.top ? (
            <span className="kd-chip kd-w-label kd-cpu-top" title={view.top.name}>
              <span>{`Top: ${view.top.name}`}</span>
              <span>{`${String(view.top.percent)}%`}</span>
            </span>
          ) : null}
        </span>
        <Sparkline history={history} height={52} />
        <div className="kd-cpu-per-core">
          <span className="kd-cpu-per-core-head kd-w-label">
            <span>{view && view.coresPerBar > 1 ? `Per core, ${String(view.coresPerBar)} a bar` : "Per core"}</span>
            <span>{view?.peak ? `Peak ${String(view.peak.percent)}%, core ${String(view.peak.core)}` : ""}</span>
          </span>
          {view ? <Cores view={view} /> : null}
        </div>
        {memoryMeter}
      </div>
      {gpuMeter}
    </div>
  );
}
