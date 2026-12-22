import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { Icon } from "../design/Icon";
import type { NowPlayingView } from "../ipc/bindings";
import type { AgendaEvent } from "../widgets/agenda";
import { CLOSE } from "../widgets/agenda";
import {
  isFocusKey,
  length,
  minutesSeconds,
  left as timeLeft,
  runningTimer,
  ROUNDS,
  type Focus,
} from "../widgets/focus";
import { useListened, type NowPlayingCore } from "../widgets/NowPlayingWidget";
import motion from "./island-motion.json";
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
import "./Island.css";

// The Island (Figma "Island 2.0" 729:74138; behaviour in the spec-island-2
// branch's docs/island-2.md). Part 1: the compact level of Music, Timer,
// Charging, App launched and Do Not Disturb, one live at a time, one glass
// surface that morphs.
//
// The surface is two halves of one long pill, each clipped at the centre
// line and moved apart by transform: the width changes without layout,
// and the rim, fill and shadow stay whole (Figma: "a clip on a fixed-size
// layer ... plus transform"). Content fades by opacity only; text never
// scales. One requestAnimationFrame loop runs while something moves and
// stops when every spring has settled.

/** The window's width (src-tauri/src/island.rs), and so the long pill's. */
const PILL = 480;
const HALF = PILL / 2;
/** The smallest the pill gets: a circle, where it opens from and closes to. */
const MIN = 44;
/** A paused track stays this long, then the Island lets it go. */
const MUSIC_GRACE_MS = 30_000;

export interface IslandCore extends IslandSourcesCore {
  nowPlaying: Pick<NowPlayingCore, "read" | "listen">;
  /** Something live is drawn (`true`) or the Island has closed: the window shows or hides. */
  live: (live: boolean) => Promise<void>;
  /** The window was shown or hidden (a full-screen app, or nothing live). */
  onShown: (listener: (shown: boolean) => void) => Promise<() => void>;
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
  const live =
    view !== null &&
    view !== expired &&
    (view.title !== "" || view.artist !== "");
  return { view, live };
}

/**
 * The running Focus timer, the last one that ran (kept while its content
 * fades out) and the time now, moving each second while one runs and the
 * Island shows.
 */
function useTimer(shown: boolean, fixedNow: number | undefined) {
  const [state, setState] = useState(() => {
    const now = fixedNow ?? Date.now();
    const focus = runningTimer(now);
    return { now, focus, last: focus };
  });
  const read = useCallback(() => {
    const now = Date.now();
    const focus = runningTimer(now);
    setState((was) => ({ now, focus, last: focus ?? was.last }));
  }, []);
  useEffect(() => {
    if (fixedNow !== undefined) return undefined;
    const onStorage = (event: StorageEvent) => {
      if (event.key === null || isFocusKey(event.key)) read();
    };
    window.addEventListener("storage", onStorage);
    return () => {
      window.removeEventListener("storage", onStorage);
    };
  }, [fixedNow, read]);
  const running = state.focus !== null;
  useEffect(() => {
    if (!running || !shown || fixedNow !== undefined) return undefined;
    const timer = window.setInterval(read, 1000);
    return () => {
      window.clearInterval(timer);
    };
  }, [running, shown, fixedNow, read]);
  return state;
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
  const music = useMusic(core.nowPlaying, fixedMusic);
  const timer = useTimer(shown, fixedNow);
  const sources = useSources(core);
  const next = useNextEvent(core.agenda, fixedNow);
  const kind = chooseKind({
    charge: sources.charge.now,
    launch: sources.launch.now,
    timer: timer.focus !== null,
    music: music.live,
    quiet: sources.quiet,
    event: next.event ? { close: next.event.startMs - next.now <= CLOSE } : null,
  });

  // The last of each stays drawn while its content fades out.
  const focus = timer.focus ?? timer.last;
  const view = music.view;

  const left = useRef<HTMLDivElement>(null);
  const right = useRef<HTMLDivElement>(null);
  const surface = useRef<HTMLDivElement>(null);
  const layers = useRef<Partial<Record<Kind, HTMLDivElement | null>>>({});
  const engine = useRef({
    width: still(MIN),
    surface: still(0, OPACITY),
    content: {
      music: still(0, OPACITY),
      timer: still(0, OPACITY),
      charging: still(0, OPACITY),
      launched: still(0, OPACITY),
      event: still(0, OPACITY),
      quiet: still(0, OPACITY),
    },
    frame: 0,
    last: 0,
    kind: null as Kind | null,
    open: false,
  });

  const paint = useCallback(() => {
    const state = engine.current;
    const width = Math.max(MIN, state.width.spring.value);
    if (left.current)
      left.current.style.transform = `translateX(${String(HALF - width / 2)}px)`;
    if (right.current)
      right.current.style.transform = `translateX(${String(width / 2 - PILL)}px)`;
    if (surface.current)
      surface.current.style.opacity = String(state.surface.spring.value);
    for (const each of KINDS) {
      const layer = layers.current[each];
      if (layer) layer.style.opacity = String(state.content[each].spring.value);
    }
  }, []);

  const settle = useCallback(() => {
    const state = engine.current;
    if (
      !state.open &&
      settled(state.surface.spring) &&
      state.surface.spring.value === 0
    ) {
      void core.live(false).catch(() => undefined);
    }
  }, [core]);

  const run = useCallback(() => {
    const state = engine.current;
    if (state.frame !== 0) return;
    state.last = performance.now();
    const tick = (time: number) => {
      const seconds = Math.min(0.064, Math.max(0, (time - state.last) / 1000));
      state.last = time;
      state.width = step(state.width, time, seconds);
      state.surface = step(state.surface, time, seconds);
      for (const each of KINDS)
        state.content[each] = step(state.content[each], time, seconds);
      paint();
      const tracks = [
        state.width,
        state.surface,
        ...KINDS.map((each) => state.content[each]),
      ];
      if (tracks.every((track) => settled(track.spring))) {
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
      window.cancelAnimationFrame(engine.current.frame);
    },
    [],
  );

  /** Moves everything toward `kind` at `width` (null: close). */
  const retarget = useCallback(
    (next: Kind | null, width: number) => {
      const state = engine.current;
      const now = performance.now();
      const reduced = reducedMotion();
      const { springs, delays } = motion;
      const fade: Drive = { fade: motion.reducedMotion.crossFade };
      if (next === null) {
        state.open = false;
        for (const each of KINDS) {
          state.content[each] = aim(
            state.content[each],
            0,
            reduced ? fade : springs.contentOut,
            now,
            0,
          );
        }
        const after = reduced ? 0 : delays.shapeAfterContentOut;
        state.surface = aim(
          state.surface,
          0,
          reduced ? fade : springs.contentOut,
          now,
          after,
        );
        if (!reduced)
          state.width = aim(state.width, MIN, springs.close, now, after);
      } else {
        const opening = !state.open;
        state.open = true;
        if (opening && state.surface.spring.value === 0) {
          state.width = still(reduced ? width : MIN);
          void core.live(true).catch(() => undefined);
        }
        state.width = reduced
          ? still(width)
          : aim(state.width, width, springs.stateChange, now, 0);
        state.surface = aim(
          state.surface,
          1,
          reduced ? fade : springs.contentIn,
          now,
          0,
        );
        for (const each of KINDS) {
          state.content[each] =
            each === next
              ? aim(
                  state.content[each],
                  1,
                  reduced ? fade : springs.contentIn,
                  now,
                  reduced ? 0 : delays.contentInAfterShape,
                )
              : aim(
                  state.content[each],
                  0,
                  reduced ? fade : springs.contentOut,
                  now,
                  0,
                );
        }
      }
      state.kind = next;
      paint();
      run();
    },
    [core, paint, run],
  );

  // A new state (or none): measure its content and morph to it. Its
  // width then follows the content (a longer title, "10:00" to "9:59").
  useLayoutEffect(() => {
    const layer = kind ? layers.current[kind] : null;
    if (!kind || !layer) {
      if (engine.current.kind !== null || engine.current.open)
        retarget(null, MIN);
      return undefined;
    }
    retarget(kind, Math.max(MIN, Math.ceil(layer.offsetWidth)));
    const observer = new ResizeObserver(() => {
      const width = Math.max(MIN, Math.ceil(layer.offsetWidth));
      if (Math.abs(engine.current.width.spring.target - width) >= 1)
        retarget(kind, width);
    });
    observer.observe(layer);
    return () => {
      observer.disconnect();
    };
  }, [kind, retarget]);

  // The last of each transient stays drawn while it fades out.
  const charge = sources.charge.now ?? sources.charge.last;
  const launch = sources.launch.now ?? sources.launch.last;
  const event = next.last;
  const caption =
    kind === "event" && event
      ? eventCaption(event, next.now, sources.tray)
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

  const contents: Record<Kind, ReactNode> = {
    music: view ? <MusicContent view={view} /> : null,
    timer: focus ? <TimerContent focus={focus} now={timer.now} /> : null,
    charging: charge ? (
      <ChargingContent charge={charge} tray={sources.tray} />
    ) : null,
    launched: launch ? <LaunchedContent launch={launch} /> : null,
    event: event ? <EventContent event={event} caption={eventCaption(event, next.now, sources.tray)} /> : null,
    // Always drawn (it never changes), so it can fade out.
    quiet: <QuietContent />,
  };

  return (
    <div
      className="island"
      role="group"
      aria-label={label}
      data-shown={shown}
      data-kind={kind ?? "none"}
    >
      <div className="island-surface" ref={surface}>
        <div className="island-half island-half-left">
          <div className="island-pill kd-glass kd-glass-drop" ref={left} />
        </div>
        <div className="island-half island-half-right">
          <div className="island-pill kd-glass kd-glass-drop" ref={right} />
        </div>
      </div>
      {KINDS.map((each) =>
        contents[each] === null ? null : (
          <div
            key={each}
            className="island-content"
            data-kind={each}
            data-playing={each === "music" ? view?.playing : undefined}
            aria-hidden={kind !== each}
            ref={(element) => {
              layers.current[each] = element;
            }}
          >
            {contents[each]}
          </div>
        ),
      )}
      <span className="island-status" role="status" aria-live="polite">
        {announce}
      </span>
    </div>
  );
}
