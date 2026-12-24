import { useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { NudgeForm } from "./NudgeForm";
import { useNudge, useUse } from "./activity";
import type { Breaks } from "./breaks";
import { EVERY, breakDay, breakNudge, breakStore, endBreak, later, takeBreak } from "./breaks";
import type { LocalCore, Stretch } from "./core";
import { Bar, ChipButton, Facts, Head, Hero, Ring, TextButton } from "./parts";
import { useRings } from "./rings";
import { useStore } from "./store";
import { useTick } from "./ticker";
import { MINUTE, spanText, timeText, untilMinute } from "./when";

interface BreakWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "takeKeyboard" | "readUse" | "setNudge" | "setRings">;
  /** For tests and the design shots. */
  breaks?: Breaks;
  use?: readonly Stretch[];
  now?: number;
}

const SNOOZE = 10;

/**
 * Break reminder (Figma 274:28814): S is the time to the next break, M how
 * long you have been at it, L the day and Take it now or Snooze. Five
 * minutes away from the keyboard and mouse is a break.
 */
export function BreakWidget({ id, size, calendar, core, breaks: fixed, use: fixedUse, now: fixedNow }: BreakWidgetProps) {
  const [breaks, set] = useStore(breakStore, id, fixed);
  const ticked = useTick("minute", fixedNow);
  const use = useUse(core.readUse, ticked, fixedUse);
  const [editing, setEditing] = useState(false);
  const real = fixed === undefined;
  useNudge(id, breakNudge(breaks), real ? core.setNudge : undefined);
  const day = breakDay(breaks, use, ticked);
  useRings(id, day.on && breaks.sound ? [{ at: day.on.to, alarm: false }] : [], real ? core.setRings : undefined);

  const edit = () => {
    setEditing(true);
  };
  const every = `Every ${String(breaks.every)} min`;

  if (editing) {
    const close = () => {
      setEditing(false);
    };
    return (
      <NudgeForm
        size={size}
        icon="coffee"
        title="Break reminder"
        numbers={[{ words: "Every, min", value: breaks.every, ...EVERY }]}
        sound={breaks.sound}
        takeKeyboard={core.takeKeyboard}
        onSave={([minutes = breaks.every], sound) => {
          set((was) => ({ ...was, every: minutes, sound, snoozed: null }));
          close();
        }}
        onCancel={close}
      />
    );
  }

  const { on, due, since, now } = day;
  const at = timeText(calendar, due);
  const minutes = Math.round(untilMinute(on ? on.to : due, now) / MINUTE);
  const isDue = !on && minutes <= 0;
  const worked = Math.max(0, now - since);
  const share = on ? (now - on.from) / Math.max(1, on.to - on.from) : worked / Math.max(1, due - since);

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <button type="button" className="kl-plain" aria-label={`Break, ${every.toLowerCase()}. Change`} onClick={edit}>
          <Head icon="coffee" title="Break" />
        </button>
        {isDue ? <span className="kd-w-display-s kl-say">Time for a break</span> : <Hero figure={String(Math.max(0, minutes))} words="min" />}
        <span className="kl-foot kd-w-label">{on ? "Left of your break" : isDue ? `${spanText(worked)} without one` : `Next break at ${at}`}</span>
      </div>
    );
  }

  const head = (
    <Head icon="coffee" title="Break reminder">
      <ChipButton icon="hourglass" onClick={edit}>
        {every}
      </ChipButton>
    </Head>
  );

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        {head}
        {isDue ? <span className="kd-w-display-l">Time for a break</span> : <Hero figure={String(Math.max(0, minutes))} words={on ? "min left of your break" : "min to your break"} />}
        <span className="kl-foot kl-stack kl-most">
          <Bar share={share} />
          <span className="kd-w-caption">
            {on
              ? `The next one is ${String(breaks.every)} min after it`
              : isDue
                ? `${spanText(worked)} since your last break`
                : `${String(Math.floor(worked / MINUTE))} of ${String(Math.round((due - since) / MINUTE))} min since your last break, next at ${at}`}
          </span>
        </span>
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      {head}
      <span className="kl-body">
        <span className="kl-beside">
          <Ring px={120} stroke={10} share={share}>
            <span className="kd-w-display-l kl-digits">{isDue ? "Now" : String(Math.max(0, minutes))}</span>
            <span className="kd-w-label">{on ? "min left" : isDue ? "take a break" : "min to break"}</span>
          </Ring>
          <Facts
            facts={[
              { word: "Next break", figure: isDue ? "Now" : at },
              { word: "Breaks today", figure: String(day.today) },
              { word: "Longest stretch", figure: spanText(day.longest) },
            ]}
          />
        </span>
        <span className="kd-w-caption">{breaks.sound ? "Waits during calls and full-screen games" : "The sound is off"}</span>
      </span>
      <span className="kl-foot kl-halves">
        {on ? (
          <TextButton
            primary
            icon="check"
            onClick={() => {
              set(endBreak);
            }}
          >
            Back to it
          </TextButton>
        ) : (
          <>
            <TextButton
              primary
              icon="coffee"
              onClick={() => {
                set(takeBreak);
              }}
            >
              Take it now
            </TextButton>
            <TextButton
              icon="hourglass"
              onClick={() => {
                set((was, pressed) => ({ ...was, snoozed: later(due, pressed, SNOOZE) }));
              }}
            >
              {`Snooze ${String(SNOOZE)} min`}
            </TextButton>
          </>
        )}
      </span>
    </div>
  );
}
