import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "../design/Icon";
import type { AgendaView, DockAppInfo, TrayView } from "../ipc/bindings";
import { useCoreValue } from "../ipc/useCoreValue";
import type { AgendaEvent } from "../widgets/agenda";
import { eventsOf, islandEvent, nextChange } from "../widgets/agenda";
import { shortTimeFormatter } from "../tray/clock";
import { lengthText } from "./length";

// The Island's other live states (Figma "Island 2.0" Level=Compact): the
// battery charging and an app launched, which show for a few seconds, and
// Do Not Disturb, which stays while it is on. All of them come from events
// the core already sends every page (the tray, the apps); nothing polls.

/** How long the transient states show (docs/island-2.md, section 2). */
export const CHARGING_MS = 6000;
export const LAUNCHED_MS = 2500;

export interface Charge {
  percent: number;
  /** Null until Windows knows the rate (a few seconds after plug-in). */
  minutesToFull: number | null;
  /** When it was plugged in (Date.now() ms). */
  at: number;
}

export interface Launch {
  key: string;
  name: string;
  /** The app's icon, a `data:` URL, once read. */
  icon: string | null;
  at: number;
}

export interface IslandSourcesCore {
  tray: {
    read: () => Promise<TrayView | null>;
    listen: (listener: (tray: TrayView | null) => void) => Promise<() => void>;
  };
  apps: {
    read: () => Promise<DockAppInfo[]>;
    listen: (listener: (apps: DockAppInfo[]) => void) => Promise<() => void>;
    /** One app's icon, a `data:` URL, or null. */
    icon: (key: string) => Promise<string | null>;
    /**
     * Heard each time the core has made icons. The app list comes before
     * an app's icon is made, so `icon` asked as the app opens can find
     * none yet: the launch message then takes the icon from here.
     */
    onIcons?: (
      listener: (icons: readonly { key: string; url: string }[]) => void,
    ) => Promise<() => void>;
  };
  minutesToFull: () => Promise<number | null>;
  agenda: IslandAgendaCore;
  /**
   * When Do Not Disturb ends by itself, ms since 1970, where Kaleo knows:
   * set until a time, a meeting's end, the end of quiet hours. Null when
   * the user or Windows switched it. Heard whenever it changes.
   */
  quietUntil?: {
    read: () => Promise<number | null>;
    listen: (listener: (until: number | null) => void) => Promise<() => void>;
  };
}

/**
 * A value that shows for `ms`, then goes. The last one is kept, so its
 * content can stay drawn while it fades out.
 */
function useTransient<T>(ms: number) {
  const [state, setState] = useState<{ now: T | null; last: T | null }>({
    now: null,
    last: null,
  });
  const timer = useRef(0);
  const show = useCallback(
    (value: T) => {
      window.clearTimeout(timer.current);
      setState({ now: value, last: value });
      timer.current = window.setTimeout(() => {
        setState((was) => ({ now: null, last: was.last }));
      }, ms);
    },
    [ms],
  );
  /** Changes the value showing (an icon or a time read late), not one gone. */
  const update = useCallback((change: (value: T) => T) => {
    setState((was) =>
      was.now === null ? was : { now: change(was.now), last: change(was.now) },
    );
  }, []);
  useEffect(
    () => () => {
      window.clearTimeout(timer.current);
    },
    [],
  );
  return { now: state.now, last: state.last, show, update };
}

/**
 * Subscribes `listener` to `listen` and gives it `read`'s first answer,
 * unless an event came first: the event is newer, and a late answer must
 * not put an old state back (a plug-in would then never be seen).
 */
function useFeed<T>(
  read: () => Promise<T>,
  listen: (listener: (value: T) => void) => Promise<() => void>,
  listener: (value: T) => void,
) {
  useEffect(() => {
    let live = true;
    let heard = false;
    let stop: (() => void) | null = null;
    void listen((value) => {
      heard = true;
      if (live) listener(value);
    }).then((unlisten) => {
      if (live) stop = unlisten;
      else unlisten();
    });
    void read().then((value) => {
      if (live && !heard) listener(value);
    });
    return () => {
      live = false;
      stop?.();
    };
  }, [read, listen, listener]);
}

/** The apps with a window open, by key. */
function running(apps: readonly DockAppInfo[]): Map<string, DockAppInfo> {
  return new Map(
    apps.filter((app) => app.windows.length > 0).map((app) => [app.key, app]),
  );
}

/**
 * The tray (battery, Do Not Disturb, the clock's format), a plug-in shown
 * for 6 s and an app's first window shown for 2.5 s. The first reading of
 * each is where they start from: nothing shows for what was already so.
 */
export function useSources(core: IslandSourcesCore) {
  const [tray, setTray] = useState<TrayView | null>(null);
  const charge = useTransient<Charge>(CHARGING_MS);
  const launch = useTransient<Launch>(LAUNCHED_MS);
  const plugged = useRef<boolean | null>(null);
  const open = useRef<Map<string, DockAppInfo> | null>(null);
  const { show: showCharge, update: updateCharge } = charge;
  const { show: showLaunch, update: updateLaunch } = launch;

  const onTray = useCallback(
    (next: TrayView | null) => {
      setTray(next);
      const battery = next?.battery ?? null;
      const was = plugged.current;
      plugged.current = battery ? battery.plugged : null;
      if (battery?.plugged && was === false) {
        showCharge({
          percent: battery.percent,
          minutesToFull: null,
          at: Date.now(),
        });
        void core
          .minutesToFull()
          .then((minutes) => {
            updateCharge((value) => ({ ...value, minutesToFull: minutes }));
          })
          .catch(() => undefined);
      }
    },
    [core, showCharge, updateCharge],
  );

  const onApps = useCallback(
    (apps: DockAppInfo[]) => {
      const now = running(apps);
      const was = open.current;
      open.current = now;
      if (was === null) return;
      const started = [...now.values()]
        .filter((app) => !was.has(app.key) && !app.cameBack)
        .at(-1);
      if (!started) return;
      showLaunch({
        key: started.key,
        name: started.name,
        icon: null,
        at: Date.now(),
      });
      void core.apps
        .icon(started.key)
        .then((icon) => {
          // This answer can come after the icons' own word (below): it
          // only fills an empty place. A late "none" must not take away
          // an icon that is there, nor a late copy swap it.
          updateLaunch((value) =>
            value.key === started.key && !value.icon && icon
              ? { ...value, icon }
              : value,
          );
        })
        .catch(() => undefined);
    },
    [core, showLaunch, updateLaunch],
  );

  useFeed(core.tray.read, core.tray.listen, onTray);
  useFeed(core.apps.read, core.apps.listen, onApps);

  // An app opened for the first time since the dock started has no icon
  // made when its window is told: the ask above found none, and the
  // message kept the plain glyph for all its 2.5 s (KD-387). The icon is
  // taken as soon as the core says it is there.
  const onIcons = core.apps.onIcons;
  useEffect(() => {
    if (!onIcons) return undefined;
    let live = true;
    let stop: (() => void) | null = null;
    void onIcons((icons) => {
      if (!live) return;
      updateLaunch((value) => {
        if (value.icon) return value;
        const made = icons.find((icon) => icon.key === value.key);
        return made ? { ...value, icon: made.url } : value;
      });
    })
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      })
      .catch(() => undefined);
    return () => {
      live = false;
      stop?.();
    };
  }, [onIcons, updateLaunch]);

  const quiet = tray?.quiet?.on === true && !tray.quiet.pending;
  const quietUntil = useQuietUntil(core.quietUntil, quiet);
  return { tray, charge, launch, quiet, quietUntil };
}

const nothing = () => Promise.resolve(null);
const unheard = () => Promise.resolve(() => undefined);

/**
 * The end of Do Not Disturb, while it is on and has one that is still
 * ahead (KD-262: the Island said "Until you turn it off" through a
 * timed half hour, a meeting and quiet hours). Asked when it goes on,
 * heard when the end changes, and dropped by one timer at the end itself:
 * nothing ticks.
 */
function useQuietUntil(source: IslandSourcesCore["quietUntil"], quiet: boolean): number | null {
  const [until, setUntil] = useState<number | null>(null);
  const read = quiet && source ? source.read : nothing;
  const listen = quiet && source ? source.listen : unheard;
  // An end that has passed is no end: Windows may be slow to switch off.
  const take = useCallback((value: number | null) => {
    setUntil(value !== null && value > Date.now() ? value : null);
  }, []);
  useFeed(read, listen, take);
  const ahead = quiet ? until : null;
  useEffect(() => {
    if (ahead === null) return undefined;
    const timer = window.setTimeout(
      () => {
        setUntil((now) => (now === ahead ? null : now));
      },
      Math.max(0, ahead - Date.now()),
    );
    return () => {
      window.clearTimeout(timer);
    };
  }, [ahead]);
  return ahead;
}

/** "Until 21:49" in the user's clock format, or that it has no end. */
export function quietCaption(until: number | null, tray: TrayView | null): string {
  if (until === null || !tray) return "Until you turn it off";
  return `Until ${shortTimeFormatter(tray.clock)(new Date(until))}`;
}

/** "Full at 23:10" in the user's clock format, or "Charging" while Windows doesn't know. */
export function chargeCaption(charge: Charge, tray: TrayView | null): string {
  if (charge.minutesToFull === null || !tray) return "Charging";
  const full = new Date(charge.at + charge.minutesToFull * 60_000);
  return `Full at ${shortTimeFormatter(tray.clock)(full)}`;
}

export function ChargingContent({
  charge,
  tray,
}: {
  charge: Charge;
  tray: TrayView | null;
}) {
  return (
    <>
      <span className="island-badge">
        <Icon name="battery-charging" size={20} />
      </span>
      <span className="island-text">
        <span className="island-title island-figure">{`${String(charge.percent)}%`}</span>
        <span className="island-caption">{chargeCaption(charge, tray)}</span>
      </span>
    </>
  );
}

export function LaunchedContent({ launch }: { launch: Launch }) {
  return (
    <>
      <span className="island-badge">
        {launch.icon ? (
          <img
            className="island-app-icon"
            src={launch.icon}
            alt=""
            draggable={false}
          />
        ) : (
          <Icon name="monitor" size={20} />
        )}
      </span>
      <span className="island-text">
        <span className="island-title island-clamp">{launch.name}</span>
        <span className="island-caption">Launched</span>
      </span>
    </>
  );
}

export function QuietContent({ until, tray }: { until: number | null; tray: TrayView | null }) {
  return (
    <>
      <span className="island-badge">
        <Icon name="bell-off" size={20} />
      </span>
      <span className="island-text">
        <span className="island-title">Do not disturb</span>
        <span className="island-caption">{quietCaption(until, tray)}</span>
      </span>
    </>
  );
}

/** What the Island asks of the calendar (src-tauri/src/calendar.rs). */
export interface IslandAgendaCore {
  read: () => Promise<AgendaView | null>;
  listen: (listener: (view: AgendaView | null) => void) => Promise<() => void>;
  /**
   * "Next event on the Island", the user's switch in Settings. Missing
   * where there is no switch: the next event shows.
   */
  shown?: NextEventSwitch;
}

/** The switch as the Island reads it: on or off, and when it changes. */
export interface NextEventSwitch {
  read: () => Promise<boolean | null>;
  listen: (hear: (on: boolean | null) => void) => Promise<() => void>;
}

/**
 * Whether the next event may show. Until the switch has answered it may
 * not: an event the user turned off never shows for a moment at start.
 */
function useEventShown(shown: NextEventSwitch | undefined): boolean {
  const [on, setOn] = useState<boolean>(shown === undefined);
  useEffect(() => {
    if (!shown) return undefined;
    let gone = false;
    let heard = false;
    let stop: (() => void) | undefined;
    void shown
      .listen((next) => {
        heard = true;
        if (!gone) setOn(next === true);
      })
      .then((unlisten) => {
        if (gone) unlisten();
        else stop = unlisten;
      });
    void shown.read().then((next) => {
      // What was heard since the ask is the newer.
      if (!gone && !heard) setOn(next === true);
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, [shown]);
  return on;
}

/**
 * The longest one wait for a coming event. A timer counts the PC's steady
 * time, not its clock: when the clock is put forward, or the PC sleeps
 * through the wait, one long timer ends that much late and the event
 * shows late or not at all. So the wait is taken in looks of a minute
 * each. A look only reads the clock; nothing is drawn until an event is
 * due.
 */
export const LOOK_MS = 60_000;

/**
 * The Island's Next event (docs/island-2.md, section 2): from 30 minutes
 * before an event until 5 minutes after it starts. One timer waits for
 * the next change: the next minute while one shows, else the moment the
 * next event comes within 30 minutes, looked for once a minute so a
 * clock that jumps is caught within the minute. Nothing runs without a
 * calendar, with no event ahead, or with "Next event on the Island"
 * switched off in Settings.
 */
export function useNextEvent(core: IslandAgendaCore, fixedNow?: number) {
  const view = useCoreValue(core.read, core.listen);
  const on = useEventShown(core.shown);
  const [now, setNow] = useState(() => fixedNow ?? Date.now());
  // Switched off, there are no events for the Island: none shows and no
  // timer waits for one.
  const events = useMemo(() => (on ? eventsOf(view) : []), [view, on]);
  useEffect(() => {
    if (fixedNow !== undefined) return undefined;
    let timer: number | undefined;
    /** Whether an event showed at the last look; `null` before the first. */
    let showed: boolean | null = null;
    const plan = () => {
      const at = Date.now();
      const shows = islandEvent(events, at) !== null;
      // Drawn again only when one shows or has just stopped showing: a
      // look that finds nothing due changes nothing.
      if (shows || showed !== false) setNow(at);
      showed = shows;
      const next = nextChange(events, at);
      if (next !== null) timer = window.setTimeout(plan, Math.min(next - at + 50, LOOK_MS));
    };
    timer = window.setTimeout(plan, 0);
    return () => {
      window.clearTimeout(timer);
    };
  }, [events, fixedNow]);
  const at = fixedNow ?? now;
  const event = islandEvent(events, at);
  // The last one stays drawn while it fades out.
  const [last, setLast] = useState<AgendaEvent | null>(null);
  if (event && event !== last) setLast(event);
  return { now: at, event, last: event ?? last };
}

/** "In 30 min, 22:00" ("In 1h 14m, 22:00" from an hour), or "Now, 22:00" for its first 5 minutes. */
export function eventCaption(event: AgendaEvent, now: number, tray: TrayView | null): string {
  const time = shortTimeFormatter(tray?.clock ?? { locale: "en-GB", hour12: false, seconds: false })(new Date(event.startMs));
  if (event.startMs <= now) return `Now, ${time}`;
  return `In ${lengthText(Math.ceil((event.startMs - now) / 60_000))}, ${time}`;
}

export function EventContent({ event, caption }: { event: AgendaEvent | null; caption: string }) {
  return (
    <>
      <span className="island-badge">
        <Icon name="calendar-clock" size={20} />
      </span>
      <span className="island-text">
        <span className="island-title island-clamp">{event?.title ?? ""}</span>
        <span className="island-caption island-figure">{caption}</span>
      </span>
    </>
  );
}
