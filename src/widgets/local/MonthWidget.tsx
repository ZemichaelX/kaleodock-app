import { useCallback, useState } from "react";
import type { AgendaView, CalendarView, WidgetSize } from "../../ipc/bindings";
import { asDate, monthGrid, sameDay, today } from "../calendar";
import type { LocalCore } from "./core";
import { AddMonth, MonthLink } from "./MonthLink";
import { MOST, busyDays, comingEvents, countText, dayLine, eventsIn, monthStart, useMonth, whenText } from "./month";
import type { MonthEvent } from "./month";
import { Chip } from "./parts";
import { useTick } from "./ticker";
import { midnight, written } from "./when";

interface MonthWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "month" | "takeKeyboard">;
  /** For tests and the design shots. */
  agenda?: AgendaView;
  now?: number;
}

/** The month's weeks, its days outside it quieter and today in the accent; at L a dot under a day with events. */
function Grid({ size, calendar, now, busy }: { size: WidgetSize; calendar: CalendarView; now: number; busy?: ReadonlySet<number> }) {
  const day = today(new Date(now));
  const rows = monthGrid(day, { firstDay: calendar.firstDay, firstWeek: calendar.firstWeek });
  return (
    <span className="kl-month" data-size={size} data-long={rows.length > 5 ? "" : undefined}>
      {(rows[0] ?? []).map((each) => (
        <span key={each.date} className="kd-w-caption" aria-hidden="true">
          {written(calendar.locale, { weekday: "narrow" }, asDate(each).getTime())}
        </span>
      ))}
      {rows.flat().map((each) => {
        const at = asDate(each).getTime();
        const isToday = sameDay(each, day);
        return (
          <span
            key={at}
            className={size === "L" ? "kl-month-day kd-w-body" : "kl-month-day kd-w-caption"}
            data-outside={each.month === day.month ? undefined : ""}
            data-busy={busy?.has(midnight(at)) ? "" : undefined}
            aria-current={isToday ? "date" : undefined}
          >
            <span>{each.date}</span>
          </span>
        );
      })}
    </span>
  );
}

/**
 * Month (Figma 196:3269): S is the month alone, so it asks for no
 * calendar; M adds the next three events, L the days that have any and the
 * next two of this month. Those two read the calendar of the other calendar
 * widgets; a press on the month's name changes or removes the link.
 */
export function MonthWidget({ size, calendar, core, agenda, now: fixedNow }: MonthWidgetProps) {
  const month = useMonth(size === "S" ? undefined : core.month, agenda);
  const now = useTick("minute", fixedNow);
  const [link, setLink] = useState<string | null>(null);
  const done = useCallback(() => {
    setLink(null);
  }, []);
  const { locale } = calendar;

  if (size === "S") {
    return (
      <div className="kl kl-tight" data-size="S">
        <span className="kl-month-head">
          <span className="kd-w-title kl-cut">{written(locale, { month: "long" }, now)}</span>
          <span className="kd-w-caption">{new Date(now).getFullYear()}</span>
        </span>
        <Grid size="S" calendar={calendar} now={now} />
      </div>
    );
  }

  if (link !== null && core.month) {
    return <MonthLink size={size} first={link} connected={month?.connected ?? false} core={core.month} takeKeyboard={core.takeKeyboard} onDone={done} />;
  }
  if (month && (!month.connected || month.gone)) {
    return (
      <AddMonth
        size={size}
        left={month.linkLeft}
        gone={month.gone ? month.waits : null}
        onPaste={() => {
          void core.month?.paste().then((found) => {
            setLink(found ?? "");
          });
        }}
      />
    );
  }

  const name = written(locale, { month: "long", year: "numeric" }, now);
  const title = (look: string) => (
    <button
      type="button"
      className="kl-plain kl-cut"
      aria-label={`${name}. Change the calendar link`}
      onClick={() => {
        setLink("");
      }}
    >
      <span className={look}>{name}</span>
    </button>
  );
  const events = month?.events ?? [];
  const old = month?.old(now) ?? null;
  const line = (event: MonthEvent) => `${String(event.startMs)} ${event.title}`;

  if (size === "M") {
    const coming = comingEvents(events, now, 3);
    return (
      <div className="kl-month-m">
        <span className="kl-stack">
          {title("kd-w-title")}
          <Grid size="M" calendar={calendar} now={now} />
        </span>
        <span className="kl-stack kl-gap-8">
          <span className="kd-w-label">{old ?? "Coming up"}</span>
          {coming.map((event) => (
            <span key={line(event)} className="kl-stack kl-gap-0 kl-most">
              <span className="kd-w-caption kl-accent">{dayLine(calendar, event, now)}</span>
              <span className="kd-w-label kl-ink kl-cut kl-most" title={`${event.title}, ${whenText(calendar, event, now)}`}>
                {event.title}
              </span>
            </span>
          ))}
          {coming.length === 0 && month ? <span className="kd-w-label kl-say">{month.waits ?? "Nothing in the next weeks"}</span> : null}
        </span>
      </div>
    );
  }

  const inMonth = eventsIn(events, now);
  const later = comingEvents(events, now, 2, monthStart(now, 1));
  return (
    <div className="kl kl-month-l" data-size="L">
      <span className="kl-head">
        {title("kd-w-display-s")}
        {month?.waits === null ? <Chip icon="calendar">{countText(inMonth.length, events.length >= MOST)}</Chip> : null}
      </span>
      <Grid size="L" calendar={calendar} now={now} busy={busyDays(events)} />
      <span className="kl-stack kl-most">
        <span className="kd-w-label">{old ? `Later this month. ${old}` : "Later this month"}</span>
        {later.map((event) => (
          <span key={line(event)} className="kl-month-event">
            <span className="kl-stack kl-gap-0">
              <span className="kd-w-title kl-cut kl-most" title={event.title}>
                {event.title}
              </span>
              <span className="kd-w-caption">{whenText(calendar, event, now)}</span>
            </span>
          </span>
        ))}
        {later.length === 0 && month ? <span className="kd-w-title kl-say">{month.waits ?? "Nothing else this month"}</span> : null}
      </span>
    </div>
  );
}
