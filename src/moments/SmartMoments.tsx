import { useCallback, useId, useRef, useState, type ReactNode } from "react";
import { Icon } from "../design/Icon";
import type { IconMark, IconName } from "../design/icons";
import { MOMENT_ICONS, type MomentIconName } from "./icons";
import "./moments.css";

// The Smart moments card (Figma "Smart moments settings" 476:30609): small
// things Kaleo Dock does on its own, each with its own switch. Three work
// in v1: Focus when a meeting starts, Pause music when a call starts, and
// Quiet hours. Two are shown as coming soon. The rules behind them are
// crates/core/src/moments.rs.

/** The switches, as the core keeps them (crates/core/src/moments.rs, `Switches`). */
export interface MomentSwitches {
  meetingFocus: boolean;
  pauseOnCall: boolean;
  quietHours: boolean;
  /** Minutes after midnight: 22:00 is 1320. */
  quietFrom: number;
  /** Minutes after midnight: 07:00 is 420. */
  quietTo: number;
}

export const DEFAULT_SWITCHES: MomentSwitches = {
  meetingFocus: false,
  pauseOnCall: false,
  quietHours: false,
  quietFrom: 22 * 60,
  quietTo: 7 * 60,
};

/** "22:00" for 1320. */
export function clockOf(minutes: number): string {
  const whole = ((Math.round(minutes) % 1440) + 1440) % 1440;
  return `${String(Math.floor(whole / 60)).padStart(2, "0")}:${String(whole % 60).padStart(2, "0")}`;
}

/**
 * A time as the PC's own clock says it: "22:00" on a 24 hour clock,
 * "10:00 PM" on a 12 hour one, as the fields beside it show it (KD-111).
 */
export function clockWords(minutes: number, hour12: boolean): string {
  if (!hour12) return clockOf(minutes);
  const whole = ((Math.round(minutes) % 1440) + 1440) % 1440;
  const hours = Math.floor(whole / 60);
  return `${String(((hours + 11) % 12) + 1)}:${String(whole % 60).padStart(2, "0")} ${hours < 12 ? "AM" : "PM"}`;
}

/** 1320 for "22:00"; null for what is not a time. */
export function minutesOf(clock: string): number | null {
  const found = /^(\d{1,2}):(\d{2})$/.exec(clock.trim());
  if (!found) return null;
  const hours = Number(found[1]);
  const minutes = Number(found[2]);
  return hours < 24 && minutes < 60 ? hours * 60 + minutes : null;
}

type Name = IconName | MomentIconName;

function Glyph({ name, size = 16 }: { name: Name; size?: 12 | 16 }) {
  // The app's own icons are drawn at 16 here; only the card's own come smaller.
  if (!(name in MOMENT_ICONS)) return <Icon name={name as IconName} size={16} />;
  const marks: readonly IconMark[] = MOMENT_ICONS[name as MomentIconName][16];
  return (
    <svg className="kd-icon" data-icon={name} width={size} height={size} viewBox="0 0 16 16" fill="none" aria-hidden="true" focusable="false">
      {marks.map(([d, width, , evenodd]) =>
        width > 0 ? (
          <path key={d} d={d} stroke="currentColor" strokeWidth={width} strokeLinecap="round" strokeLinejoin="round" />
        ) : (
          <path key={d} d={d} fill="currentColor" fillRule={evenodd ? "evenodd" : undefined} />
        ),
      )}
    </svg>
  );
}

function Row({
  icon,
  title,
  words,
  tag,
  note,
  end,
}: {
  icon: Name;
  title: string;
  words: string;
  /** A small note under the words, read with them: where it reads from. */
  note?: string;
  /** What stands there in its place: quiet hours' times. */
  tag?: ReactNode;
  /** The switch, which the words describe, or "Coming soon". */
  end: (describedby: string) => ReactNode;
}) {
  const id = useId();
  return (
    <li className="moment-row">
      <span className="moment-icon">
        <Glyph name={icon} />
      </span>
      <span className="moment-words">
        <span className="moment-title">{title}</span>
        <span className="moment-detail" id={`${id}-words`}>
          {words}
        </span>
        {note !== undefined && (
          <span className="moment-tag" id={`${id}-note`}>
            {note}
          </span>
        )}
        {tag}
      </span>
      {end(note === undefined ? `${id}-words` : `${id}-words ${id}-note`)}
    </li>
  );
}

function Switch({
  label,
  describedby,
  on,
  disabled = false,
  onChange,
}: {
  label: string;
  describedby: string;
  on: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <button
      type="button"
      className="moment-switch"
      role="switch"
      aria-checked={on}
      aria-label={label}
      aria-describedby={describedby}
      disabled={disabled}
      onClick={() => {
        onChange(!on);
      }}
    >
      <span className="moment-switch-knob" />
    </button>
  );
}

/** "Coming soon", with its small hourglass (Figma 1069:54744: 12 px, 5 from the words). */
const Soon = () => (
  <span className="moment-soon">
    <Glyph name="hourglass" size={12} />
    Coming soon
  </span>
);

/** Quiet hours' times: a tag that says them, and two fields once it is pressed. */
function Hours({
  from,
  to,
  hour12,
  onChange,
}: {
  from: number;
  to: number;
  /** The PC's clock is a 12 hour one. */
  hour12: boolean;
  onChange: (from: number, to: number) => void;
}) {
  const [editing, setEditing] = useState(false);
  // The keyboard goes with the press: to the first field, and back.
  const edited = useRef(false);
  const focusTag = useCallback((button: HTMLButtonElement | null) => {
    if (button && edited.current) button.focus();
  }, []);
  if (!editing) {
    const words = `${clockWords(from, hour12)} to ${clockWords(to, hour12)}`;
    return (
      <button
        ref={focusTag}
        type="button"
        className="moment-tag moment-tag-button"
        aria-label={`Quiet hours, ${words}. Change`}
        onClick={() => {
          edited.current = true;
          setEditing(true);
        }}
      >
        {words}
      </button>
    );
  }
  // A time is kept when the field is left or Enter is pressed, not at
  // every key: typing "11 PM" passes through 1 PM on its way (KD-107).
  const field = (label: string, value: number, set: (minutes: number) => void, first = false) => {
    const keep = (input: HTMLInputElement) => {
      const minutes = minutesOf(input.value);
      if (minutes !== null && minutes !== value) set(minutes);
    };
    return (
      <input
        className="moment-time"
        type="time"
        aria-label={label}
        autoFocus={first}
        defaultValue={clockOf(value)}
        onBlur={(event) => {
          keep(event.currentTarget);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") keep(event.currentTarget);
        }}
      />
    );
  };
  return (
    <span className="moment-hours">
      {field("Quiet hours start", from, (minutes) => {
        onChange(minutes, to);
      }, true)}
      <span className="moment-detail">to</span>
      {field("Quiet hours end", to, (minutes) => {
        onChange(from, minutes);
      })}
      <button
        type="button"
        className="moment-tag moment-tag-button"
        onClick={() => {
          setEditing(false);
        }}
      >
        Done
      </button>
    </span>
  );
}

export function SmartMoments({
  value,
  calendar,
  hour12 = false,
  onChange,
}: {
  value: MomentSwitches;
  /** A calendar link is set: without one, no meeting can start Focus. */
  calendar: boolean;
  /** The PC's clock is a 12 hour one: quiet hours' times are said its way. */
  hour12?: boolean;
  onChange: (next: MomentSwitches) => void;
}) {
  return (
    <section className="moments" aria-label="Smart moments">
      <ul className="moments-list">
        <Row
          icon="calendar"
          title="Focus when a meeting starts"
          words="Turns on Do not disturb for the length of the event, then turns it off."
          note={calendar ? "From your calendar" : "Needs a calendar: add one in the Next event widget"}
          end={(describedby) => (
            <Switch
              describedby={describedby}
              label="Focus when a meeting starts"
              on={value.meetingFocus}
              onChange={(on) => {
                onChange({ ...value, meetingFocus: on });
              }}
            />
          )}
        />
        <Row
          icon="music"
          title="Pause music when a call starts"
          words="Pauses the player in the Island when the mic or camera turns on, and plays it again after."
          end={(describedby) => (
            <Switch
              describedby={describedby}
              label="Pause music when a call starts"
              on={value.pauseOnCall}
              onChange={(on) => {
                onChange({ ...value, pauseOnCall: on });
              }}
            />
          )}
        />
        <Row
          icon="sparkle"
          title="Warn before an AI limit runs out"
          words="A notification at 80% and 95% of your Claude Code, Codex or Grok Build limit."
          note="80% and 95%"
          end={() => <Soon />}
        />
        <Row
          icon="receipt"
          title="Remind before a subscription renews"
          words="Two days before, with the price and the card it will use."
          note="2 days before"
          end={() => <Soon />}
        />
        <Row
          icon="bell-off"
          title="Quiet hours"
          words="No notifications at night. Everything waits in the list."
          tag={
            <Hours
              from={value.quietFrom}
              to={value.quietTo}
              hour12={hour12}
              onChange={(quietFrom, quietTo) => {
                onChange({ ...value, quietFrom, quietTo });
              }}
            />
          }
          end={(describedby) => (
            <Switch
              describedby={describedby}
              label="Quiet hours"
              on={value.quietHours}
              onChange={(on) => {
                onChange({ ...value, quietHours: on });
              }}
            />
          )}
        />
      </ul>
      <p className="moments-foot">
        All of it runs on this PC. Nothing is sent anywhere. What Kaleo Dock turns on by
        itself, it turns off again, unless you have switched it since.
      </p>
    </section>
  );
}
