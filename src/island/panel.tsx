import { useState } from "react";
import { Icon } from "../design/Icon";
import type { IconName } from "../design/icons";
import type { MediaButton, NowPlayingView, SoundView } from "../ipc/bindings";
import type { AgendaEvent } from "../widgets/agenda";
import { minutesSeconds } from "../widgets/focus";
import {
  Badge,
  hasTimeline,
  meetingLink,
  MusicRow,
  Pill,
  placeOf,
  Round,
  Text,
  type HoverActions,
} from "./hover";
import { QUICK_MINUTES } from "./quickTimer";
import type { IslandTimer } from "./timer";

// The Island's full panel (Figma "Island 2.0" Level=Panel 729:74058): a
// click on the Island opens it. Every live activity as a card with its
// controls, then the quick tiles: Do Not Disturb, the Scene, a timer.
// 400 px wide, as tall as what is live.

export interface PanelActions extends HoverActions {
  /** Turns Do Not Disturb on or off. */
  quiet?: ((on: boolean) => void) | undefined;
  /** Starts the Island's quick timer. */
  startTimer: (minutes: number) => void;
  /** Opens the Scene switch. Missing until Scenes are in the app. */
  scene?: (() => void) | undefined;
}

/** Do Not Disturb as the tile shows it. */
export interface PanelQuiet {
  on: boolean;
  /** Windows has not answered yet: the tile claims neither and takes no press. */
  pending: boolean;
}

/** The Scene the app is in, for its tile: "Focus", "Alt+1". */
export interface PanelScene {
  name: string;
  keys: string;
}

/** A quick tile: an icon, a title and one line under it. Filled with the accent while on. */
function Tile({
  icon,
  title,
  caption,
  on = false,
  shown,
  onPress,
}: {
  icon: IconName;
  title: string;
  caption: string;
  on?: boolean;
  shown: boolean;
  onPress: (() => void) | undefined;
}) {
  return (
    <button
      type="button"
      className="island-tile"
      data-on={on}
      aria-label={`${title}, ${caption}`}
      aria-pressed={on}
      disabled={!onPress}
      tabIndex={shown ? 0 : -1}
      onClick={onPress}
    >
      <Icon name={icon} size={16} />
      <span className="island-text">
        <span className="island-title">{title}</span>
        <span className="island-caption">{caption}</span>
      </span>
    </button>
  );
}

/** The Timer tile once pressed: the three lengths to pick from. */
function TimerChoice({
  shown,
  onPick,
}: {
  shown: boolean;
  onPick: (minutes: number) => void;
}) {
  return (
    <div className="island-tile island-tile-choice" role="group" aria-label="Timer, minutes">
      <Icon name="timer" size={16} />
      <span className="island-choices">
        {QUICK_MINUTES.map((minutes, at) => (
          <button
            key={minutes}
            type="button"
            className="island-choice"
            aria-label={`${String(minutes)} minutes`}
            tabIndex={shown ? 0 : -1}
            // The keyboard lands on the first length when the tile turns into them.
            autoFocus={at === 0}
            onClick={() => {
              onPick(minutes);
            }}
          >
            {minutes}
          </button>
        ))}
      </span>
      <span className="island-caption">minutes</span>
    </div>
  );
}

export function PanelContent({
  music,
  now,
  sound,
  timer,
  event,
  eventWords,
  quiet,
  scene,
  shown,
  actions,
}: {
  /** What plays, while it is live. */
  music: NowPlayingView | null;
  /** The time now, for the track's position. */
  now: number;
  sound: SoundView | null;
  /** The timer that shows: running, or paused from the Island. */
  timer: IslandTimer | null;
  /** The next event, from 30 minutes before it. */
  event: AgendaEvent | null;
  /** "In 30 min, 22:00". */
  eventWords: string;
  /** Null while the tray has not said. */
  quiet: PanelQuiet | null;
  scene: PanelScene | null;
  /** The panel is open: its controls can be reached. */
  shown: boolean;
  actions: PanelActions;
}) {
  const [choosing, setChoosing] = useState(false);
  // Closed, the Timer tile is itself again.
  if (!shown && choosing) setChoosing(false);
  const press = (button: MediaButton, can: boolean) => {
    const { media } = actions;
    return can && media
      ? () => {
          media(button);
        }
      : undefined;
  };
  const picture = music ? (music.art ?? music.appIcon ?? null) : null;
  const link = event ? meetingLink(event) : null;
  const place = event ? placeOf(event) : null;
  const { join, quiet: setQuiet } = actions;
  const cards = music !== null || timer !== null || event !== null;
  return (
    <>
      {cards ? <span className="island-panel-title">Live now</span> : null}
      {music ? (
        <div className="island-card island-card-music" data-card="music">
          <span className="island-music-top">
            {picture ? (
              <img className="island-cover" src={picture} alt="" draggable={false} />
            ) : (
              <span className="island-cover island-cover-none">
                <Icon name="music" size={20} />
              </span>
            )}
            <Text title={music.title || music.app} caption={music.artist || music.app} clamp />
            <span className="island-controls">
              <Round
                icon="previous"
                label="Previous"
                shown={shown}
                onPress={press("previous", music.controls.previous)}
              />
              <Round
                icon={music.playing ? "pause" : "play"}
                label={music.playing ? "Pause" : "Play"}
                size={40}
                strong
                shown={shown}
                onPress={press("playPause", music.controls.toggle)}
              />
              <Round
                icon="next"
                label="Next"
                shown={shown}
                onPress={press("next", music.controls.next)}
              />
            </span>
          </span>
          <MusicRow
            view={music}
            now={now}
            sound={sound}
            volume={!hasTimeline(music)}
            shown={shown}
            onSeek={hasTimeline(music) ? actions.seek : undefined}
          />
        </div>
      ) : null}
      {timer ? (
        <div className="island-card" data-card="timer">
          <Badge>
            <Icon name="timer" size={20} />
          </Badge>
          <Text title={minutesSeconds(timer.left)} caption={timer.caption} figure grow />
          <Pill label="+1 min" shown={shown} onPress={actions.addMinute} />
          <Round icon="close" label="End timer" shown={shown} onPress={actions.endTimer} />
          <Round
            icon={timer.running ? "pause" : "play"}
            label={timer.running ? "Pause timer" : "Resume timer"}
            shown={shown}
            onPress={actions.toggleTimer}
          />
        </div>
      ) : null}
      {event ? (
        <div className="island-card" data-card="event">
          <Badge>
            <Icon name="calendar-clock" size={20} />
          </Badge>
          <Text title={event.title} caption={place ? `${eventWords}, ${place}` : eventWords} clamp />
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
        </div>
      ) : null}
      <div className="island-tiles">
        <Tile
          // Crossed out only while it is on (round 2C): off, it is a bell.
          icon={quiet?.on === true ? "bell-off" : "bell"}
          title="Do not disturb"
          caption={quiet?.pending ? "Waiting for Windows" : quiet?.on ? "On" : "Off"}
          on={quiet?.on === true && !quiet.pending}
          shown={shown}
          onPress={
            setQuiet && quiet && !quiet.pending
              ? () => {
                  setQuiet(!quiet.on);
                }
              : undefined
          }
        />
        {scene ? (
          <Tile
            // Figma draws Kitset/contrast (729:74111), which the app's icon
            // set doesn't hold yet (docs/island-panel.md).
            icon="image"
            title="Scene"
            caption={`${scene.name}, ${scene.keys}`}
            on
            shown={shown}
            onPress={actions.scene}
          />
        ) : null}
        {choosing ? (
          <TimerChoice
            shown={shown}
            onPick={(minutes) => {
              setChoosing(false);
              actions.startTimer(minutes);
            }}
          />
        ) : (
          <Tile
            icon="timer"
            title="Timer"
            caption="5, 10 or 25 min"
            shown={shown}
            onPress={() => {
              setChoosing(true);
            }}
          />
        )}
      </div>
    </>
  );
}
