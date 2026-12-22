import { useEffect, useRef } from "react";
import type { CSSProperties } from "react";
import { Icon } from "../../design/Icon";
import { isOver, nextEvent, span, untilWord, wordsFor } from "../agenda";
import type { AgendaEvent } from "../agenda";
import { AgendaFrame } from "./AgendaFrame";
import type { AgendaProps, AgendaReady } from "./AgendaFrame";
import { canJoin, eventsOn, firstHour, isOn, timeline } from "./agendaDays";
import type { Block } from "./agendaDays";
import { Chip } from "./parts";
import { plural } from "./StreakWidget";

/** An hour in L's timeline (Figma 63:1037), in px. */
const HOUR = 61.5;
/** Where the first hour's line is. */
const TOP = 7;

/** "Now, until 22:00", "22:15 to 23:00", "All day". */
export function todayLine(event: AgendaEvent, now: number, time: (date: Date) => string): string {
  if (event.allDay) return "All day";
  const end = time(new Date(event.endMs));
  if (isOn(event, now)) return event.endMs > event.startMs ? `Now, until ${end}` : "Now";
  return event.endMs > event.startMs ? `${time(new Date(event.startMs))} to ${end}` : time(new Date(event.startMs));
}

/** Calendar - Today (Figma 63:1596): what is on and what comes next today. */
export function TodayWidget(props: AgendaProps) {
  return (
    <AgendaFrame {...props} icon="calendar" label={props.size === "M" ? "Today" : "Calendar"} name="Calendar, today">
      {(ready) => <Today {...props} {...ready} />}
    </AgendaFrame>
  );
}

function Today({ size, calendar, core, events, now, time, days, old, head, change }: AgendaProps & AgendaReady) {
  const words = wordsFor(calendar.locale, calendar.hour12);
  const all = eventsOn(events, now);
  const left = all.filter((event) => !isOver(event, now));
  const number = String(new Date(now).getDate());
  // S and L have the date for a heading.
  const heading = (className: string, date: string, big: string) => (
    <button
      type="button"
      className={`kd-on-date ${className}`}
      aria-label={`${days.weekday(now)}, ${days.date(now)}. Change the calendar link`}
      onClick={change}
    >
      <span className="kd-w-label kd-on-accent">{days.weekday(now)}</span>
      <span className={big}>{date}</span>
    </button>
  );
  if (size === "S") {
    const [first] = left;
    return (
      <div className="kd-on" data-size={size} data-gap="8">
        {heading("", number, "kd-w-display-l")}
        {first ? (
          <div className="kd-on-today-s" title={old ?? undefined}>
            <span className="kd-on-dot8" />
            <span className="kd-on-row-text">
              <span className="kd-w-title kd-on-lines" data-lines="2">
                {first.title}
              </span>
              <span className="kd-w-label kd-on-quiet kd-on-clip">{todayLine(first, now, time)}</span>
            </span>
          </div>
        ) : (
          <span className="kd-w-label kd-on-wrap">{all.length > 0 ? "Nothing else today" : "Nothing today"}</span>
        )}
      </div>
    );
  }
  if (size === "M") {
    const next = nextEvent(left, now);
    return (
      <div className="kd-on" data-size={size} data-gap="12">
        {head(old && <span className="kd-w-label kd-on-end">{old}</span>)}
        <div className="kd-on-today-m">
          <div className="kd-on-today-date">
            <span className="kd-w-label kd-on-accent kd-on-upper">{days.short(now)}</span>
            <span className="kd-w-display-l">{number}</span>
            <span className="kd-w-label kd-on-quiet kd-on-clip">{days.month(now)}</span>
          </div>
          <div className="kd-on-today-list">
            {left.slice(0, 2).map((event) => (
              <div key={`${event.title}-${String(event.startMs)}`} className="kd-on-bar">
                <span className="kd-on-row-text">
                  <span className="kd-w-title kd-on-clip">{event.title}</span>
                  <span className="kd-w-label kd-on-quiet kd-on-clip">
                    {event.allDay ? "All day" : span(words, event)}
                  </span>
                </span>
                {event === next && (
                  <Chip accent={isOn(event, now)} dot={isOn(event, now)}>
                    {untilWord(words, event, now)}
                  </Chip>
                )}
              </div>
            ))}
            {left.length === 0 && (
              <span className="kd-w-label kd-on-wrap">{all.length > 0 ? "Nothing else today" : "Nothing today"}</span>
            )}
            {left.length > 2 && (
              <span className="kd-w-caption kd-on-quiet">{`${String(left.length - 2)} more`}</span>
            )}
          </div>
        </div>
      </div>
    );
  }
  const whole = all.filter((event) => event.allDay);
  return (
    <div className="kd-on" data-size={size}>
      <div className="kd-on-foot" data-top="">
        {heading("kd-on-date-l", days.date(now), "kd-w-display-s")}
        <Chip icon="calendar">
          {old ?? (all.length === 0 ? "Nothing today" : `${String(all.length)} ${plural(all.length, "event")}`)}
        </Chip>
      </div>
      {whole.length > 0 && (
        <div className="kd-on-whole kd-w-label" title={whole.map((event) => event.title).join(", ")}>
          <span className="kd-on-clip">{whole.map((event) => event.title).join(", ")}</span>
          <span className="kd-w-caption kd-on-quiet">All day</span>
        </div>
      )}
      <Timeline
        blocks={timeline(events, now)}
        now={now}
        time={time}
        label={(event) => span(words, event)}
        onJoin={core.open}
      />
    </div>
  );
}

/** The day by the hour. It shows five, from two before now, and scrolls to the rest. */
function Timeline({
  blocks,
  now,
  time,
  label,
  onJoin,
}: {
  blocks: readonly Block[];
  now: number;
  time: (date: Date) => string;
  label: (event: AgendaEvent) => string;
  onJoin: (link: string) => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const first = firstHour(now);
  useEffect(() => {
    if (box.current) box.current.scrollTop = first * HOUR;
  }, [first]);
  const clock = new Date(now);
  const at = TOP + (clock.getHours() + clock.getMinutes() / 60) * HOUR;
  return (
    <div ref={box} className="kd-on-agenda" tabIndex={0} role="group" aria-label="Today, hour by hour">
      <div className="kd-on-day-hours" style={{ height: 24 * HOUR + 2 * TOP }}>
        {Array.from({ length: 25 }, (_, hour) => (
          <div
            key={hour}
            className="kd-on-hour-mark"
            style={{ top: hour * HOUR }}
            // The minute's chip takes the place of an hour it would cover.
            data-under={Math.abs(hour * HOUR + TOP - at) < 15 ? "" : undefined}
          >
            <span className="kd-w-caption">{time(new Date(2026, 0, 1, hour))}</span>
          </div>
        ))}
        <div className="kd-on-blocks">
          {blocks.map((block) => {
            const { event, from, to, lane, lanes } = block;
            const height = (to - from) * HOUR - 1.5;
            const on = isOn(event, now);
            const link = canJoin(event, now) && height >= 32 && lanes < 3 ? event.link : null;
            const style: CSSProperties = {
              top: TOP + 1 + from * HOUR,
              height,
              left: `calc(${String((100 * lane) / lanes)}% + ${lane === 0 ? "0px" : "2px"})`,
              width: `calc(${String(100 / lanes)}% - ${lane === 0 ? "0px" : "2px"})`,
            };
            return (
              <div
                key={`${event.title}-${String(event.startMs)}-${String(lane)}`}
                className="kd-on-block"
                data-state={on ? "on" : isOver(event, now) ? "over" : undefined}
                data-short={height < 40 ? "" : undefined}
                style={style}
                title={`${event.title}, ${label(event)}`}
              >
                {!on && <span className="kd-on-dot8" />}
                <span className="kd-on-row-text">
                  <span className="kd-w-title kd-on-clip">{event.title}</span>
                  {(lanes === 1 || height >= 40) && <span className="kd-w-label kd-on-clip">{label(event)}</span>}
                </span>
                {link !== null && (
                  <button
                    type="button"
                    className="kd-wbtn kd-w-title"
                    data-primary=""
                    aria-label={`Join ${event.title}`}
                    data-icon={lanes > 1 ? "" : undefined}
                    onClick={() => {
                      onJoin(link);
                    }}
                  >
                    <Icon name="video" size={16} />
                    {lanes === 1 && "Join"}
                  </button>
                )}
              </div>
            );
          })}
        </div>
        <div className="kd-on-minute" style={{ top: at }}>
          <span className="kd-w-caption">{time(clock)}</span>
        </div>
      </div>
    </div>
  );
}
