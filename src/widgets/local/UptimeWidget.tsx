import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { LocalCore, Uptime } from "./core";
import { ChipButton, Head } from "./parts";
import { useTick } from "./ticker";
import { hoursText, sinceText, useUptime, week, wholeSpan } from "./uptime";
import { longDay, shortDay, spanText, timeText, weekday } from "./when";

interface UptimeWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readUptime" | "openSettings">;
  /** For tests and the design shots. */
  uptime?: Uptime;
  now?: number;
}

/**
 * Uptime (Figma 211:2932): how long Windows has run since its last
 * restart, how often it slept, and the hours it was on this week, from
 * Windows' own clock and event log.
 */
export function UptimeWidget({ size, calendar, core, uptime: fixed, now: fixedNow }: UptimeWidgetProps) {
  const now = useTick("minute", fixedNow);
  const uptime = useUptime(core.readUptime, size !== "S", now, fixed);
  if (!uptime) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="history" title="Uptime" />
      </div>
    );
  }

  const { since, restart, history } = uptime;
  const ran = Math.max(0, now - since);
  if (size === "S") {
    return (
      <div className="kl kl-gap-8" data-size="S">
        <Head icon="history" title="Uptime" />
        <span className="kd-w-display-l kl-digits">{spanText(ran)}</span>
        <span className="kl-foot kd-w-label">{sinceText(calendar, since, now)}</span>
      </div>
    );
  }

  const head = (
    <Head icon="history" title="Uptime">
      {restart ? (
        <ChipButton
          icon="sync"
          onClick={() => {
            core.openSettings?.("windowsUpdate");
          }}
        >
          Restart pending
        </ChipButton>
      ) : null}
    </Head>
  );
  const row = (word: string, value: string) => (
    <span className="kl-between kl-fill">
      <span className="kd-w-label">{word}</span>
      <span className="kd-w-label kl-ink kl-digits">{value}</span>
    </span>
  );
  const sleeps = history === null ? "Not known" : String(history.sleeps);

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        {head}
        <span className="kd-w-display-s kl-digits">{wholeSpan(ran)}</span>
        <span className="kl-foot kl-stack kl-most">
          {row("Last restart", `${shortDay(calendar.locale, since)}, ${timeText(calendar, since)}`)}
          {row("Sleeps since", sleeps)}
        </span>
      </div>
    );
  }

  const days = history === null ? [] : week(history.on, now);
  const most = Math.max(1, ...days.map(({ on }) => on));
  const longest = days.find(({ on }) => on === most);
  return (
    <div className="kl" data-size="L">
      {head}
      <span className="kl-body">
        <span className="kl-stack">
          <span className="kd-w-display-xl kl-digits">{spanText(ran)}</span>
          <span className="kd-w-label">{`Since ${longDay(calendar.locale, since)}, ${timeText(calendar, since)}`}</span>
        </span>
        <span className="kl-stack kl-most">
          <span className="kd-w-label">Hours on, last 7 days</span>
          {history === null ? (
            <span className="kd-w-label kl-say">Windows’ event log can’t be read here.</span>
          ) : (
            <span className="kl-week" role="list">
              {days.map(({ at, on }, place) => {
                const name = `${weekday(calendar.locale, at)}, ${hoursText(on)}`;
                return (
                  <span key={at} role="listitem" aria-label={name} title={name} data-today={place === 6 ? "" : undefined}>
                    <span style={{ height: on === 0 ? 0 : Math.max(2, (on / most) * 56) }} />
                    <span className="kd-w-caption">{weekday(calendar.locale, at, "short")}</span>
                  </span>
                );
              })}
            </span>
          )}
        </span>
      </span>
      <span className="kl-foot kl-stack kl-most">
        {row("Sleeps since restart", sleeps)}
        {longest ? row("Longest day", `${weekday(calendar.locale, longest.at)}, ${hoursText(longest.on)}`) : null}
      </span>
    </div>
  );
}
