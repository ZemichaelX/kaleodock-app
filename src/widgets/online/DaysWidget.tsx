import { Icon } from "../../design/Icon";
import { degrees, sky } from "../weather";
import type { DayRange } from "../weather";
import { Credit, Forecast, Line } from "./ForecastFrame";
import type { ForecastProps, Ready } from "./ForecastFrame";
import { week, wetDay } from "./forecast";
import { Chip } from "./parts";

const dayName = (day: DayRange, now: number, weekday: (date: Date) => string): string =>
  day.start <= now ? "Today" : weekday(new Date(day.start));

/** "Today, light rain, 60% chance of rain, 12° to 18°": what Narrator reads of a day. */
function dayWords(day: DayRange, name: string, fahrenheit: boolean): string {
  const rain = (day.chance ?? 0) >= 10 ? `${String(Math.round(day.chance ?? 0))}% chance of rain` : null;
  const range = `${degrees(day.min, fahrenheit)} to ${degrees(day.max, fahrenheit)}`;
  return [name, sky(day.symbol).words.toLowerCase(), rain, range].filter((part) => part !== null).join(", ");
}

function Large({ view, now, hour, old, words, head }: Ready) {
  const { fahrenheit } = view;
  const ahead = week(view, now, 6);
  const low = Math.min(...ahead.map((day) => day.min));
  const high = Math.max(...ahead.map((day) => day.max));
  const share = (value: number) => ((value - low) / (high - low || 1)) * 100;
  const coldest = [...ahead].sort((a, b) => a.min - b.min)[0];
  return (
    <div className="kd-on" data-size="L" data-gap="8">
      {head(<Chip icon="calendar">Five days</Chip>)}
      <span className="kd-on-week" role="list">
        {ahead.map((day) => (
          <span
            key={day.start}
            className="kd-on-day"
            role="listitem"
            aria-label={dayWords(day, dayName(day, now, words.weekday), fahrenheit)}
          >
            <span className="kd-w-title kd-on-day-name">{dayName(day, now, words.weekday)}</span>
            <Icon name={sky(day.symbol).icon} size={20} />
            <span className="kd-on-day-rain kd-w-caption">
              {(day.chance ?? 0) >= 10 && (
                <>
                  <Icon name="drop" size={12} />
                  {`${String(Math.round(day.chance ?? 0))}%`}
                </>
              )}
            </span>
            <span className="kd-w-label kd-on-day-low">{degrees(day.min, fahrenheit)}</span>
            <span className="kd-on-span">
              <span style={{ left: `${String(share(day.min))}%`, right: `${String(100 - share(day.max))}%` }} />
              {day.start <= now && <i style={{ left: `${String(share(hour.temperature ?? day.min))}%` }} />}
            </span>
            <span className="kd-w-title kd-on-day-high">{degrees(day.max, fahrenheit)}</span>
          </span>
        ))}
      </span>
      <Credit>
        <span className="kd-w-label">
          {old ??
          (coldest &&
            `Coldest ${coldest.start <= now ? "today" : `on ${words.longDay(new Date(coldest.start))}`}, ${degrees(coldest.min, fahrenheit)}`)}
        </span>
      </Credit>
    </div>
  );
}

function Face({ size, ready }: { size: "S" | "M" | "L"; ready: Ready }) {
  if (size === "L") return <Large {...ready} />;
  const { view, now, old, words, head } = ready;
  const ahead = week(view, now, 5);
  const rain = old ?? wetDay(ahead, now, words.longDay);
  if (size === "S") {
    // "Showers Wednesday, 60%" is too long here.
    const line = rain.length > 18 && !old ? wetDay(ahead, now, words.weekday) : rain;
    return (
      <div className="kd-on" data-size="S">
        {head()}
        <span className="kd-on-ahead">
          {ahead.slice(0, 3).map((day) => (
            <span key={day.start} className="kd-on-next">
              <span className="kd-w-label kd-on-quiet kd-on-day-short">{dayName(day, now, words.weekday)}</span>
              <Icon name={sky(day.symbol).icon} size={20} />
              <span className="kd-on-high-low">
                <span className="kd-w-title">{degrees(day.max, view.fahrenheit)}</span>
                <span className="kd-w-label kd-on-quiet">{degrees(day.min, view.fahrenheit)}</span>
              </span>
            </span>
          ))}
        </span>
        <Line icon={old ? "history" : "drop"}>{line}</Line>
      </div>
    );
  }
  return (
    <div className="kd-on" data-size="M">
      {head(<span className="kd-w-label kd-on-aside">{rain}</span>)}
      <span className="kd-on-hours">
        {ahead.map((day) => (
          <span key={day.start} className="kd-on-hour">
            <span className="kd-w-caption">{dayName(day, now, words.weekday)}</span>
            <Icon name={sky(day.symbol).icon} size={20} />
            <span className="kd-w-title">{degrees(day.max, view.fahrenheit)}</span>
            <span className="kd-w-label kd-on-quiet">{degrees(day.min, view.fahrenheit)}</span>
          </span>
        ))}
      </span>
    </div>
  );
}

/**
 * 5-day forecast (Figma 175:2032): highs and lows. S has today and two
 * more, M today and four more, L today and five more on one scale, with
 * the temperature now as a dot.
 */
export function DaysWidget(props: ForecastProps) {
  const small = props.size === "S";
  return (
    <Forecast
      {...props}
      name="5-day forecast"
      icon={small ? "calendar" : "map-pin"}
      sign="calendar"
      label={(city) => (small ? "Next days" : city)}
    >
      {(ready) => <Face size={props.size} ready={ready} />}
    </Forecast>
  );
}
