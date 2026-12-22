import { useCallback, useMemo, useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { useReading } from "../useReading";
import type { LocalCore, Warm } from "./core";
import type { Evening, EveningMode } from "./evening";
import { clockAt, eveningStore, nextOn, nightNow, nightsOf, useEveningKept } from "./evening";
import { Glyph } from "./Glyph";
import type { Home } from "./home";
import { homeChoices, useHome } from "./home";
import { Head, Slider, Tabs, TextButton, Toggle, Well } from "./parts";
import { Picker } from "./Picker";
import { useStore } from "./store";
import { useTick } from "./ticker";
import { useAsked } from "./useAsked";
import { midnight, timeField, timeText } from "./when";

interface WarmWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "takeKeyboard" | "searchCities" | "readWarm" | "setWarm" | "setWarmStrength" | "setEvening" | "openSettings">;
  /** For tests and the design shots. */
  evening?: Evening;
  warm?: Warm;
  home?: Home;
  now?: number;
}

const nothing = () => Promise.resolve(null);
const same = () => null;

const MODES: readonly { key: EveningMode; name: string }[] = [
  { key: "hours", name: "Set hours" },
  { key: "sun", name: "Sunset to sunrise" },
  { key: "hand", name: "By hand" },
];

/** The tint, and a switch for it. */
export function useWarm(core: Pick<LocalCore, "readWarm" | "setWarm">, fixed: Warm | undefined): [boolean, (on: boolean) => void] {
  const [view, ask] = useAsked(useReading(core.readWarm ?? nothing, null, same, fixed));
  return [
    view?.on ?? false,
    (on) => {
      core.setWarm?.(on);
      ask({ on, offAt: view?.offAt ?? null });
    },
  ];
}

/** "until 07:00" while it is on, "at 21:00" while it is off; nothing when only the user switches it. */
export function warmWhen(calendar: CalendarView, on: boolean, nights: ReturnType<typeof nightsOf>, now: number): string | undefined {
  const ends = nightNow(nights, now)?.to;
  const starts = nextOn(nights, now);
  if (on) return ends === undefined ? undefined : `until ${timeText(calendar, ends)}`;
  return starts === undefined ? undefined : `at ${timeText(calendar, starts)}`;
}

/** One end of the hours. What is typed counts once the field is left, or Enter is pressed. */
function Clock({ word, minutes, now, takeKeyboard, onSet }: { word: string; minutes: number; now: number; takeKeyboard: () => void; onSet: (minutes: number) => void }) {
  const [typed, setTyped] = useState<string | null>(null);
  const done = () => {
    const parts = /^(\d{2}):(\d{2})/.exec(typed ?? "");
    if (parts) onSet(Number(parts[1]) * 60 + Number(parts[2]));
    setTyped(null);
  };
  return (
    <label className="kl-well kl-hour">
      <span className="kd-w-label">{word}</span>
      <input
        type="time"
        className="kd-w-title"
        aria-label={word}
        value={typed ?? timeField(clockAt(now, minutes))}
        onFocus={takeKeyboard}
        onChange={(event) => {
          setTyped(event.target.value);
        }}
        onBlur={done}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
        }}
      />
    </label>
  );
}

/**
 * Warm screen (Figma 211:1893): Kaleo's own tint, how warm it is and when
 * it is on. L sets the hours. Windows' Night light is another thing, which
 * apps can't switch, so M and L only lead to it.
 */
export function WarmWidget({ id, size, calendar, core, evening: fixed, warm: fixedWarm, home: fixedHome, now: fixedNow }: WarmWidgetProps) {
  const [evening, set] = useStore(eveningStore, 0, fixed);
  const [on, turn] = useWarm(core, fixedWarm);
  const now = useTick("minute", fixedNow);
  const home = useHome(core.searchCities, fixedHome);
  const [picking, setPicking] = useState(false);
  const find = useCallback((query: string) => homeChoices(query, core.searchCities), [core.searchCities]);
  const today = midnight(now);
  const nights = useMemo(() => nightsOf(evening, home.spot, today), [evening, home.spot, today]);
  // Until its city is known, sunset can't be told from no hours at all.
  useEveningKept(id, nights, evening.strength, fixed === undefined ? core : undefined);

  if (picking) {
    const close = () => {
      setPicking(false);
    };
    return (
      <div className="kl" data-size={size}>
        <Picker
          placeholder="Search for a city"
          room={size === "L" ? 7 : 2}
          search={find}
          takeKeyboard={core.takeKeyboard}
          onPick={(city) => {
            home.pick(city);
            close();
          }}
          onCancel={close}
        />
      </div>
    );
  }

  const when = warmWhen(calendar, on, nights, now);
  // With no end to its hours: near the poles, or before its city is known.
  const why = evening.mode !== "sun" ? "By hand" : home.spot ? "No sunset soon" : "No city set yet";
  const state = on ? "On" : "Off";
  const toggle = <Toggle on={on} label="Warm screen" onChange={turn} />;
  const strength = `${String(evening.strength)}%`;
  const slider = (
    <Slider
      warm
      value={evening.strength}
      label="Strength"
      onSet={(percent) => {
        set((was) => ({ ...was, strength: percent }));
      }}
    />
  );

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="sunset" title="Warm screen" />
        <span className="kl-between kl-top">
          <span className="kl-stack">
            <span className="kd-w-display-l">{state}</span>
            <span className="kd-w-label">{when === undefined ? why : on ? `U${when.slice(1)}` : `On ${when}`}</span>
          </span>
          {toggle}
        </span>
        <span className="kl-foot kl-dim">{slider}</span>
      </div>
    );
  }

  const words = on ? `Warmer ${when ?? "until you turn it off"}` : when === undefined ? "Until you turn it on" : `Turns on ${when}`;
  const nightLight = (
    <button
      type="button"
      className="kl-plain kl-link"
      onClick={() => {
        core.openSettings?.("nightLight");
      }}
    >
      <span className="kd-w-caption">Windows Night light settings</span>
      <Glyph name="external-link" />
    </button>
  );
  const head = (
    <Head icon="sunset" title="Warm screen">
      {toggle}
    </Head>
  );
  const night = nightNow(nights, now);

  if (size === "M") {
    const hours = evening.mode === "hand" ? "By hand" : evening.mode === "sun" ? "Sunset to sunrise" : night ? `${timeText(calendar, night.from)} to ${timeText(calendar, night.to)}` : "";
    return (
      <div className="kl kl-gap-8 kl-warm-m" data-size="M">
        {head}
        <span className="kl-time kl-gap-8">
          <span className="kd-w-display-l">{state}</span>
          <span className="kd-w-title kl-quiet kl-cut">{words}</span>
        </span>
        <span className="kl-stack kl-most kl-foot">
          <span className="kl-dim kl-fill">{slider}</span>
          <span className="kl-between kl-fill kd-w-caption">
            <span>{`Strength ${strength}`}</span>
            <span>{hours}</span>
          </span>
        </span>
        {nightLight}
      </div>
    );
  }

  const pick = () => {
    setPicking(true);
  };
  return (
    <div className="kl" data-size="L">
      {head}
      <span className="kl-body">
        <span className="kl-stack">
          <span className="kd-w-display-xl">{state}</span>
          <span className="kd-w-title kl-quiet">{words}</span>
        </span>
        <span className="kl-stack">
          <span className="kl-dim kl-fill">{slider}</span>
          <span className="kl-between kl-fill kd-w-caption">
            <span>Strength</span>
            <span className="kl-ink">{strength}</span>
          </span>
        </span>
        <span className="kl-stack kl-gap-8 kl-hours-set">
          <Tabs
            label="When it is on"
            tabs={MODES}
            picked={evening.mode}
            onPick={(mode) => {
              set((was) => ({ ...was, mode }));
            }}
          />
          {evening.mode === "hand" ? (
            <span className="kd-w-label kl-say">Turn it on and off here, or in the Control Center.</span>
          ) : evening.mode === "sun" && !home.spot ? (
            <>
              <span className="kd-w-label kl-say">Set your city to know when the sun sets.</span>
              <TextButton onClick={pick}>Set city</TextButton>
            </>
          ) : (
            <span className="kl-warm-hours kl-fill">
              {evening.mode === "hours"
                ? ([["Turn on", "from"], ["Turn off", "to"]] as const).map(([word, end]) => (
                    <Clock
                      key={end}
                      word={word}
                      minutes={evening[end]}
                      now={now}
                      takeKeyboard={core.takeKeyboard}
                      onSet={(minutes) => {
                        set((was) => ({ ...was, [end]: minutes }));
                      }}
                    />
                  ))
                : ([["Sunset", night?.from], ["Sunrise", night?.to]] as const).map(([word, at]) => (
                    <Well key={word} className="kl-hour">
                      <span className="kd-w-label">{word}</span>
                      <span className="kd-w-title kl-digits">{at === undefined ? "None" : timeText(calendar, at)}</span>
                    </Well>
                  ))}
            </span>
          )}
          {evening.mode === "sun" && home.spot ? (
            <button type="button" className="kl-plain" onClick={pick}>
              <span className="kd-w-caption">{home.name === null ? "Change city" : `In ${home.name}. Change city`}</span>
            </button>
          ) : null}
        </span>
      </span>
      {nightLight}
    </div>
  );
}
