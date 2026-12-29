import { useEffect, useState } from "react";
import { Icon } from "../design/Icon";
import type {
  MediaButton,
  NowPlayingView,
  SoundView,
  WidgetSize,
} from "../ipc/bindings";
import { IconButton } from "./IconButton";
import { OpenApp } from "./local/OpenAppButton";
import { clock, positionAt, speaker, useListened } from "./nowPlaying";
import type { NowPlayingCore } from "./nowPlaying";

interface NowPlayingWidgetProps {
  size: WidgetSize;
  core: NowPlayingCore;
  /** For tests and the design shots: a fixed reading, sound and now. */
  playing?: NowPlayingView | null;
  sound?: SoundView;
  now?: number;
}

/**
 * The time now, moving on every second while a track plays and the page
 * can be seen; no timer while paused or hidden.
 */
function useNow(on: boolean, fixed: number | undefined): number {
  const [now, setNow] = useState(() => fixed ?? Date.now());
  useEffect(() => {
    if (fixed !== undefined || !on) return undefined;
    let timer: number | undefined;
    const go = () => {
      window.clearInterval(timer);
      timer = undefined;
      if (document.visibilityState !== "visible") return;
      setNow(Date.now());
      timer = window.setInterval(() => {
        setNow(Date.now());
      }, 1000);
    };
    go();
    document.addEventListener("visibilitychange", go);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", go);
    };
  }, [on, fixed]);
  return fixed ?? now;
}

/** The cover; the app's own icon while there is none. */
function Art({ view, px }: { view: NowPlayingView | null; px: number }) {
  if (view?.art) {
    return (
      <img className="kd-np-art" src={view.art} alt="" width={px} height={px} />
    );
  }
  return (
    <span
      className="kd-np-art kd-np-art-none"
      style={{ width: px, height: px }}
    >
      {view?.appIcon ? (
        <img src={view.appIcon} alt="" width={Math.min(40, px / 2)} height={Math.min(40, px / 2)} />
      ) : (
        <Icon name="music" size={px >= 88 ? 24 : 20} />
      )}
    </span>
  );
}

function AppIcon({ view, px }: { view: NowPlayingView | null; px: number }) {
  if (!view?.appIcon) return null;
  return (
    <img
      className="kd-np-app"
      src={view.appIcon}
      alt={view.app}
      title={view.app}
      width={px}
      height={px}
    />
  );
}

function Progress({
  view,
  at,
  times,
}: {
  view: NowPlayingView;
  at: number;
  times: boolean;
}) {
  const duration = view.durationMs ?? 0;
  if (duration <= 0) return null;
  const share = Math.min(1, at / duration);
  return (
    <span className="kd-np-progress">
      <span
        className="kd-np-track"
        role="progressbar"
        aria-label="Position"
        aria-valuemin={0}
        aria-valuemax={Math.round(duration / 1000)}
        aria-valuenow={Math.round(at / 1000)}
        aria-valuetext={`${clock(at)} of ${clock(duration)}`}
      >
        <span style={{ transform: `scaleX(${String(share)})` }} />
      </span>
      {times ? (
        <span className="kd-np-times kd-w-caption">
          <span>{clock(at)}</span>
          <span>{clock(duration)}</span>
        </span>
      ) : null}
    </span>
  );
}

function Transport({
  view,
  press,
}: {
  view: NowPlayingView;
  press: (button: MediaButton) => void;
}) {
  const { playing } = view;
  return (
    <span className="kd-np-transport">
      <IconButton
        icon="previous"
        label="Previous"
        disabled={!view.controls.previous}
        onClick={() => {
          press("previous");
        }}
      />
      <IconButton
        icon={playing ? "pause" : "play"}
        label={playing ? "Pause" : "Play"}
        big
        accent
        disabled={!view.controls.toggle}
        onClick={() => {
          press("playPause");
        }}
      />
      <IconButton
        icon="next"
        label="Next"
        disabled={!view.controls.next}
        onClick={() => {
          press("next");
        }}
      />
    </span>
  );
}

/**
 * Now playing (Figma 62:1548): the track playing in Spotify or any app
 * that reports to Windows' media controls. S is the cover and track with
 * play or pause, M adds previous, next and the times, L a large cover and
 * the PC's speaker. Windows tells the dock when anything changes; the bar
 * moves on its own between reports, once a second while it can be seen.
 */
export function NowPlayingWidget({
  size,
  core,
  playing: fixed,
  sound: fixedSound,
  now: fixedNow,
}: NowPlayingWidgetProps) {
  const view = useListened(core.read, core.listen, fixed);
  const sound = useListened(
    core.readSound,
    core.listenSound,
    size === "L" ? fixedSound : null,
  );
  const now = useNow(view?.playing ?? false, fixedNow);
  const at = view ? positionAt(view, now) : 0;
  const title = view?.title ?? "Nothing playing";
  const artist = view ? view.artist : "Play music in any app";
  const quiet = view ? undefined : "";
  // Next was pressed: the song that stands there is on its way out.
  const changing = view?.changing ? "" : undefined;
  // With nothing to skip or pause, grey buttons are no help: one that opens a player is.
  const transport = view ? <Transport view={view} press={core.press} /> : <OpenApp core={core.apps} wanted="music" short={size === "S"} />;

  if (size === "S") {
    return (
      <div className="kd-np kd-np-s" data-quiet={quiet} data-changing={changing}>
        <span className="kd-np-top">
          <Art view={view} px={56} />
          {view ? (
            <IconButton
              icon={view.playing ? "pause" : "play"}
              label={view.playing ? "Pause" : "Play"}
              accent
              disabled={!view.controls.toggle}
              onClick={() => {
                core.press("playPause");
              }}
            />
          ) : null}
        </span>
        <span className="kd-np-text">
          <span className="kd-w-title kd-np-title" dir="auto">{title}</span>
          {view || !core.apps ? (
            <span className="kd-np-by">
              <AppIcon view={view} px={12} />
              <span className="kd-w-label" dir="auto">{artist}</span>
            </span>
          ) : null}
          {view ? <Progress view={view} at={at} times={false} /> : null}
        </span>
        {view ? null : <span className="kd-np-open">{transport}</span>}
      </div>
    );
  }

  const heading = (
    <span className="kd-np-heading">
      <span className="kd-np-names">
        <span className="kd-w-display-s kd-np-title" dir="auto">{title}</span>
        <span className="kd-w-label" dir="auto">{artist}</span>
      </span>
      <AppIcon view={view} px={size === "L" ? 20 : 16} />
    </span>
  );

  if (size === "M") {
    return (
      <div className="kd-np kd-np-m" data-quiet={quiet} data-changing={changing}>
        <Art view={view} px={88} />
        <span className="kd-np-side">
          {heading}
          {view ? <Progress view={view} at={at} times /> : null}
          {view ? transport : <span className="kd-np-open">{transport}</span>}
        </span>
      </div>
    );
  }

  const muted = sound?.muted ?? false;
  return (
    <div className="kd-np kd-np-l" data-quiet={quiet} data-changing={changing}>
      <Art view={view} px={120} />
      {heading}
      {view ? <Progress view={view} at={at} times /> : null}
      <span className="kd-np-row">
        <button
          type="button"
          className="kd-np-speaker"
          aria-label={muted ? "Unmute the PC" : "Mute the PC"}
          aria-pressed={muted}
          disabled={!sound}
          onClick={() => {
            core.setMuted(!muted);
          }}
        >
          <Icon name={speaker(sound)} size={16} />
        </button>
        {transport}
        <span className="kd-np-balance" />
      </span>
    </div>
  );
}
