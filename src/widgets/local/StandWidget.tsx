import { useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { NudgeForm } from "./NudgeForm";
import { HOURS, began, dueAt, standingHours, useNudge, useUse } from "./activity";
import type { Stands } from "./breaks";
import { STAND, STAND_EVERY, later, standNudge, standStore } from "./breaks";
import type { LocalCore, Stretch } from "./core";
import { Blocks, Chip, Head, Hero, TextButton } from "./parts";
import { useStore } from "./store";
import { useTick } from "./ticker";
import { MINUTE, spanText, timeText } from "./when";

interface StandWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "takeKeyboard" | "readUse" | "setNudge">;
  /** For tests and the design shots. */
  stands?: Stands;
  use?: readonly Stretch[];
  now?: number;
}

const SNOOZE = 15;

/**
 * Stand up (Figma 274:30190): the hours of the day with a stand in them. Two
 * minutes without the keyboard and mouse count as one, which is as much as
 * the PC can tell.
 */
export function StandWidget({ id, size, calendar, core, stands: fixed, use: fixedUse, now: fixedNow }: StandWidgetProps) {
  const [stands, set] = useStore(standStore, id, fixed);
  const now = useTick("minute", fixedNow);
  const use = useUse(core.readUse, now, fixedUse);
  const [editing, setEditing] = useState(false);
  useNudge(id, standNudge(stands), fixed === undefined ? core.setNudge : undefined);

  if (editing) {
    const close = () => {
      setEditing(false);
    };
    return (
      <NudgeForm
        size={size}
        icon="person-standing"
        title="Stand up"
        numbers={[]}
        sound={stands.sound}
        takeKeyboard={core.takeKeyboard}
        onSave={(_, sound) => {
          set((was) => ({ ...was, sound }));
          close();
        }}
        onCancel={close}
      />
    );
  }

  const hours = standingHours(use, STAND, now);
  const stood = String(hours.filter((hour) => hour.stood).length);
  const since = began(use, STAND, now);
  const due = dueAt(since, STAND_EVERY, stands.snoozed);
  const isDue = due - now < MINUTE;
  const sat = now - since;
  const title = (words: string) => (
    <button type="button" className="kl-plain" aria-label={`${words}. Change the sound`} onClick={() => { setEditing(true); }}>
      <Head icon="person-standing" title={words} />
    </button>
  );

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        {title("Stand")}
        <Hero figure={stood} words={`of ${String(HOURS)}h`} />
        <span className="kl-foot kd-w-label">{isDue ? "Time to stand up" : `Stand up at ${timeText(calendar, due)}`}</span>
      </div>
    );
  }

  const head = (
    <span className="kl-head">
      {title("Stand up")}
      {sat < MINUTE ? <Chip state="ok">Just sat down</Chip> : <Chip state="warn">{isDue ? "Time to stand up" : `Sitting ${sat < 60 * MINUTE ? `${String(Math.floor(sat / MINUTE))} min` : spanText(sat)}`}</Chip>}
    </span>
  );
  const strip = (tall: number, marks: readonly number[]) => (
    <span className="kl-stack kl-most">
      <Blocks filled={hours.map((hour) => hour.stood)} tall={tall} />
      <span className="kl-ends">
        {marks.map((mark) => (
          <span key={mark} className="kd-w-caption" style={{ gridColumn: mark + 1 }} data-end={mark === HOURS - 1 ? "" : undefined}>
            {timeText(calendar, hours[mark]?.at ?? now)}
          </span>
        ))}
      </span>
    </span>
  );

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        {head}
        <Hero figure={stood} words={`of ${String(HOURS)} hours with a stand`} />
        <span className="kl-foot">{strip(12, [0, HOURS - 1])}</span>
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      {head}
      <span className="kl-body">
        <span className="kl-stack kl-gap-0">
          <Hero figure={stood} words={`of ${String(HOURS)} hours`} look="display-xl" />
          <span className="kd-w-label">Stand for two minutes in each hour</span>
        </span>
        {strip(20, [0, 5, HOURS - 1])}
        <span className="kl-stack kl-most">
          <span className="kl-between kl-fill">
            <span className="kd-w-label">Next reminder</span>
            <span className="kd-w-label kl-ink">{isDue ? "Now" : timeText(calendar, due)}</span>
          </span>
          <span className="kl-between kl-fill">
            <span className="kd-w-label">Sitting since</span>
            <span className="kd-w-label kl-ink">{timeText(calendar, since)}</span>
          </span>
        </span>
      </span>
      <span className="kl-foot kl-halves">
        <TextButton
          icon="hourglass"
          onClick={() => {
            set((was, at) => ({ ...was, snoozed: later(due, at, SNOOZE) }));
          }}
        >
          {`Snooze ${String(SNOOZE)} min`}
        </TextButton>
      </span>
    </div>
  );
}
