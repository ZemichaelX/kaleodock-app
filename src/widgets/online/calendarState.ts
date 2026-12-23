// How the user's calendar stands: what its widgets and tiles say when it
// can't be read, or what they show is old.
import { useEffect, useMemo, useState } from "react";
import type { AgendaView } from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import { CLOCK_MOVED } from "../useMinute";
import type { Reading } from "./core";
import { stale, told } from "./words";
import type { Told } from "./words";

const HALF_HOUR = 30 * 60_000;

/** The calendar as the other online widgets have their readings. */
function readingOf(view: AgendaView): Reading<true> {
  const read = (view.updatedMs ?? 0) > 0;
  return {
    value: read ? true : null,
    updatedMs: view.updatedMs,
    health: view.health ?? (view.failed ? "offline" : read ? "good" : "waiting"),
    nextMs: view.nextMs ?? 0,
    clockWrong: view.clockWrong ?? false,
  };
}

/** Read every 15 minutes, so its events are old only after half an hour. */
const isOld = (view: AgendaView, now: number) => Math.abs(now - (view.updatedMs ?? 0)) >= HALF_HOUR;

/** "Offline, 2 h old", or null while there is nothing to say. Short enough for S. */
export function calendarOld(view: AgendaView, now: number): string | null {
  const reading = readingOf(view);
  if (reading.clockWrong) return stale(reading, now);
  if (reading.health === "missing") return "Link stopped working";
  return isOld(view, now) ? stale(reading, now) : null;
}

/** The same for a dock tile. */
export function calendarTold(view: AgendaView | null, now: number): Told | null {
  if (!view?.connected) return null;
  const reading = readingOf(view);
  if (reading.health === "missing" && !reading.clockWrong) return { short: "Check link", long: "its link stopped working" };
  return reading.value === null || reading.clockWrong || isOld(view, now) ? told(reading, now) : null;
}

/** The link stopped working before anything was read through it: the widget asks for it again. */
export const linkGone = (view: AgendaView): boolean => {
  const { value, health } = readingOf(view);
  return view.connected && value === null && health === "missing";
};

/** What a calendar widget says before there is anything to show. */
export function calendarWait(view: AgendaView): string {
  const { health, clockWrong } = readingOf(view);
  switch (health) {
    case "offline":
      return clockWrong ? "Set this PC’s clock right to reach your calendar." : "Calendar not reached. Trying again soon.";
    case "missing":
    case "signedOut":
      return "This calendar link stopped working. Paste it again.";
    case "limited":
    case "refused":
      return "The calendar’s server had a problem. Trying again soon.";
    default:
      return "Reading the calendar";
  }
}

/** The calendar as the core has it; asked for again when the PC's clock was put right. */
export function useCalendar(
  read: () => Promise<AgendaView | null>,
  listen: (listener: (view: AgendaView | null) => void) => Promise<() => void>,
): AgendaView | null {
  const [asked, setAsked] = useState(0);
  useEffect(() => {
    const again = () => {
      setAsked((count) => count + 1);
    };
    window.addEventListener(CLOCK_MOVED, again);
    return () => {
      window.removeEventListener(CLOCK_MOVED, again);
    };
  }, []);
  // A new question for each time the clock moved.
  const ask = useMemo(() => (asked === 0 ? read : () => read()), [asked, read]);
  return useCoreValue(ask, listen);
}
