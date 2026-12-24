import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";
import type { IconName } from "../../design/icons";
import type { AgendaView } from "../../ipc/bindings";
import { daysApart, isOver, nextEvent, untilWord, wordsFor } from "../agenda";
import { callOf, countOf, eventsOn, isOn, todayLine, weekAhead } from "./agendaDays";
import { Fit, Small } from "../../dock/Small";
import { calendarTold } from "./calendarState";
import { Beside, Figure, TileIcon, labelled } from "./tile";
import { useAgenda } from "./useAgenda";
import { plural } from "./words";
import type { Told } from "./words";
import type { TileProps } from "./tile";
import "./tiles.css";

/**
 * Before there is a calendar, before it was read, and with nothing on it.
 * `short` is for a small tile without room for the words.
 */
const plain = (
  frame: TileProps["frame"],
  icon: IconName,
  label: string,
  words = "",
  short = "",
  say: Told | null = null,
): ReactNode =>
  frame({
    label: labelled(label, say),
    children: (
      <>
        <TileIcon name={icon} />
        {words !== "" && <span className="dock-w-label">{words}</span>}
        {words === "" ? (
          <Figure say={say} />
        ) : (
          <>
            <Small forms={[words, short]} />
            <Beside say={say} />
          </>
        )}
      </>
    ),
  });

/** Before there is a calendar the four tiles say the same; null once there is one. */
const without = (frame: TileProps["frame"], icon: IconName, name: string, view: AgendaView | null): ReactNode => {
  if (view?.linkLeft === "unread") return plain(frame, icon, `${name}, can’t read your calendar link`, "Can’t read calendar", "Can’t read");
  return view && !view.connected ? plain(frame, icon, `${name}, no calendar yet`, "No calendar yet", "None") : null;
};

const dayCount = (days: number) => `${String(days)} ${plural(days, "day")}`;

export function TodayTile({ calendar, core, frame, now: fixed }: TileProps) {
  const { view, now, events, time } = useAgenda(core.meetings, calendar, fixed);
  const say = calendarTold(view, now);
  const none = without(frame, "calendar", "Calendar", view);
  if (none) return none;
  if (!view?.updatedMs) return plain(frame, "calendar", "Calendar, today", "", "", say);
  const first = eventsOn(events, now).find((event) => !isOver(event, now));
  if (!first) return plain(frame, "calendar", "Calendar, nothing else today", say ? "" : "Nothing else today", "None", say);
  const line = todayLine(first, now, time);
  return frame({
    label: labelled(`Calendar, ${first.title}, ${line}`, say),
    children: (
      <>
        <Icon name="calendar" size={20} />
        <span className="kd-on-dock-two">
          <span className="dock-w-label kd-on-ink" dir="auto">{first.title}</span>
          <span className="dock-w-label">{line}</span>
        </span>
        <Small forms={[first.allDay ? "All day" : isOn(first, now) ? "Now" : time(new Date(first.startMs))]} />
        <Beside say={say} />
      </>
    ),
  });
}

export function WeekAgendaTile({ calendar, core, frame, now: fixed }: TileProps) {
  const { view, now, events } = useAgenda(core.meetings, calendar, fixed);
  const say = calendarTold(view, now);
  const none = without(frame, "calendar", "Week agenda", view);
  if (none) return none;
  if (!view?.updatedMs) return plain(frame, "calendar", "Week agenda", "", "", say);
  const count = countOf(weekAhead(events, now));
  const words = `${String(count)} ${plural(count, "event")}`;
  return frame({
    label: labelled(`Week agenda, ${words} this week`, say),
    children: (
      <>
        <TileIcon name="calendar" />
        <Figure value={words} short={[String(count)]} unit="this week" say={say} />
      </>
    ),
  });
}

/** Next event (Figma 196:89): "22:15 Release notes", and the day when it isn't today. */
export function NextEventTile({ calendar, core, frame, now: fixed }: Omit<TileProps, "id">) {
  const { view, now, events, time, days } = useAgenda(core.meetings, calendar, fixed);
  const none = without(frame, "calendar-clock", "Next event", view);
  if (none) return none;
  const say = calendarTold(view, now);
  if (!view?.updatedMs) return plain(frame, "calendar-clock", "Next event", "", "", say);
  const event = nextEvent(events, now);
  if (!event) return plain(frame, "calendar-clock", "Next event, nothing this week", say ? "" : "Nothing this week", "None", say);
  const apart = daysApart(now, event.startMs);
  const day = apart === 1 ? "Tomorrow" : days.short(event.startMs);
  const when = event.allDay ? (apart <= 0 ? "Today" : day) : event.startMs <= now ? "Now" : time(new Date(event.startMs));
  // An all-day event has its day where the time stands.
  const before = apart <= 0 || event.allDay ? "" : `${day}, `;
  return frame({
    label: labelled(`Next event, ${when}, ${before}${event.title}`, say),
    children: (
      <>
        <TileIcon name="calendar-clock" />
        {/* A small tile has no room for the title, but says which day the time is on. */}
        <Fit figure={when} small={apart <= 0 ? [when] : [...(event.allDay ? [when] : [`${days.short(event.startMs)} ${when}`, days.short(event.startMs)]), dayCount(apart)]} />
        <span className="dock-w-label kd-on-dock-event" dir="auto">
          {before !== "" && <bdi>{before}</bdi>}
          {event.title}
        </span>
        <Beside say={say} />
      </>
    ),
  });
}

/** The call that is on or next; a press joins it. */
export function JoinTile({ calendar, core, frame, now: fixed }: TileProps) {
  const { view, now, events, days } = useAgenda(core.meetings, calendar, fixed);
  const say = calendarTold(view, now);
  const none = without(frame, "video", "Join meeting", view);
  if (none) return none;
  if (!view?.updatedMs) return plain(frame, "video", "Join meeting", "", "", say);
  const call = callOf(events, now);
  const link = call?.link ?? null;
  if (!call || link === null) return plain(frame, "video", "Join meeting, no calls this week", "No calls", "None", say);
  const apart = daysApart(now, call.startMs);
  // "Tomorrow" is wider than a small tile, and so are most weekdays.
  const short = apart > 0 ? [...(apart > 1 ? [days.short(call.startMs)] : []), dayCount(apart)] : [];
  const words = isOn(call, now) ? "Join" : untilWord(wordsFor(calendar.locale, calendar.hour12), call, now);
  return frame({
    label: labelled(`Join ${call.title}, ${isOn(call, now) ? "on now" : words}`, say),
    onPress: () => {
      core.meetings.open(link);
    },
    children: (
      <>
        <TileIcon name="video" accent />
        <Fit className={words === "Join" ? "kd-on-dock-word" : ""} figure={words} short={short} />
        <span className="dock-w-label kd-on-dock-story" dir="auto">{call.guests[0]?.name ?? call.title}</span>
        <Beside say={say} />
      </>
    ),
  });
}
