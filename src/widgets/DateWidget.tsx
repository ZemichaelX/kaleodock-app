import { useEffect, useState } from "react";
import { Icon } from "../design/Icon";
import type { CalendarView, WidgetSize } from "../ipc/bindings";
import { asDate, dayOfYear, weekday, daysInYear, monthGrid, sameDay, today, untilMidnight, weekNumber, weekOf } from "./calendar";
import type { Day, WeekRule } from "./calendar";

interface DateWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  /** For tests and the design shots: the day to show. Today otherwise. */
  day?: Day;
}

/** Today, moving on at midnight (one timer a day, no polling). */
function useToday(fixed: Day | undefined): Day {
  const [day, setDay] = useState<Day>(() => fixed ?? today());
  useEffect(() => {
    if (fixed) return undefined;
    let timer = 0;
    const next = () => {
      setDay(today());
      timer = window.setTimeout(next, untilMidnight());
    };
    timer = window.setTimeout(next, untilMidnight());
    // The PC slept through midnight: the timer fires late, but a page that
    // comes back visible checks at once.
    const wake = () => {
      if (document.visibilityState === "visible") setDay(today());
    };
    document.addEventListener("visibilitychange", wake);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", wake);
    };
  }, [fixed]);
  return fixed ?? day;
}

function formatter(locale: string, options: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  try {
    return new Intl.DateTimeFormat(locale, options);
  } catch {
    return new Intl.DateTimeFormat(undefined, options);
  }
}

/**
 * Date (Figma 169:4129): S is the day and date, M adds this week with today
 * marked, L a month grid with week numbers. Names and the week come from
 * the regional format.
 */
export function DateWidget({ size, calendar, day: fixed }: DateWidgetProps) {
  const day = useToday(fixed);
  const rule: WeekRule = { firstDay: calendar.firstDay, firstWeek: calendar.firstWeek };
  const date = asDate(day);
  const locale = calendar.locale;
  const weekdayName = formatter(locale, { weekday: "long" }).format(date);
  const monthName = formatter(locale, { month: "long" }).format(date);
  const monthYear = formatter(locale, { month: "long", year: "numeric" }).format(date);
  const week = weekNumber(day, rule);
  const narrow = formatter(locale, { weekday: "narrow" });

  if (size === "S") {
    return (
      <>
        <div className="kd-date-s">
          <span className="kd-w-label">{weekdayName}</span>
          <span className="kd-w-hero">{day.date}</span>
        </div>
        <span className="kd-w-label">
          {monthName}, week {week}
        </span>
      </>
    );
  }

  const chip = (
    <span className="kd-chip kd-w-label">
      <Icon name="calendar" size={12} />
      Week {week}
    </span>
  );

  if (size === "M") {
    return (
      <div className="kd-date-m">
        <div className="kd-date-today">
          <span className="kd-w-label">{weekdayName}</span>
          <span className="kd-w-hero">{day.date}</span>
          <span className="kd-w-label">{monthYear}</span>
        </div>
        <div className="kd-date-week">
          <div className="kd-date-head">
            <span className="kd-w-label">This week</span>
            {chip}
          </div>
          <div className="kd-date-days">
            {weekOf(day, rule).map((each) => (
              <div key={each.date} className="kd-date-day" data-today={sameDay(each, day) || undefined}>
                <span className="kd-w-caption">{narrow.format(asDate(each))}</span>
                <span className="kd-w-title">{each.date}</span>
              </div>
            ))}
          </div>
        </div>
      </div>
    );
  }

  const rows = monthGrid(day, rule);
  const left = daysInYear(day.year) - dayOfYear(day);
  return (
    <>
      <div className="kd-date-l">
        <div className="kd-date-head">
          <span className="kd-w-display-s">{monthYear}</span>
          {chip}
        </div>
        <div className="kd-date-grid" role="grid" aria-label={monthYear}>
          <span className="kd-date-names kd-w-caption">Wk</span>
          {(rows[0] ?? []).map((each) => (
            <span key={weekday(each)} className="kd-date-names kd-w-caption">
              {narrow.format(asDate(each))}
            </span>
          ))}
          {rows.map((row) => {
            const first = row[0] ?? day;
            return [
              <span key={`w${String(first.month)}-${String(first.date)}`} className="kd-w-caption">
                {weekNumber(first, rule)}
              </span>,
              ...row.map((each) => (
                <span
                  key={`${String(each.month)}-${String(each.date)}`}
                  className="kd-date-cell kd-w-body"
                  data-outside={each.month !== day.month || undefined}
                  data-today={sameDay(each, day) || undefined}
                >
                  <span>{each.date}</span>
                </span>
              )),
            ];
          })}
        </div>
      </div>
      <span className="kd-w-label">
        Day {dayOfYear(day)} of {daysInYear(day.year)},{" "}
        {left === 0 ? "the last day of the year" : `${String(left)} ${left === 1 ? "day" : "days"} left this year`}
      </span>
    </>
  );
}
