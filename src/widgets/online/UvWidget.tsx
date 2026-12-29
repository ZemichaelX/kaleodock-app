import { Bars, Credit, Forecast, Line } from "./ForecastFrame";
import type { ForecastProps, Ready } from "./ForecastFrame";
import { level, onGauge, uvDay } from "./forecast";
import type { UvDay } from "./forecast";
import { Chip } from "./parts";
import { letters } from "../local/figure";

const TONES = ["up", "warn", "down"] as const;

/** Low, moderate, and high and above, with a mark at the index now. */
function Gauge({ uv, large }: { uv: number; large?: boolean }) {
  const { part, share } = onGauge(uv);
  return (
    <span className="kd-on-uv-gauge" data-large={large ? "" : undefined} aria-hidden="true">
      {TONES.map((tone, index) => (
        <span key={tone} data-tone={tone}>
          {index === part && <i style={{ left: `${String(share * 100)}%` }} />}
        </span>
      ))}
    </span>
  );
}

function Hours({ day, height, every, ready }: { day: UvDay; height: number; every: number; ready: Ready }) {
  const time = (ms: number) => ready.words.time(new Date(ms));
  return (
    <>
      <Bars
        bars={day.hours.map(({ uv }) => uv / Math.max(1, day.peak))}
        peak={day.peak > 0 ? day.hours.findIndex(({ ms }) => ms === day.peakMs) : -1}
        height={height}
        words={`${day.name}: peak ${String(day.peak)} around ${time(day.peakMs)}`}
      />
      <span className="kd-on-ticks kd-w-caption" aria-hidden="true">
        {day.hours
          .filter((_, index) => index % every === 0)
          .map(({ ms }) => (
            <span key={ms}>{time(ms)}</span>
          ))}
      </span>
    </>
  );
}

function Face({ size, ready }: { size: "S" | "M" | "L"; ready: Ready }) {
  const { view, now, hour, place, old, words, head } = ready;
  const day = uvDay(view, now, place.longitude, words.weekday);
  if (typeof hour.uv !== "number" || !day) {
    return (
      <div className="kd-on" data-size={size}>
        {head()}
        <span className="kd-w-label kd-on-wrap">MET Norway has no UV index here right now.</span>
      </div>
    );
  }
  const uv = Math.round(hour.uv);
  const { word, tone, advice } = level(hour.uv);
  const peakAt = words.time(new Date(day.peakMs));
  if (size === "S") {
    const peaks = `Peaks at ${String(day.peak)} around ${peakAt}`;
    return (
      <div className="kd-on" data-size="S" data-gap="8">
        {head()}
        <span className="kd-on-uv-now">
          <span className="kd-w-display-l">{uv}</span>
          <span>
            <span className="kd-w-title">{word}</span>
            <span className="kd-w-caption kd-on-quiet">right now</span>
          </span>
        </span>
        <span className="kd-on-meter">
          <Gauge uv={hour.uv} />
          <span className="kd-w-label kd-on-quiet kd-on-clip">
            {old ?? (letters(peaks) > (/\p{Nd}$/u.test(peakAt) ? 23 : 22) ? `Peak ${String(day.peak)} at ${peakAt}` : peaks)}
          </span>
        </span>
      </div>
    );
  }
  if (size === "M") {
    return (
      <div className="kd-on" data-size="M">
        {head(old && <span className="kd-w-label kd-on-aside">{old}</span>)}
        <span className="kd-on-uv-m">
          <span className="kd-on-number">
            <span className="kd-w-display-l">{uv}</span>
            <span className="kd-w-label kd-on-quiet">{`${word} right now`}</span>
          </span>
          <span className="kd-on-uv-chart">
            <span className="kd-on-foot">
              <span className="kd-w-title">{day.name}</span>
              <Chip dot>{`Peak ${String(day.peak)}`}</Chip>
            </span>
            <Hours day={day} height={44} every={4} ready={ready} />
          </span>
        </span>
      </div>
    );
  }
  const when = day.name === "Today" || day.name === "Tomorrow" ? day.name.toLowerCase() : `on ${day.name}`;
  return (
    <div className="kd-on" data-size="L">
      {head(
        <Chip dot tone={tone}>
          {word}
        </Chip>,
      )}
      <span className="kd-on-uv-l">
        <span className="kd-on-uv-now">
          <span className="kd-w-display-xl">{uv}</span>
          <span>
            <span className="kd-w-title">Right now</span>
            <span className="kd-w-label kd-on-quiet">{hour.uv === 0 ? "The sun is down" : advice}</span>
          </span>
        </span>
        <span className="kd-on-meter">
          <Gauge uv={hour.uv} large />
          <span className="kd-on-uv-names kd-w-caption" aria-hidden="true">
            <span>Low</span>
            <span>Moderate</span>
            <span>High and above</span>
          </span>
        </span>
        <span className="kd-on-meter">
          <span className="kd-on-foot">
            <span className="kd-w-title">{day.name}</span>
            <span className="kd-w-label kd-on-quiet">{`Peak ${String(day.peak)} around ${peakAt}`}</span>
          </span>
          <Hours day={day} height={40} every={2} ready={ready} />
        </span>
      </span>
      <Line icon="sun">
        {day.strong
          ? `3 or higher from ${words.time(new Date(day.strong.from))} to ${words.time(new Date(day.strong.to))} ${when}`
          : `Stays low all day ${when}, peak ${String(day.peak)}`}
      </Line>
      <Credit>{old ?? "For a clear sky"}</Credit>
    </div>
  );
}

/**
 * UV index (Figma 176:1471): the index now, and the hours around the next
 * peak, today's or tomorrow's. MET gives it for a clear sky.
 */
export function UvWidget(props: ForecastProps) {
  return (
    <Forecast
      {...props}
      name="UV index"
      icon="sun"
      label={(city) => (props.size === "L" ? `UV index, ${city}` : "UV index")}
    >
      {(ready) => <Face size={props.size} ready={ready} />}
    </Forecast>
  );
}
