import { useCallback, useState } from "react";
import type { CSSProperties } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { dayOfYear, weekNumber } from "../calendar";
import { Glyph } from "./Glyph";
import { Picker } from "./Picker";
import type { Alarms } from "./alarms";
import { alarmStore, nextOfAll } from "./alarms";
import type { Home } from "./home";
import { homeChoices, useHome } from "./home";
import { Chip, Time, Trio } from "./parts";
import type { CitySearch } from "./spots";
import { useAll } from "./store";
import type { DayLight } from "./sunday";
import { dayLength, lightOn, sinceSun } from "./sunday";
import { useTick } from "./ticker";
import { DAY, daysBetween, longDay, midnight, shortDay, timeParts, timeText, weekday } from "./when";
import { dates } from "../../zone/dates";

interface ClockWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  search: CitySearch;
  takeKeyboard: () => void;
  /** For tests and the design shots. */
  home?: Home;
  alarms?: readonly Alarms[];
  now?: number;
}

/** "EST", or "+5:30" where the zone has no letters of its own. */
export function zoneLetters(now: number): string {
  for (const locale of ["en-US", "en-GB", "en-AU"]) {
    const name = dates(locale, { timeZoneName: "short" }).formatToParts(now).find((part) => part.type === "timeZoneName")?.value;
    if (name !== undefined && !/^(GMT|UTC)[+-]/.test(name)) return name;
    if (name !== undefined && locale === "en-AU") return name.replace(/^(GMT|UTC)/, "");
  }
  return "UTC";
}

/**
 * The day from sunrise to midnight (Figma 61:7): its daylight in the
 * accent, the night in ink, a mark at sunset and one now. Before sunrise
 * it is the night so far.
 */
function DayTrack({ light, now, tall }: { light: DayLight; now: number; tall?: boolean }) {
  if (light.sun.kind !== "day") return null;
  const { rise, set } = light.sun;
  const early = now < rise;
  const start = early ? set - DAY : rise;
  const end = early ? rise : Math.max(set, midnight(set, 1));
  const at = (ms: number) => Math.min(1, Math.max(0, (ms - start) / (end - start)));
  const style = { "--kl-sun": early ? 0 : at(Math.min(now, set)), "--kl-set": at(set), "--kl-at": at(now) } as CSSProperties;
  return (
    <span className="kl-track" data-tall={tall ? "" : undefined} style={style} aria-hidden="true">
      <span className="kl-track-sun" />
      {early || now > set ? <span className="kl-track-night" /> : null}
      {early ? null : <span className="kl-track-set" />}
      <span className="kl-track-now" />
    </span>
  );
}

/**
 * Clock (Figma 61:353): S is the time with the date and city, M adds the
 * day's light, L the week, day and time zone. The next alarm shows when an
 * Alarm widget has one on. Press the city to set where the sun is.
 */
export function ClockWidget({ size, calendar, search, takeKeyboard, home: fixedHome, alarms: fixedAlarms, now: fixedNow }: ClockWidgetProps) {
  const now = useTick("minute", fixedNow);
  const home = useHome(search, fixedHome);
  const all = useAll(alarmStore, fixedAlarms);
  const [picking, setPicking] = useState(false);
  const find = useCallback((query: string) => homeChoices(query, search), [search]);
  const { locale } = calendar;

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

  const time = timeParts(calendar, now);
  const alarm = nextOfAll(all, now);
  const alarmAt = alarm === null ? "" : `Alarm ${timeText(calendar, alarm)}`;
  const light = home.spot ? lightOn(now, home.spot) : null;
  const city = (
    <button type="button" className="kl-plain kd-w-label kl-cut" aria-label={`${home.name ?? "No city"}. Change city`} onClick={() => { setPicking(true); }}>
      {home.name ?? "Set your city"}
    </button>
  );

  if (size === "S") {
    const days = alarm === null ? 0 : daysBetween(now, alarm);
    const sun = light?.sun.kind === "day" ? light.sun : null;
    return (
      <div className="kl" data-size="S">
        <span className="kl-stack kl-gap-8">
          <span className="kd-w-label kl-accent">{shortDay(locale, now)}</span>
          <Time {...time} look={time.half === "" ? "display-xl" : "display-l"} />
          {city}
        </span>
        {alarm !== null ? (
          <span className="kl-foot kl-note kd-w-caption">
            <Glyph name="alarm" size={16} />
            <span>{`${alarmAt} ${days === 0 ? "today" : days === 1 ? "tomorrow" : `on ${weekday(locale, alarm)}`}`}</span>
          </span>
        ) : sun ? (
          <span className="kl-foot kd-w-caption">{now < sun.rise ? `Sunrise ${timeText(calendar, sun.rise)}` : `Sunset ${timeText(calendar, sun.set)}`}</span>
        ) : null}
      </div>
    );
  }

  const words = light ? sunWords(light, calendar) : null;
  const head = (
    <span className="kl-head">
      <span className="kd-w-label">{longDay(locale, now)}</span>
      {alarm === null ? null : <Chip icon="alarm">{alarmAt}</Chip>}
    </span>
  );
  const hero = (
    <span className="kl-hero-row">
      <Time {...time} look="hero" />
      {city}
    </span>
  );

  if (size === "M") {
    return (
      <div className="kl kl-clock-m" data-size="M">
        {head}
        {hero}
        {light && words ? (
          <span className="kl-foot kl-stack kl-fill">
            <DayTrack light={light} now={now} />
            <span className="kl-between kl-fill kd-w-caption">
              <span>{words}</span>
              <span>{sinceSun(light, now)}</span>
            </span>
          </span>
        ) : null}
      </div>
    );
  }

  const date = new Date(now);
  const day = { year: date.getFullYear(), month: date.getMonth(), date: date.getDate() };
  return (
    <div className="kl kl-clock-l" data-size="L">
      {head}
      {hero}
      {light && words ? (
        <span className="kl-well kl-light">
          <span className="kl-between">
            <span className="kd-w-title">Daylight</span>
            <span className="kd-w-label">{dayLength(light)}</span>
          </span>
          <DayTrack light={light} now={now} tall />
          <span className="kl-between kd-w-label">
            <span className="kl-cut">{words}</span>
            <span>{sinceSun(light, now)}</span>
          </span>
        </span>
      ) : null}
      <Trio
        look="display-s"
        above
        items={[
          { word: "Week", figure: String(weekNumber(day, { firstDay: calendar.firstDay, firstWeek: calendar.firstWeek })) },
          { word: "Day", figure: String(dayOfYear(day)) },
          { word: "Zone", figure: zoneLetters(now) },
        ]}
      />
    </div>
  );
}

/** "Sunrise 07:05, sunset 16:29", or what the sun does instead near the poles. */
function sunWords({ sun }: DayLight, calendar: CalendarView): string {
  if (sun.kind === "up") return "The sun stays up today";
  if (sun.kind === "down") return "The sun stays down today";
  return `Sunrise ${timeText(calendar, sun.rise)}, sunset ${timeText(calendar, sun.set)}`;
}
