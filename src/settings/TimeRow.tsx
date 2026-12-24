import { useState } from "react";
import { Row } from "./controls";

const clock = (minutes: number) =>
  [Math.floor(minutes / 60), minutes % 60].map((part) => String(part).padStart(2, "0")).join(":");

/** Null for a time that isn't whole. */
export function minutesOf(text: string): number | null {
  const parts = /^(\d{2}):(\d{2})/.exec(text);
  return parts ? Number(parts[1]) * 60 + Number(parts[2]) : null;
}

/**
 * What is typed stays in the field and is saved on Enter or when it is left:
 * each key makes another whole time ("11" is 1 AM on its way), and one saved
 * and shown again takes the place of what is being typed.
 */
function TimeField({ label, value, onSave }: { label: string; value: number; onSave: (value: number) => void }) {
  const [typed, setTyped] = useState<string | null>(null);
  const save = () => {
    const next = typed === null ? null : minutesOf(typed);
    // A time that isn't whole goes back to the one that is saved.
    setTyped(null);
    if (next !== null && next !== value) onSave(next);
  };
  return (
    <input
      type="time"
      className="kd-set-field"
      aria-label={label}
      value={typed ?? clock(value)}
      onChange={(event) => {
        setTyped(event.currentTarget.value);
      }}
      onBlur={save}
      onKeyDown={(event) => {
        if (event.key === "Enter") save();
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
  onChange,
}: {
  /** What the times do; `nextDay` is ", the next day" where they pass midnight. */
  text: (nextDay: string) => string;
  labels: readonly [from: string, to: string];
  /** Minutes after midnight. */
  from: number;
  to: number;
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
            onSave={(next) => {
              onChange(next, to);
            }}
          />
          <span aria-hidden="true">to</span>
          <TimeField
            label={labels[1]}
            value={to}
            onSave={(next) => {
              onChange(from, next);
            }}
          />
        </span>
      )}
    />
  );
}
