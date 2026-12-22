import { useState } from "react";
import { Icon } from "../../design/Icon";
import type { ObsAction, ObsRecording_Serialize as ObsRecording } from "../../ipc/bindings";
import { useTick } from "../local/ticker";
import { Figure, OBS, Stat, WithObs, bytes, clock, useObs, without } from "./obs";
import type { ObsCore, ObsWidgetProps } from "./obs";
import { Chip, Head, Quiet } from "./parts";

/** How long the disk lasts at this rate: "about 22h left"; null in the first half minute. */
export function left(recording: ObsRecording): string | null {
  const { freeBytes, bytes: size, durationMs } = recording;
  if (freeBytes === null || !size || (durationMs ?? 0) < 30_000) return null;
  const minutes = Math.floor(((durationMs ?? 0) * (freeBytes / size)) / 60_000);
  if (minutes < 60) return `about ${String(minutes)} min left`;
  if (minutes < 48 * 60) return `about ${String(Math.floor(minutes / 60))}h left`;
  return `about ${String(Math.floor(minutes / 60 / 24))} days left`;
}

/** The recording's own time: it stands still while paused. */
export const recorded = (recording: ObsRecording, now: number): number =>
  recording.paused ? (recording.durationMs ?? 0) : now - (recording.startedMs ?? now);

function Buttons({ core, paused }: { core: ObsCore; paused: boolean }) {
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const press = (action: ObsAction, no: string) => {
    setBusy(true);
    setFailed(null);
    void core.act(action).then((done) => {
      setBusy(false);
      if (!done) setFailed(no);
    });
  };
  return (
    <>
      <span className="kd-w-caption kd-on-said" role="status">
        {failed}
      </span>
      <div className="kd-on-buttons">
        <button
          type="button"
          className="kd-wbtn kd-w-title"
          disabled={busy}
          onClick={() => {
            if (paused) press("resumeRecording", "OBS did not resume it.");
            else press("pauseRecording", "OBS can't pause a recording that shares the stream's encoder.");
          }}
        >
          <Icon name={paused ? "play" : "pause"} size={16} />
          {paused ? "Resume" : "Pause"}
        </button>
        <button
          type="button"
          className="kd-wbtn kd-w-title"
          data-primary=""
          disabled={busy}
          onClick={() => {
            press("stopRecording", "OBS did not stop it.");
          }}
        >
          <Icon name="record" size={16} />
          Stop
        </button>
      </div>
    </>
  );
}

function Face({ size, calendar, core, now: fixed, openAccount }: ObsWidgetProps & { openAccount: () => void }) {
  const reading = useObs(core);
  const status = reading?.value;
  const recording = status?.recording;
  const now = useTick(recording && !recording.paused ? "second" : null, fixed);
  const heading = (children?: React.ReactNode) => (
    <Head mark={OBS.recording.logo(16)} label="Recording" opens="Your OBS setup" onOpen={openAccount}>
      {children}
    </Head>
  );
  if (!status || !recording) {
    return (
      <Quiet size={size} head={heading()}>
        {without(reading, "Not recording. The timer starts when OBS does.")}
      </Quiet>
    );
  }
  const time = clock(recorded(recording, now));
  const so = bytes(recording.bytes ?? 0, calendar.locale);
  const free = recording.freeBytes === null ? null : `${bytes(recording.freeBytes, calendar.locale)} free`;

  if (size === "S") {
    return (
      <div className="kd-on" data-size="S">
        {heading(
          <span
            className="kd-on-rec"
            data-paused={recording.paused ? "" : undefined}
            role="img"
            aria-label={recording.paused ? "Paused" : "Recording now"}
          />,
        )}
        <span className={`${time.length > 7 ? "kd-w-display-m" : "kd-w-display-l"} kd-on-clock`} role="timer">
          {time}
        </span>
        <span className="kd-w-label kd-on-clip kd-on-last">{recording.paused ? `Paused at ${so}` : `${so} so far`}</span>
      </div>
    );
  }
  const chip = recording.paused ? (
    <Chip dot tone="warn">
      Paused
    </Chip>
  ) : (
    <Chip dot tone="down">
      Rec
    </Chip>
  );
  if (size === "M") {
    return (
      <div className="kd-on" data-size="M">
        {heading(chip)}
        <span className="kd-w-display-l kd-on-clock" role="timer">
          {time}
        </span>
        <div className="kd-on-foot kd-on-last">
          <span className="kd-w-label kd-on-clip">{[so, status.video].filter(Boolean).join(", ")}</span>
          <span className="kd-w-label kd-on-stay">{free}</span>
        </div>
      </div>
    );
  }
  const disk = [status.disk === null ? null : `Disk ${status.disk}`, free, left(recording)].filter(Boolean).join(", ");
  const used =
    recording.diskBytes !== null && recording.diskBytes > 0 && recording.freeBytes !== null
      ? Math.min(100, Math.max(0, (1 - recording.freeBytes / recording.diskBytes) * 100))
      : null;
  return (
    <div className="kd-on" data-size="L">
      {heading(chip)}
      <div className="kd-on-stack">
        <Figure value={time} big />
        {disk !== "" && (
          <div className="kd-on-meter">
            <span className="kd-w-label kd-on-clip">{disk}</span>
            {used !== null && (
              <span className="kd-on-gauge">
                <span style={{ width: `${String(used)}%` }} />
              </span>
            )}
          </div>
        )}
        <div className="kd-on-stats">
          <Stat label="Size" value={so} />
          <Stat label="Format" value={status.format ?? "Other"} />
          <Stat label="Video" value={status.video ?? "Other"} />
        </div>
      </div>
      <Buttons core={core} paused={recording.paused} />
    </div>
  );
}

/** Recording (Figma 251:25546): how long OBS has recorded, and the room left. */
export function RecordingWidget(props: ObsWidgetProps) {
  return (
    <WithObs
      core={props.core}
      size={props.size}
      look={OBS.recording}
      words={{ head: ["Recording", "Recording"], short: "Set up OBS to see your recording." }}
      takeKeyboard={props.takeKeyboard}
    >
      {(openAccount) => <Face {...props} openAccount={openAccount} />}
    </WithObs>
  );
}
