import { useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { localesOf } from "../../tray/clock";
import { NudgeForm } from "./NudgeForm";
import { useNudge, useUse } from "./activity";
import type { LocalCore, Stretch } from "./core";
import type { Eyes } from "./eyes";
import { EVERY, REST, eyeDay, eyeNudge, eyeStore, restNow, skipRest } from "./eyes";
import { Bar, ChipButton, Facts, Head, Hero, Ring, TextButton } from "./parts";
import { useStore } from "./store";
import { useTick } from "./ticker";
import { MINUTE, timeText, untilMinute } from "./when";

interface EyeWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "takeKeyboard" | "readUse" | "setNudge">;
  /** For tests and the design shots. */
  eyes?: Eyes;
  use?: readonly Stretch[];
  now?: number;
}

/** Twenty feet, or six metres where nobody thinks in feet. */
export function farAway(locale: string): string {
  try {
    const { region } = new Intl.Locale(localesOf(locale)[0] ?? "en");
    return ["US", "GB", "CA", "LR", "MM"].includes(region ?? "") ? "20 ft" : "6 m";
  } catch {
    return "6 m";
  }
}

/**
 * Eye rest (Figma 274:31133): every 20 minutes at the PC, look 20 feet away
 * for 20 seconds. The rest counts down by itself when it is due, and a
 * minute away from the PC starts the 20 minutes again.
 */
export function EyeWidget({ id, size, calendar, core, eyes: fixed, use: fixedUse, now: fixedNow }: EyeWidgetProps) {
  const [eyes, set] = useStore(eyeStore, id, fixed);
  const [due, setDue] = useState(0);
  // By the second around a rest, or it would come and go between two minutes.
  const ticked = useTick((at) => (at > due - MINUTE && at < due + REST + MINUTE ? "second" : "minute"), fixedNow);
  const use = useUse(core.readUse, ticked, fixedUse);
  const [editing, setEditing] = useState(false);
  useNudge(id, eyeNudge(eyes), fixed === undefined ? core.setNudge : undefined);
  const day = eyeDay(eyes, use, ticked);
  const { now } = day;
  const watch = day.until === null ? day.due : day.since;
  if (watch !== due) setDue(watch);

  const edit = () => {
    setEditing(true);
  };
  if (editing) {
    const close = () => {
      setEditing(false);
    };
    return (
      <NudgeForm
        size={size}
        icon="eye"
        title="Eye rest"
        numbers={[]}
        sound={eyes.sound}
        takeKeyboard={core.takeKeyboard}
        onSave={(_, sound) => {
          set((was) => ({ ...was, sound }));
          close();
        }}
        onCancel={close}
      />
    );
  }

  const far = farAway(calendar.locale);
  const resting = day.until !== null;
  const at = timeText(calendar, day.due);
  const figure = day.until === null ? String(Math.max(1, Math.round(untilMinute(day.due, now) / MINUTE))) : String(Math.ceil((day.until - now) / 1000));
  const share = day.until === null ? (now - day.since) / EVERY : 1 - (day.until - now) / REST;

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <button type="button" className="kl-plain" aria-label="Eye rest. Change the sound" onClick={edit}>
          <Head icon="eye" title="Eye rest" />
        </button>
        <Hero figure={figure} words={resting ? "s" : "min"} />
        <span className="kl-foot kd-w-label">{resting ? `Look ${far} away` : `Next rest at ${at}`}</span>
      </div>
    );
  }

  const head = (
    <Head icon="eye" title="Eye rest">
      <ChipButton icon="eye" onClick={edit}>
        20-20-20
      </ChipButton>
    </Head>
  );

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        {head}
        <Hero figure={figure} words={resting ? `s, look ${far} away` : "min to your next rest"} />
        <span className="kl-foot kl-stack kl-most">
          <Bar share={share} />
          <span className="kd-w-caption">{resting ? `The next one is at ${at}` : `At ${at}, look ${far} away for 20s`}</span>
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
            <span className="kd-w-display-l kl-digits">{figure}</span>
            <span className="kd-w-label">{resting ? "seconds" : "min to rest"}</span>
          </Ring>
          <Facts
            facts={[
              { word: "Next rest", figure: at },
              { word: "Rests today", figure: String(day.rests) },
              { word: "Skipped", figure: String(day.skipped) },
            ]}
          />
        </span>
        <span className="kd-w-label">{resting ? `Look at something ${far} away` : `Every 20 minutes, look ${far} away for 20 seconds`}</span>
      </span>
      <span className="kl-foot kl-halves">
        <TextButton
          primary
          icon="eye"
          disabled={resting}
          onClick={() => {
            set(restNow);
          }}
        >
          Rest now
        </TextButton>
        <TextButton
          icon="next"
          onClick={() => {
            set((was, pressed) => skipRest(was, eyeDay(was, use, pressed), pressed));
          }}
        >
          Skip
        </TextButton>
      </span>
    </div>
  );
}
