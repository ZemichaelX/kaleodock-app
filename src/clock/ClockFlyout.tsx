import { useMemo, useState } from "react";
import type { KeyboardEvent } from "react";
import type { TrayView } from "../ipc/core";
import { clockFormatter, localesOf } from "../tray/clock";
import { useNow } from "../tray/useNow";
import { firstDayOfWeek, isoWeek, monthWeeks, weekdayNames } from "./calendar";
import "./ClockFlyout.css";

interface ClockFlyoutProps {
  clock: TrayView["clock"];
}

/**
 * The clock's flyout (Figma 882:43448): the time and the date, then the
 * month with today marked, in the user's regional format and first day of
 * the week. The arrows, Page Up and Page Down go a month back or on; Home
 * comes back to this month. The next event and world clocks join it with
 * Settings, where the iCal link and the cities are chosen.
 */
export function ClockFlyout({ clock }: ClockFlyoutProps) {
  const now = useNow(false);
  const [offset, setOffset] = useState(0);
  const text = useMemo(() => {
    const locales = localesOf(clock.locale);
    const firstDay = firstDayOfWeek(locales);
    return {
      locales,
      firstDay,
      time: clockFormatter({ ...clock, seconds: false }),
      date: new Intl.DateTimeFormat(locales, { weekday: "long", day: "numeric", month: "long" }),
      month: new Intl.DateTimeFormat(locales, { month: "long", year: "numeric" }),
      day: new Intl.DateTimeFormat(locales, { day: "numeric" }),
      fullDay: new Intl.DateTimeFormat(locales, { weekday: "long", day: "numeric", month: "long", year: "numeric" }),
      weekdays: weekdayNames(locales, firstDay),
    };
  }, [clock]);

  const first = new Date(now.getFullYear(), now.getMonth() + offset, 1);
  const weeks = monthWeeks(first.getFullYear(), first.getMonth(), text.firstDay, now);
  const week = isoWeek(offset === 0 ? now : first);
  const month = text.month.format(first);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "PageUp") setOffset(offset - 1);
    else if (event.key === "PageDown") setOffset(offset + 1);
    else if (event.key === "Home") setOffset(0);
    else return;
    event.preventDefault();
  };

  return (
    <div className="cf-main" onKeyDown={onKeyDown}>
      <div className="cf-now">
        <time className="cf-time" dateTime={now.toISOString()}>
          {text.time(now).time}
        </time>
        <span className="cf-date">{text.date.format(now)}</span>
      </div>
      <div className="cf-divider" />
      <div className="cf-head">
        <div className="cf-month" aria-live="polite">
          <span className="cf-month-name">{month}</span>
          <span className="cf-week">{`Week ${String(week)}`}</span>
        </div>
        <button
          type="button"
          className="cf-step"
          aria-label="Previous month"
          onClick={() => {
            setOffset(offset - 1);
          }}
        >
          <span className="cf-chevron cf-chevron-back" aria-hidden="true" />
        </button>
        <button
          type="button"
          className="cf-step"
          aria-label="Next month"
          onClick={() => {
            setOffset(offset + 1);
          }}
        >
          <span className="cf-chevron cf-chevron-on" aria-hidden="true" />
        </button>
      </div>
      <table className="cf-grid" aria-label={month}>
        <thead>
          <tr>
            {text.weekdays.map((name) => (
              <th key={name.long} scope="col" abbr={name.long}>
                {name.short}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {weeks.map((days) => (
            <tr key={days[0]?.date.toDateString()}>
              {days.map((day) => (
                <td
                  key={day.date.toDateString()}
                  data-outside={day.inMonth ? undefined : ""}
                  aria-current={day.today ? "date" : undefined}
                  aria-label={text.fullDay.format(day.date)}
                >
                  <span className="cf-day">{text.day.format(day.date)}</span>
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
