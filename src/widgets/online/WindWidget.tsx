import type { WidgetSize } from "../../ipc/bindings";
import { Credit, Forecast } from "./ForecastFrame";
import type { ForecastProps, Ready } from "./ForecastFrame";
import { beaufort, compass, pace, paceUnit, strongest } from "./forecast";
import { Figure, Stat } from "./obs";
import { Chip } from "./parts";

/** Figma's dials: across, the arrow's line, its head and its tail, and how far each end is from the middle. */
const DIALS = {
  S: { across: 48, rim: 1.5, line: 2, head: 10, tail: 3, reach: 15 },
  M: { across: 88, rim: 1.5, line: 3.2, head: 14, tail: 2.6, reach: 24.2 },
  L: { across: 120, rim: 1.9, line: 4.4, head: 19.2, tail: 3.6, reach: 33 },
} as const;

const LETTERS = [
  ["N", 0, -1],
  ["E", 1, 0],
  ["S", 0, 1],
  ["W", -1, 0],
] as const;

/** The dial: an arrow that points where the wind goes, or none when it is calm. */
function Dial({ size, from, words }: { size: WidgetSize; from: number | null; words: string }) {
  const { across, rim, line, head, tail, reach: whole } = DIALS[size];
  // Pointing at a letter, the arrow stops short of it.
  const aside = from === null ? 0 : Math.abs(((from + 45) % 90) - 45);
  const reach = size !== "S" && aside < 20 ? whole * 0.82 : whole;
  const middle = across / 2;
  const letters = middle * 0.62;
  return (
    <svg
      className="kd-on-dial"
      width={across}
      height={across}
      viewBox={`0 0 ${String(across)} ${String(across)}`}
      role="img"
      aria-label={words}
    >
      <circle className="kd-on-dial-rim" cx={middle} cy={middle} r={middle - rim / 2} strokeWidth={rim} />
      {size !== "S" &&
        [30, 60, 120, 150, 210, 240, 300, 330].map((turn) => (
          <path
            key={turn}
            className="kd-on-dial-tick"
            d={`M${String(middle)},${(across * 0.0535).toFixed(1)}v${(across * 0.04).toFixed(1)}`}
            transform={`rotate(${String(turn)} ${String(middle)} ${String(middle)})`}
          />
        ))}
      {size !== "S" &&
        LETTERS.map(([letter, x, y]) => (
          <text
            key={letter}
            className={size === "L" ? "kd-w-label" : "kd-w-caption"}
            data-north={letter === "N" ? "" : undefined}
            x={middle + x * letters}
            y={middle + y * letters}
            dy="0.35em"
            textAnchor="middle"
          >
            {letter}
          </text>
        ))}
      {from !== null && (
        <g className="kd-on-dial-arrow" transform={`translate(${String(middle)} ${String(middle)}) rotate(${String(from)})`}>
          <path d={`M0,${String(-reach)}V${String(reach - head * 0.7)}`} strokeWidth={line} />
          <path d={`M0,${String(reach)}L${String(-head / 2)},${String(reach - head)}H${String(head / 2)}Z`} />
          <circle cy={-reach} r={tail} />
        </g>
      )}
    </svg>
  );
}

function Face({ size, ready }: { size: WidgetSize; ready: Ready }) {
  const { view, now, hour, old, head } = ready;
  if (typeof hour.wind !== "number") {
    return (
      <div className="kd-on" data-size={size}>
        {head()}
        <span className="kd-w-label kd-on-wrap">MET Norway has no wind forecast here right now.</span>
      </div>
    );
  }
  const unit = paceUnit(view.mph);
  const say = (wind: number) => `${String(pace(wind, view.mph))} ${unit}`;
  const speed = pace(hour.wind, view.mph);
  const from = speed > 0 ? (hour.windFrom ?? null) : null;
  const point = from === null ? null : compass(from);
  const where = point ? `From the ${point.long}` : speed > 0 ? "Direction not known" : "Calm";
  const gust = typeof hour.gust === "number" ? say(hour.gust) : null;
  const most = strongest(view, now, 0);
  const tomorrow = strongest(view, now, 1);
  const dial = <Dial size={size} from={from} words={`${where}, ${say(hour.wind)}`} />;
  if (size === "S") {
    return (
      <div className="kd-on" data-size="S" data-gap="8">
        {head()}
        <span className="kd-on-wind-s">
          <Figure value={String(speed)} unit={unit} />
          {dial}
        </span>
        <span className="kd-w-label kd-on-quiet kd-on-clip">
          {old ?? (point && gust ? `${point.short}, gusts ${gust}` : where)}
        </span>
      </div>
    );
  }
  if (size === "M") {
    return (
      <div className="kd-on" data-size="M" data-gap="12">
        {head(old && <span className="kd-w-label kd-on-aside">{old}</span>)}
        <span className="kd-on-wind-m">
          {dial}
          <span className="kd-on-number">
            <Figure value={String(speed)} unit={unit} />
            <span className="kd-w-label kd-on-quiet">{where}</span>
            <span className="kd-w-label">
              {gust ? `Gusts up to ${gust}` : most !== null && `Up to ${say(most)} today`}
            </span>
          </span>
        </span>
      </div>
    );
  }
  return (
    <div className="kd-on" data-size="L">
      {head(<Chip icon="wind">{beaufort(hour.wind)}</Chip>)}
      <span className="kd-on-stack">
        <span className="kd-on-wind-m">
          {dial}
          <span className="kd-on-number">
            <Figure value={String(speed)} unit={unit} big />
            <span className="kd-w-label kd-on-quiet">{where}</span>
          </span>
        </span>
        <span className="kd-on-stats">
          {gust ? <Stat label="Gusts" value={gust} /> : most !== null && <Stat label="Most today" value={say(most)} />}
          {tomorrow !== null && <Stat label="Tomorrow" value={say(tomorrow)} />}
          <Stat label="Direction" value={point?.short ?? (speed > 0 ? "Not known" : "None")} />
        </span>
      </span>
      <Credit>{old}</Credit>
    </div>
  );
}

/**
 * Wind (Figma 176:2213): how hard it blows and where from. The arrow
 * points the way the wind goes. MET seldom gives gusts outside the Nordic
 * countries; the day's strongest wind stands in for them.
 */
export function WindWidget(props: ForecastProps) {
  return (
    <Forecast
      {...props}
      name="Wind"
      icon="wind"
      iconSize={props.size === "M" ? 16 : 20}
      label={(city) => (props.size === "L" ? `Wind, ${city}` : "Wind")}
    >
      {(ready) => <Face size={props.size} ready={ready} />}
    </Forecast>
  );
}
