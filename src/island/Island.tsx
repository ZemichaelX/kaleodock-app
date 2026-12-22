import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent,
  type ReactNode,
  type WheelEvent,
} from "react";
import { Icon } from "../design/Icon";
import type { MediaButton, NowPlayingView } from "../ipc/bindings";
import type { AgendaEvent } from "../widgets/agenda";
import { CLOSE } from "../widgets/agenda";
import {
  isFocusKey,
  length,
  minutesSeconds,
  left as timeLeft,
  ROUNDS,
  type Focus,
} from "../widgets/focus";
import { useListened, type NowPlayingCore } from "../widgets/NowPlayingWidget";
import {
  ChargingHover,
  EventHover,
  LaunchedHover,
  MusicHover,
  QuietHover,
  TimerHover,
  type HoverActions,
} from "./hover";
import { expanded, nextIntent, timerFor, type Intent, type IntentEvent } from "./intent";
import motion from "./island-motion.json";
import {
  COMPACT,
  contains,
  drawnRadius,
  HEIGHTS,
  HOVER,
  HOVER_MUSIC,
  MIN,
  parts,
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
  useNextEvent,
  useSources,
  type Charge,
  type IslandSourcesCore,
  type Launch,
} from "./sources";
import { readerOf, type FocusTimers } from "./timer";
import "./Island.css";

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
/** A tap's hover level closes this long after the last touch: a finger has no "leave". */
const TAP_HOLD_MS = 4000;
/** After the core says the pointer came on: how long the page waits to see it. */
const POINTER_CHECK_MS = 300;

/**
 * What the hover level's controls ask of the core. The window lets clicks
 * through except on the parts given to `hit`, so a click beside the
 * Island always reaches what is under it.
 */
export interface IslandControls {
  /**
   * The parts of the window the Island covers now (none: nothing shows),
   * and whether the pointer is on them. While it is, the window takes the
   * pointer; otherwise the core watches the parts for it.
   */
  hit: (parts: Part[], inside: boolean) => Promise<void>;
  /**
   * The pointer came onto the parts while clicks passed through. `pressed`
   * for a tap or a click that came with it, which the page did not see.
   */
  onPointer: (listener: (pressed: boolean) => void) => Promise<() => void>;
  /**
   * A finger tapped the surface at (`x`, `y`), CSS px in the window. The
   * window never takes the pointer for a finger, so a tap beside the
   * Island always reaches the window behind; the page does what was
   * tapped.
   */
  onTap?: (listener: (x: number, y: number) => void) => Promise<() => void>;
  media: (button: MediaButton) => Promise<void>;
  /** Moves the track: missing where the core cannot seek. */
  seek?: (positionMs: number) => Promise<void>;
  /** Sets the PC's volume, 0 to 100. */
  volume: (percent: number) => Promise<void>;
  quietOff: () => Promise<void>;
  /** Opens a meeting link in the default browser or app. */
  open: (link: string) => Promise<void>;
  /**
   * Lane 2's Focus timers, to show a paused one and to act on them (+1 min,
   * pause). Missing until lane 2 provides them: the Timer's hover level
   * then has no buttons.
   */
  timers?: FocusTimers;
}

export interface IslandCore extends IslandSourcesCore {
  nowPlaying: Pick<NowPlayingCore, "read" | "listen">;
  /** Something live is drawn (`true`) or the Island has closed: the window shows or hides. */
  live: (live: boolean) => Promise<void>;
  /** The window was shown or hidden (a full-screen app, or nothing live). */
  onShown: (listener: (shown: boolean) => void) => Promise<() => void>;
  /** The hover level's controls. Without them the Island only shows. */
  controls?: IslandControls;
}

type Kind = "music" | "timer" | "charging" | "launched" | "event" | "quiet";
const KINDS: readonly Kind[] = [
  "music",
  "timer",
  "charging",
  "launched",
  "event",
  "quiet",
];

type Level = "compact" | "hover";
const LEVELS: readonly Level[] = ["compact", "hover"];

/**
 * What shows (docs/island-2.md, section 2): a plug-in or a launch for its
 * few seconds (the newer if both), then an event within 5 minutes, a
 * running timer, music, an event within 30 minutes, and Do Not Disturb
 * last.
 */
export function chooseKind(live: {
  charge: Charge | null;
  launch: Launch | null;
  timer: boolean;
  music: boolean;
  quiet: boolean;
  /** The next event, and whether it starts within 5 minutes (or has). */
  event?: { close: boolean } | null;
}): Kind | null {
  const { charge, launch } = live;
  if (charge && launch) return launch.at > charge.at ? "launched" : "charging";
  if (launch) return "launched";
  if (charge) return "charging";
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
 * The running Focus timer, the last one that ran (kept while its content
 * fades out, and read again while the hover level holds it, so a pause
 * made there shows) and the time now, moving each second while one shows.
 */
function useTimer(
  timers: FocusTimers | undefined,
  shown: boolean,
  held: boolean,
  fixedNow: number | undefined,
) {
  const reader = useMemo(() => readerOf(timers), [timers]);
  const [state, setState] = useState(() => {
    const now = fixedNow ?? Date.now();
    const found = reader.runningEntry(now);
    return { now, running: found, last: found };
  });
  const read = useCallback(() => {
    const now = fixedNow ?? Date.now();
    const found = reader.runningEntry(now);
    setState((was) => ({
      now,
      running: found,
      last: found ?? (was.last ? (reader.entry(was.last.id, now) ?? was.last) : null),
    }));
  }, [reader, fixedNow]);
  useEffect(() => {
    const onStorage = (event: StorageEvent) => {
      if (event.key === null || isFocusKey(event.key)) read();
    };
    window.addEventListener("storage", onStorage);
    return () => {
      window.removeEventListener("storage", onStorage);
    };
  }, [read]);
  const ticking = (state.running !== null || (held && state.last !== null)) && shown;
  useEffect(() => {
    if (!ticking || fixedNow !== undefined) return undefined;
    const timer = window.setInterval(read, 1000);
    return () => {
      window.clearInterval(timer);
    };
  }, [ticking, fixedNow, read]);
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

function useShown(core: IslandCore) {
  const [shown, setShown] = useState(true);
  useEffect(() => {
    let live = true;
    let stop: (() => void) | null = null;
    void core
      .onShown((next) => {
        if (live) setShown(next);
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
  return shown;
}

/** "of 25 min, round 2" (Figma 728:113182); a break says which. */
export function timerCaption(focus: Focus): string {
  const minutes = String(Math.round(length(focus.phase, focus.round) / 60_000));
  if (focus.phase === "focus")
    return `of ${minutes} min, round ${String(focus.round)}`;
  return focus.round >= ROUNDS
    ? `of ${minutes} min, long break`
    : `of ${minutes} min, break`;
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

function TimerContent({ focus, now }: { focus: Focus; now: number }) {
  return (
    <>
      <span className="island-badge">
        <Icon name="timer" size={20} />
      </span>
      <span className="island-text">
        <span className="island-title island-figure">
          {minutesSeconds(timeLeft(focus, now))}
        </span>
        <span className="island-caption">{timerCaption(focus)}</span>
      </span>
    </>
  );
}

/** What Narrator reads for the Island, and what it announces when a state starts. */
export function islandLabel(
  kind: Kind | null,
  view: NowPlayingView | null,
  focus: Focus | null,
  now: number,
  more: {
    charge?: Charge | null;
    launch?: Launch | null;
    event?: AgendaEvent | null;
    caption?: string;
  } = {},
): string {
  if (kind === "charging" && more.charge) {
    return `Charging, ${String(more.charge.percent)}%, ${(more.caption ?? "").toLowerCase()}`.replace(
      /, $/,
      "",
    );
  }
  if (kind === "launched" && more.launch) return `${more.launch.name} launched`;
  if (kind === "quiet") return "Do Not Disturb, on until you turn it off";
  if (kind === "event" && more.event) return `Next event, ${more.event.title}, ${(more.caption ?? "").toLowerCase()}`;
  if (kind === "music" && view) {
    const by = view.artist ? ` by ${view.artist}` : "";
    return `Music, ${view.title || view.app}${by}, ${view.playing ? "playing" : "paused"}`;
  }
  if (kind === "timer" && focus) {
    return `Timer, ${minutesSeconds(timeLeft(focus, now))} left, ${timerCaption(focus)}`;
  }
  return "Island";
}

/** The shape the surface rests at for `kind` at `level`, its content `width` wide. */
function shapeOf(kind: Kind, level: Level, width: number): Shape {
  if (level === "compact") return { width: Math.max(MIN, width), ...COMPACT };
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
 */
export function shadowShares(height: number): Record<Height, number> {
  const shares = Object.fromEntries(HEIGHTS.map((each) => [each, 0])) as Record<Height, number>;
  const above = HEIGHTS.findIndex((each) => each >= height);
  const high = HEIGHTS[above === -1 ? HEIGHTS.length - 1 : above] ?? COMPACT.height;
  const low = HEIGHTS[above - 1];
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
  content: Record<Level, Record<Kind, Track>>;
  frame: number;
  last: number;
  kind: Kind | null;
  level: Level;
  open: boolean;
  /** Where the surface is going: what the pointer is tested against. */
  target: Shape | null;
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
    content: { compact: tracks(KINDS, 0), hover: tracks(KINDS, 0) },
    frame: 0,
    last: 0,
    kind: null,
    level: "compact",
    open: false,
    target: null,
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
    ...LEVELS.flatMap((level) => KINDS.map((kind) => state.content[level][kind])),
  ];
}

export function Island({
  core,
  fixedNow,
  fixedMusic,
}: {
  core: IslandCore;
  /** Tests: a fixed time, and no ticking. */
  fixedNow?: number | undefined;
  /** Tests: what plays, instead of the core's. */
  fixedMusic?: NowPlayingView | null | undefined;
}) {
  const shown = useShown(core);
  const { controls } = core;
  const [intent, setIntent] = useState<Intent>("idle");
  const open = expanded(intent);
  // The state the hover level opened on stays while it is open, even past
  // its own time: a plug-in's 6 s, a timer paused from the Island.
  const [hold, setHold] = useState<Kind | null>(null);
  const music = useMusic(core.nowPlaying, fixedMusic);
  const timer = useTimer(controls?.timers, shown, hold === "timer", fixedNow);
  const sources = useSources(core);
  const next = useNextEvent(core.agenda, fixedNow);
  const kind = chooseKind({
    charge: sources.charge.now ?? (hold === "charging" ? sources.charge.last : null),
    launch: sources.launch.now ?? (hold === "launched" ? sources.launch.last : null),
    timer: timer.running !== null || (hold === "timer" && timer.last !== null),
    music: music.live || (hold === "music" && music.named),
    quiet: sources.quiet,
    event: next.event ? { close: next.event.startMs - next.now <= CLOSE } : null,
  });
  const level: Level = open && kind !== null ? "hover" : "compact";
  // Holding a state never changes which one is chosen, so this settles
  // in one more render.
  const held = open ? kind : null;
  if (hold !== held) setHold(held);

  // The last of each stays drawn while its content fades out.
  const focus = (timer.running ?? timer.last)?.focus ?? null;
  const view = music.view;
  const second = useSecond(
    shown && level === "hover" && kind === "music" && view?.playing === true,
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
  const split = useRef<HTMLDivElement>(null);
  /** The four copies of the box, the two bands that hold them and each shadow's halves. */
  const pieces = useRef<Record<string, HTMLElement | null>>({});
  const layers = useRef<Record<Level, Partial<Record<Kind, HTMLDivElement | null>>>>({
    compact: {},
    hover: {},
  });
  const engine = useRef<Engine>(null);
  engine.current ??= newEngine();
  const inside = useRef(false);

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
    const down = shape.height - STAGE.height - middle;
    draw("split", split.current, "transform", `translateY(${String(middle)}px)`);
    draw("top.left", at["top.left"], "transform", `translate(${String(left)}px, ${String(up)}px)`);
    draw("top.right", at["top.right"], "transform", `translate(${String(right)}px, ${String(up)}px)`);
    draw("bottom.left", at["bottom.left"], "transform", `translate(${String(left)}px, ${String(down)}px)`);
    draw("bottom.right", at["bottom.right"], "transform", `translate(${String(right)}px, ${String(down)}px)`);
    // The one thing here that is not a transform or an opacity: see the
    // note on the radius in docs/island-hover.md.
    for (const piece of ["top.left", "top.right", "bottom.left", "bottom.right"])
      draw(piece, at[piece], "borderRadius", radius);
    const shares = shadowShares(shape.height);
    for (const height of HEIGHTS) {
      const key = String(height);
      const share = Math.round(shares[height] * 1000) / 1000;
      draw(`shadow.${key}`, at[`shadow.${key}`], "opacity", String(share));
      // A shadow that doesn't show isn't moved.
      if (share === 0) continue;
      const stretch = `scaleY(${String(Math.round((shape.height / height) * 10000) / 10000)})`;
      draw(`shadow.${key}.left`, at[`shadow.${key}.left`], "transform", `translateX(${String(left)}px) ${stretch}`);
      draw(`shadow.${key}.right`, at[`shadow.${key}.right`], "transform", `translateX(${String(right)}px) ${stretch}`);
    }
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
  }, [draw]);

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
      for (const each of LEVELS)
        for (const kindOf of KINDS)
          state.content[each][kindOf] = move(state.content[each][kindOf]);
      paint();
      if (everyTrack(state).every((track) => settled(track.spring))) {
        state.frame = 0;
        settle();
        return;
      }
      state.frame = window.requestAnimationFrame(tick);
    };
    state.frame = window.requestAnimationFrame(tick);
  }, [paint, settle]);

  useEffect(
    () => () => {
      window.cancelAnimationFrame(engine.current?.frame ?? 0);
    },
    [],
  );

  /** Tells the core which parts take the pointer, and whether it is on them. */
  const report = useCallback(() => {
    const target = engine.current?.target ?? null;
    void controls
      ?.hit(target ? parts(target) : [], target !== null && inside.current)
      .catch(() => undefined);
  }, [controls]);

  /** Moves everything toward `kind` at `level`, shaped `shape` (null: close). */
  const retarget = useCallback(
    (nextKind: Kind | null, nextLevel: Level, shape: Shape) => {
      const state = engine.current;
      if (!state) return;
      const now = performance.now();
      const reduced = reducedMotion();
      const { springs, delays } = motion;
      const fade: Drive = { fade: motion.reducedMotion.crossFade };
      const fadeIn = reduced ? fade : springs.contentIn;
      const fadeOut = reduced ? fade : springs.contentOut;
      const hide = (delay = 0) => {
        for (const each of LEVELS)
          for (const kindOf of KINDS)
            state.content[each][kindOf] = aim(state.content[each][kindOf], 0, fadeOut, now, delay);
      };
      if (nextKind === null) {
        state.open = false;
        state.target = null;
        hide();
        const after = reduced ? 0 : delays.shapeAfterContentOut;
        state.surface = aim(state.surface, 0, fadeOut, now, after);
        if (!reduced) {
          state.width = aim(state.width, MIN, springs.close, now, after);
          state.height = aim(state.height, COMPACT.height, springs.close, now, after);
          state.radius = aim(state.radius, COMPACT.radius, springs.close, now, after);
        }
      } else {
        const opening = !state.open && state.surface.spring.value === 0;
        const closing = state.level === "hover" && nextLevel === "compact";
        const expanding = state.level === "compact" && nextLevel === "hover";
        state.open = true;
        state.target = shape;
        if (opening) {
          // From a circle, or under reduced motion at its size at once.
          state.width = still(reduced ? shape.width : MIN);
          state.height = still(reduced ? shape.height : COMPACT.height);
          state.radius = still(reduced ? shape.radius : COMPACT.radius);
          void core.live(true).catch(() => undefined);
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
            style.left = `${String(HALF - was.width / 2)}px`;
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
        } else {
          const spring = closing ? springs.close : expanding ? springs.open : springs.stateChange;
          const after = closing ? delays.shapeAfterContentOut : 0;
          state.width = aim(state.width, shape.width, spring, now, after);
          state.height = aim(state.height, shape.height, spring, now, after);
          state.radius = aim(state.radius, shape.radius, spring, now, after);
        }
        state.surface = aim(state.surface, 1, fadeIn, now, 0);
        const wait = reduced
          ? 0
          : closing
            ? delays.contentInAfterClose
            : delays.contentInAfterShape;
        for (const each of LEVELS) {
          for (const kindOf of KINDS) {
            const track = state.content[each][kindOf];
            state.content[each][kindOf] =
              each === nextLevel && kindOf === nextKind
                ? aim(track, 1, fadeIn, now, wait)
                : aim(track, 0, fadeOut, now, 0);
          }
        }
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
    const layer = kind ? layers.current[level][kind] : null;
    const state = engine.current;
    if (!kind || !layer) {
      if (state && (state.kind !== null || state.open))
        retarget(null, "compact", { width: MIN, ...COMPACT });
      return undefined;
    }
    const measure = () => shapeOf(kind, level, Math.ceil(layer.offsetWidth));
    retarget(kind, level, measure());
    const observer = new ResizeObserver(() => {
      const shape = measure();
      if (Math.abs((engine.current?.width.spring.target ?? 0) - shape.width) >= 1)
        retarget(kind, level, shape);
    });
    observer.observe(layer);
    return () => {
      observer.disconnect();
    };
  }, [kind, level, retarget]);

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
      report();
    },
    [send, report],
  );

  // Hidden (a full-screen app in front) or nothing live: no hover.
  const closed = !shown || kind === null;
  if (closed && intent !== "idle") setIntent("idle");
  useEffect(() => {
    if (closed) inside.current = false;
  }, [closed]);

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
  const onPointer = (event: PointerEvent<HTMLDivElement>) => {
    const target = engine.current?.target;
    const on = target ? contains(target, event.clientX, event.clientY) : false;
    if (event.pointerType === "mouse") {
      point(on);
      return;
    }
    if (event.type === "pointerdown" && on) tap();
  };
  const onLeave = (event: PointerEvent<HTMLDivElement>) => {
    if (event.pointerType === "mouse") point(false);
  };

  // A finger: the core says where it tapped, and the window takes nothing.
  // The first tap opens the hover level. A tap on one of its controls
  // presses it. Either way it stays open four seconds more.
  useEffect(() => {
    if (!controls?.onTap) return undefined;
    let live = true;
    let stop: (() => void) | null = null;
    void controls
      .onTap((x, y) => {
        const opened = root.current?.dataset.level !== "compact";
        if (opened && typeof document.elementFromPoint === "function") {
          const control = document.elementFromPoint(x, y)?.closest("button");
          if (control instanceof HTMLButtonElement && !control.disabled) control.click();
        }
        tap();
      })
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      });
    return () => {
      live = false;
      stop?.();
    };
  }, [controls, tap]);

  // The core watches the surface while clicks pass through the window,
  // and takes the pointer when it comes on. If the page then never sees
  // it (it left again at once), the core goes back to watching.
  useEffect(() => {
    if (!controls) return undefined;
    let live = true;
    let stop: (() => void) | null = null;
    let check = 0;
    void controls
      .onPointer((pressed) => {
        // A tap the core took for the page: the hover level at once.
        if (pressed) tap();
        window.clearTimeout(check);
        check = window.setTimeout(() => {
          if (!inside.current) report();
        }, POINTER_CHECK_MS);
      })
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      });
    return () => {
      live = false;
      window.clearTimeout(check);
      stop?.();
    };
  }, [controls, report, tap]);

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
  const onWheel = (event: WheelEvent<HTMLDivElement>) => {
    if (!controls || level !== "hover" || kind !== "music" || !sound || event.deltaY === 0) return;
    const now = percent ?? sound.volume;
    const wanted = Math.min(100, Math.max(0, now + (event.deltaY < 0 ? VOLUME_STEP : -VOLUME_STEP)));
    setVolume({ percent: wanted, from: sound.volume });
    setVolumeRow(true);
    window.clearTimeout(volumeTimer.current);
    volumeTimer.current = window.setTimeout(() => {
      setVolumeRow(false);
    }, VOLUME_ROW_MS);
    if (wanted !== now) void controls.volume(wanted).catch(() => undefined);
  };

  const timerId = (timer.running ?? timer.last)?.id ?? null;
  const readTimer = timer.read;
  const timers = controls?.timers;
  const actions: HoverActions = useMemo(() => {
    const act = (timerAction: ((id: number, now: number) => void) | undefined) =>
      timerAction && timerId !== null
        ? () => {
            timerAction(timerId, fixedNow ?? Date.now());
            readTimer();
          }
        : undefined;
    return {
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
      addMinute: act(timers?.addMinute),
      toggleTimer: act(timers?.toggle),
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
  }, [controls, timers, timerId, fixedNow, readTimer]);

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
  const more = { charge, launch, event, caption };
  const label = islandLabel(kind, view, focus, timer.now, more);
  const announce =
    kind === null
      ? ""
      : kind === "timer"
        ? "Timer running"
        : islandLabel(kind, view, null, 0, more);

  const compact: Record<Kind, ReactNode> = {
    music: view ? <MusicContent view={view} /> : null,
    timer: focus ? <TimerContent focus={focus} now={timer.now} /> : null,
    charging: charge ? (
      <ChargingContent charge={charge} tray={sources.tray} />
    ) : null,
    launched: launch ? <LaunchedContent launch={launch} /> : null,
    event: event ? <EventContent event={event} caption={eventWords} /> : null,
    // Always drawn (it never changes), so it can fade out.
    quiet: <QuietContent />,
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
    timer: focus ? (
      <TimerHover
        focus={focus}
        now={timer.now}
        caption={timerCaption(focus)}
        shown={live("timer")}
        actions={actions}
      />
    ) : null,
    charging: charge ? <ChargingHover charge={charge} tray={sources.tray} /> : null,
    launched: launch ? <LaunchedHover launch={launch} /> : null,
    event: event ? (
      <EventHover event={event} caption={eventWords} shown={live("event")} actions={actions} />
    ) : null,
    quiet: <QuietHover shown={live("quiet")} actions={actions} />,
  };
  const contents: Record<Level, Record<Kind, ReactNode>> = { compact, hover };

  const piece = (key: string) => (element: HTMLElement | null) => {
    pieces.current[key] = element;
  };

  return (
    <div
      className="island"
      role="group"
      aria-label={label}
      data-shown={shown}
      data-kind={kind ?? "none"}
      data-level={level}
      ref={root}
      onPointerMove={onPointer}
      onPointerDown={onPointer}
      onPointerLeave={onLeave}
      onWheel={onWheel}
    >
      <div className="island-surface" ref={surface}>
        {HEIGHTS.map((height) => (
          <div
            key={height}
            className="island-shadow"
            data-height={height}
            ref={piece(`shadow.${String(height)}`)}
          >
            {(["left", "right"] as const).map((side) => (
              <div key={side} className={`island-half island-half-${side}`}>
                <div
                  className="island-shade"
                  style={{ height: `${String(height)}px`, borderRadius: `${String(RADIUS[height])}px` }}
                  ref={piece(`shadow.${String(height)}.${side}`)}
                />
              </div>
            ))}
          </div>
        ))}
        <div className="island-split" ref={split}>
          {(["top", "bottom"] as const).map((edge) => (
            <div key={edge} className="island-band" data-edge={edge}>
              {(["left", "right"] as const).map((side) => (
                <div key={side} className={`island-half island-half-${side}`}>
                  <div
                    className="island-body kd-glass"
                    data-edge={edge}
                    ref={piece(`${edge}.${side}`)}
                  />
                </div>
              ))}
            </div>
          ))}
        </div>
      </div>
      <div className="island-ghost kd-glass kd-glass-drop" ref={ghost} />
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
                    data-live={level === each && kind === kindOf}
                    data-playing={kindOf === "music" ? view?.playing : undefined}
                    aria-hidden={!(level === each && kind === kindOf)}
                    ref={(element) => {
                      layers.current[each][kindOf] = element;
                    }}
                  >
                    {contents[each][kindOf]}
                  </div>
                ),
              ),
            )}
      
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
