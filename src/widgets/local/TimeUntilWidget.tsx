import { useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { Glyph } from "./Glyph";
import type { Countdown, Countdowns } from "./countdowns";
import { MOST_COUNTDOWNS, countdownStore, first, leftUntil, put, waited } from "./countdowns";
import { fitted, letters } from "./figure";
import { Bar, Chip, ChipButton, Field, Form, Head, Trio } from "./parts";
import { useStore } from "./store";
import { useTick } from "./ticker";
import { dateField, dayMonth, daysBetween, fromFields, shortDay, spanText, timeField, timeText, untilMinute, weekday } from "./when";
import { homePlace } from "./zones";
import { asOf } from "./newYear";

interface TimeUntilWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  takeKeyboard: () => void;
  /** For tests and the design shots. */
  countdowns?: Countdowns;
  now?: number;
}

const count = (value: number, one: string, many: string) => `${String(value)} ${value === 1 ? one : many}`;

function Editor({ size, was, now, takeKeyboard, onSave, onCancel, onRemove }: {
  size: WidgetSize;
  was: Countdown | undefined;
  now: number;
  takeKeyboard: () => void;
  onSave: (name: string, at: number) => void;
  onCancel: () => void;
  onRemove: (() => void) | undefined;
}) {
  const [name, setName] = useState(was?.name ?? "");
  const [date, setDate] = useState(was ? dateField(was.at) : "");
  const [time, setTime] = useState(was ? timeField(was.at) : "09:00");
  const at = fromFields(date, time);
  return (
    <Form
      // In the past there is nothing to count to.
      ready={at !== null && at > now}
      takeKeyboard={takeKeyboard}
      onSave={() => {
        if (at !== null) onSave(name.trim(), at);
      }}
      onCancel={onCancel}
      onRemove={onRemove}
    >
      <Field label="What for" value={name} onChange={setName} autoFocus />
      <span className="kl-fields">
        <Field type="date" label="Date" value={date} onChange={setDate} />
        {size === "S" ? null : <Field type="time" label="Time" value={time} onChange={setTime} />}
      </span>
    </Form>
  );
}

const nameOf = (one: Countdown) => (one.name === "" ? "Countdown" : one.name);

/**
 * Time until (Figma 199:1552): S is the two largest units left with how
 * much of the wait is done, M days, hours and minutes, L two more dates.
 * Press the name to change it.
 */
export function TimeUntilWidget({ id, size, calendar, takeKeyboard, countdowns: fixed, now: fixedNow }: TimeUntilWidgetProps) {
  const [kept, set] = useStore(countdownStore, id, fixed);
  const [editing, setEditing] = useState<number | null>(null);
  // The clock stops when nothing is left to count.
  const now = useTick((at) => (asOf(kept, at).some((one) => one.at > at) ? "minute" : null), fixedNow);
  const list = asOf(kept, now);
  const main = list[0];
  const { locale } = calendar;
  if (!main) return null;

  if (editing !== null) {
    const was = list.find((one) => one.id === editing);
    const close = () => {
      setEditing(null);
    };
    return (
      <div className="kl" data-size={size}>
        {size === "L" ? <Head icon="calendar-clock" title={was ? "Change date" : "New date"} /> : null}
        <Editor
          key={editing}
          size={size}
          was={was}
          now={now}
          takeKeyboard={takeKeyboard}
          onSave={(name, at) => {
            // A date moved starts its wait again; a name alone doesn't.
            set((had, today) => put(had, { id: editing, name, at, since: was?.at === at ? was.since : today }));
            close();
          }}
          onCancel={close}
          onRemove={
            was && list.length > 1
              ? () => {
                  set((had) => had.filter((one) => one.id !== was.id));
                  close();
                }
              : undefined
          }
        />
      </div>
    );
  }

  const open = (which: number) => () => {
    setEditing(which);
  };
  const left = leftUntil(main.at, now);
  const here = main.at <= now;
  const share = waited(main, now);
  const when = `${shortDay(locale, main.at, now)}, ${timeText(calendar, main.at)}`;
  const title = (text: string) => (
    <button type="button" className="kl-plain" aria-label={`${nameOf(main)}, ${when}. Change date`} onClick={open(main.id)}>
      <Head icon="calendar-clock" title={text} />
    </button>
  );
  const units = [
    { word: left.days === 1 ? "day" : "days", figure: String(left.days) },
    { word: left.hours === 1 ? "hour" : "hours", figure: String(left.hours) },
    { word: "min", figure: String(left.minutes) },
  ];

  // 1,000 days are too wide for the size's figure in a third of the tile.
  const look = (top: "l" | "xl") => `display-${fitted(String(left.days), 84, top) ?? "s"}` as const;

  if (size === "S") {
    const days = daysBetween(now, main.at);
    // Within the week the weekday says it; later, the date.
    const day = days >= 0 && days < 7 ? weekday(locale, main.at, "short") : dayMonth(locale, main.at, now);
    const both = `${day} ${timeText(calendar, main.at)}`;
    // "2036年12月25日 上午9:00" has no room: a day that far off does without its time.
    const at = letters(both) > 21 ? day : both;
    const name = nameOf(main);
    const span = here ? "Now" : spanText(untilMinute(main.at, now));
    return (
      <div className="kl" data-size="S">
        {title("Time until")}
        <span className="kl-stack kl-gap-8 kl-fill">
          <span className={`kd-w-display-${fitted(span, 136, "l") ?? "s"} kl-digits`}>{span}</span>
          <Bar share={share} />
        </span>
        {letters(name) + letters(at) > 21 ? (
          <span className="kl-foot kl-stack kl-gap-0 kd-w-label">
            <span className="kl-cut kl-most">{name}</span>
            <span>{at}</span>
          </span>
        ) : (
          <span className="kl-foot kd-w-label">{`${name}, ${at}`}</span>
        )}
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl kl-gap-8" data-size="M">
        <span className="kl-head">
          {title(nameOf(main))}
          <span className="kd-w-label kl-keep">{when}</span>
        </span>
        <Trio look={look("l")} items={units} />
        <span className="kl-foot kl-note kd-w-caption">
          <Glyph name="history" size={16} />
          <span>{here ? "The wait is over" : `Counting since ${dayMonth(locale, main.since, now)}, ${String(Math.floor(share * 100))}% of the wait done`}</span>
        </span>
      </div>
    );
  }

  const set0 = daysBetween(main.since, now);
  const given = main.since === new Date(new Date(main.since).getFullYear(), 0, 1).getTime();
  const zone = homePlace()?.name;
  return (
    <div className="kl" data-size="L">
      <span className="kl-head">
        {title("Time until")}
        <Chip icon="calendar" accent>
          <span className="kl-cut kl-chip-name">{nameOf(main)}</span>
        </Chip>
      </span>
      <span className="kl-body">
        <Trio look={look("xl")} items={units} />
        <span className="kl-stack kl-fill">
          <Bar share={share} />
          <span className="kl-between kl-fill kd-w-caption">
            {/* The one it starts with was set by nobody: its wait is the year. */}
            <span>{given ? `Since ${dayMonth(locale, main.since, now)}` : set0 === 0 ? "Set today" : `Set ${count(set0, "day", "days")} ago`}</span>
            <span>{when}</span>
          </span>
        </span>
        <span className="kl-stack kl-gap-8 kl-fill">
          <span className="kl-between kl-fill">
            <span className="kd-w-label">Also counting</span>
            {list.length < MOST_COUNTDOWNS ? (
              <ChipButton icon="add" label="New date" onClick={open(Math.max(...list.map((one) => one.id)) + 1)} />
            ) : null}
          </span>
          {list.slice(1).map((one) => (
            <button
              key={one.id}
              type="button"
              className="kl-plain kl-between kl-fill"
              aria-label={`${nameOf(one)}. Show it big`}
              onClick={() => {
                set((was) => first(was, one.id));
              }}
            >
              <span className="kd-w-title kl-cut">{nameOf(one)}</span>
              <span className="kd-w-label kl-keep">{one.at <= now ? "Now" : daysBetween(now, one.at) === 0 ? spanText(untilMinute(one.at, now)) : count(daysBetween(now, one.at), "day", "days")}</span>
            </button>
          ))}
          {list.length === 1 ? <span className="kd-w-caption">Nothing else yet</span> : null}
        </span>
      </span>
      <span className="kd-w-caption">{zone === undefined ? "Counted in your time zone" : `Counted in your time zone, ${zone}`}</span>
    </div>
  );
}
