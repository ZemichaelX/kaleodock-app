// Do not disturb and when it ends (the widget and its tile).
import type { AgendaView, CalendarView } from "../../ipc/bindings";
import { useReading } from "../useReading";
import type { LocalCore, Quiet, Stretch } from "./core";
import { useTick } from "./ticker";
import { useAsked } from "./useAsked";
import { useHeard } from "./useHeard";
import { momentsOf, wallAt } from "../../zone/moments";
import { DAY, HOUR, MINUTE, midnight, timeText } from "./when";

const nothing = () => Promise.resolve(null);
const both = () => null;
/** "Until morning". */
const MORNING = 7;

export interface QuietState {
  quiet: Quiet | null;
  /** When it began and ends, while it is on and has an end. */
  until: Stretch | null;
  now: number;
  set: (on: boolean) => void;
  /** On until then; the one it has already switches it off. */
  setUntil: (to: number, wall?: number) => void;
}

export interface FixedQuiet {
  quiet: Quiet | null;
  until: Stretch | null;
}

/** The switch, shared with the Control Center, and its end, which the core keeps. */
export function useQuiet(core: Pick<LocalCore, "quiet" | "readQuietUntil" | "setQuietUntil">, fixed: FixedQuiet | undefined, fixedNow: number | undefined): QuietState {
  const quiet = useHeard(core.quiet, fixed?.quiet);
  const [read, ask] = useAsked(useReading(quiet?.on && core.readQuietUntil ? core.readQuietUntil : nothing, null, both, fixed));
  const now = useTick("minute", fixedNow);
  const until = quiet?.on && read?.until && read.until.to > now ? read.until : null;
  const set = (on: boolean) => {
    if (quiet?.pending) return;
    core.quiet?.set(on);
    ask({ until: null });
  };
  return {
    quiet,
    until,
    now,
    set,
    setUntil: (to, wall) => {
      if (quiet?.pending) return;
      if (until?.to === to) {
        set(false);
        return;
      }
      core.setQuietUntil?.(to, wall);
      ask({ until: { from: until?.from ?? Date.now(), to } });
    },
  };
}

/** The next 07:00, and what the clock shows then: it is the morning where the PC is. */
export function morning(now: number): { at: number; wall: number } {
  const on = (days: number) => {
    const wall = wallAt(midnight(now, days) + 12 * HOUR);
    const seven = wall - (wall % DAY) + MORNING * HOUR;
    return { at: momentsOf(seven)[0] ?? seven, wall: seven };
  };
  const today = on(0);
  return today.at > now ? today : on(1);
}

/** The event that is on and ends first, if it has at least a minute left. */
export function eventNow(view: AgendaView | null, now: number): { title: string; end: number } | null {
  const on = (view?.events ?? []).flatMap(({ title, startMs, endMs, allDay }) =>
    !allDay && startMs !== null && endMs !== null && startMs <= now && endMs - now >= MINUTE ? [{ title, end: endMs }] : [],
  );
  return on.reduce<{ title: string; end: number } | null>((first, one) => (first && first.end <= one.end ? first : one), null);
}

/** "Until 22:00", "On", "Off". */
export function quietText(calendar: CalendarView, { quiet, until }: Pick<QuietState, "quiet" | "until">): string {
  // Not asked yet is not "off" (KD-249).
  if (!quiet || quiet.pending) return "Waiting";
  if (!quiet.on) return "Off";
  return until ? `Until ${timeText(calendar, until.to)}` : "On";
}

/** "24 min left", "8h 20m left". */
export function quietLeft(until: Stretch, now: number): string {
  const minutes = Math.max(1, Math.ceil((until.to - now) / MINUTE));
  return minutes < 60 ? `${String(minutes)} min left` : `${String(Math.floor(minutes / 60))}h${minutes % 60 === 0 ? "" : ` ${String(minutes % 60)}m`} left`;
}
