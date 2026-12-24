import { useState } from "react";
import type { MixSourceView, MixView, WidgetSize } from "../../ipc/bindings";
import { Switch } from "../../design/Switch";
import type { ServiceLook } from "../online/Connect";
import { Figure } from "../online/obs";
import { Chip, Head, Quiet } from "../online/parts";
import { WithObs } from "../online/WithObs";
import type { LocalCore } from "./core";
import { Glyph } from "./Glyph";
import { levelText, useMix } from "./mix";
import type { Mix, MixPart } from "./mix";

const LOOK: ServiceLook = { name: "OBS", logo: (size) => <Glyph name="microphone" size={size} /> };

interface MicLevelProps {
  size: WidgetSize;
  core: Pick<LocalCore, "mixer" | "takeKeyboard">;
  /** For tests and the design shots. */
  mix?: MixView | null;
}

/** Figma's segments: 6 px each, 23 across a small widget and 52 across the others. */
function Level({ part, source, bar, small }: { part: MixPart; source: MixSourceView; bar: Mix["bar"]; small?: boolean }) {
  return (
    <span
      className="kl-gauge"
      data-small={small ? "" : undefined}
      data-clips={source.clips ? "" : undefined}
      role="meter"
      aria-label={source.name}
      aria-valuemin={-60}
      aria-valuemax={0}
      aria-valuenow={source.db}
      aria-valuetext={levelText(source)}
    >
      <span ref={bar(part)} data-parts={small ? 23 : 52} />
    </span>
  );
}

/** A source with its figure, at L. */
function Row({ part, source, bar }: { part: MixPart; source: MixSourceView; bar: Mix["bar"] }) {
  return (
    <div className="kd-on-meter">
      <span className="kl-source kd-w-label">
        <span>{source.name}</span>
        <span>{levelText(source)}</span>
      </span>
      <Level part={part} source={source} bar={bar} />
    </div>
  );
}

function Face({ size, core, mix: fixed, openAccount }: MicLevelProps & { openAccount: () => void }) {
  const { mix, bar } = useMix(core, true, fixed);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const mic = mix?.mic ?? null;
  const heading = (label: string, children?: React.ReactNode) => (
    <Head mark={<Glyph name={mic?.muted ? "microphone-off" : "microphone"} />} label={label} opens="Your OBS setup" onOpen={openAccount}>
      {children}
    </Head>
  );
  const plain = heading(size === "L" ? "Audio mixer" : "Mic");
  if (!mix) {
    return (
      <Quiet size={size} head={plain}>
        {mix === undefined ? "Looking for OBS" : "OBS is not open."}
      </Quiet>
    );
  }
  if (!mic) {
    return (
      <Quiet size={size} head={plain}>
        No mic in OBS. Pick one in its audio settings.
      </Quiet>
    );
  }
  const big = mic.muted ? <Figure value="Muted" big={size === "L"} /> : <Figure value={String(mic.db)} unit="dB" big={size === "L"} />;

  if (size === "S") {
    return (
      <div className="kd-on kl-mic" data-size="S">
        {plain}
        {big}
        <span className="kd-on-last">
          <Level part="mic" source={mic} bar={bar} small />
        </span>
      </div>
    );
  }
  const { desktop, other } = mix;
  if (size === "M") {
    const set = (on: boolean) => {
      setBusy(true);
      setFailed(false);
      void core.mixer?.mute(mic.name, !on).then((done) => {
        setBusy(false);
        setFailed(!done);
      });
    };
    return (
      <div className="kd-on kl-mic" data-size="M">
        {heading(mic.name, <Switch on={!mic.muted} label={`${mic.name} in OBS`} off={busy} onChange={set} />)}
        <div className="kd-on-meter">
          <span className="kd-w-label kl-quiet" role="status">
            {failed ? "OBS did not change it." : mic.muted ? "Mic, muted" : "Mic"}
          </span>
          <Level part="mic" source={mic} bar={bar} />
        </div>
        <div className="kd-on-meter kd-on-last">
          <span className="kd-w-label kd-on-clip kl-quiet">{desktop ? desktop.name : "No desktop audio in OBS"}</span>
          {desktop && <Level part="desktop" source={desktop} bar={bar} />}
        </div>
      </div>
    );
  }
  const clips = [mic, desktop, other].some((source) => source?.clips);
  return (
    <div className="kd-on kl-mic" data-size="L">
      {heading(
        "Audio mixer",
        <Chip dot tone={clips ? "down" : "up"}>
          {clips ? "Clipping" : "No clipping"}
        </Chip>,
      )}
      <div className="kl-mixer">
        {big}
        <Row part="mic" source={mic} bar={bar} />
        {desktop && <Row part="desktop" source={desktop} bar={bar} />}
        {other && (
          <div className="kd-on-last">
            <Row part="other" source={other} bar={bar} />
          </div>
        )}
      </div>
    </div>
  );
}

/**
 * Mic level (Figma 251:24553): how loud the mic, the desktop audio and one
 * more source are in OBS. OBS sends the numbers, on this PC, and only while
 * this can be seen. The switch mutes the mic in OBS.
 */
export function MicLevelWidget(props: MicLevelProps) {
  const { core, size } = props;
  if (!core.mixer) {
    return (
      <Quiet size={size} head={<span className="kd-w-label">{LOOK.name}</span>}>
        OBS is not open.
      </Quiet>
    );
  }
  return (
    <WithObs
      core={core.mixer.obs}
      size={size}
      look={LOOK}
      words={{ head: ["Mic", size === "L" ? "Audio mixer" : "Mic"], short: "Set up OBS to see your mic level." }}
      takeKeyboard={core.takeKeyboard}
    >
      {(openAccount) => <Face {...props} openAccount={openAccount} />}
    </WithObs>
  );
}
