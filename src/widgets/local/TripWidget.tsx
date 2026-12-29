import { useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { Glyph } from "./Glyph";
import { leftUntil } from "./countdowns";
import { fitted, letters } from "./figure";
import { Bar, Chip, Field, Form, GlyphButton, Head, TextButton, Trio } from "./parts";
import { useStore } from "./store";
import { useTick } from "./ticker";
import type { Trip } from "./trips";
import { pack, tripStore } from "./trips";
import { DAY, dateField, dayMonth, fromFields, shortDay, timeField, timeText } from "./when";

interface TripWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  takeKeyboard: () => void;
  /** For tests and the design shots. */
  trip?: Trip;
  now?: number;
}

function Editor({ size, was, takeKeyboard, onSave, onCancel, onRemove }: {
  size: WidgetSize;
  was: Trip | null;
  takeKeyboard: () => void;
  onSave: (trip: Trip) => void;
  onCancel: () => void;
  onRemove: (() => void) | undefined;
}) {
  const [place, setPlace] = useState(was?.place ?? "");
  const [name, setName] = useState(was?.name ?? "");
  const [date, setDate] = useState(was ? dateField(was.at) : "");
  const [time, setTime] = useState(was ? timeField(was.at) : "09:00");
  const [back, setBack] = useState(was?.back ? dateField(was.back) : "");
  const [note, setNote] = useState(was?.note ?? "");
  const [things, setThings] = useState(was && was.toPack > 0 ? String(was.toPack) : "");
  const at = fromFields(date, time);
  return (
    <Form
      ready={place.trim() !== "" && at !== null}
      takeKeyboard={takeKeyboard}
      onSave={() => {
        if (at === null) return;
        const toPack = Math.min(99, Math.max(0, Math.round(Number(things)) || 0));
        onSave({ place: place.trim(), name: name.trim(), at, back: fromFields(back, "12:00"), note: note.trim(), toPack, packed: Math.min(toPack, was?.packed ?? 0) });
      }}
      onCancel={onCancel}
      onRemove={onRemove}
    >
      <span className="kl-fields">
        <Field label="Where to" value={place} onChange={setPlace} autoFocus />
        {size === "S" ? null : <Field label="Trip name" value={name} onChange={setName} />}
      </span>
      <span className="kl-fields">
        <Field type="date" label="Leaving on" value={date} onChange={setDate} />
        {size === "S" ? null : <Field type="time" label="Leaving at" value={time} onChange={setTime} />}
      </span>
      {size === "L" ? (
        <>
          <span className="kl-asked kd-w-label">
            <span>Back on</span>
            <Field type="date" label="Back on" value={back} onChange={setBack} />
          </span>
          <Field label="Note, such as a flight and seat" value={note} onChange={setNote} />
          <Field type="number" label="Things to pack" value={things} onChange={setThings} />
        </>
      ) : null}
    </Form>
  );
}

/**
 * Trip countdown (Figma 303:34141): S is the days left, M the hours and
 * minutes too, L how packing goes. One trip, typed in by the user. Press
 * the title to change it.
 */
export function TripWidget({ id, size, calendar, takeKeyboard, trip: fixed, now: fixedNow }: TripWidgetProps) {
  const [trip, set] = useStore(tripStore, id, fixed);
  const [editing, setEditing] = useState(false);
  const now = useTick((at) => (trip && (trip.back ?? trip.at) + DAY > at ? "minute" : null), fixedNow);
  const { locale } = calendar;
  const open = () => {
    setEditing(true);
  };

  if (editing) {
    const close = () => {
      setEditing(false);
    };
    return (
      <div className="kl" data-size={size}>
        {size === "L" ? <Head icon="suitcase" title={trip ? "Change trip" : "New trip"} /> : null}
        <Editor
          size={size}
          was={trip}
          takeKeyboard={takeKeyboard}
          onSave={(next) => {
            set(() => next);
            close();
          }}
          onCancel={close}
          onRemove={
            trip && size !== "S"
              ? () => {
                  set(() => null);
                  close();
                }
              : undefined
          }
        />
      </div>
    );
  }

  if (!trip) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="suitcase" title="Trip countdown" />
        <span className="kd-w-label kl-say">Add a trip and count the days.</span>
        <span className="kl-foot">
          <TextButton icon="add" onClick={open}>
            Add trip
          </TextButton>
        </span>
      </div>
    );
  }

  const left = leftUntil(trip.at, now);
  const { days } = left;
  const gone = trip.at <= now;
  const over = gone && now > (trip.back ?? trip.at) + DAY / 2;
  const leaves = timeText(calendar, trip.at);
  const title = (text: string) => (
    <button type="button" className="kl-plain" aria-label={`${text}. Change trip`} onClick={open}>
      <Head icon="suitcase" title={text} />
    </button>
  );
  const units = [
    { word: left.days === 1 ? "day" : "days", figure: String(left.days) },
    { word: left.hours === 1 ? "hour" : "hours", figure: String(left.hours) },
    { word: "min", figure: String(left.minutes) },
  ];
  const status = over ? "Welcome back" : gone ? "You're on your way" : null;

  if (size === "S") {
    // On the day itself the hours count.
    const [figure, word] = status ? ["0", "days"] : days > 0 ? [String(days), days === 1 ? "day" : "days"] : left.hours > 0 ? [String(left.hours), left.hours === 1 ? "hour" : "hours"] : [String(left.minutes), "min"];
    // With its year the date may have no room for all of it: the day of the week goes first, then the time.
    const date = dayMonth(locale, trip.at, now);
    const most = date === dayMonth(locale, trip.at) ? Infinity : 22;
    const leaving = [`${shortDay(locale, trip.at, now)}, ${leaves}`, `${date}, ${leaves}`].find((line) => letters(line) <= most) ?? date;
    return (
      <div className="kl" data-size="S">
        {title(trip.place)}
        <span className="kl-time">
          <span className="kd-w-display-l kl-digits">{figure}</span>
          <span className="kd-w-title kl-quiet">{word}</span>
        </span>
        <span className="kl-foot kd-w-label">{status ?? leaving}</span>
      </div>
    );
  }

  const packed = trip.toPack > 0 ? `${String(trip.packed)} of ${String(trip.toPack)}` : null;

  if (size === "M") {
    const line = status ?? [`Leaving ${leaves}`, packed ? `packed ${packed}` : trip.note].filter((part) => part !== "").join(", ");
    return (
      <div className="kl kl-gap-8" data-size="M">
        <span className="kl-head">
          {title(trip.name === "" ? trip.place : `${trip.name}, ${trip.place}`)}
          <Chip icon="calendar">{shortDay(locale, trip.at, now)}</Chip>
        </span>
        <Trio look="display-l" above items={units} />
        <span className="kl-foot kl-note kd-w-caption">
          <Glyph name="plane" size={16} />
          <span className="kl-cut">{line}</span>
        </span>
      </div>
    );
  }

  const look = fitted(trip.place, 306, "xl");
  return (
    <div className="kl" data-size="L">
      <span className="kl-head">
        {title(trip.name === "" ? "Trip countdown" : trip.name)}
        <Chip icon="calendar">{shortDay(locale, trip.at, now)}</Chip>
      </span>
      <span className="kl-body">
        <span className="kl-stack kl-gap-8 kl-fill">
          <span className={`kd-w-display-${look ?? "s"} kl-place`}>{trip.place}</span>
          <span className="kd-w-label">{status ?? `Leaving at ${leaves}${trip.back === null ? "" : `, back ${shortDay(locale, trip.back, now)}`}`}</span>
        </span>
        <Trio look="display-m" above items={units} />
        {packed ? (
          <span className="kl-stack kl-gap-8 kl-fill">
            <span className="kl-between kl-fill kd-w-label">
              <span>Packed</span>
              <span className="kl-actions">
                <GlyphButton icon="minus" label="One less packed" disabled={trip.packed === 0} onClick={() => { set((was) => pack(was, -1)); }} />
                <span className="kl-ink">{packed}</span>
                <GlyphButton icon="add" label="One more packed" disabled={trip.packed === trip.toPack} onClick={() => { set((was) => pack(was, 1)); }} />
              </span>
            </span>
            <Bar share={trip.packed / trip.toPack} />
          </span>
        ) : null}
      </span>
      {trip.note === "" ? null : (
        <span className="kl-note kd-w-caption">
          <Glyph name="plane" size={16} />
          <span className="kl-cut">{trip.note}</span>
        </span>
      )}
    </div>
  );
}
