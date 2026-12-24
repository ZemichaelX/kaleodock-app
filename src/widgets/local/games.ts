// The games on this PC and the times played, for Game library, Session
// timer and their tiles.
import { useEffect, useState } from "react";
import type { Game, GameArt, Games, GameSession, GameStore, LocalCore } from "./core";
import type { Store } from "./store";
import { useTick } from "./ticker";
import { DAY, HOUR, MINUTE, dayMonth, daysBetween, midnight, spanText } from "./when";

/** How often the library is read again for new games, while it can be seen. */
const AGAIN = 5 * MINUTE;

/** Read again when a game starts or ends, and now and then for new ones. */
export function useGames(core: Pick<LocalCore, "games">, fixed: Games | undefined, fixedNow: number | undefined): { games: Games | null; now: number } {
  const [games, setGames] = useState<Games | null>(null);
  const now = useTick("minute", fixedNow);
  const turn = Math.floor(now / AGAIN);
  const from = core.games;
  useEffect(() => {
    if (fixed || !from) return undefined;
    let gone = false;
    let stop: (() => void) | undefined;
    void from
      .listen((next) => {
        if (!gone) setGames(next);
      })
      .then((unlisten) => {
        if (gone) unlisten();
        else stop = unlisten;
      });
    return () => {
      gone = true;
      stop?.();
    };
  }, [from, fixed]);
  useEffect(() => {
    if (fixed || !from) return undefined;
    let gone = false;
    void from.read().then((next) => {
      if (!gone) setGames(next);
    });
    return () => {
      gone = true;
    };
  }, [from, fixed, turn]);
  return { games: fixed ?? games, now };
}

/** Pictures already read; a game that is still coming may get one later. */
const pictures = new Map<string, GameArt>();

export function useArt(core: Pick<LocalCore, "games">, id: string | undefined): GameArt | null {
  const [art, setArt] = useState<{ id: string; art: GameArt | null } | null>(null);
  const from = core.games;
  useEffect(() => {
    if (id === undefined || !from || pictures.has(id)) return undefined;
    let gone = false;
    void from.art(id).then((read) => {
      if (read) pictures.set(id, read);
      if (!gone) setArt({ id, art: read });
    });
    return () => {
      gone = true;
    };
  }, [from, id]);
  if (id === undefined) return null;
  return pictures.get(id) ?? (art?.id === id ? art.art : null);
}

/** For tests. */
export function forgetPictures(): void {
  pictures.clear();
}

/** How long a start may take before the button comes back. */
const STARTING = 20_000;

/** Starts a game, and says so until it runs. */
export function useStart(core: Pick<LocalCore, "games">, playing: string | null): [string | null, (id: string) => void] {
  const [asked, setAsked] = useState<string | null>(null);
  useEffect(() => {
    if (asked === null) return undefined;
    const timer = window.setTimeout(() => {
      setAsked(null);
    }, STARTING);
    return () => {
      window.clearTimeout(timer);
    };
  }, [asked]);
  return [
    asked === playing ? null : asked,
    (id) => {
      core.games?.start(id);
      if (id !== playing) setAsked(id);
    },
  ];
}

export const STORES: Readonly<Record<GameStore, string | null>> = { steam: "Steam", epic: "Epic Games", gog: "GOG Galaxy", xbox: "Xbox", other: null };

export interface Shown extends GameSession {
  /** It runs. */
  on: boolean;
}

/** The session that runs, up to now, or the last one. */
export function lastSession(games: Games | null, now: number): Shown | null {
  const last = games?.sessions.at(-1);
  if (!games || !last) return null;
  const on = games.playing === last.id;
  return { ...last, on, to: on ? Math.max(now, last.to) : last.to };
}

/** The sessions, the one that runs up to now. */
function upToNow(games: Games, now: number): GameSession[] {
  const last = lastSession(games, now);
  return last ? [...games.sessions.slice(0, -1), last] : [];
}

const within = (one: GameSession, from: number, to: number) => Math.max(0, Math.min(one.to, to) - Math.max(one.from, from));

/** "1:17", as a clock that began when the game did. */
export function clockOf(ms: number): string {
  const minutes = Math.floor(Math.max(0, ms) / MINUTE);
  return `${String(Math.floor(minutes / 60))}:${String(minutes % 60).padStart(2, "0")}`;
}

/** "57 min", "2h 5m". */
export const lengthOf = (ms: number): string => (ms < HOUR ? `${String(Math.floor(ms / MINUTE))} min` : spanText(ms));

export interface Week {
  /** Seven days from the week's first. */
  days: { from: number; played: number; today: boolean }[];
  played: number;
  longest: GameSession | null;
  average: number;
}

/** The calendar's week `now` is in; `firstDay` is Windows' (0 is Monday). */
export function weekOf(games: Games | null, now: number, firstDay: number): Week {
  const past = (new Date(now).getDay() + 6 - firstDay + 7) % 7;
  const [start, end] = [midnight(now, -past), midnight(now, 7 - past)];
  const sessions = games ? upToNow(games, now).filter((one) => within(one, start, end) > 0) : [];
  const days = Array.from({ length: 7 }, (_, day) => {
    const from = midnight(start, day);
    const to = midnight(start, day + 1);
    return { from, played: sessions.reduce((sum, one) => sum + within(one, from, to), 0), today: day === past };
  });
  const length = (one: GameSession) => one.to - one.from;
  const longest = sessions.reduce<GameSession | null>((most, one) => (most && length(most) >= length(one) ? most : one), null);
  return {
    days,
    played: days.reduce((sum, day) => sum + day.played, 0),
    longest,
    average: sessions.length > 0 ? sessions.reduce((sum, one) => sum + length(one), 0) / sessions.length : 0,
  };
}

/** How long `id` was played today. */
export function todayOf(games: Games, id: string, now: number): number {
  const from = midnight(now);
  return upToNow(games, now)
    .filter((one) => one.id === id)
    .reduce((sum, one) => sum + within(one, from, now), 0);
}

/** "Yesterday", "2 days ago", "Last week", "3 weeks ago", "14 Sept". */
export function sinceDay(locale: string, at: number, now: number): string {
  const days = daysBetween(at, now);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  if (days < 7) return `${String(days)} days ago`;
  if (days < 14) return "Last week";
  return now - at < 60 * DAY ? `${String(Math.floor(days / 7))} weeks ago` : dayMonth(locale, at);
}

/** What stands under a game's name. */
export function gameWords(locale: string, games: Games, game: Game, now: number, starting: boolean, unread = false): string {
  if (starting) return "Starting";
  const today = todayOf(games, game.id, now);
  const time = today >= MINUTE ? `${lengthOf(today)} today` : "";
  if (games.playing === game.id) return time === "" ? "Playing now" : `Playing now, ${time}`;
  if (game.installing) return "Installing";
  if (time !== "") return time;
  // Without the list (unread.ts) nobody knows whether it was.
  if (game.played === null && unread) return "Can't read its time";
  return game.played === null ? "Not played yet" : sinceDay(locale, game.played, now);
}

/** A session timer's own setting: a break after so many minutes. */
export interface BreakAfter {
  after: number;
}

const AFTER = [60, 90, 120, 180] as const;

export const sessionStore: Store<BreakAfter> = {
  prefix: "kd.session",
  fresh: () => ({ after: 120 }),
  read: (value) => {
    const after = (value as Partial<BreakAfter> | null)?.after;
    return AFTER.some((one) => one === after) ? (value as BreakAfter) : null;
  },
};

/** The next of the four lengths. */
export const nextAfter = ({ after }: BreakAfter): BreakAfter => ({ after: AFTER.find((one) => one > after) ?? AFTER[0] });
