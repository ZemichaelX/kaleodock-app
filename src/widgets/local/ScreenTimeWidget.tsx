import { useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { LocalCore, Usage } from "./core";
import { Bar, Chip, Head, Tabs } from "./parts";
import { useUnread } from "./unread";
import { Unread } from "./UnreadFace";
import type { AppTime } from "./usage";
import { columnText, hoursText, todayTimes, useUsage, weekTimes } from "./usage";
import { MINUTE, timeText } from "./when";

interface ScreenTimeWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readUsage" | "unread">;
  /** For tests and the design shots. */
  unread?: boolean;
  usage?: Usage;
  span?: Span;
  now?: number;
}

type Span = "today" | "week";
const SPANS = [
  { key: "today", name: "Today" },
  { key: "week", name: "Week" },
] as const;

/** How much room the chip has for the day it compares with. */
const WORDS = { S: "short", M: "short", L: "long" } as const;

/** The highest bar. */
const TALL = 52;

/** The apps used most, each bar against the first one's. */
function Rows({ apps }: { apps: readonly AppTime[] }) {
  const most = apps[0]?.ms ?? 1;
  return (
    <span className="kl-times" role="list">
      {apps.slice(0, 4).map((app) => (
        <span key={app.id} role="listitem" aria-label={`${app.name}, ${hoursText(app.ms)}`}>
          <span className="kd-w-label kl-ink kl-cut" title={app.name}>
            {app.name}
          </span>
          <Bar share={app.ms / most} />
          <span className="kd-w-title kl-digits">{columnText(app.ms)}</span>
        </span>
      ))}
    </span>
  );
}

/**
 * Screen time (Figma 101:739): how long apps were in front today. The core
 * counts while the widget is out, and keeps it on this PC only.
 */
export function ScreenTimeWidget({ size, calendar, core, usage: fixed, unread: fixedUnread, span: fixedSpan, now: fixedNow }: ScreenTimeWidgetProps) {
  const { usage, now } = useUsage(core, fixed, fixedNow);
  const [span, setSpan] = useState<Span>(fixedSpan ?? "today");
  const unread = useUnread(core, "usage", usage, fixedUnread);
  if (unread) return <Unread list="usage" size={size} icon="monitor" title="Screen time" />;

  const hour = (ms: number) => timeText(calendar, ms);
  const week = size === "L" && span === "week";
  const times = usage && (week ? weekTimes(usage, now, calendar.locale, calendar.firstDay) : todayTimes(usage, now, calendar.locale, hour, WORDS[size]));
  const figure = times ? hoursText(times.total) : "–";
  const chip = times?.beside ? <Chip>{times.beside}</Chip> : null;
  const none = <span className="kd-w-label kl-say">Counting from now on. It stays on this PC.</span>;

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="monitor" title="Screen time" />
        <span className="kl-stack">
          <span className={`${figure.length > 6 ? "kd-w-display-m" : "kd-w-display-l"} kl-digits`}>{figure}</span>
          <span className="kd-w-label">today</span>
        </span>
        {times?.total === 0 && !chip ? <span className="kl-foot kd-w-caption kl-say">It stays on this PC.</span> : <span className="kl-foot">{chip}</span>}
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl kl-times-m" data-size="M">
        <span className="kl-times-left">
          <Head icon="monitor" title="Today" />
          <span className="kl-stack">
            <span className="kd-w-display-l kl-digits">{figure}</span>
            <span className="kd-w-label">on this PC</span>
            {chip}
          </span>
        </span>
        {times?.apps.length ? <Rows apps={times.apps} /> : times ? none : null}
      </div>
    );
  }

  const high = Math.max(...(times?.bars ?? [0]), week ? 60 * MINUTE : 15 * MINUTE);
  return (
    <div className="kl kl-screen-time" data-size="L">
      <Head icon="monitor" title="Screen time">
        <Tabs label="Days" tabs={SPANS} picked={span} onPick={setSpan} />
      </Head>
      <span className="kl-between kl-times-top">
        <span className="kd-w-display-xl kl-digits">{figure}</span>
        {chip}
      </span>
      {times ? (
        <>
          <span className="kl-stack kl-most">
            <span className="kl-times-bars" aria-hidden="true">
              {times.bars.map((ms, at) => (
                <span key={at} data-now={(week ? at === (new Date(now).getDay() + 6 - calendar.firstDay + 7) % 7 : at === times.bars.length - 1) ? "" : undefined} style={{ height: Math.max(2, Math.round((ms / high) * TALL)) }} />
              ))}
            </span>
            <span className="kl-times-words kd-w-caption">
              <span>{times.first}</span>
              {times.middle ? <span style={{ left: `${String(times.middle.share * 100)}%` }}>{times.middle.words}</span> : null}
              <span>{times.last}</span>
            </span>
          </span>
          {times.apps.length > 0 ? <Rows apps={times.apps} /> : none}
        </>
      ) : null}
    </div>
  );
}
