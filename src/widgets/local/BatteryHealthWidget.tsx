import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { useCapacity, wattText, wearOf } from "./capacity";
import { drawn } from "./chart";
import type { Capacity, LocalCore } from "./core";
import { Chart, Chip, Head, Well } from "./parts";
import { useTick } from "./ticker";
import { dayMonth, written } from "./when";

interface BatteryHealthWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readCapacity">;
  /** For tests and the design shots. */
  capacity?: { battery: Capacity | null };
  now?: number;
}

/**
 * Battery health (Figma 106:3252): how much of its first capacity the
 * battery still holds. M and L take the capacities and the last year from
 * the battery report Windows keeps by itself.
 */
export function BatteryHealthWidget({ size, calendar, core, capacity: fixed, now: fixedNow }: BatteryHealthWidgetProps) {
  const now = useTick("minute", fixedNow);
  const read = useCapacity(core, size !== "S", fixed);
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

  const { health, report } = battery;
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
    ["Full charge", "Full", wattText(locale, report?.full)],
    ["Design capacity", "Design", wattText(locale, report?.designed)],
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

  const history = (report?.history ?? []).map((one) => ({ ago: Math.max(0, now - one.at), value: one.health }));
  const [first] = history;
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
        ) : report ? (
          <span className="kd-w-label kl-say">Windows has no history of it yet.</span>
        ) : null}
        <span className="kl-figures">
          {figures.map(([, name, value]) => (
            <Well key={name}>
              <span className="kd-w-label">{name}</span>
              <span className="kd-w-display-s kl-digits">{value}</span>
            </Well>
          ))}
        </span>
      </span>
      {report ? <span className="kl-foot kd-w-caption">{`From the Windows battery report, ${dayMonth(locale, report.at)}`}</span> : null}
    </div>
  );
}
