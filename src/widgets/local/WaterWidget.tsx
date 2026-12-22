import { useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { NudgeForm } from "./NudgeForm";
import { useNudge, useUse } from "./activity";
import type { LocalCore, Stretch } from "./core";
import { Bar, Blocks, ChipButton, Facts, Head, Hero, Ring, TextButton } from "./parts";
import { useStore } from "./store";
import { useTick } from "./ticker";
import type { Water } from "./water";
import { GLASS, GOAL, addGlass, fromOunces, glassText, inOunces, nextGlass, poured, takeBack, toOunces, today, waterNudge, waterStore } from "./water";
import { timeText } from "./when";

interface WaterWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "takeKeyboard" | "readUse" | "setNudge">;
  /** For tests and the design shots. */
  water?: Water;
  use?: readonly Stretch[];
  now?: number;
}

/**
 * Water (Figma 274:29485): the day's glasses against a goal, logged with one
 * click. Every Water widget shows the same day. Its title or chip changes
 * the glass and the goal, and takes back a glass logged by mistake.
 */
export function WaterWidget({ id, size, calendar, core, water: fixed, use: fixedUse, now: fixedNow }: WaterWidgetProps) {
  const [water, set] = useStore(waterStore, 0, fixed);
  const now = useTick("minute", fixedNow);
  const use = useUse(core.readUse, now, fixedUse);
  const [editing, setEditing] = useState(false);
  useNudge(id, waterNudge(water, now), fixed === undefined ? core.setNudge : undefined);

  const { locale } = calendar;
  const { glass, goal } = water;
  const drunk = today(water, now);
  const last = drunk.at(-1);
  const edit = () => {
    setEditing(true);
  };

  if (editing) {
    const ounces = inOunces(locale);
    const close = () => {
      setEditing(false);
    };
    return (
      <NudgeForm
        size={size}
        icon="water"
        title="Water"
        numbers={[
          ounces
            ? { words: "Glass, fl oz", value: toOunces(glass), least: 2, most: 33 }
            : { words: "Glass, ml", value: glass, ...GLASS },
          { words: size === "S" ? "Goal" : "Glasses a day", value: goal, ...GOAL },
        ]}
        sound={water.sound}
        takeKeyboard={core.takeKeyboard}
        onSave={([amount = glass, glasses = goal], sound) => {
          set((was) => ({ ...was, glass: ounces ? (amount === toOunces(glass) ? glass : fromOunces(amount)) : amount, goal: glasses, sound }));
          close();
        }}
        onCancel={close}
        {...(last === undefined
          ? {}
          : {
              removes: "Take back a glass",
              onRemove: () => {
                set(takeBack);
                close();
              },
            })}
      />
    );
  }

  const add = () => {
    set(addGlass);
  };
  const { figure, unit } = poured(drunk.length, glass, locale);
  const all = poured(goal, glass, locale);
  const ofAll = `of ${all.figure} ${all.unit}`;
  const share = drunk.length / goal;
  const met = drunk.length >= goal;

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <button type="button" className="kl-plain" aria-label="Water. Change the glass and the goal" onClick={edit}>
          <Head icon="water" title="Water" />
        </button>
        <button type="button" className="kl-plain kl-drink" aria-label={`${figure} ${unit} ${ofAll} today. Add a glass`} onClick={add}>
          <Hero figure={figure} words={unit} />
          <span className="kl-stack kl-most">
            <Bar share={share} />
            <span className="kd-w-label">{met ? "Goal met today" : `${ofAll} today`}</span>
          </span>
        </button>
      </div>
    );
  }

  const next = nextGlass(water, use, now);
  const head = (
    <Head icon="water" title="Water">
      <ChipButton icon="clock" onClick={edit}>
        {last === undefined ? "No glass yet" : `Last glass ${timeText(calendar, last)}`}
      </ChipButton>
    </Head>
  );
  const button = (
    <TextButton primary icon="add" onClick={add}>
      Add a glass
    </TextButton>
  );
  const blocks = Array.from({ length: goal }, (_, at) => at < drunk.length);

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        {head}
        <span className="kl-foot kl-stack kl-gap-8 kl-most">
          <span className="kl-between kl-fill kl-level">
            <Hero figure={figure} words={ofAll} />
            {button}
          </span>
          <span className="kl-stack kl-fill">
            <Blocks filled={blocks} />
            <span className="kd-w-caption">{`${String(drunk.length)} of ${String(goal)} glasses, ${glassText(glass, locale)} each`}</span>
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
            <span className={figure.length > 4 ? "kd-w-display-m kl-digits" : "kd-w-display-l kl-digits"}>{figure}</span>
            <span className="kd-w-label">{ofAll}</span>
          </Ring>
          <Facts
            facts={[
              { word: "Glasses", figure: `${String(drunk.length)} of ${String(goal)}` },
              { word: "Next nudge", figure: next === null ? "Goal met" : next <= now ? "Now" : timeText(calendar, next) },
              { word: "Goal", figure: `${all.figure} ${all.unit} a day` },
            ]}
          />
        </span>
        <Blocks filled={blocks} tall={14} />
      </span>
      <span className="kl-foot kl-halves">{button}</span>
    </div>
  );
}
