import { useMemo } from "react";
import { Icon } from "../../design/Icon";
import { hourFormatter } from "../weather";
import { apart } from "../apart";
import { AgendaFrame } from "./AgendaFrame";
import type { AgendaProps, AgendaReady } from "./AgendaFrame";
import { countOf, weekAhead, whenWord } from "./agendaDays";
import type { AgendaDay } from "./agendaDays";
import { Chip } from "./parts";
import { plural } from "./words";

/** Week agenda (Figma 198:1268): today and the six days after it. */
export function WeekAgendaWidget(props: AgendaProps) {
  return (
    <AgendaFrame {...props} icon="calendar" label={props.size === "S" ? "This week" : "Week agenda"} name="Week agenda">
      {(ready) => <Week {...props} {...ready} />}
    </AgendaFrame>
  );
}

function Week({ size, calendar, events, now, time, days, old, head }: AgendaProps & AgendaReady) {
  const week = weekAhead(events, now);
  const count = countOf(week);
  const busy = week.filter((day) => day.events.length > 0);
  const counted = `${String(count)} ${plural(count, "event")}`;
  const next = (day: AgendaDay, lines: 1 | 2) => {
    const [event] = day.events;
    if (!event) return null;
    return (
      <span key={day.at} className="kd-on-row-text kd-on-coming" title={event.title}>
        <span className="kd-w-caption" data-today={day.today ? "" : undefined}>
          {whenWord(event, day.at, now, days, time)}
        </span>
        <span className={`kd-w-label ${lines === 1 ? "kd-on-clip" : "kd-on-lines"}`} data-lines={lines} dir="auto">
          {event.title}
        </span>
      </span>
    );
  };
  // "8 ጥዋት" for "8:00 ጥዋት": beside a wide word for the half of the day, the title needs the room of the noughts.
  const hour = useMemo(() => hourFormatter(calendar), [calendar]);
  const clock = (at: Date) => (at.getMinutes() === 0 && calendar.hour12 && !/[AP]M/i.test(hour(at)) ? apart(hour(at)) : time(at));
  if (size === "S") {
    return (
      <div className="kd-on" data-size={size}>
        {head(<span className="kd-w-title kd-on-ink">{count}</span>)}
        <div className="kd-on-week-s">
          {busy.length === 0 ? (
            <span className="kd-w-label kd-on-wrap">Nothing in the next seven days</span>
          ) : (
            busy.slice(0, old ? 1 : 2).map((day) => next(day, 2))
          )}
        </div>
        {old && <span className="kd-w-caption">{old}</span>}
      </div>
    );
  }
  if (size === "M") {
    return (
      <div className="kd-on" data-size={size}>
        {head(<span className="kd-w-label kd-on-end">{old ?? counted}</span>)}
        <div className="kd-on-week-m">
          <div className="kd-on-strip">
            {week.map((day) => (
              <div
                key={day.at}
                className="kd-on-cell"
                data-today={day.today ? "" : undefined}
                aria-label={`${days.day(day.at)}, ${String(day.events.length)} ${plural(day.events.length, "event")}`}
                role="img"
              >
                <span className="kd-w-caption">{days.cell(day.at)}</span>
                <span className="kd-on-cell-dots">
                  {day.events.slice(0, 3).map((event) => (
                    <span key={`${event.title}-${String(event.startMs)}`} />
                  ))}
                </span>
              </div>
            ))}
          </div>
          {busy.length === 0 ? (
            <span className="kd-w-label">Nothing in the next seven days</span>
          ) : (
            <div className="kd-on-coming-m">{busy.slice(0, 4).map((day) => next(day, 1))}</div>
          )}
        </div>
      </div>
    );
  }
  return (
    <div className="kd-on" data-size={size}>
      {head(<Chip icon="calendar">{days.range(now, week.at(-1)?.at ?? now)}</Chip>)}
      <div className="kd-on-week-l">
        {week.map((day) => {
          const [event, ...more] = day.events;
          return (
            <div key={day.at} className="kd-on-week-row" data-today={day.today ? "" : undefined}>
              <span className="kd-w-label kd-on-clip">{days.day(day.at)}</span>
              <span className="kd-on-week-day">
                {event ? (
                  <span className="kd-on-week-event" title={day.events.map((one) => one.title).join(", ")}>
                    <span className="kd-on-tick" />
                    <span className="kd-w-label kd-on-clip kd-on-ink" dir="auto">{event.title}</span>
                    <span className="kd-w-caption">
                      {event.allDay || event.startMs < day.at ? "All day" : clock(new Date(event.startMs))}
                    </span>
                  </span>
                ) : (
                  <span className="kd-on-week-event" data-free="">
                    <span className="kd-w-label">Free</span>
                  </span>
                )}
                {more.length > 0 && <Chip dot>{`+${String(more.length)}`}</Chip>}
              </span>
            </div>
          );
        })}
      </div>
      <div className="kd-on-head kd-on-last">
        <Icon name="calendar" size={16} />
        <span className="kd-w-caption">{old ?? (count === 0 ? "Nothing in the next seven days" : `${counted} this week`)}</span>
      </div>
    </div>
  );
}
