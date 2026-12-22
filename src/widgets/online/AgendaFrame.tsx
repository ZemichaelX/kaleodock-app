import { useCallback, useMemo, useState } from "react";
import type { ReactNode } from "react";
import type { IconName } from "../../design/icons";
import { Icon } from "../../design/Icon";
import type { AgendaView, CalendarView, WidgetSize } from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import { AddCalendar, LinkForm, useMinute } from "../NextEventWidget";
import type { AgendaCore } from "../NextEventWidget";
import { eventsOf, wordsFor } from "../agenda";
import type { AgendaEvent } from "../agenda";
import { dayWords, oldness } from "./agendaDays";
import type { DayWords } from "./agendaDays";
import { Head, Quiet } from "./parts";

/** The user's calendar (Next event's core), and the way into a call. */
export interface MeetingsCore extends AgendaCore {
  open: (link: string) => void;
}

export interface AgendaProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: MeetingsCore;
  /** For tests and the design shots. */
  now?: number | undefined;
}

export interface AgendaReady {
  events: AgendaEvent[];
  now: number;
  time: (date: Date) => string;
  days: DayWords;
  /** "Offline, 2 h old", while the calendar can't be read. */
  old: string | null;
  /** The heading: a press opens the calendar's link. */
  head: (children?: ReactNode) => ReactNode;
  change: () => void;
}

export function useAgenda(core: Pick<AgendaCore, "read" | "listen">, calendar: Pick<CalendarView, "locale" | "hour12">, fixed: number | undefined) {
  const view: AgendaView | null = useCoreValue(core.read, core.listen);
  const now = useMinute(fixed);
  const events = useMemo(() => eventsOf(view), [view]);
  const time = useMemo(() => wordsFor(calendar.locale, calendar.hour12).time, [calendar.locale, calendar.hour12]);
  const days = useMemo(() => dayWords(calendar.locale), [calendar.locale]);
  return { view, now, events, time, days };
}

/**
 * What the calendar widgets share: the events, Figma's State=Add calendar
 * before there is a link, the link's form behind the heading, and what to
 * say before the first reading.
 */
export function AgendaFrame({
  size,
  calendar,
  core,
  now: fixed,
  icon,
  label,
  name,
  children,
}: AgendaProps & {
  icon: IconName;
  label: string;
  /** For Narrator. */
  name: string;
  children: (ready: AgendaReady) => ReactNode;
}) {
  const { view, now, events, time, days } = useAgenda(core, calendar, fixed);
  const [form, setForm] = useState<string | null>(null);
  const done = useCallback(() => {
    setForm(null);
  }, []);
  const change = () => {
    setForm("");
  };

  if (form !== null) {
    return (
      <div className="kd-agenda" data-size={size}>
        <LinkForm core={core} size={size} first={form} connected={view?.connected ?? false} onDone={done} />
      </div>
    );
  }
  const head = (extra?: ReactNode) => (
    <Head mark={<Icon name={icon} size={16} />} label={label} name={name} opens="Change the calendar link" onOpen={change}>
      {extra}
    </Head>
  );
  if (view === null) return <div className="kd-on" data-size={size} />;
  if (!view.connected) {
    return (
      <div className="kd-agenda" data-size={size} data-empty="">
        <AddCalendar
          size={size}
          icon={icon}
          head={label}
          onPaste={() => {
            void core.paste().then((link) => {
              setForm(link ?? "");
            });
          }}
        />
      </div>
    );
  }
  if (view.updatedMs === null || view.updatedMs === 0) {
    return (
      <Quiet size={size} head={head()}>
        {view.failed ? "Calendar not reached. Trying again soon." : "Reading the calendar"}
      </Quiet>
    );
  }
  return children({ events, now, time, days, old: oldness(view, now), head, change });
}
