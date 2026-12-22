import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { BatteryLog } from "./capacity";
import { batteryLog, useCapacity, wattText, wearOf } from "./capacity";
import { drawn } from "./chart";
import type { Capacity, LocalCore } from "./core";
import { Chart, Chip, Head, Well } from "./parts";
import { useStore } from "./store";
import { useTick } from "./ticker";
import { MINUTE, written } from "./when";

const WEEK = 7 * 24 * 60 * MINUTE;

interface BatteryHealthWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readCapacity">;
  /** For tests and the design shots. */
  capacity?: { battery: Capacity | null };
  log?: BatteryLog;
  now?: number;
}

/**
 * Battery health (Figma 106:3252): how much of its first capacity the
 * battery still holds. L draws the last year from what the widget itself
 * noted once a week.
 */
export function BatteryHealthWidget({ id, size, calendar, core, capacity: fixed, log: fixedLog, now: fixedNow }: BatteryHealthWidgetProps) {
  const now = useTick("minute", fixedNow);
  const read = useCapacity(core, id, fixed);
  const [log] = useStore(batteryLog, 0, fixedLog);
  const battery = read?.battery;
  const { locale } = calendar;
  const title = "Battery health";

  if (!battery) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="battery-full" title={title} />
        {read ? <span className="kd-w-label kl-say">Windows finds no battery in this PC.</span> : null}
      </div>
    );
  }

  const { health, sizes } = battery;
  const { word, state } = wearOf(health);
  const chip = <Chip state={state}>{word}</Chip>;
  const figure = `${String(health)}%`;
  const cycles = battery.cycles === null ? "–" : String(battery.cycles);

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="battery-full" title={title} />
        <span className="kl-stack kl-lower">
          <span className="kd-w-display-l kl-digits">{figure}</span>
          <span className="kd-w-label">of design capacity</span>
        </span>
        <span className="kl-foot">{chip}</span>
      </div>
    );
  }

  const figures = [
    ["Charge cycles", "Cycles", cycles],
    ["Full charge", "Full", wattText(locale, sizes?.full)],
    ["Design capacity", "Design", wattText(locale, sizes?.designed)],
  ] as const;

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="battery-full" title={title} />
        <span className="kl-body kl-health">
          <span className="kl-stack kl-gap-8">
            <span className="kd-w-display-l kl-digits">{figure}</span>
            {chip}
          </span>
          <span className="kl-stack kl-gap-8 kl-grow">
            {figures.map(([name, , value]) => (
              <span key={name} className="kl-between kl-fill">
                <span className="kd-w-label">{name}</span>
                <span className="kd-w-title kl-digits">{value}</span>
              </span>
            ))}
          </span>
        </span>
      </div>
    );
  }

  const history = log.map((one) => ({ ago: Math.max(0, now - one.at), value: one.health }));
  // One week makes the first line.
  const first = history.find(({ ago }) => ago >= WEEK);
  // The year up to now, ending on what the battery holds today.
  const points = [...history, { ago: 0, value: health }];
  const low = Math.min(...points.map(({ value }) => value)) - 5;
  return (
    <div className="kl" data-size="L">
      <Head icon="battery-full" title={title}>
        {chip}
      </Head>
      <span className="kl-body">
        <span className="kl-time kl-gap-8">
          <span className="kd-w-display-xl kl-digits">{figure}</span>
          <span className="kd-w-label">of design capacity</span>
        </span>
        {first ? (
          <Chart {...drawn(points, first.ago, low, 100, 60)} height={60} from={written(locale, { month: "short", year: "numeric" }, now - first.ago)} />
        ) : (
          <span className="kd-w-label kl-say">A chart of its health starts here after a week.</span>
        )}
        <span className="kl-figures">
          {figures.map(([, name, value]) => (
            <Well key={name}>
              <span className="kd-w-label">{name}</span>
              <span className="kd-w-display-s kl-digits">{value}</span>
            </Well>
          ))}
        </span>
      </span>
      {first ? <span className="kl-foot kd-w-caption">{`Noted once a week since ${written(locale, { day: "numeric", month: "short", year: "numeric" }, now - first.ago)}`}</span> : null}
    </div>
  );
}
