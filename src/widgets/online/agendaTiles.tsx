import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";
import type { IconName } from "../../design/icons";
import { daysApart, isOver, nextEvent, untilWord, wordsFor } from "../agenda";
import { callOf, countOf, eventsOn, isOn, todayLine, weekAhead } from "./agendaDays";
import { calendarTold } from "./calendarState";
import { Figure, labelled } from "./tile";
import { useAgenda } from "./useAgenda";
import { plural } from "./words";
import type { Told } from "./words";
import type { TileProps } from "./tile";
import "./tiles.css";

/** Before there is a calendar, before it was read, and with nothing on it. */
const plain = (frame: TileProps["frame"], icon: IconName, label: string, words = "", say: Told | null = null): ReactNode =>
  frame({
    label: labelled(label, say),
    children: (
      <>
        <Icon name={icon} size={20} />
        {words !== "" && <span className="dock-w-label">{words}</span>}
        <Figure say={say} />
      </>
    ),
  });

export function TodayTile({ calendar, core, frame, now: fixed }: TileProps) {
  const { view, now, events, time } = useAgenda(core.meetings, calendar, fixed);
  const say = calendarTold(view, now);
  if (!view?.connected || !view.updatedMs) return plain(frame, "calendar", "Calendar, today", "", say);
  const first = eventsOn(events, now).find((event) => !isOver(event, now));
  if (!first) return plain(frame, "calendar", "Calendar, nothing else today", say ? "" : "Nothing else today", say);
  const line = todayLine(first, now, time);
  return frame({
    label: labelled(`Calendar, ${first.title}, ${line}`, say),
    children: (
      <>
        <Icon name="calendar" size={20} />
        <span className="kd-on-dock-two">
          <span className="dock-w-label kd-on-ink">{first.title}</span>
          <span className="dock-w-label">{line}</span>
        </span>
        <Figure say={say} />
      </>
    ),
  });
}

export function WeekAgendaTile({ calendar, core, frame, now: fixed }: TileProps) {
  const { view, now, events } = useAgenda(core.meetings, calendar, fixed);
  const say = calendarTold(view, now);
  if (!view?.connected || !view.updatedMs) return plain(frame, "calendar", "Week agenda", "", say);
  const count = countOf(weekAhead(events, now));
  const words = `${String(count)} ${plural(count, "event")}`;
  return frame({
    label: labelled(`Week agenda, ${words} this week`, say),
    children: (
      <>
        <Icon name="calendar" size={20} />
        <Figure value={words} unit="this week" say={say} />
      </>
    ),
  });
}

/** Next event (Figma 196:89): "22:15 Release notes", and the day when it isn't today. */
export function NextEventTile({ calendar, core, frame, now: fixed }: Omit<TileProps, "id">) {
  const { view, now, events, time, days } = useAgenda(core.meetings, calendar, fixed);
  if (view?.linkLeft === "unread")
    return plain(frame, "calendar-clock", "Next event, can’t read your calendar link", "Can’t read calendar");
  if (view && !view.connected) return plain(frame, "calendar-clock", "Next event, no calendar yet", "No calendar");
  const say = calendarTold(view, now);
  if (!view?.updatedMs) return plain(frame, "calendar-clock", "Next event", "", say);
  const event = nextEvent(events, now);
  if (!event) return plain(frame, "calendar-clock", "Next event, nothing this week", say ? "" : "Nothing this week", say);
  const when = event.startMs <= now ? "Now" : time(new Date(event.startMs));
  const apart = daysApart(now, event.startMs);
  const day = apart === 1 ? "Tomorrow" : days.short(event.startMs);
  const what = apart <= 0 ? event.title : `${day}, ${event.title}`;
  return frame({
    label: labelled(`Next event, ${when}, ${what}`, say),
    children: (
      <>
        <Icon name="calendar-clock" size={20} />
        <span className="dock-w-figure">{when}</span>
        <span className="dock-w-label kd-on-dock-event">{what}</span>
        <Figure say={say} />
      </>
    ),
  });
}

/** The call that is on or next; a press joins it. */
export function JoinTile({ calendar, core, frame, now: fixed }: TileProps) {
  const { view, now, events } = useAgenda(core.meetings, calendar, fixed);
  const say = calendarTold(view, now);
  if (!view?.connected || !view.updatedMs) return plain(frame, "video", "Join meeting", "", say);
  const call = callOf(events, now);
  const link = call?.link ?? null;
  if (!call || link === null) return plain(frame, "video", "Join meeting, no calls this week", "No calls", say);
  const words = isOn(call, now) ? "Join" : untilWord(wordsFor(calendar.locale, calendar.hour12), call, now);
  return frame({
    label: labelled(`Join ${call.title}, ${isOn(call, now) ? "on now" : words}`, say),
    onPress: () => {
      core.meetings.open(link);
    },
    children: (
      <>
        <Icon name="video" size={20} />
        <span className="dock-w-figure">{words}</span>
        <span className="dock-w-label kd-on-dock-story">{call.guests[0]?.name ?? call.title}</span>
        <Figure say={say} />
      </>
    ),
  });
}
