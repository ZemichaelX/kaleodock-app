import { lengthText } from "../../island/length";
import type { CalendarView, NowPlayingView, WidgetSize } from "../../ipc/bindings";
import { Switch } from "../../design/Switch";
import type { LocalCore, Sleep } from "./core";
import { Chip, ChipButton, Head, Ring, TextButton, Well } from "./parts";
import { leftOf, trackEnd, useSleep } from "./sleep";
import { usePlaying } from "./track";
import { timeText } from "./when";

interface SleepWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readSleep" | "startSleep" | "stopSleep" | "fadeSleep" | "playing">;
  /** For tests and the design shots. */
  sleep?: Sleep;
  playing?: NowPlayingView | null;
  now?: number;
}

/** The app that didn’t take the pause: a long name is cut, what it did is not. */
function Kept({ app }: { app: string }) {
  return (
    <span className="kl-ago">
      <span className="kl-cut">{app}</span>
      <span> didn’t pause last time</span>
    </span>
  );
}

/**
 * Sleep timer (Figma 193:3267): pauses what plays after a set time, or at
 * the end of the track. The core counts and turns the volume down, so it
 * works while the page sleeps; there is one timer for the PC. The ring
 * starts the last length again, and stops it.
 */
export function SleepWidget({ size, calendar, core, sleep: fixed, playing: fixedPlaying, now: fixedNow }: SleepWidgetProps) {
  const view = usePlaying(size === "L" ? core : {}, fixedPlaying);
  const ends = trackEnd(view);
  const timer = useSleep(core, ends, fixed, fixedNow);
  const { sleep, now, minutes, fade, start, stop, setFade } = timer;
  const { on } = sleep;

  const left = on ? leftOf(on.to, now) : null;
  const until = on ? timeText(calendar, on.to) : null;
  const press = () => {
    if (on) stop();
    else start(minutes);
  };
  const ringLabel = left ? `${String(left.count)} ${left.unit} left. Stop` : `Start, ${lengthText(minutes)}`;
  const share = on ? (on.to - now) / (on.to - on.from) : 0;
  const pick = (one: number) => (
    <ChipButton
      key={one}
      icon="hourglass"
      pressed={on !== null && sleep.minutes === one}
      onClick={() => {
        if (on && sleep.minutes === one) stop();
        else start(one);
      }}
    >
      {lengthText(one)}
    </ChipButton>
  );

  if (size !== "L") {
    const ring = (
      <button type="button" className="kl-plain kl-press-ring" aria-label={ringLabel} onClick={press}>
        <Ring px={88} stroke={8} share={share}>
          <span className="kl-ring-value">{left ? left.count : minutes % 60 === 0 ? minutes / 60 : minutes}</span>
          <span className="kd-w-caption">{left ? (size === "S" ? left.unit : `${left.unit} left`) : minutes % 60 === 0 ? "h" : "min"}</span>
        </Ring>
      </button>
    );
    if (size === "S") {
      return (
        <div className="kl" data-size="S">
          <Head icon="hourglass" title="Sleep timer" />
          <span className="kl-centre">{ring}</span>
        </div>
      );
    }
    const words = on ? (fade ? "Fades out over the last minute" : "Stops without a fade") : sleep.keptOn === null ? "Pick a time, or press the ring" : <Kept app={sleep.keptOn} />;
    return (
      <div className="kl kl-sleep-m" data-size="M">
        <Head icon="hourglass" title="Sleep timer" />
        <span className="kl-beside">
          {ring}
          <span className="kl-stack">
            <span className="kd-w-title">{until === null ? "Pause the music later" : `Music pauses at ${until}`}</span>
            <span className="kd-w-label kl-cut">{words}</span>
            <span className="kl-actions">
              {pick(30)}
              {pick(60)}
            </span>
          </span>
        </span>
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      <Head icon="hourglass" title={sleep.keptOn === null ? "Sleep timer" : <Kept app={sleep.keptOn} />}>
        <Chip accent={on !== null}>
          {on ? "On" : "Off"}
        </Chip>
      </Head>
      <span className="kl-body">
        <span className="kl-centre">
          <button type="button" className="kl-plain kl-press-ring" aria-label={ringLabel} onClick={press}>
            <Ring px={120} stroke={10} share={share}>
              <span className="kl-ring-value" data-long="">
                {left ? `${String(left.count)} ${left.unit}` : lengthText(minutes)}
              </span>
              <span className="kd-w-label">{until === null ? "not started" : `until ${until}`}</span>
            </Ring>
          </button>
        </span>
        <span className="kl-actions kl-picks">
          {pick(15)}
          {pick(30)}
          {pick(60)}
          <ChipButton
            icon="hourglass"
            pressed={on !== null && sleep.minutes === null}
            disabled={ends === null && !(on !== null && sleep.minutes === null)}
            onClick={() => {
              if (on && sleep.minutes === null) stop();
              else start(null);
            }}
          >
            End of track
          </ChipButton>
        </span>
        <Well className="kl-between kl-fade">
          <span className="kd-w-title">Fade out at the end</span>
          <Switch on={fade} label="Fade out at the end" onChange={setFade} />
        </Well>
      </span>
      <span className="kl-foot">
        <TextButton wide primary={on === null} onClick={press}>
          {on ? "Stop" : `Start, ${lengthText(minutes)}`}
        </TextButton>
      </span>
    </div>
  );
}
