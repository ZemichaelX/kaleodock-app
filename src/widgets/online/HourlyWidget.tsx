import { Icon } from "../../design/Icon";
import type { WeatherHour } from "../../ipc/bindings";
import { degrees, sky, upcoming } from "../weather";
import { Bars, Credit, Forecast, Line } from "./ForecastFrame";
import type { ForecastProps, Ready } from "./ForecastFrame";
import { curvePath } from "./StarsWidget";
import { at, nextRain, rainBars } from "./forecast";
import { Chip } from "./parts";

/** An even night should look even: the curve spans this many degrees Celsius at least. */
const LEAST = 4;

const temperature = (hour: WeatherHour, fahrenheit: boolean) => degrees(hour.temperature ?? 0, fahrenheit);

function Large({ view, now, old, words, head }: Ready) {
  const { fahrenheit } = view;
  const hours = upcoming(view, now, 12);
  const shown = hours.slice(0, 11);
  const columns = shown.filter((_, index) => index % 2 === 0);
  const rain = rainBars(hours, words.time, words.locale);
  const night = shown.map((hour) => /_(night|polartwilight)$/.test(hour.symbol));
  const dark = night[0] === true && night.filter(Boolean).length > night.length / 2;
  const lowest = shown.length > 0 ? Math.min(...shown.map((hour) => hour.temperature ?? 0)) : 0;
  const highest = shown.length > 0 ? Math.max(...shown.map((hour) => hour.temperature ?? 0)) : 0;
  const { line, area } = curvePath(
    shown.map((hour) => hour.temperature ?? 0),
    258,
    96,
    LEAST,
  );
  return (
    <div className="kd-on" data-size="L" data-gap="12">
      {head(<Chip icon={dark ? "moon" : "sun"}>{dark ? "Overnight" : "Next 10 hours"}</Chip>)}
      <svg
        className="kd-on-curve kd-on-curve-mid"
        width={258}
        height={96}
        viewBox="0 0 258 96"
        role="img"
        aria-label={`Between ${degrees(lowest, fahrenheit)} and ${degrees(highest, fahrenheit)} in the next 10 hours`}
      >
        <path className="kd-on-curve-area" d={area} />
        <path className="kd-on-curve-line" d={line} />
      </svg>
      <span className="kd-on-hours">
        {columns.map((hour) => (
          <span key={hour.timeMs} className="kd-on-hour">
            <span className="kd-w-title">{temperature(hour, fahrenheit)}</span>
            <Icon name={sky(hour.symbol).icon} size={20} />
            <span className="kd-w-caption">{words.time(new Date(at(hour)))}</span>
          </span>
        ))}
      </span>
      <span className="kd-on-meter">
        <span className="kd-on-foot kd-w-label kd-on-quiet">
          <span className="kd-on-line">
            <Icon name="drop" size={16} />
            {rain.label}
          </span>
          <span className="kd-on-clip">{rain.words}</span>
        </span>
        <Bars bars={rain.bars} peak={rain.peak} height={32} words={`${rain.label}. ${rain.words}`} />
      </span>
      <Credit>{old}</Credit>
    </div>
  );
}

function Face({ size, ready }: { size: "S" | "M" | "L"; ready: Ready }) {
  if (size === "L") return <Large {...ready} />;
  const { view, now, old, words, head } = ready;
  const rain = old ?? nextRain(view, now, words.time);
  if (size === "S") {
    return (
      <div className="kd-on" data-size="S">
        {head()}
        <span className="kd-on-ahead">
          {upcoming(view, now, 3).map((hour) => (
            <span key={hour.timeMs} className="kd-on-next">
              <span className="kd-w-label kd-on-quiet">{words.time(new Date(at(hour)))}</span>
              <Icon name={sky(hour.symbol).icon} size={20} />
              <span className="kd-w-title">{temperature(hour, view.fahrenheit)}</span>
            </span>
          ))}
        </span>
        <Line icon={old ? "history" : "drop"}>{rain}</Line>
      </div>
    );
  }
  return (
    <div className="kd-on" data-size="M">
      {head(<span className="kd-w-label kd-on-aside">{rain}</span>)}
      <span className="kd-on-hours">
        {upcoming(view, now, 6).map((hour) => (
          <span key={hour.timeMs} className="kd-on-hour">
            <span className="kd-w-caption">{words.time(new Date(at(hour)))}</span>
            <Icon name={sky(hour.symbol).icon} size={20} />
            <span className="kd-w-title">{temperature(hour, view.fahrenheit)}</span>
            {typeof hour.chance === "number" && (
              <span className="kd-w-caption kd-on-wet">{`${String(Math.round(hour.chance))}%`}</span>
            )}
          </span>
        ))}
      </span>
    </div>
  );
}

/**
 * Hourly forecast (Figma 175:986): the hours after this one. S lists
 * three, M shows six with their chance of rain, L draws ten hours as a
 * curve, over twelve of rain.
 */
export function HourlyWidget(props: ForecastProps) {
  const small = props.size === "S";
  return (
    <Forecast
      {...props}
      name="Hourly forecast"
      icon={small ? "clock" : "map-pin"}
      sign="clock"
      label={(city) => (small ? "Next 3 hours" : city)}
    >
      {(ready) => <Face size={props.size} ready={ready} />}
    </Forecast>
  );
}
