import { useEffect, useMemo, useState } from "react";
import type { CSSProperties } from "react";
import { Icon } from "../design/Icon";
import type { MemoryApp, MemoryView, WidgetSize } from "../ipc/bindings";
import { localesOf } from "../tray/clock";

/** How often a Memory widget reads again while it can be seen, ms. */
export const READ_EVERY = 2000;

interface MemoryWidgetProps {
  size: WidgetSize;
  locale: string;
  /** The PC's memory now, with up to `apps` apps holding the most. */
  read: (apps: number) => Promise<MemoryView | null>;
  /** For tests and the design shots: a fixed reading. */
  reading?: MemoryView;
}

/** How full memory is, for the L widget's chip. */
export function fullness(percent: number): { label: string; state: "ok" | "warn" | "low" } {
  if (percent >= 85) return { label: "Almost full", state: "low" };
  if (percent >= 70) return { label: "Getting full", state: "warn" };
  return { label: "Plenty free", state: "ok" };
}

/** Reads now, then every READ_EVERY while the page can be seen. */
function useReading(read: MemoryWidgetProps["read"], apps: number, fixed: MemoryView | undefined) {
  const [reading, setReading] = useState<MemoryView | null>(null);
  useEffect(() => {
    if (fixed) return;
    let timer: number | undefined;
    let live = true;
    const next = () => {
      window.clearTimeout(timer);
      timer = undefined;
      if (document.visibilityState !== "visible") return;
      void read(apps)
        .then((view) => {
          if (live && view) setReading(view);
        })
        .finally(() => {
          if (live && timer === undefined && document.visibilityState === "visible") {
            timer = window.setTimeout(next, READ_EVERY);
          }
        });
    };
    next();
    document.addEventListener("visibilitychange", next);
    return () => {
      live = false;
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", next);
    };
  }, [read, apps, fixed]);
  return fixed ?? reading;
}

/** GB with one decimal, in the regional format: "9.8". */
function useFigures(locale: string) {
  return useMemo(() => {
    const one = new Intl.NumberFormat(localesOf(locale), { minimumFractionDigits: 1, maximumFractionDigits: 1 });
    const whole = new Intl.NumberFormat(localesOf(locale), { maximumFractionDigits: 0 });
    return {
      gb: (mb: number) => one.format(mb / 1024),
      /** What is fitted: "16 GB". */
      fitted: (mb: number) => `${whole.format(Math.round(mb / 1024))} GB`,
      /** An app's share: "2.4 GB", or "820 MB" under a gigabyte. */
      amount: (mb: number) => (mb >= 1024 ? `${one.format(mb / 1024)} GB` : `${whole.format(mb)} MB`),
    };
  }, [locale]);
}

/** Share of the total, 0 to 1. */
function share(part: number, total: number): number {
  return total > 0 ? Math.min(1, Math.max(0, part / total)) : 0;
}

/** In use, cached, free: one bar split three ways (Figma 210:717). */
function SplitBar({ view }: { view: MemoryView | null }) {
  const total = view?.totalMb ?? 0;
  const style = (part: number) => ({ "--kd-share": share(part, total) }) as CSSProperties;
  return (
    <div className="kd-mem-bar" aria-hidden="true">
      <span data-part="use" style={style(view?.inUseMb ?? 0)} />
      <span data-part="cache" style={style(view?.cachedMb ?? 0)} />
      <span data-part="free" />
    </div>
  );
}

function Legend({ view, gb }: { view: MemoryView | null; gb: (mb: number) => string }) {
  return (
    <div className="kd-mem-legend kd-w-caption">
      <span>
        <span className="kd-mem-dot" data-part="use" />
        {`In use ${view ? gb(view.inUseMb) : ""}`}
      </span>
      <span>
        <span className="kd-mem-dot" data-part="cache" />
        {`Cached ${view ? gb(view.cachedMb) : ""}`}
      </span>
      <span>
        <span className="kd-mem-dot" data-part="free" />
        {`Free ${view ? gb(view.freeMb) : ""}`}
      </span>
    </div>
  );
}

function AppRow({ app, inUse, amount }: { app: MemoryApp; inUse: number; amount: (mb: number) => string }) {
  return (
    <div className="kd-mem-app" role="listitem">
      <span className="kd-mem-app-name">
        {app.icon ? <img src={app.icon} alt="" width={18} height={18} /> : <span className="kd-mem-app-blank" />}
        <span className="kd-w-label">{app.name}</span>
      </span>
      <span className="kd-mem-app-track" aria-hidden="true">
        <span style={{ "--kd-share": share(app.mb, inUse) } as CSSProperties} />
      </span>
      <span className="kd-w-label kd-mem-app-amount">{amount(app.mb)}</span>
    </div>
  );
}

function Heading({ text }: { text: string }) {
  return (
    <span className="kd-mem-title kd-w-label">
      <Icon name="memory" size={16} />
      <span>{text}</span>
    </span>
  );
}

/**
 * Memory (Figma 210:1435): how much is in use, cached and free. S is the
 * amount in use, M splits it into a bar, L adds the apps using the most.
 * Read from Windows on the PC, every two seconds while it can be seen.
 */
export function MemoryWidget({ size, locale, read, reading: fixed }: MemoryWidgetProps) {
  const view = useReading(read, size === "L" ? 3 : 0, fixed);
  const { gb, fitted, amount } = useFigures(locale);
  const waiting = view ? undefined : "";
  const fittedText = view ? fitted(view.installedMb) : "";
  const percent = view ? `${String(view.percent)}%` : "";

  if (size === "S") {
    return (
      <div className="kd-mem kd-mem-s" data-waiting={waiting}>
        <Heading text="Memory" />
        <span className="kd-mem-figure">
          <span className="kd-w-display-l">{view ? gb(view.inUseMb) : ""}</span>
          <span className="kd-w-title">GB</span>
        </span>
        <span className="kd-mem-foot">
          <SplitBar view={view} />
          <span className="kd-w-label">{view ? `${percent} of ${fittedText} in use` : ""}</span>
        </span>
      </div>
    );
  }

  const figure = (
    <span className="kd-mem-figure">
      <span className={size === "L" ? "kd-w-display-xl" : "kd-w-display-l"}>{percent}</span>
      <span className="kd-w-title kd-mem-in-use">{view ? `${gb(view.inUseMb)} GB in use` : ""}</span>
    </span>
  );
  const split = (
    <span className="kd-mem-foot">
      <SplitBar view={view} />
      <Legend view={view} gb={gb} />
    </span>
  );

  if (size === "M") {
    return (
      <div className="kd-mem kd-mem-m" data-waiting={waiting}>
        <span className="kd-mem-head">
          <Heading text="Memory" />
          <span className="kd-w-label">{fittedText}</span>
        </span>
        {figure}
        {split}
      </div>
    );
  }

  const state = fullness(view?.percent ?? 0);
  return (
    <div className="kd-mem kd-mem-l" data-waiting={waiting}>
      <span className="kd-mem-head">
        <Heading text={view ? `Memory, ${fittedText}` : "Memory"} />
        {view ? (
          <span className="kd-chip kd-w-label" data-state={state.state}>
            <span className="kd-chip-dot" />
            {state.label}
          </span>
        ) : null}
      </span>
      <div className="kd-mem-body">
        {figure}
        {split}
        <div className="kd-mem-apps">
          <span className="kd-w-label">Using the most</span>
          <div role="list" aria-label="Apps using the most memory">
            {(view?.apps ?? []).map((app) => (
              <AppRow key={app.name} app={app} inUse={view?.inUseMb ?? 0} amount={amount} />
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
