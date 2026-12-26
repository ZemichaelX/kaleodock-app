import { useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, PointerEvent } from "react";
import type { NowPlayingView, WidgetSize } from "../../ipc/bindings";
import { clock, positionAt } from "../nowPlaying";
import type { Level, LocalCore } from "./core";
import { Glyph } from "./Glyph";
import { OpenApp } from "./OpenAppButton";
import { GlyphButton, Slider } from "./parts";
import { useVolume, volumeIcon, volumeText } from "./sound";
import { useTick } from "./ticker";
import { usePlaying, useSeek } from "./track";

interface MiniPlayerWidgetProps {
  size: WidgetSize;
  core: Pick<LocalCore, "playing" | "seek" | "volume" | "apps">;
  /** For tests and the design shots. */
  playing?: NowPlayingView | null;
  level?: Level;
  now?: number;
}

/** One press of an arrow key, and of Page up or down, in milliseconds. */
const STEP = 5000;
const PAGE = 30_000;

/** The bar: a press or a drag moves the track, once the pointer is let go. */
function Scrub({ at, length, onSeek }: { at: number; length: number; onSeek: (ms: number) => void }) {
  const [held, setHeld] = useState<number | null>(null);
  const track = useRef<HTMLSpanElement>(null);
  const shown = held ?? at;
  const under = ({ clientX }: PointerEvent) => {
    const rect = track.current?.getBoundingClientRect();
    return rect && rect.width > 0 ? Math.min(1, Math.max(0, (clientX - rect.left) / rect.width)) * length : shown;
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const to: Record<string, number> = {
      ArrowRight: shown + STEP,
      ArrowUp: shown + STEP,
      ArrowLeft: shown - STEP,
      ArrowDown: shown - STEP,
      PageUp: shown + PAGE,
      PageDown: shown - PAGE,
      Home: 0,
    };
    const next = to[event.key];
    if (next === undefined) return;
    event.preventDefault();
    onSeek(Math.min(length, Math.max(0, next)));
  };
  return (
    <span
      ref={track}
      className="kl-scrub"
      role="slider"
      tabIndex={0}
      aria-label="Position"
      aria-valuemin={0}
      aria-valuemax={Math.round(length / 1000)}
      aria-valuenow={Math.round(shown / 1000)}
      aria-valuetext={`${clock(shown)} of ${clock(length)}`}
      data-held={held === null ? undefined : ""}
      style={{ "--kl-level": String(shown / length) } as CSSProperties}
      onKeyDown={onKeyDown}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        setHeld(under(event));
      }}
      onPointerMove={(event) => {
        if (held !== null) setHeld(under(event));
      }}
      onPointerUp={(event) => {
        if (held !== null) onSeek(under(event));
        setHeld(null);
      }}
      onLostPointerCapture={() => {
        setHeld(null);
      }}
    >
      <span className="kl-scrub-knob" />
    </span>
  );
}

function Cover({ view, px }: { view: NowPlayingView | null; px: number }) {
  if (view?.art) return <img className="kl-cover" src={view.art} alt="" width={px} height={px} />;
  return (
    <span className="kl-cover" style={{ width: px, height: px }}>
      {view?.appIcon ? <img src={view.appIcon} alt="" width={px / 2} height={px / 2} /> : <Glyph name="music" size={20} />}
    </span>
  );
}

function AppIcon({ view }: { view: NowPlayingView }) {
  return view.appIcon ? <img className="kl-app-icon" src={view.appIcon} alt="" width={16} height={16} /> : null;
}

/**
 * Mini player (Figma 193:3931): what plays in any app that tells Windows,
 * with skip, and a bar to move the track by. Windows doesn't say what is
 * next or which playlist it is from, so M and L name the app in their
 * place. L has the PC's volume too.
 */
export function MiniPlayerWidget({ size, core, playing: fixed, level: fixedLevel, now: fixedNow }: MiniPlayerWidgetProps) {
  const [view, seek] = useSeek(core, usePlaying(core, fixed));
  const { level, set } = useVolume(size === "L" ? core : {}, fixedLevel);
  const now = useTick(view?.playing ? "second" : null, fixedNow);
  const length = view?.durationMs ?? 0;
  const at = view ? positionAt(view, now) : 0;
  const title = view ? view.title : "Nothing playing";
  const by = view ? view.artist : "Play music in any app";

  const press = (button: "previous" | "playPause" | "next") => () => {
    core.playing?.press(button);
  };
  // With nothing to skip or pause, three grey buttons are no help: one that opens a player is.
  const transport = !view ? (
    <OpenApp core={core.apps} wanted="music" short={size !== "L"} />
  ) : (
    <span className="kl-actions kl-transport">
      <GlyphButton icon="previous" label="Previous" disabled={!view.controls.previous} onClick={press("previous")} />
      <GlyphButton
        icon={view.playing ? "pause" : "play"}
        label={view.playing ? "Pause" : "Play"}
        big
        accent
        disabled={!view.controls.toggle}
        onClick={press("playPause")}
      />
      <GlyphButton icon="next" label="Next" disabled={!view.controls.next} onClick={press("next")} />
    </span>
  );
  const bar = length > 0 ? <Scrub at={at} length={length} onSeek={seek} /> : null;
  const times =
    length > 0 ? (
      <span className="kl-between kd-w-caption kl-digits">
        <span>{clock(at)}</span>
        <span>{clock(length)}</span>
      </span>
    ) : null;

  if (size === "S") {
    return (
      <div className="kl kl-gap-8" data-size="S">
        <span className="kl-song">
          <Cover view={view} px={44} />
          <span className="kl-stack">
            <span className="kd-w-title kl-two-lines" dir="auto">{title}</span>
            {view ? <span className="kd-w-caption kl-cut">{by}</span> : null}
          </span>
        </span>
        {bar}
        <span className={view ? "kl-foot kl-centre" : "kl-foot"}>{transport}</span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <span className="kl-song kl-song-m">
          <Cover view={view} px={56} />
          <span className="kl-stack">
            <span className="kd-w-title kl-cut">{title}</span>
            <span className="kd-w-label kl-cut">{by}</span>
          </span>
          {transport}
        </span>
        <span className="kl-stack kl-place">
          {bar}
          {times}
        </span>
        {view ? (
          <span className="kl-foot kl-title kd-w-caption">
            <AppIcon view={view} />
            <span>{`Playing in ${view.app}`}</span>
          </span>
        ) : null}
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      <span className="kl-song kl-song-l">
        <Cover view={view} px={120} />
        <span className="kl-stack kl-gap-8">
          {view ? (
            <span className="kl-title kd-w-label">
              <AppIcon view={view} />
              <span>{view.app}</span>
            </span>
          ) : null}
          <span className="kd-w-display-s kl-two-high">{title}</span>
          <span className="kd-w-label kl-cut">{by}</span>
        </span>
      </span>
      <span className="kl-stack kl-place">
        {bar}
        {times}
      </span>
      <span className={view ? "kl-centre" : undefined}>{transport}</span>
      {level ? (
        <span className="kl-foot kl-loudness">
          <Glyph name={volumeIcon(level)} />
          <Slider value={level.muted ? 0 : level.volume} label="Volume" onSet={set} />
          <span className="kd-w-label kl-digits kl-percent">{volumeText(level)}</span>
        </span>
      ) : null}
    </div>
  );
}
