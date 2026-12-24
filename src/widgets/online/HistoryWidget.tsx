import { useMemo } from "react";
import { Icon } from "../../design/Icon";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { dayWords } from "./agendaDays";
import { CREDIT, useHistory, yearWord } from "./history";
import type { HistoryCore } from "./history";
import { Chip, Head, Quiet } from "./parts";
import { missing } from "./words";
import { useMinute } from "../useMinute";
import { dates } from "../../zone/dates";

/** On this day (Figma 332:36762): what happened on today's date. A press opens the article. */
export function HistoryWidget({
  size,
  calendar,
  core,
  now: fixed,
}: {
  size: WidgetSize;
  calendar: CalendarView;
  core: HistoryCore;
  now?: number | undefined;
}) {
  const now = useMinute(fixed);
  const reading = useHistory(core, now);
  const days = useMemo(() => dayWords(calendar.locale), [calendar.locale]);
  const today = new Date(now);
  const page = `https://en.wikipedia.org/wiki/${dates("en-US", { month: "long" }).format(today)}_${String(today.getDate())}`;
  const head = (
    <Head
      mark={<Icon name="calendar-today" size={16} />}
      label="On this day"
      opens="Wikipedia's page of the day"
      onOpen={() => {
        core.open(page);
      }}
    >
      {size !== "S" && <Chip>{days.date(now)}</Chip>}
    </Head>
  );
  const events = reading?.value?.events ?? [];
  const [first, ...others] = events;
  if (!first) {
    return (
      <Quiet size={size} head={head}>
        {reading?.value ? "Nothing on Wikipedia's list for today." : missing("Wikipedia", reading)}
      </Quiet>
    );
  }
  const press = (event: typeof first) => ({
    type: "button" as const,
    title: `${event.text} ${CREDIT}`,
    "aria-label": `${yearWord(event.year)}: ${event.text} ${CREDIT}. Open the article`,
    onClick: () => {
      core.open(event.link);
    },
  });
  if (size === "S") {
    return (
      <div className="kd-on" data-size={size}>
        {head}
        <button {...press(first)} className="kd-on-past kd-on-past-s">
          <span className="kd-w-display-l">{yearWord(first.year)}</span>
          <span className="kd-w-caption kd-on-lines" data-lines="4" dir="auto">
            {first.text}
          </span>
        </button>
      </div>
    );
  }
  const row = (event: typeof first) => (
    <button key={`${String(event.year)}-${event.text}`} {...press(event)} className="kd-on-past kd-on-past-row">
      <span className="kd-w-title kd-on-accent">{yearWord(event.year)}</span>
      <span className="kd-w-label kd-on-lines" data-lines="2" dir="auto">
        {event.text}
      </span>
    </button>
  );
  if (size === "M") {
    return (
      <div className="kd-on" data-size={size} data-gap="8">
        {head}
        <div className="kd-on-pasts kd-on-pasts-m">{events.slice(0, 3).map(row)}</div>
      </div>
    );
  }
  const also = others[2];
  return (
    <div className="kd-on" data-size={size}>
      {head}
      <div className="kd-on-stack">
        <button {...press(first)} className="kd-on-past kd-on-past-l">
          <span className="kd-w-display-xl">{yearWord(first.year)}</span>
          <span className="kd-w-body kd-on-lines" data-lines="3" dir="auto">
            {first.text}
          </span>
        </button>
        <div className="kd-on-pasts">{others.slice(0, 2).map(row)}</div>
        {also && (
          <button {...press(also)} className="kd-on-past">
            <span className="kd-w-caption kd-on-lines" data-lines="2" dir="auto">
              {`Also on this day in ${yearWord(also.year)}: ${also.text}`}
            </span>
          </button>
        )}
      </div>
      <span className="kd-w-caption kd-on-quiet kd-on-last">{CREDIT}</span>
    </div>
  );
}
