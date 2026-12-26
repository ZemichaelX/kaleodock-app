// The Island steps aside for windows (KD-419, docs/island-and-music.md).
//
// With the setting on Automatic and a window under it, the Island stays
// away and comes only when something calls it: a song that starts, a timer
// that starts or is about to end, an event that is near or begins, Do Not
// Disturb coming on. Each call lasts a few seconds. Charging, a launched
// app and "Timer done" pass by as they always did. Brought by hand (the
// pointer at the top edge, F6, the pointer on it) it shows everything, as
// with nothing under it.
//
// This file is the rule alone: which of the lasting states show now, and
// when that next changes. Island.tsx feeds it and draws the answer.

/** The setting: Settings, Dock, "Island". */
export type IslandMode = "automatic" | "always" | "off";

/** A song that starts, changes or goes on after a pause. */
export const SONG_MS = 4000;
/** A timer that starts. */
export const TIMER_START_MS = 4000;
/** A timer shows from this long before its end until it is over. */
export const TIMER_END_MS = 10_000;
/** How long before an event it is called the first time, and for how long. */
export const EVENT_AHEAD_MS = 5 * 60_000;
export const EVENT_AHEAD_FOR_MS = 4000;
/** An event that begins. */
export const EVENT_START_MS = 10_000;
/** Do Not Disturb coming on. */
export const QUIET_MS = 4000;
/**
 * The longest that a message ("Charging", "opened just now", "Timer done")
 * passes by: a call that comes during one starts when it is over.
 */
export const MESSAGE_MS = 10_000;
/** Brought by hand, it goes this long after the pointer has left it. */
export const LEAVE_MS = 300;

/** What sounds or runs now, as far as a call goes by it. */
export interface Heard {
  /**
   * The song that plays ([`songOf`]), or null while nothing plays. A cover
   * that comes later, or the same song read again, is the same song.
   */
  song: string | null;
  /** The timer that ticks: which one, or null while none does. */
  timer: string | null;
  /** Do Not Disturb is on. */
  quiet: boolean;
}

/** When each was last called (ms), or null: with a message in its place, when that is over. */
export interface Calls {
  song: number | null;
  timer: number | null;
  quiet: number | null;
}

export const NO_CALLS: Calls = { song: null, timer: null, quiet: null };
export const NOTHING_HEARD: Heard = { song: null, timer: null, quiet: false };

/** What plays, as far as a call goes by it. */
export interface Playing {
  title: string;
  artist: string;
  playing: boolean;
  /**
   * The core's own count of songs (KD-420): it goes up only when another
   * song is shown, never for other words or a later cover of the same one.
   * Missing from a core that does not count yet.
   */
  song?: number;
  /** Next or Previous was pressed in Kaleo and the song has not changed yet (KD-420). */
  changing?: boolean;
}

/** Whether a press on Next or Previous was taken and its song is still to come. */
export const isChanging = (view: Playing | null): boolean => view?.changing === true;

/**
 * The song as a call goes by it: null unless it plays and has a name. By
 * the core's count where it gives one, so that the Island and the check
 * that songs are shown right (KD-420) mean the same by "another song"; else
 * by its words.
 */
export function songOf(view: Playing | null): string | null {
  if (!view?.playing || (view.title === "" && view.artist === "")) return null;
  return view.song === undefined ? `${view.title}\n${view.artist}` : `#${String(view.song)}`;
}

/**
 * The calls after what is heard went from `was` to `now` at `at`: a song
 * that was not playing a moment ago (a start, another song, on after a
 * pause), a timer that was not ticking, Do Not Disturb that was off. What
 * stopped keeps its last call: it has nothing to show anyway.
 *
 * `freeAt`: when the message that shows now is over, or null while none
 * does. A call that comes under it has its whole time after it.
 */
export function heard(calls: Calls, was: Heard, now: Heard, at: number, freeAt: number | null = null): Calls {
  const from = Math.max(at, Math.min(freeAt ?? at, at + MESSAGE_MS));
  const song = now.song !== null && now.song !== was.song ? from : calls.song;
  const timer = now.timer !== null && now.timer !== was.timer ? from : calls.timer;
  const quiet = now.quiet && !was.quiet ? from : calls.quiet;
  if (song === calls.song && timer === calls.timer && quiet === calls.quiet) return calls;
  return { song, timer, quiet };
}

/** No message shows at `at` (one was dismissed early): what waited for its end starts now. */
export function freed(calls: Calls, at: number): Calls {
  const by = (from: number | null) => (from === null ? null : Math.min(from, at));
  const next = { song: by(calls.song), timer: by(calls.timer), quiet: by(calls.quiet) };
  const same = next.song === calls.song && next.timer === calls.timer && next.quiet === calls.quiet;
  return same ? calls : next;
}

/** What a call is measured against that is not a call itself. */
export interface Times {
  /** When the ticking timer ends (ms), or null. */
  timerEndsAt: number | null;
  /** When the next event starts (ms), or null. */
  eventStartsAt: number | null;
}

/** Which of the lasting states show under a window. */
export interface Shows {
  music: boolean;
  timer: boolean;
  event: boolean;
  quiet: boolean;
}

export const ALL: Shows = { music: true, timer: true, event: true, quiet: true };
export const NONE: Shows = { music: false, timer: false, event: false, quiet: false };

const within = (from: number | null, length: number, now: number) =>
  from !== null && now >= from && now < from + length;

/** A call holds until its time is over, also while the message before it still shows. */
const calledSince = (from: number | null, length: number, now: number) =>
  from !== null && now >= from - MESSAGE_MS && now < from + length;

/** Which lasting states are called at `now`, with a window under the Island. */
export function called(calls: Calls, times: Times, now: number): Shows {
  const { timerEndsAt: ends, eventStartsAt: starts } = times;
  return {
    music: calledSince(calls.song, SONG_MS, now),
    timer: calledSince(calls.timer, TIMER_START_MS, now) || (ends !== null && now >= ends - TIMER_END_MS),
    event:
      starts !== null &&
      (within(starts - EVENT_AHEAD_MS, EVENT_AHEAD_FOR_MS, now) || within(starts, EVENT_START_MS, now)),
    quiet: calledSince(calls.quiet, QUIET_MS, now),
  };
}

/**
 * The next moment after `now` at which [`called`] may answer otherwise, or
 * null where nothing is ahead: the page looks again then, and not before.
 * A timer's end is one of them: with the Island away or off the page is
 * hidden, and must still say in time that the timer has ended.
 */
export function nextTurn(calls: Calls, times: Times, now: number): number | null {
  const { timerEndsAt: ends, eventStartsAt: starts } = times;
  const turns = [
    calls.song === null ? null : calls.song + SONG_MS,
    calls.timer === null ? null : calls.timer + TIMER_START_MS,
    calls.quiet === null ? null : calls.quiet + QUIET_MS,
    ends === null ? null : ends - TIMER_END_MS,
    ends,
    starts === null ? null : starts - EVENT_AHEAD_MS,
    starts === null ? null : starts - EVENT_AHEAD_MS + EVENT_AHEAD_FOR_MS,
    starts,
    starts === null ? null : starts + EVENT_START_MS,
  ];
  let next: number | null = null;
  for (const turn of turns) if (turn !== null && turn > now && (next === null || turn < next)) next = turn;
  return next;
}

/** What the app says of the Island's place (`IslandWay`). */
export interface Way {
  mode: IslandMode;
  /**
   * A window of another app is under the compact Island. null: not known
   * yet, which counts as one: the Island never shows over a window and
   * then goes.
   */
  covered: boolean | null;
  /** Brought by hand from outside the page: the top edge, a dock on the top edge, F6. */
  called: boolean;
}

/** Before the app has said anything: as it always was. */
export const OPEN_WAY: Way = { mode: "always", covered: false, called: false };

/**
 * An app that says where the Island may be has not answered yet: nothing
 * that was live before the page shows, so it is never over a window for the
 * moment that takes.
 */
export const UNSAID_WAY: Way = { mode: "automatic", covered: null, called: false };

/**
 * Which lasting states show: all of them with nothing under the Island,
 * on Always, or while it is held by hand (`held`: brought from outside, or
 * the pointer or the keyboard is on it); none on Off; else the called ones.
 */
export function shows(way: Way, held: boolean, calls: Calls, times: Times, now: number): Shows {
  if (way.mode === "off") return NONE;
  if (way.mode === "always" || way.covered === false || way.called || held) return ALL;
  return called(calls, times, now);
}
