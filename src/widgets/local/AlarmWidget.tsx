import { useMemo, useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { Switch } from "../../design/Switch";
import type { Alarm, Alarms, Ringing } from "./alarms";
import {
  EVERY_DAY,
  MOST_ALARMS,
  comingRings,
  daysText,
  isOn,
  remove,
  replace,
  ringingNow,
  toggleDay,
  turn,
  useAlarms,
  weekdays,
} from "./alarms";
import type { LocalCore } from "./core";
import { Chip, Field, Form, Head, TextButton, Time } from "./parts";
import { useAnswers, useRings } from "./rings";
import { useTick } from "./ticker";
import { daysBetween, spanText, timeParts, timeWords, untilMinute, weekday, weekdayLetter, MINUTE } from "./when";
import type { TimeParts } from "./when";

interface AlarmWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "takeKeyboard" | "setRings" | "alarm">;
  /** For tests and the design shots. */
  alarms?: Alarms;
  now?: number;
}

const two = (value: number) => String(value).padStart(2, "0");

/** Seven round days, filled when the alarm rings on them. */
function Days({ days, firstDay, long, letters, onPress }: { days: readonly number[]; firstDay: number; long: readonly string[]; letters: readonly string[]; onPress: (day: number) => void }) {
  return (
    <span className="kl-days" role="group" aria-label="Repeats on">
      {EVERY_DAY.map((step) => (step + firstDay) % 7).map((day) => (
        <button
          key={day}
          type="button"
          className="kl-weekday kd-w-label"
          aria-pressed={days.includes(day)}
          aria-label={long[day]}
          onClick={() => {
            onPress(day);
          }}
        >
          {letters[day]}
        </button>
      ))}
    </span>
  );
}

function Editor({ size, alarm, names, firstDay, takeKeyboard, onSave, onCancel, onRemove }: {
  size: WidgetSize;
  alarm: Alarm;
  names: { long: readonly string[]; letters: readonly string[] };
  firstDay: number;
  takeKeyboard: () => void;
  onSave: (alarm: Alarm) => void;
  onCancel: () => void;
  onRemove: (() => void) | undefined;
}) {
  const [time, setTime] = useState(`${two(Math.floor(alarm.at / 60))}:${two(alarm.at % 60)}`);
  const [name, setName] = useState(alarm.name);
  const [days, setDays] = useState(alarm.days);
  const read = /^(\d{2}):(\d{2})/.exec(time);
  return (
    <Form
      ready={read !== null}
      takeKeyboard={takeKeyboard}
      onSave={() => {
        if (read) onSave({ ...alarm, at: Number(read[1]) * 60 + Number(read[2]), name: name.trim(), days });
      }}
      onCancel={onCancel}
      onRemove={onRemove}
    >
      <span className="kl-fields">
        <Field type="time" label="Time" value={time} onChange={setTime} autoFocus />
        {size === "S" ? null : <Field label="Name" value={name} onChange={setName} />}
      </span>
      {size === "S" ? null : (
        <Days
          days={days}
          firstDay={firstDay}
          {...names}
          onPress={(day) => {
            setDays((was) => (was.includes(day) ? was.filter((one) => one !== day) : [...was, day].sort()));
          }}
        />
      )}
    </Form>
  );
}

/** "Tomorrow", "Today", "Wednesday". */
function dayWord(locale: string, now: number, at: number): string {
  const days = daysBetween(now, at);
  return days === 0 ? "Today" : days === 1 ? "Tomorrow" : weekday(locale, at);
}

/**
 * Alarm (Figma 171:718): S and M are the next alarm, L lists them all with
 * their switches. It rings with one of Windows' own alarm sounds until it
 * is stopped, for a minute at most.
 */
export function AlarmWidget({ id, size, calendar, core, alarms: fixed, now: fixedNow }: AlarmWidgetProps) {
  const now = useTick("minute", fixedNow);
  const [alarms, set] = useAlarms(id, now, fixed);
  const [editing, setEditing] = useState<number | null>(null);
  const { locale, firstDay } = calendar;
  const names = useMemo(
    () => ({
      long: weekdays((ms) => weekday(locale, ms)),
      short: weekdays((ms) => weekday(locale, ms, "short")),
      // The calendar's own: in Arabic and Chinese every name starts the same.
      letters: weekdays((ms) => weekdayLetter(locale, ms)),
    }),
    [locale],
  );
  const coming = comingRings(alarms, now);
  useRings(id, coming.map(({ alarm, at, wall }) => ({ at, wall, id: alarm.id, alarm: true, name: alarm.name })), fixed === undefined ? core.setRings : undefined);
  useAnswers(id, fixed === undefined ? core.alarm : undefined);

  const flip = (alarm: Alarm) => (on: boolean) => {
    set((was, at) => replace(was, turn(alarm, on, at)));
  };
  const timeOf = (alarm: Alarm) => timeParts(calendar, alarm.at * MINUTE, "UTC");
  const said = (alarm: Alarm) => timeWords(timeOf(alarm));

  const ringing = ringingNow(alarms, now);
  if (ringing) {
    return (
      <Ring
        size={size}
        ring={ringing}
        time={timeOf(ringing.alarm)}
        onStop={() => {
          void core.alarm?.stop(id);
        }}
        onSnooze={() => {
          void core.alarm?.snooze(id);
        }}
      />
    );
  }

  if (editing !== null) {
    const had = alarms.list.find((alarm) => alarm.id === editing);
    const close = () => {
      setEditing(null);
    };
    return (
      <div className="kl" data-size={size}>
        {size === "L" ? <Head icon="alarm" title={had ? "Change alarm" : "New alarm"} /> : null}
        <Editor
          key={editing}
          size={size}
          alarm={had ?? { id: editing, at: 7 * 60, days: [], name: "", on: true, once: null }}
          names={names}
          firstDay={firstDay}
          takeKeyboard={core.takeKeyboard}
          onSave={(alarm) => {
            set((was, at) => replace(was, turn(alarm, true, at)));
            close();
          }}
          onCancel={close}
          onRemove={
            had && size !== "S"
              ? () => {
                  set((was) => remove(was, had.id));
                  close();
                }
              : undefined
          }
        />
      </div>
    );
  }

  const add = () => {
    setEditing(Math.max(0, ...alarms.list.map((alarm) => alarm.id)) + 1);
  };
  const next = coming[0];
  const main = next?.alarm ?? alarms.list[0];

  if (size === "L") {
    return (
      <div className="kl" data-size="L">
        <Head icon="alarm" title="Alarms">
          {next ? <Chip icon="hourglass">{`Next in ${spanText(untilMinute(next.at, now))}`}</Chip> : null}
        </Head>
        <span className="kl-body kl-gap-8">
          {alarms.list.map((alarm) => {
            const on = isOn(alarm, now);
            const days = daysText(alarm.days, names.long, names.short, firstDay);
            return (
              <span key={alarm.id} className="kl-well kl-alarm-row" data-off={on ? undefined : ""}>
                <button type="button" className="kl-plain kl-stack" aria-label={`${said(alarm)}, ${days}. Change alarm`} onClick={() => { setEditing(alarm.id); }}>
                  <Time {...timeOf(alarm)} look="display-s" />
                  <span className="kd-w-label kl-cut">
                    <bdi>{days}</bdi>
                    {alarm.name === "" ? null : (
                      <>
                        {", "}
                        <bdi>{alarm.name}</bdi>
                      </>
                    )}
                  </span>
                </button>
                <Switch on={on} label={`Alarm at ${said(alarm)}`} onChange={flip(alarm)} />
              </span>
            );
          })}
          {alarms.list.length === 0 ? <span className="kd-w-label">No alarms yet</span> : null}
        </span>
        {alarms.list.length < MOST_ALARMS ? (
          <TextButton icon="add" wide onClick={add}>
            Add alarm
          </TextButton>
        ) : null}
      </div>
    );
  }

  if (!main) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="alarm" title="Alarm" />
        <span className="kd-w-label">No alarms yet</span>
        <span className="kl-foot">
          <TextButton icon="add" onClick={add}>
            Add alarm
          </TextButton>
        </span>
      </div>
    );
  }

  const on = isOn(main, now);
  const toggle = <Switch on={on} label={`Alarm at ${said(main)}`} onChange={flip(main)} />;
  const time = (
    <button type="button" className="kl-plain" aria-label={`${said(main)}. Change alarm`} onClick={() => { setEditing(main.id); }}>
      <Time {...timeOf(main)} look="display-l" />
    </button>
  );
  const snoozed = next !== undefined && next.at === alarms.snoozed?.at;
  const wait = next ? `${snoozed ? "snoozed, " : ""}in ${spanText(untilMinute(next.at, now))}` : "";
  const waiting = `${wait.charAt(0).toUpperCase()}${wait.slice(1)}`;

  if (size === "S") {
    return (
      <div className="kl" data-size="S" data-off={on ? undefined : ""}>
        <Head icon="alarm" title={main.name === "" ? "Alarm" : main.name}>
          {toggle}
        </Head>
        {time}
        <span className="kl-foot kd-w-label">{/* Ten minutes away at most, so no day: with one the line has no room. */}{!next ? "Off" : snoozed ? waiting : `${dayWord(locale, now, next.at)}, ${wait}`}</span>
      </div>
    );
  }

  return (
    <div className="kl" data-size="M" data-off={on ? undefined : ""}>
      <Head icon="alarm" title={next ? "Next alarm" : "Alarm"}>
        {toggle}
      </Head>
      <span className="kl-alarm-m">
        {time}
        <span className="kl-stack kl-gap-0">
          <span className="kd-w-title">{next ? dayWord(locale, now, next.at) : "Off"}</span>
          <span className="kd-w-label kl-cut">{next ? waiting : daysText(main.days, names.long, names.short, firstDay)}</span>
        </span>
      </span>
      <Days
        days={main.days}
        firstDay={firstDay}
        {...names}
        onPress={(day) => {
          set((was, at) => replace(was, toggleDay(main, day, at)));
        }}
      />
    </div>
  );
}

/** While it rings (no Figma state): the time, Stop and Snooze. */
function Ring({ size, ring, time, onStop, onSnooze }: { size: WidgetSize; ring: Ringing; time: TimeParts; onStop: () => void; onSnooze: () => void }) {
  return (
    <div className="kl" data-size={size} role="alert">
      <Head icon="alarm" title={ring.alarm.name === "" ? "Alarm" : ring.alarm.name}>
        {size === "S" ? null : <Chip accent>Ringing</Chip>}
      </Head>
      <Time {...time} look={size === "S" ? "display-l" : "hero"} />
      <span className="kl-actions kl-foot">
        <TextButton primary onClick={onStop}>
          Stop
        </TextButton>
        <TextButton onClick={onSnooze}>Snooze</TextButton>
      </span>
    </div>
  );
}
