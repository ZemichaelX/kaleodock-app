import { Private, Row, Rows, ToggleRow } from "../settings/controls";
import { TimeRow } from "../settings/TimeRow";
import type { IconMark } from "../design/icons";
import { MOMENT_ICONS } from "./icons";

// Smart moments (Figma "Smart moments settings" 476:30609), in the rows every
// page of Settings is built of (KD-234): small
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

const HOURGLASS: readonly IconMark[] = MOMENT_ICONS.hourglass[16];

/** "22:00" for 1320. */
export function clockOf(minutes: number): string {
  const whole = ((Math.round(minutes) % 1440) + 1440) % 1440;
  return `${String(Math.floor(whole / 60)).padStart(2, "0")}:${String(whole % 60).padStart(2, "0")}`;
}

/**
 * A time as the PC's own clock says it: "22:00" on a 24 hour clock,
 * "10:00 PM" on a 12 hour one, as the fields under it show it (KD-111).
 */
export function clockWords(minutes: number, hour12: boolean): string {
  if (!hour12) return clockOf(minutes);
  const whole = ((Math.round(minutes) % 1440) + 1440) % 1440;
  const hours = Math.floor(whole / 60);
  return `${String(((hours + 11) % 12) + 1)}:${String(whole % 60).padStart(2, "0")} ${hours < 12 ? "AM" : "PM"}`;
}

/** "Coming soon", with its small hourglass (Figma 1069:54744: 12 px, 5 from the words). */
const Soon = () => (
  <span className="kd-set-chip">
    <svg className="kd-icon" data-icon="hourglass" width={12} height={12} viewBox="0 0 16 16" fill="none" aria-hidden="true" focusable="false">
      {HOURGLASS.map(([d, width, , evenodd]) =>
        width > 0 ? (
          <path key={d} d={d} stroke="currentColor" strokeWidth={width} strokeLinecap="round" strokeLinejoin="round" />
        ) : (
          <path key={d} d={d} fill="currentColor" fillRule={evenodd ? "evenodd" : undefined} />
        ),
      )}
    </svg>
    Coming soon
  </span>
);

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
  const { quietFrom, quietTo } = value;
  return (
    <>
      <Rows>
        <ToggleRow
          title="Focus when a meeting starts"
          text={`Turns on Do not disturb for the length of the event, then turns it off. ${
            calendar ? "Reads the calendar of your Next event widget." : "Needs a calendar: add one in the Next event widget."
          }`}
          on={value.meetingFocus}
          onChange={(meetingFocus) => {
            onChange({ ...value, meetingFocus });
          }}
        />
        <ToggleRow
          title="Pause music when a call starts"
          text="Pauses the player in the Island when the mic or camera turns on, and plays it again after."
          on={value.pauseOnCall}
          onChange={(pauseOnCall) => {
            onChange({ ...value, pauseOnCall });
          }}
        />
        <Row
          title="Warn before an AI limit runs out"
          text="A notification at 80% and 95% of your Claude Code, Codex or Grok Build limit."
          control={() => <Soon />}
        />
        <Row
          title="Remind before a subscription renews"
          text="Two days before, with the price and the card it will use."
          control={() => <Soon />}
        />
        <ToggleRow
          title="Quiet hours"
          text={`No notifications from ${clockWords(quietFrom, hour12)} to ${clockWords(quietTo, hour12)}. Everything waits in the list.`}
          on={value.quietHours}
          onChange={(quietHours) => {
            onChange({ ...value, quietHours });
          }}
        />
        <TimeRow
          text={(nextDay) => `Quiet hours start at the first and end at the second${nextDay}.`}
          labels={["Quiet hours start", "Quiet hours end"]}
          from={quietFrom}
          to={quietTo}
          onChange={(from, to) => {
            onChange({ ...value, quietFrom: from, quietTo: to });
          }}
        />
      </Rows>
      <Private>
        All of it runs on this PC. Nothing is sent anywhere. What Kaleo Dock turns on by itself, it turns off again, unless you have switched it since.
      </Private>
    </>
  );
}
