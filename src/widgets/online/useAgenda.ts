import { useMemo } from "react";
import type { AgendaView, CalendarView } from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import type { AgendaCore } from "../NextEventWidget";
import { eventsOf, wordsFor } from "../agenda";
import { useMinute } from "../useMinute";
import { dayWords } from "./agendaDays";

/** The user's events, and the words for their times. */
export function useAgenda(core: Pick<AgendaCore, "read" | "listen">, calendar: Pick<CalendarView, "locale" | "hour12">, fixed: number | undefined) {
  const view: AgendaView | null = useCoreValue(core.read, core.listen);
  const now = useMinute(fixed);
  const events = useMemo(() => eventsOf(view), [view]);
  const time = useMemo(() => wordsFor(calendar.locale, calendar.hour12).time, [calendar.locale, calendar.hour12]);
  const days = useMemo(() => dayWords(calendar.locale), [calendar.locale]);
  return { view, now, events, time, days };
}
