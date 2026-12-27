import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import { Icon } from "../design/Icon";
import { Guard, Later } from "../fault/Guard";
import { lookAttributes } from "../design/look";
import { useAsked } from "../glass/asked";
import { isOver } from "../glass/cover";
import { Covers, Patches, PillPanel } from "../glass/Covers";
import type { IslandGlass, MediaButton, NowPlayingView } from "../ipc/bindings";
import type { AgendaEvent } from "../widgets/agenda";
import { CLOSE } from "../widgets/agenda";
import { minutesSeconds } from "../widgets/focus";
import { useListened, type NowPlayingCore } from "../widgets/nowPlaying";
import {
  ChargingHover,
  EventHover,
  LaunchedHover,
  MusicHover,
  QuietHover,
  TimerHover,
} from "./hover";
import { expanded, nextIntent, timerFor, type Intent, type IntentEvent } from "./intent";
import { PanelContent, type PanelActions, type PanelScene } from "./panel";
import motion from "./island-motion.json";
import {
  COMPACT,
  drawnRadius,
  BODY,
  HEIGHTS,
  HOVER,
  HOVER_MUSIC,
  MIN,
  PANEL,
  covered,
  parts,
  physical,
  STAGE,
  type Height,
  type Part,
  type Shape,
} from "./shape";
import {
  advance,
  OPACITY,
  PX,
  settled,
  type Spring,
  type SpringSpec,
} from "./spring";
import {
  chargeCaption,
  ChargingContent,
  eventCaption,
  EventContent,
  LaunchedContent,
  QuietContent,
  quietCaption,
  useNextEvent,
  useSources,
  type Charge,
  type IslandSourcesCore,
  type Launch,
} from "./sources";
import {
  addMinute,
  canAct,
  dismissDone,
  doneMinutes,
  doneUntil,
  endedSession,
  entry,
  isTimerKey,
  quickEndsAt,
  runningEntry,
  startQuick,
  toggleTimer,
  type FocusTimers,
  type IslandTimer,
} from "./timer";
import { isNothing, tabStays, useKeysOnNothing } from "../dock/keysStay";
import type { Press } from "../dock/keysStay";
import { ringUntilLeft } from "../dock/keysTo";
import { startSceneTimer, type StartTimer } from "./startTimer";
import type { SessionEnded } from "../notifications/types";
import "./Island.css";
import { lengthText } from "./length";
import { isChanging, songOf, type Way } from "./aside";
import { useAside, type AsideCore } from "./useAside";
import { followLatest } from "../ipc/latest";

export { timerCaption } from "./timer";

// The Island (Figma "Island 2.0" 729:74138; behaviour in docs/island-2.md
// on the spec-island-2 branch). Two levels so far: Compact, the live
// state's short form, and Hover, that state's controls, which opens after
// 150 ms of hover and closes 250 ms after the pointer leaves. One glass
// surface morphs between them.
//
// The surface is four copies of one large glass box, each showing one
// corner of it: two bands (above and below the surface's middle line),
// each of two halves clipped at the centre line. Moved apart by
// transform, they make a rounded box of any width and height with its
// rim and inner shadows whole, and nothing is laid out again (Figma's
// motion note 730:78015: "a clip on a fixed-size layer ... or a 3-slice,
// plus transform"). The drop shadow never animates as a shadow: each
// resting height has one, drawn once; between two heights the two
// nearest are stretched to the surface by transform and cross-faded by
// how far along it is, so the shadow hugs the surface all the way and is
// exact at rest. Content sits
// in fixed-size layers under one clip that follows the surface, and
// fades by opacity only; text never scales. One requestAnimationFrame
// loop runs while something moves and stops when every spring has
// settled.

const HALF = STAGE.width / 2;
/** A paused track stays this long, then the Island lets it go. */
const MUSIC_GRACE_MS = 30_000;
/** The volume row stays this long after the wheel's last turn. */
const VOLUME_ROW_MS = 1500;
/** One turn of the wheel (docs/island-2.md, section 4). */
const VOLUME_STEP = 2;
/** Once the surface rests: how long the core has to say the pointer is on it. */
const REST_WAIT_MS = 100;
/** How long the Island takes to fade as it steps aside for a window (KD-419). */
const ASIDE_MS = 200;
/** A tap's hover level closes this long after the last touch: a finger has no "leave". */
const TAP_HOLD_MS = 4000;

/**
 * What the pointer did on the Island's surface, as the core tells it. The
 * Island's window never takes the pointer, so the page gets no pointer
 * events of its own: a sensor shaped like the surface takes the pointer
 * there, and this is what it saw.
 */
export interface IslandInput {
  kind: "move" | "leave" | "press" | "release" | "wheel";
  /** Where, CSS px in the window (0 for `leave`). */
  x: number;
  y: number;
  /** `press` and `release`: which button. */
  button: "left" | "right" | "middle";
  /** `wheel`: how far it turned, 120 a notch, positive away from the user. */
  delta: number;
  /** `wheel`: the wheel that turns sideways. */
  horizontal: boolean;
  /** A finger or a pen, not a mouse. */
  touch: boolean;
}

/**
 * What the hover level's controls ask of the core. The window never takes
 * the pointer: the core takes it on the parts given to `surface` and
 * nowhere else, so a click beside the Island always reaches what is under
 * it, and tells the page what the pointer did there.
 */
export interface IslandControls {
  /**
   * The parts of the window the pointer may be taken on (none: nothing
   * shows): what is drawn of the surface now and stays. `resting`:
   * nothing of the Island is moving.
   */
  surface: (parts: Part[], resting: boolean) => Promise<void>;
  /** What the pointer did on those parts. */
  onInput: (listener: (input: IslandInput) => void) => Promise<() => void>;
  media: (button: MediaButton) => Promise<void>;
  /** Moves the track: missing where the core cannot seek. */
  seek?: (positionMs: number) => Promise<void>;
  /** Sets the PC's volume, 0 to 100. */
  volume: (percent: number) => Promise<void>;
  quietOff: () => Promise<void>;
  /** Opens a meeting link in the default browser or app. */
  open: (link: string) => Promise<void>;
  /** Turns Do Not Disturb on (the panel's tile). */
  quietOn?: () => Promise<void>;
  /**
   * The panel opened (`true`) or closed. Open, the core gives the Island
   * the keyboard, so Esc and the arrow keys reach it and a click
   * elsewhere closes it; the answer says whether Windows agreed. Closed,
   * the keyboard goes back to the app that had it.
   */
  panel?: (open: boolean) => Promise<boolean>;
  /** The Island lost the keyboard while its panel was open: a click elsewhere. */
  onPanelClosed?: (listener: () => void) => Promise<() => void>;
  /** The keyboard's way through the dock, the Island and the widgets (docs/dock-behaviour.md, F6). */
  keys?: {
    /** F6 brought it here. */
    onHere: (listener: () => void) => Promise<() => void>;
    /** F6 again (Shift+F6: `back`): it goes on. */
    on: (back: boolean) => Promise<void>;
    /** Esc: back to the app that had it. */
    giveBack: () => Promise<void>;
  };
  /** The Scene the app is in, once Scenes are in the app. */
  scene?: {
    read: () => Promise<PanelScene | null>;
    listen: (listener: (scene: PanelScene | null) => void) => Promise<() => void>;
    /** Opens the Scene switch. */
    open: () => Promise<void>;
  };
  /**
   * Lane 2's Focus timers, to show a paused one and to act on them (+1 min,
   * pause). Missing until lane 2 provides them: the Timer's hover level
   * then has no buttons.
   */
  timers?: FocusTimers;
}

export interface IslandCore extends IslandSourcesCore, AsideCore {
  nowPlaying: Pick<NowPlayingCore, "read" | "listen">;
  /** Something live is drawn (`true`) or the Island has closed: the window shows or hides. */
  live: (live: boolean) => Promise<void>;
  /** The window was shown or hidden (a full-screen app, or nothing live). */
  onShown: (listener: (shown: boolean) => void) => Promise<() => void>;
  /**
   * The Island's own look: the tone of what is behind it on screen, and
   * whether that patch needs the guard fill. The Island sits over other
   * programs' windows, so the dock's tone (from the wallpaper) is not its
   * own. Without it the page keeps the tone the window was given.
   */
  onLook?: (listener: (look: IslandGlass) => void) => Promise<() => void>;
  /** The look the core told last, for the page once it listens; null: none yet. */
  getLook?: () => Promise<IslandGlass | null>;
  /** The page has drawn with the look it was last told: the window may show. */
  lookDrawn?: () => Promise<void>;
  /** The hover level's controls. Without them the Island only shows. */
  controls?: IslandControls;
  /**
   * A timer the Island shows ran out by itself: the core posts Kaleo's
   * toast for it (once for one end, whoever else tells it).
   */
  sessionEnded?: (session: SessionEnded) => void;
  /**
   * A Scene that starts with a timer came on (Focus and Create): hears
   * that an ask waits. The Island's page starts it, as the page that is
   * always there (src/island/startTimer.ts).
   */
  onStartTimer?: (listener: () => void) => Promise<() => void>;
  /**
   * Takes the ask that waits, if one does: once. The page asks when it
   * is told and when it loads, since a Scene can come on before the page
   * is there; whichever comes first starts the timer.
   */
  takeStartTimer?: () => Promise<StartTimer | null>;
}

type Kind = "music" | "timer" | "done" | "charging" | "launched" | "event" | "quiet";
const KINDS: readonly Kind[] = [
  "music",
  "timer",
  "done",
  "charging",
  "launched",
  "event",
  "quiet",
];

/** The levels a state has a layout of its own at. The panel is one layout for all. */
type StateLevel = "compact" | "hover" | "split";
type Level = StateLevel | "panel";
const LEVELS: readonly StateLevel[] = ["compact", "hover", "split"];

/** Nothing is said of what lies behind it. */
const NOWHERE: NonNullable<IslandGlass["over"]> = [];

/** The states that stay while they are live. The others pass by in seconds. */
const LASTING: readonly Kind[] = ["music", "timer", "event", "quiet"];
/** Two capsules sit this far apart (Figma Level=Split 729:74122). */
const SPLIT_GAP = 6;
/** What shows of the split Island: how wide one half is says where the other rests. */
const HALVES = '.island-content[data-level="split"][data-live="true"]';

const isSecond = (content: HTMLElement) => content.closest(".island-second") !== null;

/** Where the left edge of `content` rests in the window: in its middle, or as a half of the split Island beside the other one. */
function restsAt(content: HTMLElement): number {
  const middle = (STAGE.width - content.offsetWidth) / 2;
  if (content.dataset.level !== "split" || content.dataset.live !== "true") return middle;
  const second = isSecond(content);
  const other = [...(content.closest(".island")?.querySelectorAll<HTMLElement>(HALVES) ?? [])].find((half) => isSecond(half) !== second);
  return middle + ((second ? 1 : -1) * (SPLIT_GAP + (other?.offsetWidth ?? 0))) / 2;
}

/** One of the Island's contents by name. */
const nameOf = (level: string, kind = "", second = false) => [second ? "second" : "", level, kind].join(".");

/**
 * The live states in the order they became live, oldest first: `was`
 * without those that ended, then those that are new (several at once in
 * the order given). Two live show as two capsules, the newer on the
 * right; three or more as the pill with a "+N" chip.
 */
export function liveOrder(was: readonly Kind[], live: readonly Kind[]): Kind[] {
  return [...was.filter((each) => live.includes(each)), ...live.filter((each) => !was.includes(each))];
}

/**
 * What shows (docs/island-2.md, section 2): a plug-in or a launch for its
 * few seconds (the newer if both), then a timer that has just ended, an
 * event within 5 minutes, a running timer, music, an event within 30
 * minutes, and Do Not Disturb last.
 */
export function chooseKind(live: {
  charge: Charge | null;
  launch: Launch | null;
  timer: boolean;
  /** The quick timer has just ended ("Timer done"). */
  done?: boolean;
  music: boolean;
  quiet: boolean;
  /** The next event, and whether it starts within 5 minutes (or has). */
  event?: { close: boolean } | null;
}): Kind | null {
  const { charge, launch } = live;
  if (charge && launch) return launch.at > charge.at ? "launched" : "charging";
  if (launch) return "launched";
  if (charge) return "charging";
  if (live.done) return "done";
  if (live.event?.close) return "event";
  if (live.timer) return "timer";
  if (live.music) return "music";
  if (live.event) return "event";
  return live.quiet ? "quiet" : null;
}

/** What a moving value is driven by: a spring, or a plain fade (reduced motion). */
type Drive = SpringSpec | { fade: number };

interface Track {
  spring: Spring;
  drive: Drive;
  /** When it starts moving (performance.now() ms). */
  start: number;
  /** How close counts as there: half a pixel, or one step of opacity. */
  rest: number;
}

function still(value: number, rest = PX): Track {
  return {
    spring: { value, velocity: 0, target: value },
    drive: motion.springs.stateChange,
    start: 0,
    rest,
  };
}

function step(track: Track, now: number, seconds: number): Track {
  if (now < track.start || settled(track.spring)) return track;
  const { drive, spring } = track;
  if ("fade" in drive) {
    const move = (seconds * 1000) / drive.fade;
    const gap = spring.target - spring.value;
    const value =
      Math.abs(gap) <= move
        ? spring.target
        : spring.value + Math.sign(gap) * move;
    return {
      ...track,
      spring: {
        value,
        velocity: value === spring.target ? 0 : 1,
        target: spring.target,
      },
    };
  }
  return { ...track, spring: advance(spring, drive, seconds, track.rest) };
}

/** Retargets `track`: a track at rest waits `delay`; one moving turns now, keeping its velocity. */
function aim(
  track: Track,
  target: number,
  drive: Drive,
  now: number,
  delay: number,
): Track {
  if (track.spring.target === target) return track;
  const moving = !settled(track.spring);
  return {
    ...track,
    spring: { ...track.spring, target },
    drive,
    start: moving ? Math.min(track.start, now) : now + delay,
  };
}

function reducedMotion(): boolean {
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** What is playing, and whether the Island still shows it (paused for under 30 s). */
function useMusic(
  core: IslandCore["nowPlaying"],
  fixed: NowPlayingView | null | undefined,
) {
  const view = useListened(core.read, core.listen, fixed);
  const [expired, setExpired] = useState<NowPlayingView | null>(null);
  useEffect(() => {
    if (!view || view.playing || fixed !== undefined) return undefined;
    const timer = window.setTimeout(() => {
      setExpired(view);
    }, MUSIC_GRACE_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [view, fixed]);
  const named = view !== null && (view.title !== "" || view.artist !== "");
  return { view, named, live: named && view !== expired };
}

/**
 * The running timer (a Focus widget's or the Island's quick one), the
 * last one that ran (kept while its content fades out, and read again
 * while the Island holds it open, so a pause made there shows), the quick
 * timer that has just ended ("Timer done": its minutes) and the time now,
 * moving each second while a timer shows.
 */
function useTimer(
  timers: FocusTimers | undefined,
  shown: boolean,
  held: boolean,
  fixedNow: number | undefined,
  onEnded?: (session: SessionEnded) => void,
) {
  const [state, setState] = useState(() => {
    const now = fixedNow ?? Date.now();
    const found = runningEntry(timers, now);
    return { now, running: found, last: found, done: doneMinutes(now) };
  });
  // A timer that ran out (the quick one, a Focus round, a break) is told
  // to the core, which posts Kaleo's toast for it. The Island's page is
  // always there, also while the desktop's widgets are covered and their
  // clocks stand still, so the toast comes on time. A Focus widget tells
  // the same end; the core posts it once.
  //
  // Every look is held against the look before it, here and not in what
  // was last drawn: two looks can be drawn as one, and a timer paused
  // just before its time would then read as one that ran out.
  const looked = useRef<IslandTimer | null>(null);
  useEffect(() => {
    if (fixedNow === undefined) looked.current = runningEntry(timers, Date.now());
  }, [timers, fixedNow]);
  const read = useCallback(() => {
    const now = fixedNow ?? Date.now();
    const found = runningEntry(timers, now);
    if (fixedNow === undefined) {
      const ended = endedSession(looked.current, found, now);
      looked.current = found;
      if (ended !== null) onEnded?.(ended);
    }
    setState((was) => ({
      now,
      running: found,
      last: found ?? (was.last ? (entry(timers, was.last.key, now) ?? was.last) : null),
      done: doneMinutes(now),
    }));
  }, [timers, fixedNow, onEnded]);
  useEffect(() => {
    const onStorage = (event: StorageEvent) => {
      if (event.key === null || isTimerKey(event.key)) read();
    };
    window.addEventListener("storage", onStorage);
    return () => {
      window.removeEventListener("storage", onStorage);
    };
  }, [read]);
  const ticking = (state.running !== null || (held && state.last !== null)) && shown;
  useEffect(() => {
    if (!ticking || fixedNow !== undefined) return undefined;
    // Now, then each second: the time it kept while nothing ticked is
    // old. The core has the page read it before a show (`useLook`); this
    // is for a show that did not wait for the page.
    const first = window.setTimeout(read, 0);
    const timer = window.setInterval(read, 1000);
    return () => {
      window.clearTimeout(first);
      window.clearInterval(timer);
    };
  }, [ticking, fixedNow, read]);
  // "Timer done" shows until 10 s after the timer ended: one timer to
  // that moment, hidden or not.
  const until = state.done === null ? null : doneUntil(state.now);
  useEffect(() => {
    if (until === null || fixedNow !== undefined) return undefined;
    const timer = window.setTimeout(read, Math.max(0, until - Date.now()) + 20);
    return () => {
      window.clearTimeout(timer);
    };
  }, [until, fixedNow, read]);
  // And one look at the moment the running timer ends, when nothing
  // ticks (the window hidden): "Timer done" and the toast must not wait
  // for the next second.
  const ends = state.running?.key === "quick" ? quickEndsAt(state.now) : (state.running?.endsAt ?? null);
  useEffect(() => {
    if (ends === null || fixedNow !== undefined) return undefined;
    const timer = window.setTimeout(read, Math.max(0, ends - Date.now()) + 20);
    return () => {
      window.clearTimeout(timer);
    };
  }, [ends, fixedNow, read]);
  return { ...state, read };
}

/** The time now, moving each second while `on`: the track's position in the hover level. */
function useSecond(on: boolean, fixedNow: number | undefined): number {
  const [now, setNow] = useState(() => fixedNow ?? Date.now());
  useEffect(() => {
    if (!on || fixedNow !== undefined) return undefined;
    const tell = () => {
      setNow(Date.now());
    };
    // Now, then each second: the time it kept while off is old.
    const first = window.setTimeout(tell, 0);
    const timer = window.setInterval(tell, 1000);
    return () => {
      window.clearTimeout(first);
      window.clearInterval(timer);
    };
  }, [on, fixedNow]);
  return fixedNow ?? now;
}

/**
 * Whether the window shows, and how often the core has said so: it says
 * it again, unchanged, when it has forgotten the surface (the screen's
 * scale changed).
 */
/**
 * How long the page waits for a frame before it says a look is drawn. A
 * window that is hidden may be given no frame at all, and the show waits
 * for this word.
 */
const FRAME_WAIT_MS = 60;

const noLook = () => Promise.resolve(null);

/**
 * The look the core picked from what is behind the Island. Each one is
 * drawn (the attributes are on the root and a frame has passed) before the
 * core hears of it, because a show waits for that: the Island never shows
 * in one tone and turns to another.
 *
 * The core tells the look before every show, also the one the page has:
 * while the window is hidden nothing on it moves, so what it last drew is
 * as old as the hide. `fresh` reads the time again, in the same draw as
 * the look, and the show then waits for that draw too (KD-335: a timer
 * came back reading 19:03 where 16:30 was left, then jumped).
 *
 * And once it listens it asks for the look: one told before that was lost,
 * and the core tells the same one only once (KD-571).
 */
function useLook(core: IslandCore, fresh: RefObject<() => void>): IslandGlass | null {
  const [look, setLook] = useState<IslandGlass | null>(null);
  const { onLook, getLook = noLook, lookDrawn } = core;
  useEffect(() => {
    if (!onLook) return;
    return followLatest<IslandGlass | null>(onLook, getLook, (next) => {
      if (!next) return;
      fresh.current();
      setLook(next);
    });
  }, [onLook, getLook, fresh]);
  useEffect(() => {
    if (!look || !lookDrawn) return;
    let said = false;
    const say = () => {
      if (said) return;
      said = true;
      void lookDrawn().catch(() => undefined);
    };
    // After the frame that carries it, or after a moment where no frame
    // comes: what is drawn is on the page by then either way.
    const frame = requestAnimationFrame(say);
    const late = window.setTimeout(say, FRAME_WAIT_MS);
    return () => {
      cancelAnimationFrame(frame);
      window.clearTimeout(late);
    };
  }, [look, lookDrawn]);
  return look;
}

/** Starts the timer a Scene asks for when it comes on. */
function useSceneTimer(core: IslandCore, timers: FocusTimers | undefined) {
  const { onStartTimer, takeStartTimer } = core;
  useEffect(() => {
    if (!onStartTimer || !takeStartTimer) return undefined;
    let live = true;
    let stop: (() => void) | null = null;
    const take = () => {
      void takeStartTimer()
        .then((ask) => {
          if (live && ask) startSceneTimer(ask, timers, Date.now());
        })
        .catch(() => undefined);
    };
    void onStartTimer(take).then((unlisten) => {
      if (live) stop = unlisten;
      else unlisten();
      // An ask made before this page was there: a Scene can come on as
      // the app starts. Asked once the page listens, so none falls
      // between the two.
      if (live) take();
    });
    return () => {
      live = false;
      stop?.();
    };
  }, [onStartTimer, takeStartTimer, timers]);
}

function useShown(core: IslandCore) {
  const [state, setState] = useState({ shown: true, told: 0 });
  useEffect(() => {
    let live = true;
    let stop: (() => void) | null = null;
    void core
      .onShown((next) => {
        if (live) setState((was) => ({ shown: next, told: was.told + 1 }));
      })
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      });
    return () => {
      live = false;
      stop?.();
    };
  }, [core]);
  return state;
}

function MusicContent({ view }: { view: NowPlayingView }) {
  const picture = view.art ?? view.appIcon ?? null;
  return (
    <>
      {picture ? (
        <img className="island-art" src={picture} alt="" draggable={false} />
      ) : (
        <span className="island-badge">
          <Icon name="music" size={20} />
        </span>
      )}
      <span className="island-text">
        <span className="island-title island-clamp">
          {view.title || view.app}
        </span>
        <span className="island-caption island-clamp">
          {view.artist || view.app}
        </span>
      </span>
      {view.playing ? (
        <span className="island-bars" aria-hidden="true">
          {[6.4, 12.8, 8.8, 16, 10.4, 13.6, 7.2].map((height, at) => (
            <i key={at} style={{ height: `${String(height)}px` }} />
          ))}
        </span>
      ) : (
        <Icon name="pause" size={16} className="island-paused" />
      )}
    </>
  );
}

/** Level=Compact, State=Timer done (742:32866): the quick timer has ended. */
function DoneContent({
  minutes,
  shown,
  onDismiss,
}: {
  minutes: number;
  shown: boolean;
  onDismiss: () => void;
}) {
  return (
    <>
      <span className="island-badge island-badge-done">
        <Icon name="check" size={20} />
      </span>
      <span className="island-text">
        <span className="island-title">Timer done</span>
        <span className="island-caption island-figure">{lengthText(minutes)}</span>
      </span>
      <button
        type="button"
        className="island-pill-button island-pill-small"
        tabIndex={shown ? 0 : -1}
        onClick={onDismiss}
      >
        Dismiss
      </button>
    </>
  );
}

function TimerContent({ timer }: { timer: IslandTimer }) {
  return (
    <>
      <span className="island-badge">
        <Icon name="timer" size={20} />
      </span>
      <span className="island-text">
        <span className="island-title island-figure">
          {minutesSeconds(timer.left)}
        </span>
        <span className="island-caption">{timer.caption}</span>
      </span>
    </>
  );
}

/** What Narrator reads for the Island, and what it announces when a state starts. */
export function islandLabel(
  kind: Kind | null,
  view: NowPlayingView | null,
  timer: IslandTimer | null,
  more: {
    charge?: Charge | null;
    launch?: Launch | null;
    event?: AgendaEvent | null;
    caption?: string;
    /** "Until 21:49", or that Do Not Disturb has no end. */
    quiet?: string;
    /** The minutes of the timer that has just ended. */
    done?: number | null;
  } = {},
): string {
  if (kind === "charging" && more.charge) {
    return `Charging, ${String(more.charge.percent)}%, ${(more.caption ?? "").toLowerCase()}`.replace(
      /, $/,
      "",
    );
  }
  if (kind === "launched" && more.launch) return `${more.launch.name} launched`;
  if (kind === "done") return `Timer done, ${lengthText(more.done ?? 0)}`;
  if (kind === "quiet") return `Do not disturb, on ${(more.quiet ?? "Until you turn it off").toLowerCase()}`;
  if (kind === "event" && more.event) return `Next event, ${more.event.title}, ${(more.caption ?? "").toLowerCase()}`;
  if (kind === "music" && view) {
    const by = view.artist ? ` by ${view.artist}` : "";
    return `Music, ${view.title || view.app}${by}, ${view.playing ? "playing" : "paused"}`;
  }
  if (kind === "timer" && timer) {
    return `Timer, ${minutesSeconds(timer.left)} left, ${timer.caption}`;
  }
  return "Island";
}

/** The shape the surface rests at for `kind` at `level`, its content `width` wide. */
function shapeOf(kind: Kind, level: StateLevel, width: number): Shape {
  if (level !== "hover") return { width: Math.max(MIN, width), ...COMPACT };
  if (kind === "music") return { ...HOVER_MUSIC };
  return { width: Math.max(HOVER.height, width), ...HOVER };
}

/** The corner radius a surface of `height` rests at: its shadow's. */
const RADIUS: Record<Height, number> = {
  [COMPACT.height]: COMPACT.radius,
  [HOVER.height]: HOVER.radius,
  [HOVER_MUSIC.height]: HOVER_MUSIC.radius,
};

function tracks<T extends string>(keys: readonly T[], value: number): Record<T, Track> {
  return Object.fromEntries(keys.map((key) => [key, still(value, OPACITY)])) as Record<T, Track>;
}

/**
 * How much of each resting height's shadow shows under a surface `height`
 * tall: all of one at its own height, and between two heights a share of
 * each, by how far along the surface is. The shares add up to one.
 * `heights` in rising order; the panel adds its own, above the others.
 */
export function shadowShares(height: number, heights: readonly number[] = HEIGHTS): Record<number, number> {
  const shares: Record<number, number> = Object.fromEntries(heights.map((each) => [each, 0]));
  const above = heights.findIndex((each) => each >= height);
  const high = heights[above === -1 ? heights.length - 1 : above] ?? COMPACT.height;
  const low = heights[above - 1];
  if (above === -1 || low === undefined) {
    // Shorter than the shortest, or taller than the tallest.
    shares[high] = 1;
  } else {
    const along = (height - low) / (high - low);
    shares[low] = 1 - along;
    shares[high] = along;
  }
  return shares;
}

interface Engine {
  width: Track;
  height: Track;
  radius: Track;
  /** The whole surface: 0 while the Island is closed. */
  surface: Track;
  /** The old shape, fading out under reduced motion, and what it was. */
  ghost: Track;
  ghostShape: Shape | null;
  content: Record<StateLevel, Record<Kind, Track>>;
  /** The panel's one layout, and the height it was last opened at. */
  panel: Track;
  panelHeight: number;
  /** How far the surface sits from the centre: left of it while split. */
  shift: Track;
  /**
   * How far the whole Island is up out of the way, in its own heights: 1
   * once it has stepped aside for a window (KD-419), 0 where it rests.
   */
  lift: Track;
  /** The second capsule (Level=Split): its width, its centre from the window's, itself and its content. */
  secondWidth: Track;
  secondX: Track;
  second: Track;
  secondContent: Record<Kind, Track>;
  /** Where the second capsule is going, or null while there is one surface. */
  secondTarget: { width: number; x: number } | null;
  frame: number;
  last: number;
  kind: Kind | null;
  level: Level;
  open: boolean;
  /** Where the surface is going: what the pointer is tested against. */
  target: Shape | null;
  /** How far from the centre it is going. */
  targetShift: number;
  /** What was last written to each element, so nothing is written twice. */
  drawn: Map<string, string>;
  /** The display's scale the clips were last set for: 0 before the first. */
  ratio: number;
}

function newEngine(): Engine {
  return {
    width: still(MIN),
    height: still(COMPACT.height),
    radius: still(COMPACT.radius),
    surface: still(0, OPACITY),
    ghost: still(0, OPACITY),
    ghostShape: null,
    content: { compact: tracks(KINDS, 0), hover: tracks(KINDS, 0), split: tracks(KINDS, 0) },
    panel: still(0, OPACITY),
    panelHeight: 0,
    shift: still(0),
    lift: still(0),
    secondWidth: still(MIN),
    secondX: still(0),
    second: still(0, OPACITY),
    secondContent: tracks(KINDS, 0),
    secondTarget: null,
    frame: 0,
    last: 0,
    kind: null,
    level: "compact",
    open: false,
    target: null,
    targetShift: 0,
    drawn: new Map(),
    ratio: 0,
  };
}

function everyTrack(state: Engine): Track[] {
  return [
    state.width,
    state.height,
    state.radius,
    state.surface,
    state.ghost,
    state.panel,
    state.shift,
    state.lift,
    state.secondWidth,
    state.secondX,
    state.second,
    ...KINDS.map((kind) => state.secondContent[kind]),
    ...LEVELS.flatMap((level) => KINDS.map((kind) => state.content[level][kind])),
  ];
}

/** One live state's content: what can't be drawn says so, tries again by itself, and leaves the others. */
function Guarded({ what, children }: { what: string; children: ReactNode }) {
  return (
    <Guard
      what={`island ${what}`}
      instead={(retry, times) => (
        <>
          <span className="island-badge">
            <Icon name="alert-triangle" size={16} />
          </span>
          <span className="island-title">Couldn’t be shown</span>
          <Later retry={retry} times={times} />
        </>
      )}
    >
      {children}
    </Guard>
  );
}

export function Island({
  core,
  fixedNow,
  fixedMusic,
  fixedWay,
}: {
  core: IslandCore;
  /** Tests: what the app says of the Island's place (KD-419), instead of the core's. */
  fixedWay?: Way | undefined;
  /** Tests: a fixed time, and no ticking. */
  fixedNow?: number | undefined;
  /** Tests: what plays, instead of the core's. */
  fixedMusic?: NowPlayingView | null | undefined;
}) {
  const { shown, told } = useShown(core);
  // What reads the time again before a show (see `useLook`).
  const fresh = useRef<() => void>(() => undefined);
  const look = useLook(core, fresh);
  const { controls } = core;
  const [intent, setIntent] = useState<Intent>("idle");
  const open = expanded(intent);
  // The full panel: a click on the Island opens it.
  const [panel, setPanel] = useState(false);
  // Whether Windows gave the Island the keyboard for it. Without it, a
  // click elsewhere can't be seen, and the panel closes as the hover
  // level does, when the pointer has left.
  const [keyed, setKeyed] = useState(false);
  // The state the hover level opened on stays while it is open, even past
  // its own time: a plug-in's 6 s, a timer paused from the Island.
  const [hold, setHold] = useState<Kind | null>(null);
  const music = useMusic(core.nowPlaying, fixedMusic);
  const timer = useTimer(controls?.timers, shown, hold === "timer", fixedNow, core.sessionEnded);
  const readAgain = timer.read;
  useEffect(() => {
    fresh.current = readAgain;
  }, [readAgain]);
  useSceneTimer(core, controls?.timers);
  const sources = useSources(core);
  const next = useNextEvent(core.agenda, fixedNow);
  // With a window under it the Island steps aside (KD-419, aside.ts): its
  // lasting states show only for the few seconds one of them calls it, or
  // while the user holds it: the pointer or the keyboard on it, its hover
  // level or its panel open.
  const [keysIn, setKeysIn] = useState(false);
  const ticking = timer.running?.running ? timer.running : null;
  const aside = useAside(
    core,
    {
      song: music.live ? songOf(music.view) : null,
      timer: ticking ? `${ticking.kind}:${ticking.key}` : null,
      quiet: sources.quiet,
      timerEndsAt: ticking?.endsAt ?? null,
      eventStartsAt: next.event?.startMs ?? null,
    },
    intent !== "idle" || panel || keysIn,
    readAgain,
    fixedNow,
    fixedWay,
  );
  // "Island" is off in Settings: nothing shows. A timer that ends still
  // has its toast, which is the core's.
  const off = aside.mode === "off";
  const kind = off
    ? null
    : chooseKind({
        charge: sources.charge.now ?? (hold === "charging" ? sources.charge.last : null),
        launch: sources.launch.now ?? (hold === "launched" ? sources.launch.last : null),
        timer: (timer.running !== null && aside.shows.timer) || (hold === "timer" && timer.last !== null),
        done: timer.done !== null,
        music: (music.live && aside.shows.music) || (hold === "music" && music.named),
        quiet: sources.quiet && aside.shows.quiet,
        event:
          next.event && aside.shows.event ? { close: next.event.startMs - next.now <= CLOSE } : null,
      });
  // What stays live, in the order it became live.
  const lasting = LASTING.filter(
    (each) =>
      !off &&
      ((each === "music" && music.live && aside.shows.music) ||
        (each === "timer" && timer.running !== null && aside.shows.timer) ||
        (each === "event" && next.event !== null && aside.shows.event) ||
        (each === "quiet" && sources.quiet && aside.shows.quiet)),
  );
  // Something lasting is live, shown or not: only then does the app watch
  // for windows under the Island.
  const waiting = music.live || timer.running !== null || next.event !== null || sources.quiet;
  const tellWaits = core.waits;
  useEffect(() => {
    void tellWaits?.(waiting).catch(() => undefined);
  }, [tellWaits, waiting]);
  // It has nothing to show while something lasting is live: it stepped
  // aside, and goes up out of the way instead of closing to a circle.
  const stepsAside = waiting && !off;
  const [order, setOrder] = useState<Kind[]>([]);
  const ordered = liveOrder(order, lasting);
  if (ordered.length !== order.length || ordered.some((each, at) => each !== order[at]))
    setOrder(ordered);
  // Several live, and one of them is what shows (not a plug-in, a launch
  // or Timer done passing by).
  const several = kind !== null && ordered.includes(kind) ? ordered.length : 1;
  const older = several === 2 ? (ordered[0] ?? null) : null;
  const newer = several === 2 ? (ordered[1] ?? null) : null;
  // "Timer done" has no hover level: its one control is in the pill.
  // With several live, hovering opens the panel: it has them all.
  const level: Level =
    kind === null
      ? "compact"
      : panel || (open && several >= 2)
        ? "panel"
        : open && kind !== "done"
          ? "hover"
          : several === 2
            ? "split"
            : "compact";
  // Holding a state never changes which one is chosen, so this settles
  // in one more render.
  const held = open || panel ? kind : null;
  if (hold !== held) setHold(held);

  // The last of each stays drawn while its content fades out.
  const timing = timer.running ?? timer.last;
  const view = music.view;
  // The panel lists what is live: music with its 30 s of grace, a timer
  // that runs (or the one held), the next event.
  const liveMusic = music.live || (hold === "music" && music.named) ? view : null;
  const liveTimer = timer.running ?? (hold === "timer" ? timer.last : null);
  const second = useSecond(
    shown &&
      view?.playing === true &&
      ((level === "hover" && kind === "music") || (level === "panel" && liveMusic !== null)),
    fixedNow,
  );

  const root = useRef<HTMLDivElement>(null);
  const surface = useRef<HTMLDivElement>(null);
  const ghost = useRef<HTMLDivElement>(null);
  const clip = useRef<HTMLDivElement>(null);
  /** The other three boxes of the content's clip, and what holds the content in them. */
  const clipTopLeft = useRef<HTMLDivElement>(null);
  const clipTopRight = useRef<HTMLDivElement>(null);
  const clipBottomLeft = useRef<HTMLDivElement>(null);
  const clipHold = useRef<HTMLDivElement>(null);
  /** What holds the two bands: its top edge is the line they meet on. */
  const bandsHold = useRef<HTMLDivElement>(null);
  /** The four copies of the box, the two bands that hold them and each shadow's halves. */
  const pieces = useRef<Record<string, HTMLElement | null>>({});
  const layers = useRef<Record<StateLevel, Partial<Record<Kind, HTMLDivElement | null>>>>({
    compact: {},
    hover: {},
    split: {},
  });
  const secondLayers = useRef<Partial<Record<Kind, HTMLDivElement | null>>>({});
  const panelLayer = useRef<HTMLDivElement>(null);
  const engine = useRef<Engine>(null);
  engine.current ??= newEngine();
  const inside = useRef(false);
  // The pointer left the part that takes it while the surface was still
  // on its way: whether it has left the Island is known once the surface
  // rests (it may be on a part still to come).
  const leftOnTheWay = useRef(false);
  const restTimer = useRef(0);
  const onRest = useRef<() => void>(() => undefined);
  // The surface's pieces never change: found once, before the first morph.
  useLayoutEffect(() => {
    for (const element of root.current?.querySelectorAll<HTMLElement>("[data-piece]") ?? [])
      pieces.current[element.dataset.piece ?? ""] = element;
  }, []);

  /** Writes `value` to one style of one element, unless it is already there. */
  const draw = useCallback(
    (
      key: string,
      element: HTMLElement | null | undefined,
      property: "transform" | "opacity" | "borderRadius",
      value: string,
    ) => {
      const state = engine.current;
      if (!state || !element) return;
      const id = `${key}.${property}`;
      if (state.drawn.get(id) === value) return;
      state.drawn.set(id, value);
      element.style[property] = value;
    },
    [],
  );

  const paint = useCallback(() => {
    const state = engine.current;
    if (!state) return;
    const shape: Shape = {
      width: Math.max(MIN, state.width.spring.value),
      height: Math.max(MIN, state.height.spring.value),
      radius: state.radius.spring.value,
    };
    const radius = `${String(Math.round(drawnRadius(shape) * 100) / 100)}px`;
    const left = HALF - shape.width / 2;
    const right = shape.width / 2 - STAGE.width;
    const ratio = window.devicePixelRatio || 1;
    // The line between the bands, on a whole screen pixel. Each band's
    // clip stops a quarter of a screen pixel short of it (Island.css), so
    // however the browser rounds a clip's edge, the top band ends on the
    // row above the line and the bottom band starts on the row below:
    // no row is drawn by both, which would show as a line.
    const middle = Math.round((shape.height / 2) * ratio) / ratio;
    if (state.ratio !== ratio) {
      state.ratio = ratio;
      surface.current?.style.setProperty("--island-nudge", `${String(0.25 / ratio)}px`);
    }
    const at = pieces.current;
    // The bands' clips never change: they meet on the split's own top
    // edge, and the split moves to the surface's middle line. Each copy
    // is moved back by as much, so its own edge stays where it belongs:
    // the top copies' top on the window's, the bottom copies' bottom on
    // the surface's.
    const up = -middle;
    const down = shape.height - BODY - middle;
    draw("split", bandsHold.current, "transform", `translateY(${String(middle)}px)`);
    draw("top.left", at["top.left"], "transform", `translate(${String(left)}px, ${String(up)}px)`);
    draw("top.right", at["top.right"], "transform", `translate(${String(right)}px, ${String(up)}px)`);
    draw("bottom.left", at["bottom.left"], "transform", `translate(${String(left)}px, ${String(down)}px)`);
    draw("bottom.right", at["bottom.right"], "transform", `translate(${String(right)}px, ${String(down)}px)`);
    // The one thing here that is not a transform or an opacity: see the
    // note on the radius in docs/island-hover.md.
    for (const piece of ["top.left", "top.right", "bottom.left", "bottom.right"])
      draw(piece, at[piece], "borderRadius", radius);
    // The panel's shadow is as tall as the panel was last opened.
    const tall = state.panelHeight;
    const heights = tall > 0 ? [...HEIGHTS, tall] : HEIGHTS;
    const shares = shadowShares(shape.height, heights);
    for (const height of heights) {
      const key = height === tall ? "panel" : String(height);
      const share = Math.round((shares[height] ?? 0) * 1000) / 1000;
      draw(`shadow.${key}`, at[`shadow.${key}`], "opacity", String(share));
      // A shadow that doesn't show isn't moved.
      if (share === 0) continue;
      const stretch = `scaleY(${String(Math.round((shape.height / height) * 10000) / 10000)})`;
      draw(`shadow.${key}.left`, at[`shadow.${key}.left`], "transform", `translateX(${String(left)}px) ${stretch}`);
      draw(`shadow.${key}.right`, at[`shadow.${key}.right`], "transform", `translateX(${String(right)}px) ${stretch}`);
    }
    if (tall === 0) draw("shadow.panel", at["shadow.panel"], "opacity", "0");
    draw("surface", surface.current, "opacity", String(state.surface.spring.value));
    draw("ghost", ghost.current, "opacity", String(state.ghost.spring.value));
    // While the old shape fades out under the new one (reduced motion),
    // the content of both shows: the clip covers the two.
    const old = state.ghost.spring.value > 0 ? state.ghostShape : null;
    const cover = old
      ? {
          width: Math.max(shape.width, old.width),
          height: Math.max(shape.height, old.height),
          radius: shape.height >= old.height ? shape.radius : old.radius,
        }
      : shape;
    // The content's clip is four boxes of the window's size, one in the
    // other, that never change. Each has one round corner and is moved so
    // that corner is the surface's: what all four leave is the surface's
    // shape. The content is then moved back to where it was. Whole screen
    // pixels, so text is never drawn between two.
    const side = Math.round((HALF - cover.width / 2) * ratio) / ratio;
    const under = Math.round((STAGE.height - cover.height) * ratio) / ratio;
    const move = (x: number, y: number) => `translate(${String(x)}px, ${String(y)}px)`;
    draw("clip", clip.current, "transform", move(-side, -under));
    draw("clip.tl", clipTopLeft.current, "transform", move(2 * side, under));
    draw("clip.tr", clipTopRight.current, "transform", move(-2 * side, 0));
    draw("clip.bl", clipBottomLeft.current, "transform", move(2 * side, -under));
    draw("clip.hold", clipHold.current, "transform", move(-side, under));
    for (const each of LEVELS) {
      for (const kindOf of KINDS) {
        draw(
          `content.${each}.${kindOf}`,
          layers.current[each][kindOf],
          "opacity",
          String(state.content[each][kindOf].spring.value),
        );
      }
    }
    draw("content.panel", panelLayer.current, "opacity", String(state.panel.spring.value));
    // Split: the surface sits left of the centre, and the second capsule
    // right of it, a pill of two halves like the first Island was.
    // Each is two halves that meet at the window's centre line: moved by
    // whole screen pixels, that seam stays on a pixel and never shows.
    const whole = (value: number) => Math.round(value * ratio) / ratio;
    draw("shift", at.shift, "transform", `translateX(${String(whole(state.shift.spring.value))}px)`);
    // Stepped aside: the whole Island up by its own height. Its window
    // begins at its top, so that is out of sight.
    const lift = Math.max(0, state.lift.spring.value);
    draw("lift", root.current, "transform", lift === 0 ? "none" : `translateY(${String(-whole(lift * shape.height))}px)`);
    const second = state.second.spring.value;
    draw("second", at.second, "opacity", String(second));
    if (second > 0) {
      const wide = Math.max(MIN, state.secondWidth.spring.value);
      draw("second", at.second, "transform", `translateX(${String(whole(state.secondX.spring.value))}px)`);
      draw("second.left", at["second.left"], "transform", `translateX(${String(HALF - wide / 2)}px)`);
      draw("second.right", at["second.right"], "transform", `translateX(${String(wide / 2 - STAGE.width)}px)`);
    }
    for (const kindOf of KINDS) {
      draw(
        `second.content.${kindOf}`,
        secondLayers.current[kindOf],
        "opacity",
        String(state.secondContent[kindOf].spring.value),
      );
    }
  }, [draw]);

  /**
   * Tells the core where the pointer may be taken: what is drawn of the
   * surface now and will still be there once it has settled. Said again
   * only when it changes by a screen pixel (`again`: whatever was said).
   */
  const said = useRef("");
  const report = useCallback(
    (again = false) => {
      const state = engine.current;
      const target = state?.target ?? null;
      const moved = (cut: Part[], by: number) => cut.map((part) => ({ ...part, x: part.x + by }));
      let cut: Part[] = [];
      // At rest: nothing of the Island is moving.
      const resting = !state || everyTrack(state).every((track) => settled(track.spring));
      const ratio = window.devicePixelRatio || 1;
      const name = (given: Part[]) =>
        physical(given, ratio)
          .map((part) => `${String(part.x)},${String(part.y)},${String(part.width)},${String(part.height)}`)
          .join(";");
      if (state && target) {
        const second = state.secondTarget;
        const rest = [
          ...moved(parts(target), Math.round(state.targetShift)),
          ...(second ? moved(parts({ width: second.width, ...COMPACT }), Math.round(second.x)) : []),
        ];
        const now = [
          ...moved(
            parts({
              width: Math.max(MIN, state.width.spring.value),
              height: Math.max(MIN, state.height.spring.value),
              radius: state.radius.spring.value,
            }),
            state.shift.spring.value,
          ),
          ...(state.second.spring.value > 0
            ? moved(
                parts({ width: Math.max(MIN, state.secondWidth.spring.value), ...COMPACT }),
                state.secondX.spring.value,
              )
            : []),
        ];
        cut = covered(now, rest);
      }
      const key = `${String(ratio)}:${String(resting)}:${name(cut)}`;
      if (!again && key === said.current) return;
      said.current = key;
      void controls?.surface(cut, resting).catch(() => undefined);
    },
    [controls],
  );
  const settle = useCallback(() => {
    const state = engine.current;
    if (
      state &&
      !state.open &&
      settled(state.surface.spring) &&
      state.surface.spring.value === 0
    ) {
      void core.live(false).catch(() => undefined);
    }
  }, [core]);

  const run = useCallback(() => {
    const state = engine.current;
    if (state?.frame !== 0) return;
    state.last = performance.now();
    const tick = (time: number) => {
      const seconds = Math.min(0.064, Math.max(0, (time - state.last) / 1000));
      state.last = time;
      const move = (track: Track) => step(track, time, seconds);
      state.width = move(state.width);
      state.height = move(state.height);
      state.radius = move(state.radius);
      state.surface = move(state.surface);
      state.ghost = move(state.ghost);
      state.panel = move(state.panel);
      state.shift = move(state.shift);
      state.lift = move(state.lift);
      state.secondWidth = move(state.secondWidth);
      state.secondX = move(state.secondX);
      state.second = move(state.second);
      for (const kindOf of KINDS) state.secondContent[kindOf] = move(state.secondContent[kindOf]);
      for (const each of LEVELS)
        for (const kindOf of KINDS)
          state.content[each][kindOf] = move(state.content[each][kindOf]);
      paint();
      // The surface moved: the core takes the pointer on what is drawn.
      report();
      if (everyTrack(state).every((track) => settled(track.spring))) {
        state.frame = 0;
        // At rest: said once more, as resting.
        report();
        settle();
        onRest.current();
        return;
      }
      state.frame = window.requestAnimationFrame(tick);
    };
    state.frame = window.requestAnimationFrame(tick);
  }, [paint, settle, report]);

  useEffect(
    () => () => {
      window.cancelAnimationFrame(engine.current?.frame ?? 0);
    },
    [],
  );

  // The window came back, or the screen's scale changed: the core has
  // forgotten the surface, so it is said again.
  useEffect(() => {
    report(true);
    const again = () => {
      report(true);
    };
    window.addEventListener("resize", again);
    return () => {
      window.removeEventListener("resize", again);
    };
  }, [told, report]);

  /**
   * Moves everything toward `kind` at `level`, shaped `shape` (null:
   * close). `second` is the capsule beside it while split: its state and
   * its content's width.
   */
  const retarget = useCallback(
    (
      nextKind: Kind | null,
      nextLevel: Level,
      shape: Shape,
      second: { kind: Kind; width: number } | null = null,
      aside = false,
    ) => {
      const state = engine.current;
      if (!state) return;
      const now = performance.now();
      const reduced = reducedMotion();
      const { springs, delays } = motion;
      // Opening the panel cross-fades in 200 ms under reduced motion;
      // everything else in 150.
      const fade: Drive = {
        fade:
          nextLevel === "panel" && nextKind !== null
            ? motion.reducedMotion.panelCrossFade
            : motion.reducedMotion.crossFade,
      };
      const fadeIn = reduced ? fade : springs.contentIn;
      const fadeOut = reduced ? fade : springs.contentOut;
      const hide = (delay = 0) => {
        for (const each of LEVELS)
          for (const kindOf of KINDS)
            state.content[each][kindOf] = aim(state.content[each][kindOf], 0, fadeOut, now, delay);
        state.panel = aim(state.panel, 0, fadeOut, now, delay);
        for (const kindOf of KINDS)
          state.secondContent[kindOf] = aim(state.secondContent[kindOf], 0, fadeOut, now, delay);
      };
      const wasSplit = state.secondTarget !== null;
      /** The second capsule goes back into the seam of a surface `width` wide, and out. */
      const merge = (width: number, after: number) => {
        state.secondTarget = null;
        for (const kindOf of KINDS)
          state.secondContent[kindOf] = aim(state.secondContent[kindOf], 0, fadeOut, now, 0);
        state.second = aim(state.second, 0, fadeOut, now, after);
        if (reduced) return;
        state.secondWidth = aim(state.secondWidth, MIN, springs.merge, now, after);
        state.secondX = aim(state.secondX, width / 2 - MIN / 2, springs.merge, now, after);
      };
      if (nextKind === null) {
        state.open = false;
        state.target = null;
        state.targetShift = 0;
        hide();
        if (wasSplit) merge(MIN, reduced || aside ? 0 : delays.shapeAfterContentOut);
        if (aside && !reduced) {
          // It steps aside for a window (KD-419): up out of the way by its
          // own height and fading, in 200 ms, at the size it has. Under
          // reduced motion it only fades, as any close does.
          state.lift = aim(state.lift, 1, springs.close, now, 0);
          state.surface = aim(state.surface, 0, { fade: ASIDE_MS }, now, 0);
        } else {
          state.shift = reduced ? still(0) : aim(state.shift, 0, springs.close, now, 0);
          const after = reduced ? 0 : delays.shapeAfterContentOut;
          state.surface = aim(state.surface, 0, fadeOut, now, after);
          if (!reduced) {
            state.width = aim(state.width, MIN, springs.close, now, after);
            state.height = aim(state.height, COMPACT.height, springs.close, now, after);
            state.radius = aim(state.radius, COMPACT.radius, springs.close, now, after);
          }
        }
      } else {
        const opening = !state.open && state.surface.spring.value === 0;
        const fromPanel = state.level === "panel" && nextLevel !== "panel";
        const toPanel = state.level !== "panel" && nextLevel === "panel";
        const closing = fromPanel || (state.level === "hover" && nextLevel === "compact");
        const expanding = state.level === "compact" && nextLevel === "hover";
        const splitting = second !== null && !wasSplit;
        const merging = second === null && wasSplit;
        // Split: the surface moves left by half of what joins it.
        const shift = second ? -(SPLIT_GAP + second.width) / 2 : 0;
        // The second capsule's centre, from the surface's: half of each and the gap.
        const beside = second ? (shape.width + second.width) / 2 + SPLIT_GAP : 0;
        state.open = true;
        state.target = shape;
        state.targetShift = shift;
        if (nextLevel === "panel" && state.panelHeight !== shape.height) {
          // The panel's shadow at the panel's height: set once, before it moves.
          state.panelHeight = shape.height;
          for (const side of ["left", "right"]) {
            const shade = pieces.current[`shadow.panel.${side}`];
            if (shade) shade.style.height = `${String(shape.height)}px`;
          }
        }
        if (opening) {
          // It had stepped aside: it comes back down as it went, at its
          // size. Else from a circle, or under reduced motion at its size
          // at once.
          const lifted = !reduced && state.lift.spring.value > 0;
          state.width = still(reduced || lifted ? shape.width : MIN);
          state.height = still(reduced || lifted ? shape.height : COMPACT.height);
          state.radius = still(reduced || lifted ? shape.radius : COMPACT.radius);
          state.lift = lifted ? aim(state.lift, 0, springs.open, now, 0) : still(0);
          void core.live(true).catch(() => undefined);
        } else if (state.lift.spring.target !== 0) {
          // Called again while it was still on its way out of the way: it
          // comes back down from where it is. Its lift was aimed only when
          // it opened anew, and it stood there cut off by the screen's edge.
          state.lift = reduced ? still(0) : aim(state.lift, 0, springs.open, now, 0);
        }
        const moves =
          state.width.spring.target !== shape.width ||
          state.height.spring.target !== shape.height ||
          state.radius.spring.target !== shape.radius;
        if (reduced) {
          if (moves && !opening && ghost.current) {
            // The two shapes cross-fade (Figma: "150 ms cross-fade of the
            // two shapes, opacity only"): the old one stays as it is,
            // fading out, under the new one fading in.
            const was = {
              width: state.width.spring.value,
              height: state.height.spring.value,
              radius: state.radius.spring.value,
            };
            const style = ghost.current.style;
            style.left = `${String(HALF + state.shift.spring.value - was.width / 2)}px`;
            style.width = `${String(was.width)}px`;
            style.height = `${String(was.height)}px`;
            style.borderRadius = `${String(drawnRadius(was))}px`;
            state.ghostShape = was;
            state.ghost = aim(still(state.surface.spring.value, OPACITY), 0, fade, now, 0);
            state.surface = still(0, OPACITY);
          }
          state.width = still(shape.width);
          state.height = still(shape.height);
          state.radius = still(shape.radius);
          state.shift = still(shift);
        } else {
          const spring = splitting
            ? springs.split
            : merging && !fromPanel && nextLevel !== "panel"
              ? springs.merge
              : fromPanel
            ? springs.panelClose
            : toPanel
              ? springs.panelOpen
              : closing
                ? springs.close
                : expanding
                  ? springs.open
                  : springs.stateChange;
          const after = closing || merging ? delays.shapeAfterContentOut : 0;
          state.shift = aim(state.shift, shift, spring, now, after);
          state.width = aim(state.width, shape.width, spring, now, after);
          state.height = aim(state.height, shape.height, spring, now, after);
          state.radius = aim(state.radius, shape.radius, spring, now, after);
        }
        state.surface = aim(state.surface, 1, fadeIn, now, 0);
        const wait = reduced
          ? 0
          : closing || merging
            ? delays.contentInAfterClose
            : delays.contentInAfterShape;
        if (second) {
          state.secondTarget = { width: second.width, x: shift + beside };
          if (splitting) {
            // It comes out of the first capsule's right end (Figma: "the
            // new right capsule grows from the seam"), or under reduced
            // motion fades in at its size.
            const from = state.shift.spring.value + state.width.spring.value / 2 - MIN / 2;
            state.secondWidth = still(reduced ? second.width : MIN);
            state.secondX = still(reduced ? shift + beside : from);
          }
          if (reduced) {
            state.secondWidth = still(second.width);
            state.secondX = still(shift + beside);
          } else {
            const spring = splitting ? springs.split : springs.stateChange;
            state.secondWidth = aim(state.secondWidth, second.width, spring, now, 0);
            state.secondX = aim(state.secondX, shift + beside, spring, now, 0);
          }
          state.second = aim(state.second, 1, fadeIn, now, 0);
          for (const kindOf of KINDS) {
            state.secondContent[kindOf] =
              kindOf === second.kind
                ? aim(state.secondContent[kindOf], 1, fadeIn, now, wait)
                : aim(state.secondContent[kindOf], 0, fadeOut, now, 0);
          }
        } else if (wasSplit) {
          merge(shape.width, reduced ? 0 : delays.shapeAfterContentOut);
        }
        for (const each of LEVELS) {
          for (const kindOf of KINDS) {
            const track = state.content[each][kindOf];
            state.content[each][kindOf] =
              each === nextLevel && kindOf === nextKind
                ? aim(track, 1, fadeIn, now, wait)
                : aim(track, 0, fadeOut, now, 0);
          }
        }
        state.panel =
          nextLevel === "panel"
            ? aim(state.panel, 1, fadeIn, now, wait)
            : aim(state.panel, 0, fadeOut, now, 0);
        // The rim's gradient runs over the height the surface is going to.
        surface.current?.style.setProperty("--island-height", `${String(shape.height)}px`);
      }
      state.kind = nextKind;
      state.level = nextLevel;
      paint();
      run();
      report();
    },
    [core, paint, run, report],
  );

  // A new state or level (or none): measure its content and morph to it.
  // Its width then follows the content (a longer title, "10:00" to "9:59").
  useLayoutEffect(() => {
    // Split: the older state's short form in the surface, the newer one's
    // in the second capsule.
    const first = level === "split" && older ? older : kind;
    const beside = level === "split" && newer ? secondLayers.current[newer] : null;
    const layer = !first
      ? null
      : level === "panel"
        ? panelLayer.current
        : layers.current[level][first];
    const state = engine.current;
    if (!first || !layer) {
      if (state && (state.kind !== null || state.open))
        retarget(null, "compact", { width: MIN, ...COMPACT }, null, stepsAside);
      return undefined;
    }
    // The panel is 400 wide and as tall as what is live; a state's own
    // level is as wide as its content.
    const measure = (): Shape =>
      level === "panel"
        ? { ...PANEL, height: Math.max(MIN, Math.ceil(layer.offsetHeight)) }
        : shapeOf(first, level, Math.ceil(layer.offsetWidth));
    const second = () =>
      beside && newer ? { kind: newer, width: Math.max(MIN, Math.ceil(beside.offsetWidth)) } : null;
    retarget(first, level, measure(), second());
    const observer = new ResizeObserver(() => {
      const shape = measure();
      const next = second();
      const now = engine.current;
      if (
        !now?.target ||
        Math.abs(now.target.width - shape.width) >= 1 ||
        Math.abs(now.target.height - shape.height) >= 1 ||
        Math.abs((now.secondTarget?.width ?? 0) - (next?.width ?? 0)) >= 1
      )
        retarget(first, level, shape, next);
    });
    observer.observe(layer);
    if (beside) observer.observe(beside);
    return () => {
      observer.disconnect();
    };
  }, [kind, level, older, newer, retarget, stepsAside]);

  // Hover intent: the pointer on the surface, steady for 150 ms, opens
  // the hover level; 250 ms after it leaves, it closes.
  const send = useCallback((event: IntentEvent) => {
    setIntent((was) => nextIntent(was, event));
  }, []);
  useEffect(() => {
    const wait = timerFor(intent, motion.hover);
    if (wait === null) return undefined;
    const timeout = window.setTimeout(() => {
      send("timer");
    }, wait);
    return () => {
      window.clearTimeout(timeout);
    };
  }, [intent, send]);

  const point = useCallback(
    (on: boolean) => {
      if (inside.current === on) return;
      inside.current = on;
      send(on ? "enter" : "leave");
    },
    [send],
  );

  // A pointer that left while the surface was on its way: once the
  // surface rests, the core says at once if the pointer is on it (it grew
  // under the pointer). If it does not, the pointer has left.
  useEffect(() => {
    onRest.current = () => {
      if (!leftOnTheWay.current) return;
      leftOnTheWay.current = false;
      window.clearTimeout(restTimer.current);
      restTimer.current = window.setTimeout(() => {
        point(false);
      }, REST_WAIT_MS);
    };
  }, [point]);
  useEffect(
    () => () => {
      window.clearTimeout(restTimer.current);
    },
    [],
  );

  // Hidden (a full-screen app in front) or nothing live: no hover, no panel.
  const closed = !shown || kind === null;
  if (closed && intent !== "idle") setIntent("idle");
  if (closed && panel) setPanel(false);
  useEffect(() => {
    if (closed) {
      inside.current = false;
      leftOnTheWay.current = false;
    }
  }, [closed]);

  // The panel: the core gives the Island the keyboard while it is open
  // (Esc and the arrows reach it, a click elsewhere closes it) and takes
  // it back when it closes.
  const openPanel = controls?.panel;
  useEffect(() => {
    if (!panel) return undefined;
    let live = true;
    void openPanel?.(true)
      .then((took) => {
        if (!live) return;
        setKeyed(took);
        // The keys arrive at the panel, with no ring until one is pressed.
        if (took) panelLayer.current?.focus({ preventScroll: true });
      })
      .catch(() => undefined);
    return () => {
      live = false;
      setKeyed(false);
      void openPanel?.(false).catch(() => undefined);
    };
  }, [panel, openPanel]);
  const onPanelClosed = controls?.onPanelClosed;
  useEffect(() => {
    if (!onPanelClosed) return undefined;
    let live = true;
    let stop: (() => void) | null = null;
    void onPanelClosed(() => {
      if (live) setPanel(false);
    }).then((unlisten) => {
      if (live) stop = unlisten;
      else unlisten();
    });
    return () => {
      live = false;
      stop?.();
    };
  }, [onPanelClosed]);
  // Without the keyboard a click elsewhere can't be seen: the panel then
  // closes as the hover level does, once the pointer has left.
  if (panel && !keyed && intent === "idle") setPanel(false);

  // A finger or a pen has no "leave": a tap opens the hover level, and it
  // closes a few seconds after the last touch.
  const tapTimer = useRef(0);
  useEffect(
    () => () => {
      window.clearTimeout(tapTimer.current);
    },
    [],
  );
  const tap = useCallback(() => {
    window.clearTimeout(tapTimer.current);
    send("tap");
    tapTimer.current = window.setTimeout(() => {
      send("reset");
    }, TAP_HOLD_MS);
  }, [send]);
  // The level a press began at, and what it was on: a tap that opened the
  // hover level is not also the click that opens the panel, and a button
  // is pressed only if the press began on it.
  const pressedAt = useRef<Level>("compact");
  const pressedOn = useRef<Element | null>(null);
  // The button under the pointer, and the one held down: marked for the
  // styles, since the page gets no pointer of its own to hover with.
  const marked = useRef<{ hover: Element | null; press: Element | null }>({ hover: null, press: null });
  const mark = useCallback((which: "hover" | "press", next: Element | null) => {
    const was = marked.current[which];
    if (was === next) return;
    was?.removeAttribute(`data-${which}`);
    next?.setAttribute(`data-${which}`, "");
    marked.current[which] = next;
  }, []);
  /** What of the Island is at (`x`, `y`) of the window, and the button it is in. */
  const under = (x: number, y: number) => {
    const at = typeof document.elementFromPoint === "function" ? document.elementFromPoint(x, y) : null;
    const button = at?.closest("button") ?? null;
    return {
      button: button instanceof HTMLButtonElement ? button : null,
      track: at?.closest(".island-track") ?? null,
    };
  };
  // F6 puts the keyboard on the Island as a whole, with a ring around it,
  // as wide as what shows now.
  const ring = useRef<HTMLDivElement>(null);
  const ringed = level === "split" && older ? older : kind;
  useLayoutEffect(() => {
    const live = level !== "panel" && ringed ? layers.current[level][ringed] : null;
    if (live && ring.current) ring.current.style.width = `${String(live.offsetWidth)}px`;
  });
  const onHere = controls?.keys?.onHere;
  useEffect(() => {
    if (!onHere) return undefined;
    let live = true;
    let stop: (() => void) | null = null;
    void onHere(() => {
      if (!live || !root.current) return;
      ringUntilLeft(root.current);
      root.current.focus({ preventScroll: true });
    }).then((unlisten) => {
      if (live) stop = unlisten;
      else unlisten();
    });
    return () => {
      live = false;
      stop?.();
    };
  }, [onHere]);

  /**
   * F6 goes on to the widgets. On the Island itself Enter opens the panel
   * and Esc gives the keyboard back; in the panel Esc closes it and the
   * arrow keys move between its controls. Tab stays on the Island. With
   * the focus on nothing they do what they do on the Island itself.
   */
  const onKeyDown = (event: Press) => {
    if (event.key === "Tab" && root.current) {
      tabStays(event, root.current);
      return;
    }
    if (event.key === "F6" && controls?.keys) {
      event.preventDefault();
      void controls.keys.on(event.shiftKey);
      return;
    }
    if (!panel) {
      if (event.key === "Escape") void controls?.keys?.giveBack();
      else if ((event.key === "Enter" || event.key === " ") && (event.target === root.current || isNothing(event.target)) && kind !== null) {
        event.preventDefault();
        // The keyboard is here already: the panel needs no pointer to stay.
        setKeyed(true);
        setPanel(true);
      }
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      setPanel(false);
      return;
    }
    const step =
      event.key === "ArrowRight" || event.key === "ArrowDown"
        ? 1
        : event.key === "ArrowLeft" || event.key === "ArrowUp"
          ? -1
          : 0;
    if (step === 0) return;
    const stops = Array.from(
      panelLayer.current?.querySelectorAll<HTMLElement>("button:not(:disabled)") ?? [],
    );
    if (stops.length === 0) return;
    event.preventDefault();
    const at = stops.indexOf(document.activeElement as HTMLElement);
    const next = at === -1 ? (step === 1 ? 0 : stops.length - 1) : (at + step + stops.length) % stops.length;
    stops[next]?.focus({ preventScroll: true });
  };
  useKeysOnNothing(onKeyDown);

  // The wheel on Music's hover level: the PC's volume in 2% steps, with
  // the volume row in place of the timeline while it turns.
  const sound = sources.tray?.sound ?? null;
  const [volume, setVolume] = useState<{ percent: number; from: number } | null>(null);
  const [volumeRow, setVolumeRow] = useState(false);
  const volumeTimer = useRef(0);
  useEffect(
    () => () => {
      window.clearTimeout(volumeTimer.current);
    },
    [],
  );
  // What was asked for shows until the tray reports a volume of its own.
  const percent = sound && volume?.from === sound.volume ? volume.percent : sound?.volume;
  /** The wheel turned, `delta` away from the user (up) or toward them. */
  const onWheel = (delta: number) => {
    if (!controls || level !== "hover" || kind !== "music" || !sound || delta === 0) return;
    const now = percent ?? sound.volume;
    const wanted = Math.min(100, Math.max(0, now + (delta > 0 ? VOLUME_STEP : -VOLUME_STEP)));
    setVolume({ percent: wanted, from: sound.volume });
    setVolumeRow(true);
    window.clearTimeout(volumeTimer.current);
    volumeTimer.current = window.setTimeout(() => {
      setVolumeRow(false);
    }, VOLUME_ROW_MS);
    if (wanted !== now) void controls.volume(wanted).catch(() => undefined);
  };

  // What the pointer did on the surface, as the core tells it. A mouse
  // that moves on it is on the Island until it leaves. A press and a
  // release on the same button click it; on the timeline, they seek; on
  // the surface itself, they open the full panel. A finger or a pen has
  // no hover: its first tap opens the hover level (four seconds after the
  // last tap it closes), a tap on a control presses it, and a second tap
  // on the surface opens the panel (Timer done's first does).
  const onInput = (input: IslandInput) => {
    if (input.kind === "leave") {
      // On its way, the surface takes the pointer only where it is drawn
      // and stays: the pointer may have moved onto a part still to come.
      // Whether it left is settled once the surface rests.
      if ((engine.current?.frame ?? 0) !== 0) leftOnTheWay.current = true;
      else point(false);
      mark("hover", null);
      mark("press", null);
      pressedOn.current = null;
      return;
    }
    if (kind === null) return;
    const here = under(input.x, input.y);
    if (input.kind === "wheel") {
      if (!input.horizontal) onWheel(input.delta);
      return;
    }
    if (input.kind === "move") {
      if (input.touch) return;
      leftOnTheWay.current = false;
      window.clearTimeout(restTimer.current);
      point(true);
      // A button that is off does not answer the pointer.
      mark("hover", here.button?.disabled ? null : here.button);
      return;
    }
    if (input.button !== "left") return;
    if (input.kind === "press") {
      pressedAt.current = level;
      pressedOn.current = here.button ?? here.track ?? root.current;
      mark("press", here.button?.disabled ? null : here.button);
      return;
    }
    const began = pressedOn.current;
    const from = pressedAt.current;
    pressedOn.current = null;
    mark("press", null);
    if (began === null) return;
    // A finger's tap on the compact pill only opens the hover level,
    // unless the timer is done: that one has its button already.
    const opening = input.touch && from === "compact" && kind !== "done";
    if (here.button) {
      // A button that is off takes the click and does nothing with it.
      if (began === here.button && !opening && !here.button.disabled) here.button.click();
    } else if (here.track) {
      if (began === here.track && !opening)
        here.track.dispatchEvent(
          new MouseEvent("pointerup", { bubbles: true, clientX: input.x, clientY: input.y }),
        );
    } else if (began === root.current && !panel && !opening) {
      setPanel(true);
    }
    if (input.touch && from !== "panel") tap();
  };
  const heard = useRef(onInput);
  useEffect(() => {
    heard.current = onInput;
  });
  const listen = controls?.onInput;
  useEffect(() => {
    if (!listen) return undefined;
    let live = true;
    let stop: (() => void) | null = null;
    void listen((input) => {
      if (live) heard.current(input);
    }).then((unlisten) => {
      if (live) stop = unlisten;
      else unlisten();
    });
    return () => {
      live = false;
      stop?.();
    };
  }, [listen]);

  const timerId = timing?.key ?? null;
  const readTimer = timer.read;
  const sceneCore = controls?.scene;
  const timers = controls?.timers;
  const actions: PanelActions = useMemo(() => {
    // A Focus timer can only be acted on with lane 2's timers; the quick
    // timer is the Island's own.
    const act = (timerAction: (given: FocusTimers | undefined, key: string, now: number) => void) =>
      timerId !== null && canAct(timers, timerId)
        ? () => {
            timerAction(timers, timerId, fixedNow ?? Date.now());
            readTimer();
          }
        : undefined;
    return {
      startTimer: (minutes) => {
        startQuick(minutes, fixedNow ?? Date.now());
        readTimer();
      },
      quiet: controls
        ? (on) => {
            const ask = on ? controls.quietOn?.() : controls.quietOff();
            void ask?.catch(() => undefined);
          }
        : undefined,
      scene: sceneCore
        ? () => {
            void sceneCore.open().catch(() => undefined);
          }
        : undefined,
      media: controls
        ? (button) => {
            void controls.media(button).catch(() => undefined);
          }
        : undefined,
      seek: controls?.seek
        ? (positionMs) => {
            void controls.seek?.(positionMs).catch(() => undefined);
          }
        : undefined,
      addMinute: act(addMinute),
      toggleTimer: act(toggleTimer),
      quietOff: controls
        ? () => {
            void controls.quietOff().catch(() => undefined);
          }
        : undefined,
      join: controls
        ? (link) => {
            void controls.open(link).catch(() => undefined);
          }
        : undefined,
    };
  }, [controls, sceneCore, timers, timerId, fixedNow, readTimer]);

  // The Scene the app is in, for the panel's tile: only once Scenes exist.
  const [scene, setScene] = useState<PanelScene | null>(null);
  useEffect(() => {
    if (!sceneCore) return undefined;
    let live = true;
    let heard = false;
    let stop: (() => void) | null = null;
    void sceneCore
      .listen((next) => {
        heard = true;
        if (live) setScene(next);
      })
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      });
    void sceneCore
      .read()
      .then((next) => {
        if (live && !heard) setScene(next);
      })
      .catch(() => undefined);
    return () => {
      live = false;
      stop?.();
    };
  }, [sceneCore]);

  // "Timer done" keeps its minutes while it fades out.
  const [doneLast, setDoneLast] = useState<number | null>(null);
  if (timer.done !== null && timer.done !== doneLast) setDoneLast(timer.done);
  const dismiss = () => {
    dismissDone();
    readTimer();
  };

  // The last of each transient stays drawn while it fades out.
  const charge = sources.charge.now ?? sources.charge.last;
  const launch = sources.launch.now ?? sources.launch.last;
  const event = next.last;
  const eventWords = event ? eventCaption(event, next.now, sources.tray) : "";
  const caption =
    kind === "event" && event
      ? eventWords
      : charge
        ? chargeCaption(charge, sources.tray)
        : "";
  const quietWords = quietCaption(sources.quietUntil, sources.tray);
  const more = { charge, launch, event, caption, quiet: quietWords, done: timer.done ?? doneLast };
  const one = islandLabel(kind, view, timing, more);
  // Split names both; more than two says how many more.
  const label =
    level === "split" && older && newer
      ? `${islandLabel(older, view, timing, more)}. ${islandLabel(newer, view, timing, more)}`
      : several >= 3
        ? `${one}, and ${String(several - 1)} more live`
        : one;
  const announce =
    kind === null
      ? ""
      : kind === "timer"
        ? "Timer running"
        : islandLabel(kind, view, null, more);

  const compact: Record<Kind, ReactNode> = {
    music: view ? <MusicContent view={view} /> : null,
    timer: timing ? <TimerContent timer={timing} /> : null,
    done:
      doneLast !== null ? (
        <DoneContent
          minutes={doneLast}
          shown={level === "compact" && kind === "done"}
          onDismiss={dismiss}
        />
      ) : null,
    charging: charge ? (
      <ChargingContent charge={charge} tray={sources.tray} />
    ) : null,
    launched: launch ? <LaunchedContent launch={launch} /> : null,
    event: event ? <EventContent event={event} caption={eventWords} /> : null,
    // Always drawn (it never changes), so it can fade out.
    quiet: <QuietContent until={sources.quietUntil} tray={sources.tray} />,
  };
  const live = (each: Kind) => level === "hover" && kind === each;
  const hover: Record<Kind, ReactNode> = {
    music: view ? (
      <MusicHover
        view={view}
        now={second}
        sound={sound && percent !== undefined ? { ...sound, volume: percent } : sound}
        volume={volumeRow && live("music")}
        shown={live("music")}
        actions={actions}
      />
    ) : null,
    timer: timing ? (
      <TimerHover timer={timing} shown={live("timer")} actions={actions} />
    ) : null,
    // "Timer done" has no hover level.
    done: null,
    charging: charge ? <ChargingHover charge={charge} tray={sources.tray} /> : null,
    launched: launch ? <LaunchedHover launch={launch} /> : null,
    event: event ? (
      <EventHover event={event} caption={eventWords} shown={live("event")} actions={actions} />
    ) : null,
    quiet: (
      <QuietHover
        shown={live("quiet")}
        actions={actions}
        caption={quietWords}
      />
    ),
  };
  /** A state's shortest form, for a capsule of a split (Figma 729:74122). */
  const short = (each: Kind): ReactNode => {
    if (each === "music" && view) {
      const picture = view.art ?? view.appIcon ?? null;
      return (
        <>
          {picture ? (
            <img className="island-art" src={picture} alt="" draggable={false} />
          ) : (
            <span className="island-badge">
              <Icon name="music" size={16} />
            </span>
          )}
          {view.playing ? (
            <span className="island-bars" aria-hidden="true">
              {[6.4, 12.8, 8.8, 16, 10.4, 13.6, 7.2].map((height, at) => (
                <i key={at} style={{ height: `${String(height)}px` }} />
              ))}
            </span>
          ) : (
            <Icon name="pause" size={16} className="island-paused" />
          )}
        </>
      );
    }
    if (each === "timer" && timing) {
      return (
        <>
          <span className="island-badge">
            <Icon name="timer" size={16} />
          </span>
          <span className="island-title island-figure">{minutesSeconds(timing.left)}</span>
        </>
      );
    }
    if (each === "event" && event) {
      return (
        <>
          <span className="island-badge">
            <Icon name="calendar-clock" size={16} />
          </span>
          <span className="island-title island-figure">{eventWords.split(",")[0]}</span>
        </>
      );
    }
    if (each === "quiet") {
      return (
        <span className="island-badge">
          <Icon name="bell-off" size={16} />
        </span>
      );
    }
    return null;
  };
  const split = Object.fromEntries(KINDS.map((each) => [each, short(each)])) as Record<Kind, ReactNode>;
  const contents: Record<StateLevel, Record<Kind, ReactNode>> = { compact, hover, split };
  const shownKind = level === "split" && older ? older : kind;
  const quietView = sources.tray?.quiet ?? null;

  // Where a desktop icon lies behind it, its texts cover the icon's name
  // (KD-462): closed as it lies behind the pill, open as behind the rest.
  // Each shape is asked for its own lines, where it rests: an icon near the
  // Island, or behind another of its shapes, is no reason (KD-576).
  const places = look?.over ?? NOWHERE;
  const [lying, setLying] = useState("");
  // eslint-disable-next-line react-hooks/exhaustive-deps -- any draw may move a line; the same answer draws nothing again
  useLayoutEffect(() => {
    if (places.length === 0) return;
    const contents = [...(root.current?.querySelectorAll<HTMLElement>(".island-content") ?? [])];
    const found = contents.filter((content) => isOver(content, places, restsAt(content)));
    setLying(found.map((content) => nameOf(content.dataset.level ?? "", content.dataset.kind, isSecond(content))).join(" "));
  });
  const behind = (at: Level, of?: Kind, second = false) =>
    (at === "compact" || at === "split" ? look?.backed : look?.backedOpen) === true && (places.length === 0 || lying.split(" ").includes(nameOf(at, of, second)));
  // And where the bare desktop calls for more than its glass may have, each
  // text has the rest right behind it (KD-484): a soft patch, and closed one
  // crisp panel as round as the pill where the tone was picked by hand. Open
  // its glass is twice as strong and needs next to nothing more: a panel
  // there would be a rim round nothing.
  const helped = (look?.help ?? 0) > 0;
  const asked = useAsked();
  const crisp = (at: Level) => asked && (at === "compact" || at === "split");
  const backing = (at: Level, of?: Kind, second = false) => (behind(at, of, second) ? { "data-backed": "", "data-help": "" } : helped ? { "data-patched": "", ...(crisp(at) ? { "data-panels": "" } : {}) } : {});
  const beneath = (at: Level, of?: Kind, second = false) => (behind(at, of, second) ? <Covers over={helped ? undefined : places} from={restsAt} /> : !helped ? null : crisp(at) ? <PillPanel /> : <Patches />);
  return (
    <div
      className="island"
      {...(look ? lookAttributes(look) : {})}
      role="group"
      aria-label={label}
      data-shown={shown}
      data-kind={kind ?? "none"}
      data-level={level}
      data-live={several}
      data-changing={isChanging(view) || undefined}
      onFocus={() => {
        setKeysIn(true);
      }}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setKeysIn(false);
      }}
      ref={root}
      tabIndex={-1}
      onKeyDown={onKeyDown}
    >
      <div className="island-second" data-piece="second" aria-hidden={level !== "split"}>
        {(["left", "right"] as const).map((side) => (
          <div key={side} className={`island-half island-half-${side}`}>
            <div className="island-pill kd-glass kd-glass-drop" data-piece={`second.${side}`} />
          </div>
        ))}
        {LASTING.map((kindOf) =>
          split[kindOf] === null ? null : (
            <div
              key={kindOf}
              className="island-content"
              data-level="split"
              data-kind={kindOf}
              data-live={level === "split" && newer === kindOf}
              {...backing("split", kindOf, true)}
              data-playing={kindOf === "music" ? view?.playing : undefined}
              ref={(element) => {
                secondLayers.current[kindOf] = element;
              }}
            >
              <Guarded what={`split ${kindOf}`}>{split[kindOf]}</Guarded>
              {beneath("split", kindOf, true)}
            </div>
          ),
        )}
      </div>
      <div className="island-shift" data-piece="shift">
      <div className="island-surface" ref={surface}>
        {HEIGHTS.map((height) => (
          <div
            key={height}
            className="island-shadow"
            data-height={height}
            data-piece={`shadow.${String(height)}`}
          >
            {(["left", "right"] as const).map((side) => (
              <div key={side} className={`island-half island-half-${side}`}>
                <div
                  className="island-shade"
                  style={{ height: `${String(height)}px`, borderRadius: `${String(RADIUS[height])}px` }}
                  data-piece={`shadow.${String(height)}.${side}`}
                />
              </div>
            ))}
          </div>
        ))}
        <div className="island-shadow" data-height="panel" data-piece="shadow.panel">
          {(["left", "right"] as const).map((side) => (
            <div key={side} className={`island-half island-half-${side}`}>
              <div
                className="island-shade"
                style={{ borderRadius: `${String(PANEL.radius)}px` }}
                data-piece={`shadow.panel.${side}`}
              />
            </div>
          ))}
        </div>
        <div className="island-split" ref={bandsHold}>
          {(["top", "bottom"] as const).map((edge) => (
            <div key={edge} className="island-band" data-edge={edge}>
              {(["left", "right"] as const).map((side) => (
                <div key={side} className={`island-half island-half-${side}`}>
                  <div
                    className="island-body kd-glass"
                    data-edge={edge}
                    data-piece={`${edge}.${side}`}
                  />
                </div>
              ))}
            </div>
          ))}
        </div>
      </div>
      <div className="island-ghost kd-glass kd-glass-drop" ref={ghost} />
      <div className="island-ring" ref={ring} />
      <div className="island-clip" data-corner="bottom-right" ref={clip}>
        <div className="island-clip" data-corner="top-left" ref={clipTopLeft}>
          <div className="island-clip" data-corner="top-right" ref={clipTopRight}>
            <div className="island-clip" data-corner="bottom-left" ref={clipBottomLeft}>
              <div className="island-clip-hold" ref={clipHold}>
                {LEVELS.map((each) =>
                  KINDS.map((kindOf) =>
                    contents[each][kindOf] === null ? null : (
                      <div
                        key={`${each}.${kindOf}`}
                        className="island-content"
                        data-level={each}
                        data-kind={kindOf}
                        data-live={level === each && shownKind === kindOf}
                        {...backing(each, kindOf)}
                        data-playing={kindOf === "music" ? view?.playing : undefined}
                        aria-hidden={!(level === each && shownKind === kindOf)}
                        ref={(element) => {
                          layers.current[each][kindOf] = element;
                        }}
                      >
                        <Guarded what={`${each} ${kindOf}`}>{contents[each][kindOf]}</Guarded>
                        {each === "compact" && kindOf === kind && several >= 3 ? (
                          <span className="island-more">{`+${String(several - 1)}`}</span>
                        ) : null}
                        {beneath(each, kindOf)}
                      </div>
                    ),
                  ),
                )}
                <div
                  className="island-content island-panel"
                  data-level="panel"
                  data-live={level === "panel"}
                  {...backing("panel")}
                  role="group"
                  aria-label="Live now and quick controls"
                  aria-hidden={level !== "panel"}
                  tabIndex={-1}
                  ref={panelLayer}
                >
                  <Guarded what="panel">
                    <PanelContent
                      music={liveMusic}
                      now={second}
                      sound={sound}
                      timer={liveTimer}
                      event={next.event}
                      eventWords={eventWords}
                      quiet={quietView ? { on: quietView.on, pending: quietView.pending } : null}
                      scene={scene}
                      shown={level === "panel"}
                      actions={actions}
                    />
                  </Guarded>
                  {beneath("panel")}
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
      </div>
      <span className="island-status" role="status" aria-live="polite">
        {announce}
      </span>
    </div>
  );
}
