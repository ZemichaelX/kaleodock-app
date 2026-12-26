import type { NowPlayingView, WidgetSize } from "../../ipc/bindings";
import { clock, positionAt } from "../nowPlaying";
import type { LocalCore, WaveParts } from "./core";
import { Glyph } from "./Glyph";
import { OpenApp } from "./OpenAppButton";
import { Bar } from "./parts";
import { useTick } from "./ticker";
import { usePlaying } from "./track";
import { Wave } from "./WaveBars";
import { mixText, useWaveParts } from "./wave";
import type { WaveBox } from "./wave";

interface WaveWidgetProps {
  size: WidgetSize;
  core: Pick<LocalCore, "playing" | "wave" | "apps">;
  /** For tests and the design shots. */
  playing?: NowPlayingView | null;
  levels?: readonly number[];
  parts?: WaveParts;
  now?: number;
}

const BOXES: Record<WidgetSize, WaveBox> = {
  S: { wide: 130, high: 71, bars: 22, thick: 5.9 },
  M: { wide: 310, high: 56, bars: 46, thick: 6.7 },
  L: { wide: 310, high: 120, bars: 46, thick: 6.7 },
};

/**
 * Waveform (Figma 193:2766): the PC's sound as it goes by, the newest at
 * the right. The core measures it and keeps none of it. It listens only
 * while something plays and this can be seen.
 */
export function WaveWidget({ size, core, playing: fixed, levels, parts: fixedParts, now: fixedNow }: WaveWidgetProps) {
  const view = usePlaying(core, fixed);
  const on = view?.playing ?? false;
  const now = useTick(on ? "second" : null, fixedNow);
  const parts = useWaveParts(core, on && size === "L", fixedParts);
  const title = view ? view.title : "Nothing playing";
  const at = view?.durationMs ? clock(positionAt(view, now)) : null;
  const wave = <Wave core={core} on={on} box={BOXES[size]} levels={levels} />;
  const icon = view?.appIcon ? <img className="kl-app-icon" src={view.appIcon} alt={view.app} width={16} height={16} /> : null;

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <span className="kl-title kd-w-label kl-ink">
          {icon ?? <Glyph name="music" />}
          <span>{title}</span>
        </span>
        {/* The flat line gives way to the button: S has no room for both. */}
        {view || !core.apps ? wave : null}
        {view ? (
          <span className="kl-foot kl-ago kd-w-label kl-digits">
            <span className="kl-cut">{`${view.artist || view.app}${at === null ? "" : ","}`}</span>
            {at === null ? null : <span>{` ${at}`}</span>}
          </span>
        ) : (
          <span className="kl-foot">
            <OpenApp core={core.apps} wanted="music" short />
          </span>
        )}
      </div>
    );
  }

  const px = size === "M" ? 32 : 40;
  const head = (
    <span className="kl-song">
      {view?.art ? (
        <img className="kl-cover" src={view.art} alt="" width={px} height={px} />
      ) : (
        <span className="kl-cover" style={{ width: px, height: px }}>
          {view?.appIcon ? <img src={view.appIcon} alt="" width={px / 2} height={px / 2} /> : <Glyph name="music" />}
        </span>
      )}
      <span className={size === "M" ? "kl-stack kl-gap-0" : "kl-stack kl-gap-4"}>
        <span className="kd-w-title kl-cut">{title}</span>
        <span className="kd-w-caption kl-cut">{view ? view.artist || view.app : "Play music in any app"}</span>
      </span>
      {icon}
      {view || size === "L" ? null : <OpenApp core={core.apps} wanted="music" short />}
    </span>
  );

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        {head}
        {wave}
        {view && at !== null ? (
          <span className="kl-foot kl-between kd-w-caption kl-digits">
            <span>{at}</span>
            <span>{clock(view.durationMs ?? 0)}</span>
          </span>
        ) : null}
      </div>
    );
  }

  const shown = view ? parts : null;
  const rows = [
    ["Bass", shown?.bass],
    ["Mid", shown?.mid],
    ["Treble", shown?.treble],
  ] as const;
  return (
    <div className="kl" data-size="L">
      {head}
      <span className="kl-body">
        {wave}
        {/* No bars without a figure while there is nothing to hear. */}
        <span className="kl-stack kl-gap-8 kl-place kl-fill">
          {(view ? rows : []).map(([name, share]) => (
            <span key={name} className="kl-share kd-w-label">
              <span>{name}</span>
              <Bar share={(share ?? 0) / 100} />
              <span className="kl-digits">{share === undefined ? "–" : `${String(share)}%`}</span>
            </span>
          ))}
        </span>
      </span>
      {view ? null : (
        <span className="kl-foot">
          <OpenApp core={core.apps} wanted="music" />
        </span>
      )}
      {shown ? (
        <span className="kl-foot kl-title kd-w-caption">
          <Glyph name="volume-high" />
          <span>{on ? mixText(shown) : "Paused"}</span>
        </span>
      ) : null}
    </div>
  );
}
