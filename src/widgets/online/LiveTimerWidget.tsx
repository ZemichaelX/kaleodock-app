import { useEffect, useState } from "react";
import { Icon } from "../../design/Icon";
import { shortTimeFormatter } from "../../tray/clock";
import { useTick } from "../local/ticker";
import { load, save } from "./keep";
import { Stat, clock, mbps, share, useObs, without } from "./obs";
import type { ObsCore, ObsWidgetProps } from "./obs";
import { Chip, Head, Quiet } from "./parts";
import { took } from "./words";
import { OBS, WithObs } from "./WithObs";

interface Kept {
  longestMs: number;
}

const isKept = (value: unknown): value is Kept =>
  typeof value === "object" &&
  value !== null &&
  "longestMs" in value &&
  typeof value.longestMs === "number" &&
  Number.isFinite(value.longestMs);

/** How long the button waits for its second press. */
const SURE_MS = 4_000;

/** Ending a stream can't be undone, so it takes two presses. */
function EndStream({ core }: { core: ObsCore }) {
  const [state, setState] = useState<"idle" | "sure" | "ending" | "failed">("idle");
  useEffect(() => {
    if (state === "idle") return undefined;
    const timer = window.setTimeout(() => {
      setState("idle");
    }, SURE_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [state]);
  return (
    <button
      type="button"
      className="kd-wbtn kd-w-title kd-on-wide"
      disabled={state === "ending"}
      onClick={() => {
        if (state !== "sure") {
          setState("sure");
          return;
        }
        setState("ending");
        void core.act("endStream").then((done) => {
          setState((now) => (now === "ending" && !done ? "failed" : now));
        });
      }}
    >
      <Icon name="close" size={16} />
      <span aria-live="polite">
        {
          {
            idle: "End stream",
            sure: "Press again to end the stream",
            ending: "Ending the stream",
            failed: "OBS did not end it. Try again",
          }[state]
        }
      </span>
    </button>
  );
}

function Face({ id, size, calendar, core, now: fixed, openAccount }: ObsWidgetProps & { openAccount: () => void }) {
  const reading = useObs(core);
  const status = reading?.value;
  const stream = status?.stream;
  const now = useTick(stream ? "second" : null, fixed);
  const [before] = useState(() => load(id, isKept)?.longestMs ?? 0);
  const started = stream?.startedMs ?? now;
  const going = now - started;
  // Kept once a minute, so a stream the widget saw to its end counts.
  const minutes = Math.floor(going / 60_000);
  useEffect(() => {
    if (stream && minutes * 60_000 > (load(id, isKept)?.longestMs ?? 0)) save(id, { longestMs: minutes * 60_000 });
  }, [id, stream, minutes]);

  const heading = (children?: React.ReactNode) => (
    <Head
      mark={OBS.timer.logo(16)}
      // S has no room for the words beside the chip; Narrator still says them.
      label={size === "S" && stream ? "" : "Live timer"}
      name="Live timer"
      opens="Your OBS setup"
      onOpen={openAccount}
    >
      {children}
    </Head>
  );
  if (!status || !stream) {
    return (
      <Quiet size={size} head={heading()}>
        {without(reading, "Not live. The timer starts when your stream does.")}
      </Quiet>
    );
  }
  const live = stream.reconnecting ? (
    <Chip dot tone="warn">
      Retrying
    </Chip>
  ) : (
    <Chip dot tone="down">
      Live
    </Chip>
  );
  const since = shortTimeFormatter({ locale: calendar.locale, hour12: calendar.hour12, seconds: false })(new Date(started));
  const time = clock(going);

  if (size !== "L") {
    // Ten hours in, S has no room for the large figures.
    const type = size === "S" && time.length > 7 ? "kd-w-display-m" : "kd-w-display-l";
    return (
      <div className="kd-on" data-size={size}>
        {heading(live)}
        <span className={`${type} kd-on-clock`} role="timer">
          {time}
        </span>
        {size === "S" ? (
          <span className="kd-w-label kd-on-clip kd-on-last">{`Live since ${since}`}</span>
        ) : (
          <div className="kd-on-foot kd-on-last">
            <span className="kd-w-label kd-on-clip">{status.scene ?? ""}</span>
            <span className="kd-w-label kd-on-stay">{`Since ${since}`}</span>
          </div>
        )}
      </div>
    );
  }
  return (
    <div className="kd-on" data-size="L">
      {heading(live)}
      <div className="kd-on-stack">
        <span className="kd-on-number">
          <span className="kd-w-display-xl kd-on-clock" role="timer">
            {time}
          </span>
          {status.scene !== null && <span className="kd-w-label kd-on-clip">{status.scene}</span>}
        </span>
        <div className="kd-on-stats kd-on-stats-tall">
          <Stat label="FPS" value={String(stream.fps)} />
          <Stat label="Bitrate" value={`${mbps(stream.kbps, calendar.locale)} Mbps`} />
          <Stat label="Dropped frames" value={`${share(stream, calendar.locale)}%`} />
        </div>
        <div className="kd-on-line">
          <Icon name="history" size={16} />
          <span className="kd-w-caption kd-on-clip">
            {`Started ${since}.`}
            {before > going ? ` Longest stream ${took(Math.floor(before / 1000))}` : ""}
          </span>
        </div>
      </div>
      <EndStream core={core} />
    </div>
  );
}

/** Live timer (Figma 251:20102): how long the stream has been going. */
export function LiveTimerWidget(props: ObsWidgetProps) {
  return (
    <WithObs
      core={props.core}
      size={props.size}
      look={OBS.timer}
      words={{ head: ["Live timer", "Live timer"], short: "Set up OBS to time your stream." }}
      takeKeyboard={props.takeKeyboard}
    >
      {(openAccount) => <Face {...props} openAccount={openAccount} />}
    </WithObs>
  );
}
