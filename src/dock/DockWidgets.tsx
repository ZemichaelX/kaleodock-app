import { Suspense, lazy, use, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent, ReactNode, WheelEvent } from "react";
import { Icon } from "../design/Icon";
import { Guard } from "../fault/Guard";
import type { CalendarView, WidgetKind, WidgetView, WidgetsView } from "../ipc/bindings";
import type { DockWidgetsCore, PanelOpener } from "../ipc/core";
import { lengthText } from "../island/length";
import { useListened } from "../widgets/nowPlaying";
import { sparkline } from "../widgets/sparkline";
import { useFocus } from "../widgets/useFocus";
import { useWatch } from "../widgets/useWatch";
import { useWeather } from "../widgets/useWeather";
import { labelled } from "../widgets/online/tile";
import { told } from "../widgets/online/words";
import { useMinute } from "../widgets/useMinute";
import {
  length,
  left,
  pause as pauseFocus,
  running as focusRunning,
  settle,
  start as startFocus,
} from "../widgets/focus";
import {
  elapsed,
  pause as pauseWatch,
  running as watchRunning,
  start as startWatch,
} from "../widgets/stopwatch";
import { useReading } from "../widgets/useReading";

/** Tiles sharing a CPU reading: the busiest app if any asks for it. */
const either = (a: boolean, b: boolean): boolean => a || b;
import { degrees, current, sky } from "../widgets/weather";
import { LocalTile, isLocal } from "../widgets/local/dock";
import { noteTakenOut } from "../widgets/local/saved";
import { nameOf } from "../widgets/names";
import { isOnline } from "../widgets/online/kinds";
import { NO_PLACE, usePlace } from "../widgets/online/usePlace";
import { MoreWidgets } from "./MoreWidgets";
import { Fit, Small } from "./Small";
import { anchorOf } from "./anchor";
import { Minus, TileName, useEditing } from "./editing";
import { Side, spills, useFigure } from "./side";
import { useIncoming } from "./useIncoming";
import { useReducedMotion } from "./useReducedMotion";
import { useWidgetDrag, widgetSlots } from "./useWidgetDrag";
import "./DockWidgets.css";

/** Loaded once an online widget is in the dock, so a dock without one doesn't carry them. */
const OnlineTile = lazy(async () => ({ default: (await import("../widgets/online/tiles")).OnlineTile }));

/** The tiles of the first desktop widgets, which came to the dock later: loaded with the first of them. */
const EarlyTile = lazy(async () => ({ default: (await import("../widgets/EarlyTiles")).EarlyTile }));

/** What a widget dragged in from Edit dock's panel is drawn with. */
const WidgetGlyph = lazy(async () => ({ default: (await import("../edit/WidgetGlyph")).WidgetGlyph }));

/** Next event's, which stands with the other calendar widgets' tiles. */
const NextEventTile = lazy(async () => ({ default: (await import("../widgets/online/agendaTiles")).NextEventTile }));

/** "18:24", or "1:02:05" past the hour. Whole seconds. */
export function dockClock(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor(seconds / 60) % 60;
  const two = (value: number) => String(value).padStart(2, "0");
  return hours > 0
    ? `${String(hours)}:${two(minutes)}:${two(seconds % 60)}`
    : `${two(minutes)}:${two(seconds % 60)}`;
}

/**
 * Time left on a countdown, rounded up like the desktop widget and the
 * Island (`minutesSeconds`), so all three show the same second and 00:00
 * means done. A stopwatch counts up and keeps `dockClock`'s rounding down.
 */
export function dockCountdown(ms: number): string {
  return dockClock(Math.ceil(Math.max(0, ms) / 1000) * 1000);
}

/** The time now, moving on every second while `on`; no timer otherwise. */
function useSecond(on: boolean, fixed: number | undefined): number {
  const [now, setNow] = useState(() => fixed ?? Date.now());
  useEffect(() => {
    if (fixed !== undefined || !on) return undefined;
    let timer: number | undefined;
    const go = () => {
      window.clearInterval(timer);
      setNow(Date.now());
      timer = window.setInterval(() => {
        setNow(Date.now());
      }, 1000);
    };
    go();
    return () => {
      window.clearInterval(timer);
    };
  }, [on, fixed]);
  return fixed ?? now;
}

/** A figure in Display/Dock with its unit in ink 2 (Figma's Size=Dock tiles). */
function Figure({ value, unit }: { value: string; unit?: string | undefined }) {
  const text = useFigure(value);
  return (
    <span className="dock-w-figure">
      {text}
      {unit && <span className="dock-w-unit">{unit}</span>}
    </span>
  );
}

/**
 * A small tile's figure that outgrows it ("10:00:00") gives way to its
 * glyph: marks the tile `data-tight` while so. Looked at when the tile's
 * own content changes and, for a font that arrives late, when the figure's
 * size does; never on a top or bottom dock.
 */
function useTight(side: boolean): (element: HTMLElement | null) => void {
  const tile = useRef<HTMLElement>(null);
  const watched = useRef<{ figure: Element; observer: ResizeObserver } | null>(null);
  useLayoutEffect(() => {
    const element = tile.current;
    const figure = side ? (element?.querySelector<HTMLElement>(":scope > .dock-w-figure") ?? null) : null;
    const look = () => {
      element?.toggleAttribute("data-tight", figure !== null && spills(figure));
    };
    look();
    if ((watched.current?.figure ?? null) === figure) return;
    watched.current?.observer.disconnect();
    watched.current = null;
    if (!figure) return;
    const observer = new ResizeObserver(look);
    observer.observe(figure);
    watched.current = { figure, observer };
  });
  useEffect(
    () => () => {
      watched.current?.observer.disconnect();
      watched.current = null;
    },
    [],
  );
  return useCallback((element) => {
    tile.current = element;
  }, []);
}

/** What a tile draws takes no key and no press while the dock is edited; its minus does. */
function still(tile: HTMLElement): () => void {
  const parts = [...tile.children].filter((part) => !part.matches(".dock-minus, .dock-cover"));
  for (const part of parts) part.toggleAttribute("inert", true);
  return () => {
    for (const part of parts) part.removeAttribute("inert");
  };
}

interface TileProps {
  id: number;
  core: DockWidgetsCore;
  /** What Narrator reads for the tile. */
  label: string;
  /** A press on the tile; left out, the tile only shows. */
  onPress?: () => void;
  /** The tile opens a panel above itself (`data-opener`, dock/opener.ts). */
  opener?: PanelOpener;
  /** The wheel over the tile, a step at a time. */
  onTurn?: (up: boolean) => void;
  children: ReactNode;
}

/**
 * One pinned widget: a 40 px glass pill; its menu has "Unpin from dock". On
 * a side edge it folds to a 44 px wide tile, its glyph over its figure
 * (DockWidgets.css), and what that leaves out is its tooltip.
 */
function Tile({ id, core, label, onPress, opener, onTurn, children }: TileProps) {
  const side = use(Side);
  const ref = useTight(side);
  const editing = useEditing();
  const name = use(TileName);
  const openMenu = (
    event: MouseEvent<HTMLElement> | KeyboardEvent<HTMLElement>,
    keyboard: boolean,
  ) => {
    event.preventDefault();
    event.stopPropagation();
    if (editing) return;
    void core.openMenu(id, anchorOf(event.currentTarget), keyboard);
  };
  const common = {
    className: "tile dock-w",
    "data-widget-id": id,
    "data-opener": opener,
    "aria-label": label,
    title: side && !editing ? label : undefined,
    onContextMenu: (event: MouseEvent<HTMLElement>) => {
      openMenu(event, false);
    },
    onWheel: ({ deltaY }: WheelEvent<HTMLElement>) => {
      if (deltaY !== 0 && !editing) onTurn?.(deltaY < 0);
    },
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => {
      if (
        event.key === "ContextMenu" ||
        (event.key === "F10" && event.shiftKey)
      )
        openMenu(event, true);
    },
  };
  if (editing) {
    // Nothing on it opens or plays; the cover takes the pointer.
    return (
      <div
        role="group"
        ref={(element) => {
          ref(element);
          return element ? still(element) : undefined;
        }}
        tabIndex={0}
        {...common}
        aria-label={name}
      >
        {children}
        <span className="dock-cover" aria-hidden="true" />
        <Minus
          name={name}
          onPress={() => {
            editing.takeOut({ type: "widget", id });
            editing.say(`${name}, taken out of the dock`);
          }}
        />
      </div>
    );
  }
  return onPress ? (
    <button type="button" ref={ref} {...common} onClick={onPress}>
      {children}
    </button>
  ) : (
    <div role="group" ref={ref} tabIndex={0} {...common}>
      {children}
    </div>
  );
}

interface KindProps {
  id: number;
  core: DockWidgetsCore;
  /** For tests and the design shots: the time now. */
  now?: number | undefined;
}

function CpuTile({ id, core }: KindProps) {
  const view = useReading(core.readCpu, false, either, undefined);
  const percent = view ? String(view.percent) : "";
  const { line } = sparkline(view?.history ?? [], 16);
  return (
    <Tile id={id} core={core} label={view ? `CPU ${percent}%` : "CPU"}>
      <Icon name="cpu" className="dock-w-icon" />
      <Figure value={percent} unit={view ? "%" : undefined} />
      <svg
        className="dock-w-spark"
        width="32"
        height="16"
        viewBox="0 0 100 16"
        preserveAspectRatio="none"
        aria-hidden="true"
      >
        <path d={line} />
      </svg>
    </Tile>
  );
}

function MemoryTile({ id, core }: KindProps) {
  const view = useReading(core.readMemory, 0, Math.max, undefined);
  const percent = view ? String(view.percent) : "";
  return (
    <Tile
      id={id}
      core={core}
      label={view ? `Memory ${percent}% in use` : "Memory"}
    >
      <Icon name="memory" className="dock-w-icon" />
      <Figure value={percent} unit={view ? "%" : undefined} />
      <span className="dock-w-label">RAM</span>
    </Tile>
  );
}

function StopwatchTile({ id, core, now: fixedNow }: KindProps) {
  const [watch, change] = useWatch(id, undefined);
  const on = watchRunning(watch);
  const now = useSecond(on, fixedNow);
  const time = dockClock(elapsed(watch, now));
  const lap =
    watch.laps.length > 0 ? `Lap ${String(watch.laps.length + 1)}` : null;
  return (
    <Tile
      id={id}
      core={core}
      label={`Stopwatch ${time}${lap ? `, ${lap}` : ""}. ${on ? "Pause" : "Start"}`}
      onPress={() => {
        const at = Date.now();
        change((was) =>
          watchRunning(was) ? pauseWatch(was, at) : startWatch(was, at),
        );
      }}
    >
      <span
        className="dock-w-dot"
        data-on={on ? "" : undefined}
        aria-hidden="true"
      />
      <Small icon="timer" />
      <Fit figure={time} short={[lengthText(Math.floor(elapsed(watch, now) / 60_000))]} />
      {lap && <span className="dock-w-label">{lap}</span>}
    </Tile>
  );
}

function FocusTile({ id, core, now: fixedNow }: KindProps) {
  const [stored, change] = useFocus(id, undefined);
  const now = useSecond(focusRunning(stored), fixedNow);
  const focus = settle(stored, now);
  const rest = left(focus, now);
  const whole = length(focus.phase, focus.round);
  const on = focusRunning(focus);
  // Figma 63:520: a 20 px ring, the part gone drawn in the accent.
  const radius = 8;
  const around = 2 * Math.PI * radius;
  const gone = Math.min(1, Math.max(0, 1 - rest / whole));
  const phase = focus.phase === "focus" ? "Focus" : "Break";
  return (
    <Tile
      id={id}
      core={core}
      label={`${phase} ${dockCountdown(rest)} left. ${on ? "Pause" : "Start"}`}
      onPress={() => {
        change((was, at) =>
          focusRunning(settle(was, at))
            ? pauseFocus(was, at)
            : startFocus(was, at),
        );
      }}
    >
      <svg
        className="dock-w-ring"
        width="20"
        height="20"
        viewBox="0 0 20 20"
        aria-hidden="true"
      >
        <circle className="dock-w-ring-track" cx="10" cy="10" r={radius} />
        <circle
          className="dock-w-ring-gone"
          cx="10"
          cy="10"
          r={radius}
          strokeDasharray={`${(around * gone).toFixed(2)} ${around.toFixed(2)}`}
          transform="rotate(-90 10 10)"
        />
      </svg>
      <Figure value={dockCountdown(rest)} />
    </Tile>
  );
}

function WeatherTile({ id, core, now: fixedNow }: KindProps) {
  const [place] = usePlace(id, core.local.searchCities);
  const reading = useWeather(core.weather, place);
  const now = useMinute(fixedNow);
  const say = place === null ? NO_PLACE : told(reading, now);
  const view = reading?.value ?? null;
  const hour = view ? current(view, now) : null;
  const look = hour ? sky(hour.symbol) : null;
  const shown =
    hour && view && typeof hour.temperature === "number"
      ? degrees(hour.temperature, view.fahrenheit)
      : "";
  return (
    <Tile
      id={id}
      core={core}
      label={labelled(
        !place
          ? "Weather"
          : hour && look
            ? `${place.name} ${shown}, ${look.words}`
            : `Weather in ${place.name}`,
        say,
      )}
    >
      <Icon name={look?.icon ?? "cloud"} />
      {shown && <Figure value={shown.replace("°", "")} unit="°" />}
      {!shown && say && <Small forms={[say.short, say.small ?? say.short]} />}
      {say && <span className="dock-w-label">{say.short}</span>}
    </Tile>
  );
}

function NowPlayingTile({ id, core }: KindProps) {
  const view = useListened(
    core.nowPlaying.read,
    core.nowPlaying.listen,
    undefined,
  );
  const playing = view?.playing ?? false;
  const canToggle = view?.controls.toggle ?? false;
  const art = view?.art ?? view?.appIcon ?? null;
  return (
    <Tile
      id={id}
      core={core}
      label={view ? `${view.title}, ${view.artist}` : "Nothing playing"}
    >
      {art ? (
        <img className="dock-w-art" src={art} alt="" width={20} height={20} />
      ) : (
        <Icon name="music" />
      )}
      <span className="dock-w-track" data-changing={view?.changing ? "" : undefined}>
        <span className="dock-w-title" dir="auto">
          {view ? view.title : "Nothing playing"}
        </span>
        {view?.artist && <span className="dock-w-artist" dir="auto">{view.artist}</span>}
      </span>
      {!(view && canToggle) && <Small forms={view ? [view.title, "Music"] : ["Music"]} />}
      {view && canToggle && (
        <button
          type="button"
          className="dock-w-play"
          aria-label={playing ? "Pause" : "Play"}
          onClick={(event) => {
            event.stopPropagation();
            core.nowPlaying.press("playPause");
          }}
        >
          <Icon name={playing ? "pause" : "play"} size={16} />
        </button>
      )}
    </Tile>
  );
}

function KindTile({
  widget,
  calendar,
  core,
  now,
}: {
  widget: PinnedWidget;
  calendar: CalendarView;
  core: DockWidgetsCore;
  now?: number | undefined;
}) {
  const props = { id: widget.id, core, now };
  if (isLocal(widget.kind)) {
    return (
      <LocalTile
        kind={widget.kind}
        id={widget.id}
        calendar={calendar}
        core={core.local}
        now={now}
        frame={(tile) => <Tile id={widget.id} core={core} {...tile} />}
      />
    );
  }
  if (isOnline(widget.kind)) {
    return (
      <Suspense fallback={null}>
        <OnlineTile
          kind={widget.kind}
          id={widget.id}
          calendar={calendar}
          core={core.online}
          now={now}
          frame={(tile) => <Tile id={widget.id} core={core} {...tile} />}
        />
      </Suspense>
    );
  }
  switch (widget.kind) {
    case "cpu":
      return <CpuTile {...props} />;
    case "memory":
      return <MemoryTile {...props} />;
    case "stopwatch":
      return <StopwatchTile {...props} />;
    case "focus":
      return <FocusTile {...props} />;
    case "weather":
      return <WeatherTile {...props} />;
    case "nowPlaying":
      return <NowPlayingTile {...props} />;
    case "date":
    case "weekNumber":
    case "analogClock":
    case "battery":
    case "keepAwake":
    case "recycleBin":
      return (
        <Suspense fallback={null}>
          <EarlyTile
            kind={widget.kind}
            calendar={calendar}
            core={core}
            now={now}
            frame={(tile) => <Tile id={widget.id} core={core} {...tile} />}
          />
        </Suspense>
      );
    case "nextEvent":
      return (
        <Suspense fallback={null}>
          <NextEventTile
            calendar={calendar}
            core={core.online}
            now={now}
            frame={(tile) => <Tile id={widget.id} core={core} {...tile} />}
          />
        </Suspense>
      );
    default:
      return null;
  }
}

type PinnedWidget = Pick<WidgetView, "id" | "kind">;

/** The pinned widgets, in pin order; the dock's layout puts the last ones behind the "+3" tile when tight. */
export function pinned(view: WidgetsView | null): PinnedWidget[] {
  if (!view) return [];
  // One waiting for room on the desktop keeps its tile: the dock has its own
  // room. One that is only in the dock is among those that aren't out there.
  const all: PinnedWidget[] = [...view.items, ...view.waiting, ...view.away];
  return view.dock.flatMap((id) => all.filter((item) => item.id === id));
}

/**
 * The widgets pinned to the dock (Figma's Size=Dock tiles, "In the dock at
 * 1440" 429:23293): the middle group, between the apps and the tray. Each
 * mirrors its desktop widget: the same city, the same timer. On a side edge
 * they follow the apps as small tiles, every one of them (Figma
 * 475:28721): a kind that says nothing of the small tile gets its glyph
 * over its figure, or its glyph alone, and none is left out. The last ones
 * go behind the "+3" tile when the dock is tight.
 */
const NONE: readonly number[] = [];

/** `dock` with widget `id` at place `to`. */
function movedTo(dock: readonly number[], id: number, to: number): number[] {
  const rest = dock.filter((one) => one !== id);
  rest.splice(to, 0, id);
  return rest;
}

/** A widget dragged in from Edit dock's panel, where it would land. */
function IncomingTile({ kind }: { kind: WidgetKind }) {
  return (
    <div className="tile dock-w dock-in" aria-hidden="true">
      <Suspense fallback={null}>
        <WidgetGlyph kind={kind} />
      </Suspense>
      <span className="dock-w-label">{nameOf(kind)}</span>
    </div>
  );
}

export function DockWidgets({
  core,
  side = false,
  behind = NONE,
  now,
}: {
  core: DockWidgetsCore;
  /** The dock stands on the left or right edge. */
  side?: boolean;
  /** The ones the dock has no room for, as its layout found (Apps.tsx). */
  behind?: readonly number[];
  now?: number;
}) {
  const [view, setView] = useState<WidgetsView | null>(null);
  useEffect(() => {
    let live = true;
    let stop: (() => void) | null = null;
    void core
      .onWidgets((next) => {
        if (live) setView(next);
      })
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      });
    void core.getWidgets().then((next) => {
      if (live) setView(next);
    });
    return () => {
      live = false;
      stop?.();
    };
  }, [core]);
  useEffect(() => {
    if (view) noteTakenOut(view.takenOut.map(({ id }) => id));
  }, [view]);
  const tiles = useMemo(() => pinned(view), [view]);
  const hidden = useMemo(() => tiles.filter(({ id }) => behind.includes(id)), [tiles, behind]);
  const editing = useEditing();
  const group = useRef<HTMLDivElement>(null);
  const named = useMemo(() => tiles.map(({ id, kind }) => ({ id, name: nameOf(kind) })), [tiles]);
  const move = useCallback((id: number, to: number) => {
    setView((now) => now && { ...now, dock: movedTo(now.dock, id, to) });
  }, []);
  const reduced = useReducedMotion();
  const drag = useWidgetDrag({ editing, list: group, vertical: side, reduced, widgets: named, move });
  const slots = useCallback(() => widgetSlots(group.current, side), [side]);
  const incoming = useIncoming({ editing, type: "widget", slots, vertical: side, list: view, onPlace: drag.carry });
  if (!view || (tiles.length === 0 && !incoming)) return null;
  const coming = incoming?.tile.type === "widget" ? incoming.tile.kind : null;
  // One of its kind in the dock already goes to the new place instead.
  const own = tiles.findLast(({ kind }) => kind === coming)?.id;
  const others = coming === null ? tiles : tiles.filter(({ id }) => id !== own);
  const place = incoming?.to ?? others.length;
  const tileOf = (widget: PinnedWidget) => (
    <Guard
      key={widget.id}
      what={`${widget.kind} tile`}
      again={view}
      instead={(retry) => (
        <Tile id={widget.id} core={core} label={`${nameOf(widget.kind)} couldn’t be shown. Try again`} onPress={retry}>
          <Icon name="alert-triangle" />
          <span className="dock-w-label">Try again</span>
        </Tile>
      )}
    >
      <TileName value={nameOf(widget.kind)}>
        <KindTile widget={widget} calendar={view.calendar} core={core} now={now} />
      </TileName>
    </Guard>
  );
  return (
    <Side value={side}>
      <div ref={group} className="dock-widgets" role="group" aria-label="Widgets" {...drag.handlers}>
        {others.slice(0, place).map(tileOf)}
        {coming !== null && <IncomingTile kind={coming} />}
        {others.slice(place).map(tileOf)}
        <MoreWidgets widgets={hidden} core={core} />
      </div>
      <span className="apps-status" role="status" aria-live="polite">
        {drag.announcement}
      </span>
    </Side>
  );
}
