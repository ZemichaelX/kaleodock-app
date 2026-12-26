import type { PointerEvent, ReactNode } from "react";
import { Icon } from "../design/Icon";
import type { IconName } from "../design/icons";
import type { MediaButton, NowPlayingView, SoundView, TrayView } from "../ipc/bindings";
import type { AgendaEvent } from "../widgets/agenda";
import { minutesSeconds } from "../widgets/focus";
import { clock, positionAt, speaker } from "../widgets/nowPlaying";
import { shortTimeFormatter } from "../tray/clock";
import type { Charge, Launch } from "./sources";
import type { IslandTimer } from "./timer";
import { lengthText } from "./length";

// The Island's hover level (Figma "Island 2.0" Level=Hover, 728:113228 to
// 728:113315): each live state with its controls, or with more detail for
// the two that only pass by (Charging, App launched). Every layout has a
// fixed size; the surface morphs to it and the content only fades.

/** What the controls do. One that is missing draws its control off. */
export interface HoverActions {
  media?: ((button: MediaButton) => void) | undefined;
  /** Moves the track to `positionMs`: only where the app playing it can. */
  seek?: ((positionMs: number) => void) | undefined;
  /** The timer's three: missing until lane 2's timers are given. */
  addMinute?: (() => void) | undefined;
  toggleTimer?: (() => void) | undefined;
  /** Ends it before its time. */
  endTimer?: (() => void) | undefined;
  quietOff?: (() => void) | undefined;
  /** Opens a meeting's link. */
  join?: ((link: string) => void) | undefined;
}

/** A round control: 36 px in a row, 44 px as the hover level's main one, 40 px as the panel's. */
export function Round({
  icon,
  label,
  main = false,
  size,
  strong = false,
  shown,
  onPress,
}: {
  icon: IconName;
  label: string;
  /** 44 px (Figma 728:113238, 728:113279); otherwise 36. */
  main?: boolean;
  /** The panel's play and pause: 40 px (729:74071). */
  size?: 40;
  /** The accent fill of play and pause. */
  strong?: boolean;
  shown: boolean;
  onPress: (() => void) | undefined;
}) {
  return (
    <button
      type="button"
      className="island-round"
      data-main={main}
      data-size={size}
      data-strong={strong}
      aria-label={label}
      disabled={!onPress}
      tabIndex={shown ? 0 : -1}
      onClick={onPress}
    >
      <Icon name={icon} size={main || size === 40 ? 20 : 16} />
    </button>
  );
}

/** A text control: "+1 min", "Turn off", or the accent "Join". */
export function Pill({
  label,
  name,
  strong = false,
  shown,
  onPress,
}: {
  label: string;
  /** What a screen reader says, where the word alone is too short. */
  name?: string;
  strong?: boolean;
  shown: boolean;
  onPress: (() => void) | undefined;
}) {
  return (
    <button
      type="button"
      className="island-pill-button"
      data-strong={strong}
      aria-label={name}
      disabled={!onPress}
      tabIndex={shown ? 0 : -1}
      onClick={onPress}
    >
      {label}
    </button>
  );
}

export function Text({
  title,
  caption,
  figure = false,
  clamp = false,
  grow = false,
}: {
  title: string;
  caption: string;
  /** The title is a number in Display/S (the timer). */
  figure?: boolean;
  clamp?: boolean;
  /** Takes the room the controls leave (the panel's cards). */
  grow?: boolean;
}) {
  return (
    <span className="island-text" data-grow={clamp || grow}>
      <span
        className={`${figure ? "island-display" : "island-title"}${clamp ? " island-ellipsis" : ""}`}
      >
        {title}
      </span>
      <span className={`island-caption${clamp ? " island-ellipsis" : ""}`}>{caption}</span>
    </span>
  );
}

export function Badge({ children }: { children: ReactNode }) {
  return <span className="island-badge island-badge-hover">{children}</span>;
}

/** Whether the track has a timeline to show: a length the app reports. */
export function hasTimeline(view: NowPlayingView): boolean {
  return (view.durationMs ?? 0) > 0;
}

/**
 * A bar's fill at `part` (0 to 1): the whole bar's length, slid left under
 * the bar's clip, so its end stays round and only a transform changes.
 */
function fill(part: number): string {
  const shown = Math.min(1, Math.max(0, part));
  return `translateX(${String(Math.round((shown - 1) * 10000) / 100)}%)`;
}

/** The row under the track: where it is, or the PC's volume. */
export function MusicRow({
  view,
  now,
  sound,
  volume,
  shown,
  onSeek,
}: {
  view: NowPlayingView;
  now: number;
  sound: SoundView | null;
  /** The volume row shows instead of the timeline (the wheel turned, or there is no timeline). */
  volume: boolean;
  shown: boolean;
  onSeek: ((positionMs: number) => void) | undefined;
}) {
  if (volume) {
    const percent = sound?.volume ?? 0;
    return (
      <span className="island-row" data-row="volume">
        <Icon name={speaker(sound)} size={16} className="island-row-icon" />
        <span
          className="island-track"
          role="progressbar"
          aria-label="Volume"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={percent}
        >
          <b>
            <i style={{ transform: fill(percent / 100) }} />
          </b>
        </span>
        <span className="island-caption island-figure island-row-end">{`${String(percent)}%`}</span>
      </span>
    );
  }
  const duration = view.durationMs ?? 0;
  const position = positionAt(view, now);
  const seek = onSeek
    ? (event: PointerEvent<HTMLSpanElement>) => {
        const box = event.currentTarget.getBoundingClientRect();
        if (box.width <= 0) return;
        const part = Math.min(1, Math.max(0, (event.clientX - box.left) / box.width));
        onSeek(Math.round(part * duration));
      }
    : undefined;
  return (
    <span className="island-row" data-row="timeline">
      <span className="island-caption island-figure">{clock(position)}</span>
      <span
        className="island-track"
        data-seek={seek !== undefined}
        role={seek ? "slider" : "progressbar"}
        aria-label="Position"
        aria-valuemin={0}
        aria-valuemax={Math.round(duration / 1000)}
        aria-valuenow={Math.round(position / 1000)}
        aria-valuetext={`${clock(position)} of ${clock(duration)}`}
        tabIndex={seek && shown ? 0 : -1}
        onPointerUp={seek}
      >
        <b>
          <i
            data-playing={view.playing}
            style={{ transform: fill(duration > 0 ? position / duration : 0) }}
          />
        </b>
      </span>
      <span className="island-caption island-figure island-row-end">
        {`-${clock(Math.max(0, duration - position))}`}
      </span>
    </span>
  );
}

/** Level=Hover, State=Music (728:113228) and Music volume (728:113249). */
export function MusicHover({
  view,
  now,
  sound,
  volume,
  shown,
  actions,
}: {
  view: NowPlayingView;
  now: number;
  sound: SoundView | null;
  /** The wheel turned a moment ago: the volume row shows. */
  volume: boolean;
  shown: boolean;
  actions: HoverActions;
}) {
  const picture = view.art ?? view.appIcon ?? null;
  const press = (button: MediaButton, can: boolean) => {
    const { media } = actions;
    return can && media
      ? () => {
          media(button);
        }
      : undefined;
  };
  return (
    <>
      <span className="island-music-top">
        {picture ? (
          <img className="island-cover" src={picture} alt="" draggable={false} />
        ) : (
          <span className="island-cover island-cover-none">
            <Icon name="music" size={24} />
          </span>
        )}
        <Text title={view.title || view.app} caption={view.artist || view.app} clamp />
        <span className="island-controls">
          <Round
            icon="previous"
            label="Previous"
            shown={shown}
            onPress={press("previous", view.controls.previous)}
          />
          <Round
            icon={view.playing ? "pause" : "play"}
            label={view.playing ? "Pause" : "Play"}
            main
            strong
            shown={shown}
            onPress={press("playPause", view.controls.toggle)}
          />
          <Round
            icon="next"
            label="Next"
            shown={shown}
            onPress={press("next", view.controls.next)}
          />
        </span>
      </span>
      <MusicRow
        view={view}
        now={now}
        sound={sound}
        volume={volume || !hasTimeline(view)}
        shown={shown}
        onSeek={hasTimeline(view) ? actions.seek : undefined}
      />
    </>
  );
}

/** Level=Hover, State=Timer (728:113282). */
export function TimerHover({
  timer,
  shown,
  actions,
}: {
  timer: IslandTimer;
  shown: boolean;
  actions: HoverActions;
}) {
  return (
    <>
      <Badge>
        <Icon name="timer" size={20} />
      </Badge>
      <Text title={minutesSeconds(timer.left)} caption={timer.caption} figure />
      {actions.addMinute ? (
        <Pill label="+1 min" shown={shown} onPress={actions.addMinute} />
      ) : null}
      {actions.endTimer ? (
        <Pill label="End" name="End timer" shown={shown} onPress={actions.endTimer} />
      ) : null}
      {actions.toggleTimer ? (
        <Round
          icon={timer.running ? "pause" : "play"}
          label={timer.running ? "Pause timer" : "Resume timer"}
          main
          shown={shown}
          onPress={actions.toggleTimer}
        />
      ) : null}
    </>
  );
}

/** "Full at 23:10, in 48 min" ("in 1h 14m" from an hour), or "Charging" while Windows doesn't know the rate. */
export function chargeDetail(charge: Charge, tray: TrayView | null): string {
  if (charge.minutesToFull === null || !tray) return "Charging";
  const full = new Date(charge.at + charge.minutesToFull * 60_000);
  return `Full at ${shortTimeFormatter(tray.clock)(full)}, in ${lengthText(charge.minutesToFull)}`;
}

/** Level=Hover, State=Charging (728:113289). */
export function ChargingHover({ charge, tray }: { charge: Charge; tray: TrayView | null }) {
  const known = charge.minutesToFull !== null && tray !== null;
  return (
    <>
      <Badge>
        <Icon name="battery-charging" size={20} />
      </Badge>
      <Text
        title={known ? `${String(charge.percent)}%, charging` : `${String(charge.percent)}%`}
        caption={chargeDetail(charge, tray)}
      />
    </>
  );
}

/** Level=Hover, State=App launched (728:113297). */
export function LaunchedHover({ launch }: { launch: Launch }) {
  return (
    <>
      {launch.icon ? (
        <span className="island-app">
          <img src={launch.icon} alt="" draggable={false} />
        </span>
      ) : (
        <Badge>
          <Icon name="monitor" size={20} />
        </Badge>
      )}
      <Text title={launch.name} caption="Opened just now" clamp />
    </>
  );
}

/** Level=Hover, State=Do Not Disturb (728:113306). */
export function QuietHover({
  shown,
  actions,
  caption,
}: {
  shown: boolean;
  actions: HoverActions;
  /** "Until 21:49", or that it has no end (`quietCaption`). */
  caption: string;
}) {
  return (
    <>
      <Badge>
        <Icon name="bell-off" size={20} />
      </Badge>
      <Text title="Do not disturb" caption={caption} />
      <Pill label="Turn off" shown={shown} onPress={actions.quietOff} />
    </>
  );
}

/**
 * Where meetings are held: the one list. A link joins a meeting only if
 * its host is one of these or a subdomain of one. An event's own link is
 * often its web page (a booking page, the organiser's site), and notes
 * hold links to documents: neither is a meeting, and Join must not open
 * them.
 */
export const MEETING_HOSTS: readonly string[] = [
  // Zoom
  "zoom.us",
  "zoomgov.com",
  // Google Meet
  "meet.google.com",
  // Microsoft Teams
  "teams.microsoft.com",
  "teams.live.com",
  // Webex
  "webex.com",
  // GoTo
  "meet.goto.com",
  "gotomeeting.com",
  "gotomeet.me",
  // Whereby
  "whereby.com",
  // Jitsi
  "meet.jit.si",
];

/** Whether `host` is a meeting service's: one of the list, or a subdomain of one. Never a part of a name. */
export function isMeetingHost(host: string): boolean {
  const name = host.toLowerCase().replace(/\.$/, "");
  return MEETING_HOSTS.some((known) => name === known || name.endsWith(`.${known}`));
}

/**
 * The link to join an event's meeting: the first https link to a known
 * meeting service (`MEETING_HOSTS`) in the event's own link, then in its
 * place, then in its notes. Null when there is none: no Join.
 */
export function meetingLink(event: AgendaEvent): string | null {
  for (const text of [event.link, event.location, event.notes]) {
    for (const found of (text ?? "").match(/https:\/\/[^\s<>"')\]]+/g) ?? []) {
      try {
        const link = new URL(found);
        // The host as the browser reads it, so "zoom.us@elsewhere" and
        // "zoom.us.elsewhere" are elsewhere.
        if (link.protocol === "https:" && isMeetingHost(link.hostname)) return link.href;
      } catch {
        // Not a link after all.
      }
    }
  }
  return null;
}

/** An event's place as words: nothing for a place that is only a link. */
export function placeOf(event: AgendaEvent): string | null {
  const place = (event.location ?? "").trim();
  return place === "" || /^https?:\/\//.test(place) ? null : place;
}

/** Level=Hover, State=Next event (728:113315). */
export function EventHover({
  event,
  caption,
  shown,
  actions,
}: {
  event: AgendaEvent;
  /** "In 30 min, 22:00". */
  caption: string;
  shown: boolean;
  actions: HoverActions;
}) {
  const link = meetingLink(event);
  const place = placeOf(event);
  const { join } = actions;
  return (
    <>
      <Badge>
        <Icon name="calendar-clock" size={20} />
      </Badge>
      <Text title={event.title} caption={place ? `${caption}, ${place}` : caption} clamp />
      {link ? (
        <Pill
          label="Join"
          strong
          shown={shown}
          onPress={
            join
              ? () => {
                  join(link);
                }
              : undefined
          }
        />
      ) : null}
    </>
  );
}
