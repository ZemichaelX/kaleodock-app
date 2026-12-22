import { useCallback, useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { Picker } from "./Picker";
import type { Home } from "./home";
import { homeChoices, useHome } from "./home";
import { Chip, Head, TextButton, Time, Trio } from "./parts";
import type { CitySearch } from "./spots";
import type { DayLight } from "./sunday";
import { dayLength, lightOn, nextSun } from "./sunday";
import { useTick } from "./ticker";
import { DAY, midnight, spanText, timeParts, timeText, untilMinute } from "./when";

interface SunWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  search: CitySearch;
  takeKeyboard: () => void;
  /** For tests and the design shots. */
  home?: Home;
  now?: number;
}

/**
 * The sun's height over the day, midnight to midnight (Figma 171:1098): the
 * part above the horizon in the accent, the rest dotted, and a dot now.
 */
function Path({ light, now, width, height, stroke, dot }: { light: DayLight; now: number; width: number; height: number; stroke: number; dot: number }) {
  if (light.sun.kind !== "day") return null;
  const start = midnight(now);
  const { rise, set } = light.sun;
  const noon = (rise + set) / 2;
  // Room for the now dot at the top and the bottom.
  const pad = dot / 2 + 0.5;
  const x = (ms: number) => ((ms - start) / DAY) * width;
  const y = (ms: number) => pad + ((1 - Math.cos((2 * Math.PI * (ms - noon)) / DAY)) / 2) * (height - 2 * pad);
  const line = (from: number, to: number) =>
    Array.from({ length: 49 }, (_, step) => {
      const ms = from + ((to - from) * step) / 48;
      return `${step === 0 ? "M" : "L"}${x(ms).toFixed(2)} ${y(ms).toFixed(2)}`;
    }).join("");
  const level = y(rise);
  const [from, to] = [Math.max(start, rise), Math.min(start + DAY, set)];
  const day = line(from, to);
  return (
    <svg className="kl-sun-path" width={width} height={height} viewBox={`0 0 ${String(width)} ${String(height)}`} aria-hidden="true">
      <path className="kl-sun-fill" d={`${day}L${x(to).toFixed(2)} ${level.toFixed(2)}L${x(from).toFixed(2)} ${level.toFixed(2)}Z`} />
      <line className="kl-sun-level" x1={0} x2={width} y1={level} y2={level} />
      <path className="kl-sun-night" d={line(start, from)} strokeWidth={stroke} />
      <path className="kl-sun-night" d={line(to, start + DAY)} strokeWidth={stroke} />
      <path className="kl-sun-day" d={day} strokeWidth={stroke} />
      <circle className="kl-sun-now" cx={Math.min(width - dot / 2, Math.max(dot / 2, x(now)))} cy={y(now)} r={dot / 2} />
    </svg>
  );
}

/**
 * Sunrise and sunset (Figma 171:1204): S is the next of the two, M adds the
 * sun's path, L first light, solar noon and last light. Worked out on the
 * PC from the city's position. Press the title to change the city.
 */
export function SunWidget({ size, calendar, search, takeKeyboard, home: fixedHome, now: fixedNow }: SunWidgetProps) {
  const now = useTick("minute", fixedNow);
  const home = useHome(search, fixedHome);
  const [picking, setPicking] = useState(false);
  const find = useCallback((query: string) => homeChoices(query, search), [search]);
  const open = () => {
    setPicking(true);
  };

  if (picking) {
    const close = () => {
      setPicking(false);
    };
    return (
      <div className="kl" data-size={size}>
        <Picker
          placeholder="Search for a city"
          room={size === "L" ? 7 : 2}
          search={find}
          takeKeyboard={takeKeyboard}
          onPick={(city) => {
            home.pick(city);
            close();
          }}
          onCancel={close}
        />
      </div>
    );
  }

  if (!home.spot) {
    return (
      <div className="kl" data-size={size}>
        <Head big icon="sunrise" title={size === "S" ? "Sunrise" : "Sunrise and sunset"} />
        <span className="kd-w-label kl-say">Set your city to see the sun&rsquo;s times.</span>
        <span className="kl-foot">
          <TextButton onClick={open}>Set city</TextButton>
        </span>
      </div>
    );
  }

  const light = lightOn(now, home.spot);
  const next = nextSun(now, home.spot);
  const length = dayLength(light);
  const word = (kind: "rise" | "set") => (kind === "rise" ? "Sunrise" : "Sunset");
  const title = next ? word(next.kind) : light.sun.kind === "up" ? "Midnight sun" : "Polar night";
  const at = next ? timeParts(calendar, next.at) : { clock: length, half: "" };
  const place = `${home.name ?? ""}. Change city`;
  const head = (text: string) => (
    <button type="button" className="kl-plain" aria-label={`${text}, ${place}`} title={home.name ?? undefined} onClick={open}>
      <Head big icon="sunrise" title={text} />
    </button>
  );
  // The other of today's two, once the next one is the big figure.
  const other = light.sun.kind !== "day" ? null : next?.kind === "rise" ? ["Sunset", light.sun.set] as const : ["Sunrise", light.sun.rise] as const;

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        {head(title)}
        <Time {...at} look="display-l" />
        <span className="kl-foot kd-w-label">{next ? `In ${spanText(untilMinute(next.at, now))}` : light.sun.kind === "up" ? "Up all day" : "Down all day"}</span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        {head(title)}
        <span className="kl-foot kl-sun-m">
          <span className="kl-stack kl-gap-8">
            <Time {...at} look="display-l" />
            <span className="kd-w-label">{other ? `${other[0]} ${timeText(calendar, other[1])}` : home.name}</span>
          </span>
          <span className="kl-sun-side">
            <Path light={light} now={now} width={157} height={78} stroke={2.1} dot={8.5} />
            <span className="kd-w-label">{light.sun.kind === "up" ? "The sun stays up today" : light.sun.kind === "down" ? "The sun stays down today" : `${length} of daylight`}</span>
          </span>
        </span>
      </div>
    );
  }

  const clock = (ms: number | null) => (ms === null ? "None" : timeText(calendar, ms));
  const day = light.sun.kind === "day" ? light.sun : null;
  // Under where each is on the path, kept apart and inside the widget.
  const spot = (ms: number) => ((ms - midnight(now)) / DAY) * 310;
  const from = day ? Math.min(200, Math.max(40, spot(day.rise))) : 0;
  const to = day ? Math.min(270, Math.max(from + 76, spot(day.set))) : 0;
  return (
    <div className="kl kl-sun-l" data-size="L">
      <span className="kl-head">
        {head("Sunrise and sunset")}
        <Chip>{length}</Chip>
      </span>
      {day ? (
        <>
          <Path light={light} now={now} width={310} height={108} stroke={2.5} dot={12} />
          <span className="kl-sun-times">
            {([["Sunrise", day.rise, from], ["Sunset", day.set, to]] as const).map(([name, ms, left]) => (
              <span key={name} style={{ insetInlineStart: left }}>
                <span className="kd-w-title">{timeText(calendar, ms)}</span>
                <span className="kd-w-caption">{name}</span>
              </span>
            ))}
          </span>
        </>
      ) : (
        <span className="kl-stack kl-gap-8 kl-sun-none">
          <span className="kd-w-display-l">{title}</span>
          <span className="kd-w-label">{light.sun.kind === "up" ? "The sun stays up today" : "The sun stays down today"}</span>
        </span>
      )}
      <Trio
        look="display-s"
        above
        items={[
          { word: "First light", figure: clock(light.first) },
          { word: "Solar noon", figure: clock(day ? (day.rise + day.set) / 2 : null) },
          { word: "Last light", figure: clock(light.last) },
        ]}
      />
    </div>
  );
}
