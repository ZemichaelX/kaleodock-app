// What was played last, and for how long today (Recently played and its tile).
import { useWaits } from "../FirstWords";
import { useEffect, useState } from "react";
import type { NowPlayingView } from "../../ipc/bindings";
import type { LocalCore, Played, Stretch } from "./core";
import { usePlaying } from "./track";
import { useTick } from "./ticker";
import { DAY, HOUR, MINUTE, daysBetween, midnight } from "./when";

/** Read again when another track starts or stops, and every minute for the time of day. */
export function usePlayed(core: Pick<LocalCore, "readPlayed" | "playing">, fixed: Played | undefined, fixedNow: number | undefined): { played: Played | null; now: number } {
  const [played, setPlayed] = useState<Played | null>(null);
  const waits = useWaits();
  const view: NowPlayingView | null = usePlaying(core, fixed ? null : undefined);
  const now = useTick("minute", fixedNow);
  const { readPlayed } = core;
  useEffect(() => {
    if (fixed || !readPlayed) return undefined;
    let gone = false;
    void waits(readPlayed()).then((next) => {
      if (!gone) setPlayed(next);
    });
    return () => {
      gone = true;
    };
  }, [readPlayed, fixed, view?.title, view?.artist, view?.playing, now, waits]);
  return { played: fixed ?? played, now };
}

/** "20 min ago", "3h ago", "Yesterday", "5 days ago". */
export function agoText(at: number, now: number): string {
  const past = Math.max(0, now - at);
  if (past < MINUTE) return "Just now";
  if (past < HOUR) return `${String(Math.floor(past / MINUTE))} min ago`;
  const days = daysBetween(at, now);
  if (days === 0 || past < DAY / 2) return `${String(Math.floor(past / HOUR))}h ago`;
  return days === 1 ? "Yesterday" : `${String(days)} days ago`;
}

/** How much of `times` was today, in milliseconds. */
export function playedToday(times: readonly Stretch[], now: number): number {
  const from = midnight(now);
  return times.reduce((sum, one) => sum + Math.max(0, one.to - Math.max(from, one.from)), 0);
}
