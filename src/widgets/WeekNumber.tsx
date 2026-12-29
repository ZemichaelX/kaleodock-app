import { useMemo } from "react";
import { Icon } from "../design/Icon";
import type { CalendarView, WidgetSize } from "../ipc/bindings";
import { localesOf } from "../tray/clock";
import { asDate, dayOfYear, daysInYear, weekNumber, weekOf, weekYear, weeksInYear } from "./calendar";
import type { Day, WeekRule } from "./calendar";
import { useToday } from "./useToday";
import { dates } from "../zone/dates";

interface WeekNumberProps {
  size: WidgetSize;
  calendar: CalendarView;
  /** For tests and the design shots: the day to show. Today otherwise. */
  day?: Day;
}

/** Where the week stands in its year. */
export function weekFacts(day: Day, rule: WeekRule) {
  const week = weekNumber(day, rule);
  const year = weekYear(day, rule);
  const weeks = weeksInYear(year, rule);
  return {
    week,
    year,
    weeks,
    left: weeks - week,
    /** Through the calendar year, by days: 339 of 365 is 93%. */
    done: Math.round((100 * dayOfYear(day)) / daysInYear(day.year)),
    /**
     * Around New Year the week can count in another year than the day does:
     * what counts days then says its own year.
     */
    apart: year !== day.year,
  };
}

/** "4 weeks left", "1 week left", or none in the last week. */
function weeksLeft(left: number): string | null {
  if (left <= 0) return null;
  return left === 1 ? "1 week left" : `${String(left)} weeks left`;
}

/**
 * One bar per week of the year, as Figma 171:1265 and 914:138523 draw it:
 * the weeks gone in the accent, this week taller in ink, the rest on the
 * track.
 */
function WeekBars({ week, weeks }: { week: number; weeks: number }) {
  return (
    <div className="kd-week-bars" aria-hidden="true">
      {Array.from({ length: weeks }, (_, index) => {
        const number = index + 1;
        const state = number < week ? "gone" : number === week ? "now" : "ahead";
        return <span key={number} className="kd-week-bar" data-state={state} />;
      })}
    </div>
  );
}

/**
 * Week number (Figma 171:3307): the week with how far the year has come. S
 * is the number over a bar of the year's weeks, M adds this week's days and
 * the year done, L every week of the year as a grid. Weeks follow the
 * regional format's first day and week-1 rule, ISO 8601 by default.
 */
export function WeekNumber({ size, calendar, day: fixed }: WeekNumberProps) {
  const day = useToday(fixed);
  const rule: WeekRule = { firstDay: calendar.firstDay, firstWeek: calendar.firstWeek };
  const facts = weekFacts(day, rule);
  const { locale } = calendar;
  const [short, long] = useMemo(() => {
    const locales = localesOf(locale);
    return [
      dates(locales, { day: "numeric", month: "short" }),
      dates(locales, { day: "numeric", month: "long" }),
    ];
  }, [locale]);
  const days = weekOf(day, rule);
  const first = asDate(days[0] ?? day);
  const last = asDate(days[6] ?? day);
  const left = weeksLeft(facts.left);
  const ofYear = `${left === null ? "The last week of" : `${left} in`} ${String(facts.year)}`;

  if (size === "S") {
    return (
      <div className="kd-week-s">
        <span className="kd-week-head kd-w-label">
          <Icon name="calendar-week" size={16} />
          Week
        </span>
        <span className="kd-week-number kd-w-display-l">{facts.week}</span>
        <div className="kd-week-foot">
          <WeekBars week={facts.week} weeks={facts.weeks} />
          <span className="kd-w-label">{ofYear}</span>
        </div>
      </div>
    );
  }
  if (size === "M") {
    return (
      <div className="kd-week-m">
        <span className="kd-week-head kd-w-label">
          <Icon name="calendar-week" size={16} />
          Week
        </span>
        <div className="kd-week-row">
          <div className="kd-week-this">
            <span className="kd-w-display-l">{facts.week}</span>
            <span className="kd-w-label">{`${short.format(first)} to ${short.format(last)}`}</span>
          </div>
          <div className="kd-week-year">
            <div className="kd-week-year-head">
              <span className="kd-w-title">{facts.year}</span>
              <span className="kd-chip kd-w-label">
                <span className="kd-chip-dot" />
                {`${facts.apart ? `${String(day.year)}, ` : ""}${String(facts.done)}% done`}
              </span>
            </div>
            <WeekBars week={facts.week} weeks={facts.weeks} />
            <div className="kd-week-ends kd-w-caption">
              <span>Week 1</span>
              <span>{`Week ${String(facts.weeks)}`}</span>
            </div>
          </div>
        </div>
      </div>
    );
  }
  return (
    <div className="kd-week-l">
      <span className="kd-week-head kd-w-label">
        <Icon name="calendar-week" size={16} />
        Week
        <span className="kd-chip kd-w-label">
          <Icon name="calendar" size={12} />
          {facts.year}
        </span>
      </span>
      <div className="kd-week-top">
        <div className="kd-week-this">
          <span className="kd-w-display-xl">{facts.week}</span>
          <span className="kd-w-label">{`${long.format(first)} to ${long.format(last)}`}</span>
        </div>
        <div className="kd-week-grid" role="list" aria-label={`Weeks of ${String(facts.year)}`}>
          {Array.from({ length: facts.weeks }, (_, index) => {
            const number = index + 1;
            const state = number < facts.week ? "gone" : number === facts.week ? "now" : "ahead";
            return (
              <span key={number} role="listitem" className="kd-week-cell kd-w-caption" data-state={state}>
                {number}
              </span>
            );
          })}
        </div>
      </div>
      <div className="kd-week-ends kd-w-label">
        <span>{facts.apart ? ofYear : (left ?? "The last week")}</span>
        <span>{`Day ${String(dayOfYear(day))} of ${String(daysInYear(day.year))}${facts.apart ? ` in ${String(day.year)}` : ""}`}</span>
      </div>
    </div>
  );
}
