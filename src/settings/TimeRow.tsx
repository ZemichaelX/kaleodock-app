import { useState } from "react";
import { Row } from "./controls";
import { readTime } from "./time";

/** The PC's clock: how it writes a time of day, and whether it has 12 hours. */
export interface DayClock {
  words: (minutes: number) => string;
  hour12: boolean;
}

/** How far an arrow key moves a time. */
const STEP = 15;

/**
 * A time, written as the PC's clock writes it. Windows' own field follows
 * the language of the page instead, and said "10:00 PM" beside "22:00".
 * What is typed stays in the field and is saved on Enter or when it is left;
 * what isn't a time goes back to the one that is saved.
 */
function TimeField({ label, value, clock, onSave }: { label: string; value: number; clock: DayClock; onSave: (value: number) => void }) {
  // What stands in the field, and the time in it, while it isn't saved.
  const [typed, setTyped] = useState<{ text: string; time: number | null } | null>(null);
  const save = () => {
    const next = typed?.time ?? null;
    setTyped(null);
    if (next !== null && next !== value) onSave(next);
  };
  return (
    <input
      type="text"
      className="kd-set-field kd-set-time"
      aria-label={label}
      autoComplete="off"
      spellCheck={false}
      maxLength={12}
      value={typed?.text ?? clock.words(value)}
      onFocus={(event) => {
        event.currentTarget.select();
      }}
      onChange={(event) => {
        const text = event.currentTarget.value;
        setTyped({ text, time: readTime(text, value, clock.hour12) });
      }}
      onBlur={save}
      onKeyDown={(event) => {
        if (event.key === "Enter") save();
        if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
        event.preventDefault();
        const time = ((typed?.time ?? value) + (event.key === "ArrowUp" ? STEP : -STEP) + 1440) % 1440;
        setTyped({ text: clock.words(time), time });
      }}
    />
  );
}

/** A row with two times, "from" and "to". A field with its own name each. */
export function TimeRow({
  text,
  labels,
  from,
  to,
  clock,
  onChange,
}: {
  /** What the times do; `nextDay` is ", the next day" where they pass midnight. */
  text: (nextDay: string) => string;
  labels: readonly [from: string, to: string];
  /** Minutes after midnight. */
  from: number;
  to: number;
  clock: DayClock;
  onChange: (from: number, to: number) => void;
}) {
  return (
    <Row
      title="Time"
      text={from === to ? "Pick two different times." : text(to < from ? ", the next day" : "")}
      control={() => (
        <span className="kd-set-times">
          <TimeField
            label={labels[0]}
            value={from}
            clock={clock}
            onSave={(next) => {
              onChange(next, to);
            }}
          />
          <span aria-hidden="true">to</span>
          <TimeField
            label={labels[1]}
            value={to}
            clock={clock}
            onSave={(next) => {
              onChange(from, next);
            }}
          />
        </span>
      )}
    />
  );
}
