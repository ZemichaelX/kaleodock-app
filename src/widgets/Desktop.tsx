import "../design/allIcons";
import { useEffect, useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import { Guard, Later } from "../fault/Guard";
import { useAsked } from "../glass/asked";
import { NamesBehind, Panels, Patches } from "../glass/Covers";
import { frostAt, guardOf } from "../glass/place";
import type { CalendarView, WidgetView, WidgetsView } from "../ipc/bindings";
import type { WidgetsCore } from "../ipc/core";
import { useCoreValue } from "../ipc/useCoreValue";
import { AnalogClock } from "./AnalogClock";
import { BatteryWidget } from "./BatteryWidget";
import { CpuWidget } from "./CpuWidget";
import { DateWidget } from "./DateWidget";
import { KeepAwakeWidget } from "./KeepAwakeWidget";
import { StopwatchWidget } from "./StopwatchWidget";
import { WeatherWidget } from "./WeatherWidget";
import { prune as pruneFocus } from "./focus";
import { useKeyboardHere, useKeys } from "./keys";
import { noteTakenOut } from "./local/saved";
import { prune } from "./stopwatch";
import { prune as pruneWeather } from "./weather";
import { FocusWidget } from "./FocusWidget";
import { MemoryWidget } from "./MemoryWidget";
import { NextEventWidget } from "./NextEventWidget";
import { NowPlayingWidget } from "./NowPlayingWidget";
import { RecycleBinWidget } from "./RecycleBinWidget";
import { WeekNumber } from "./WeekNumber";
import { LocalFace, isLocal, pruneLocal, worksUnseen } from "./local/registry";
import { NotSaved } from "./NotSaved";
import { nameOf } from "./names";
import { whenNoFrameComes } from "./noFrames";
import { snap } from "./snap";
import { isOnline } from "./online/kinds";
import { OnlineFace, pruneOnline } from "./online/registry";
import "./styles.css";

/** One widget's face, by its kind. The library's previews draw it too. */
export function Widget({ item, calendar, core }: { item: WidgetView; calendar: CalendarView; core: WidgetsCore }) {
  if (isLocal(item.kind)) return <LocalFace kind={item.kind} id={item.id} size={item.size} calendar={calendar} core={core.local} />;
  if (isOnline(item.kind)) return <OnlineFace kind={item.kind} id={item.id} size={item.size} calendar={calendar} core={core.online} />;
  switch (item.kind) {
    case "date":
      return <DateWidget size={item.size} calendar={calendar} />;
    case "analogClock":
      return <AnalogClock size={item.size} calendar={calendar} />;
    case "weekNumber":
      return <WeekNumber size={item.size} calendar={calendar} />;
    case "memory":
      return <MemoryWidget size={item.size} locale={calendar.locale} read={core.readMemory} />;
    case "cpu":
      return <CpuWidget size={item.size} locale={calendar.locale} read={core.readCpu} />;
    case "battery":
      return (
        <BatteryWidget size={item.size} calendar={calendar} read={core.readBattery} openSaver={core.openBatterySaver} />
      );
    case "keepAwake":
      return <KeepAwakeWidget size={item.size} calendar={calendar} core={core.keepAwake} />;
    case "nowPlaying":
      return <NowPlayingWidget size={item.size} core={core.nowPlaying} />;
    case "recycleBin":
      return <RecycleBinWidget size={item.size} locale={calendar.locale} core={core.recycleBin} />;
    case "focus":
      return <FocusWidget id={item.id} size={item.size} calendar={calendar} onEnded={core.sessionEnded} />;
    case "weather":
      return <WeatherWidget id={item.id} size={item.size} calendar={calendar} core={core.weather} />;
    case "stopwatch":
      return <StopwatchWidget id={item.id} size={item.size} />;
    case "nextEvent":
      return <NextEventWidget size={item.size} calendar={calendar} core={core.agenda} />;
  }
}

/** What stands on a widget's glass when its face can't be drawn. The others go on. */
function CouldNotShow({ name, onRetry }: { name: string; onRetry: () => void }) {
  return (
    <div className="kd-fault">
      <span className="kd-w-label">{name}</span>
      <span className="kd-w-body kd-fault-words" role="status">
        This widget couldn’t be shown.
      </span>
      <button type="button" className="kd-wbtn kd-w-title" onClick={onRetry}>
        Try again
      </button>
    </div>
  );
}

/** How far a press moves before it is a drag, DIP. */
const DRAG_AFTER = 4;

interface Drag {
  id: number;
  pointer: number;
  startX: number;
  startY: number;
  dx: number;
  dy: number;
  moving: boolean;
}

/**
 * Whether another Scene came on between two views: a widget that was out is
 * put away now, or one that was put away is out.
 */
function sceneSwitched(before: WidgetsView, after: WidgetsView): boolean {
  const both = (out: WidgetsView, away: WidgetsView) =>
    // One that was only in the dock comes out alone.
    out.items.some(({ id }) => away.away.some((other) => other.id === id) && !away.dock.includes(id));
  return both(before, after) || both(after, before);
}

/** What lies behind a widget is told from its own corner. */
const ownCorner = () => 0;

/**
 * The desktop widgets' page (src-tauri/src/widgets.rs): every widget at its
 * place over the work area. A widget is moved by dragging it anywhere on
 * its face, lines up with one it comes beside (snap.ts), and has its menu on a right-click. F6 brings the keyboard
 * (keys.ts).
 */
export function Desktop({ core }: { core: WidgetsCore }) {
  const view = useCoreValue(core.getWidgets, core.onWidgets);
  const unsaved = useCoreValue(core.getUnsaved, core.onUnsaved);
  const asked = useAsked();
  const [drag, setDrag] = useState<Drag | null>(null);
  // Where a dropped widget is drawn until the core's new layout arrives
  // (any view after the one it was dropped on), so it never jumps back for
  // a frame.
  const [dropped, setDropped] = useState<{ id: number; x: number; y: number; on: WidgetsView } | null>(null);
  const told = useRef(false);
  const stopClock = useRef<(() => void) | null>(null);
  const desktop = useRef<HTMLDivElement>(null);
  const keys = useKeys(core);
  useKeyboardHere(desktop, core, view !== null);
  // The widgets of a Scene that just came on arrive one after the other
  // (widgets.css). Not at the start, and not one the user adds.
  const [seen, setSeen] = useState(view);
  const [arriving, setArriving] = useState<readonly number[]>([]);
  if (view !== seen) {
    setSeen(view);
    if (view && seen && sceneSwitched(seen, view)) setArriving(view.items.map((item) => item.id));
  }

  useEffect(() => {
    if (view) noteTakenOut(view.takenOut.map((item) => item.id));
  }, [view]);

  // A removed Stopwatch forgets its time, so a new one starts at zero.
  useEffect(() => {
    if (view?.forget) {
      // One waiting for room or put away with another Scene keeps what it
      // had, and so does one held back or taken out of the dock.
      const saved = [...view.items, ...view.waiting, ...view.away, ...view.takenOut];
      pruneLocal(saved);
      pruneOnline(saved, view.held);
      prune(saved.filter((item) => item.kind === "stopwatch").map((item) => item.id));
      pruneFocus(saved.filter((item) => item.kind === "focus").map((item) => item.id));
      pruneWeather(saved.filter((item) => item.kind === "weather").map((item) => item.id));
    }
  }, [view]);

  useEffect(() => {
    if (!view || told.current) return undefined;
    let second = 0;
    const first = requestAnimationFrame(() => {
      second = requestAnimationFrame(() => {
        if (told.current) return;
        told.current = true;
        stopClock.current?.();
        void core.drawn(false);
      });
    });
    return () => {
      cancelAnimationFrame(first);
      cancelAnimationFrame(second);
    };
  }, [view, core]);
  // By the clock where no frame comes: the widgets are in the page by then,
  // and without this word their window never shows. A new view doesn't put
  // it off.
  const out = view !== null;
  useEffect(() => {
    if (!out || told.current) return undefined;
    const stop = whenNoFrameComes(() => {
      told.current = true;
      void core.drawn(true);
    });
    stopClock.current = stop;
    return stop;
  }, [out, core]);

  if (!view) return null;

  const down = (item: WidgetView, event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    const on = event.target instanceof Element ? event.target : null;
    // A drag in a text field selects its text.
    if (on?.closest("input, textarea")) return;
    // Chromium sends the click to whatever holds the pointer, so a button's
    // press is only taken over once it turns into a drag.
    if (!on?.closest("button")) event.currentTarget.setPointerCapture(event.pointerId);
    setDrag({ id: item.id, pointer: event.pointerId, startX: event.clientX, startY: event.clientY, dx: 0, dy: 0, moving: false });
  };

  const move = (item: WidgetView, event: ReactPointerEvent<HTMLDivElement>) => {
    if (drag?.pointer !== event.pointerId) return;
    const dx = event.clientX - drag.startX;
    const dy = event.clientY - drag.startY;
    const moving = drag.moving || Math.hypot(dx, dy) >= DRAG_AFTER;
    if (moving && !drag.moving) {
      // Dropped, it must not arrive a second time.
      setArriving(arriving.filter((id) => id !== drag.id));
      event.currentTarget.setPointerCapture(event.pointerId);
      void core.dragging(true);
    }
    // Beside another widget it is drawn where it will be dropped: a gap away
    // and level with it (KD-338).
    const to = snap(item, { x: item.x + dx, y: item.y + dy }, view.items, { x: window.innerWidth, y: window.innerHeight });
    setDrag({ ...drag, dx: to.x - item.x, dy: to.y - item.y, moving });
  };

  const up = (item: WidgetView, event: ReactPointerEvent<HTMLDivElement>) => {
    if (drag?.pointer !== event.pointerId) return;
    setDrag(null);
    if (!drag.moving) return;
    const x = Math.round(item.x + drag.dx);
    const y = Math.round(item.y + drag.dy);
    setDropped({ id: item.id, x, y, on: view });
    void core.move(item.id, x, y);
  };

  const cancel = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (drag?.pointer !== event.pointerId) return;
    setDrag(null);
    if (drag.moving) void core.dragging(false);
  };

  return (
    <div className="kd-desktop" ref={desktop}>
      {view.items.map((item) => {
        const place = dropped?.id === item.id && dropped.on === view ? dropped : item;
        const turn = arriving.indexOf(item.id);
        const dragging = drag?.id === item.id && drag.moving ? drag : null;
        return (
          <div
            key={item.id}
            className="kd-widget kd-glass kd-glass-drop"
            data-size={item.size}
            data-tone={item.look ? (item.look.dark ? "dark" : "light") : undefined}
            data-guarded={item.look?.guard ? "" : undefined}
            data-help={item.look?.help ? "" : undefined}
            data-patched={item.look?.help ? "" : undefined}
            data-panels={asked && item.look?.help ? "" : undefined}
            data-named={item.look?.names?.length ? "" : undefined}
            data-dragging={dragging ? "" : undefined}
            data-arriving={turn >= 0 ? "" : undefined}
            data-widget={item.id}
            role="group"
            tabIndex={-1}
            aria-label={`${nameOf(item.kind)} widget`}
            style={{
              ...frostAt(place.x + (dragging?.dx ?? 0), place.y + (dragging?.dy ?? 0)),
              ...guardOf(item.look),
              left: place.x,
              top: place.y,
              animationDelay: turn >= 0 ? `calc(${String(turn)} * var(--kd-dur-scene-widget-stagger))` : undefined,
              transform: dragging ? `translate(${String(dragging.dx)}px, ${String(dragging.dy)}px)` : undefined,
            }}
            onPointerDown={(event) => {
              down(item, event);
            }}
            onPointerMove={(event) => {
              move(item, event);
            }}
            onPointerUp={(event) => {
              up(item, event);
            }}
            onPointerCancel={cancel}
            onLostPointerCapture={cancel}
            onContextMenu={(event) => {
              event.preventDefault();
              void core.openMenu(item.id, false);
            }}
            onKeyDownCapture={keys.onKeyDownCapture}
            onKeyDown={(event) => {
              keys.onKeyDown(item.id, event);
            }}
          >
            <NotSaved id={item.id} unsaved={unsaved}>
              <Guard
                what={`${item.kind} widget ${item.size}`}
                again={view}
                instead={(retry) => <CouldNotShow name={nameOf(item.kind)} onRetry={retry} />}
              >
                <Widget item={item} calendar={view.calendar} core={core} />
              </Guard>
            </NotSaved>
            {item.look?.names?.length ? <NamesBehind names={item.look.names} from={ownCorner} /> : null}
            {item.look?.help ? asked ? <Panels alone={item.look.alone} /> : <Patches alone={item.look.alone} /> : null}
          </div>
        );
      })}
      {[...view.waiting, ...view.away].map((item) =>
        // Waiting for room or put away with another Scene, it isn't drawn,
        // but its alarms still ring.
        isLocal(item.kind) && worksUnseen(item.kind) ? (
          <div key={item.id} hidden>
            <Guard what={`${item.kind} unseen`} again={view} instead={(retry, times) => <Later retry={retry} times={times} />}>
              <Widget item={{ ...item, x: 0, y: 0 }} calendar={view.calendar} core={core} />
            </Guard>
          </div>
        ) : null,
      )}
    </div>
  );
}
