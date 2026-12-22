import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";
import type { IconName } from "../../design/icons";
import { isOver, untilWord, wordsFor } from "../agenda";
import { useAgenda } from "./AgendaFrame";
import { callOf, countOf, eventsOn, isOn, weekAhead } from "./agendaDays";
import { plural } from "./StreakWidget";
import { todayLine } from "./TodayWidget";
import { Figure } from "./tiles";
import type { TileProps } from "./tiles";

/** Before there is a calendar, and before it was read. */
const plain = (frame: TileProps["frame"], icon: IconName, label: string, words = ""): ReactNode =>
  frame({
    label,
    children: (
      <>
        <Icon name={icon} size={20} />
        {words !== "" && <span className="dock-w-label">{words}</span>}
      </>
    ),
  });

export function TodayTile({ calendar, core, frame, now: fixed }: TileProps) {
  const { view, now, events, time } = useAgenda(core.meetings, calendar, fixed);
  if (!view?.connected || !view.updatedMs) return plain(frame, "calendar", "Calendar, today");
  const first = eventsOn(events, now).find((event) => !isOver(event, now));
  if (!first) return plain(frame, "calendar", "Calendar, nothing else today", "Nothing else today");
  const line = todayLine(first, now, time);
  return frame({
    label: `Calendar, ${first.title}, ${line}`,
    children: (
      <>
        <Icon name="calendar" size={20} />
        <span className="kd-on-dock-two">
          <span className="dock-w-label kd-on-ink">{first.title}</span>
          <span className="dock-w-label">{line}</span>
        </span>
      </>
    ),
  });
}

export function WeekAgendaTile({ calendar, core, frame, now: fixed }: TileProps) {
  const { view, now, events } = useAgenda(core.meetings, calendar, fixed);
  if (!view?.connected || !view.updatedMs) return plain(frame, "calendar", "Week agenda");
  const count = countOf(weekAhead(events, now));
  const words = `${String(count)} ${plural(count, "event")}`;
  return frame({
    label: `Week agenda, ${words} this week`,
    children: (
      <>
        <Icon name="calendar" size={20} />
        <Figure value={words} unit="this week" />
      </>
    ),
  });
}

/** The call that is on or next; a press joins it. */
export function JoinTile({ calendar, core, frame, now: fixed }: TileProps) {
  const { view, now, events } = useAgenda(core.meetings, calendar, fixed);
  if (!view?.connected || !view.updatedMs) return plain(frame, "video", "Join meeting");
  const call = callOf(events, now);
  const link = call?.link ?? null;
  if (!call || link === null) return plain(frame, "video", "Join meeting, no calls this week", "No calls");
  const words = isOn(call, now) ? "Join" : untilWord(wordsFor(calendar.locale, calendar.hour12), call, now);
  return frame({
    label: `Join ${call.title}, ${isOn(call, now) ? "on now" : words}`,
    onPress: () => {
      core.meetings.open(link);
    },
    children: (
      <>
        <Icon name="video" size={20} />
        <span className="dock-w-figure">{words}</span>
        <span className="dock-w-label kd-on-dock-story">{call.guests[0]?.name ?? call.title}</span>
      </>
    ),
  });
}
