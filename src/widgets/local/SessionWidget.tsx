import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Games, LocalCore } from "./core";
import type { BreakAfter } from "./games";
import { clockOf, lastSession, lengthOf, nextAfter, sessionStore, sinceDay, useGames, weekOf } from "./games";
import { OpenApp } from "./OpenAppButton";
import { ChipButton, Head, Ring, Well } from "./parts";
import { useStore } from "./store";
import { useUnread } from "./unread";
import { UnreadWords } from "./UnreadFace";
import { HOUR, MINUTE, daysBetween, spanText, timeText, weekday } from "./when";

interface SessionWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "games" | "unread" | "apps">;
  /** For tests and the design shots. */
  unread?: boolean;
  games?: Games;
  after?: BreakAfter;
  now?: number;
}

const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** The highest bar. */
const TALL = 72;

/**
 * Session timer (Figma 247:20881): how long the game that is open has been
 * played, a time for a break, and the week. Without a game it shows the
 * last session.
 */
export function SessionWidget({ id, size, calendar, core, games: fixed, unread: fixedUnread, after: fixedAfter, now: fixedNow }: SessionWidgetProps) {
  const { games, now } = useGames(core, fixed, fixedNow);
  const unread = useUnread(core, "games", games, fixedUnread);
  const [choice, change] = useStore(sessionStore, id, fixedAfter);
  const session = lastSession(games, now);
  const title = session && !session.on ? "Last session" : "Session";

  if (!session) {
    return (
      <div className="kl" data-size={size}>
        <Head icon={size === "M" ? "gamepad" : "timer"} title={title} />
        {unread ? <UnreadWords list="games" size={size} /> : games ? (
          <>
            <span className="kd-w-label kl-say">{size === "S" ? "Counts from when you open a game." : "Open a game and its time shows up here. The times stay on this PC."}</span>
            <span className="kl-foot">
              <OpenApp core={core.apps} wanted="store" short={size === "S"} />
            </span>
          </>
        ) : null}
      </div>
    );
  }

  const played = session.to - session.from;
  const time = (at: number) => timeText(calendar, at);
  const since = daysBetween(session.from, now) === 0 ? time(session.from) : `${weekday(calendar.locale, session.from, "short")} ${time(session.from)}`;
  const ended = daysBetween(session.to, now) === 0 ? `ended ${time(session.to)}` : sinceDay(calendar.locale, session.to, now).toLowerCase();
  const words = session.on ? `since ${since}` : ended;

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="timer" title={title} />
        <span className="kd-w-display-l kl-digits">{clockOf(played)}</span>
        <span className="kl-foot kl-game-since kd-w-label">
          {`${session.name}, ${words}`.length > 36 ? (
            <span className="kl-stack kl-gap-0">
              <span className="kl-cut">{session.name}</span>
              <span>{capital(words)}</span>
            </span>
          ) : (
            <span className="kl-two">{`${session.name}, ${words}`}</span>
          )}
        </span>
      </div>
    );
  }

  const after = choice.after * MINUTE;
  const over = session.on && played >= after;
  const chip = (
    <ChipButton
      icon="timer"
      accent={over}
      label={`${over ? "Time for a break" : session.on ? `Break at ${time(session.from + after)}` : `Break after ${lengthOf(after)}`}. Change to ${lengthOf(nextAfter(choice).after * MINUTE)}`}
      onClick={() => {
        change(nextAfter);
      }}
    >
      {over ? `Break, ${lengthOf(after)} is up` : session.on ? `Break at ${time(session.from + after)}` : `Break after ${lengthOf(after)}`}
    </ChipButton>
  );

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="gamepad" title={title} />
        <span className="kl-beside kl-session-m">
          <Ring px={88} stroke={9} share={session.on ? played / after : 0}>
            <span className="kl-session-dial">
              <span className={played >= 10 * HOUR ? "kd-w-display-s kl-digits" : "kd-w-display-m kl-digits"}>{clockOf(played)}</span>
              {session.on ? <span className="kd-w-caption">{`of ${lengthOf(after)}`}</span> : null}
            </span>
          </Ring>
          <span className="kl-stack kl-gap-4">
            <span className="kd-w-title kl-cut">{session.name}</span>
            <span className="kd-w-label kl-cut">{session.on ? `Playing since ${since}` : capital(words)}</span>
            {chip}
          </span>
        </span>
      </div>
    );
  }

  const week = weekOf(games, now, calendar.firstDay);
  const most = Math.max(...week.days.map((day) => day.played), MINUTE);
  return (
    <div className="kl" data-size="L">
      <Head icon="timer" title={title}>
        {chip}
      </Head>
      <span className="kl-body">
        <span className="kl-stack">
          <span className="kd-w-display-xl kl-digits">{spanText(played)}</span>
          <span className="kd-w-label kl-ago">
            <span className="kl-cut">{`${session.name},`}</span>
            <span>{` ${words}`}</span>
          </span>
        </span>
        {unread ? (
          <UnreadWords list="games" size="L" />
        ) : (
          <>
            <span className="kl-session-wells">
              <Well>
                <span className="kd-w-label">Longest</span>
                <span className="kd-w-display-s kl-cut">{week.longest ? `${lengthOf(week.longest.to - week.longest.from)}, ${weekday(calendar.locale, week.longest.from, "short")}` : "–"}</span>
              </Well>
              <Well>
                <span className="kd-w-label">Average</span>
                <span className="kd-w-display-s kl-cut">{week.longest ? lengthOf(week.average) : "–"}</span>
              </Well>
            </span>
            <span className="kd-w-label">{`This week, ${lengthOf(week.played)}`}</span>
            <span className="kl-week-bars" role="list" aria-label="Played each day">
              {week.days.map((day) => (
                <span key={day.from} role="listitem" aria-label={`${weekday(calendar.locale, day.from)}, ${lengthOf(day.played)}`} title={lengthOf(day.played)}>
                  <span className="kl-week-bar" data-today={day.today ? "" : undefined} style={{ height: Math.max(2, Math.round((day.played / most) * TALL)) }} />
                  <span className="kd-w-caption" aria-hidden="true">
                    {weekday(calendar.locale, day.from, "short")}
                  </span>
                </span>
              ))}
            </span>
          </>
        )}
      </span>
    </div>
  );
}
