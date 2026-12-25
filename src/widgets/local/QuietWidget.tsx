import { useState } from "react";
import type { AgendaView, CalendarView, WidgetSize } from "../../ipc/bindings";
import { Switch } from "../../design/Switch";
import type { LocalCore } from "./core";
import { Glyph } from "./Glyph";
import type { GlyphName } from "./Glyph";
import { ChipButton, Head, TextButton, Well } from "./parts";
import { eventNow, morning, quietLeft, quietText, useQuiet } from "./quiet";
import type { FixedQuiet } from "./quiet";
import { useHeard } from "./useHeard";
import { MINUTE, timeText } from "./when";
import { lengthText } from "../../island/length";

interface QuietWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "quiet" | "readQuietUntil" | "setQuietUntil" | "agenda" | "openSettings">;
  /** For tests and the design shots. */
  state?: FixedQuiet;
  agenda?: AgendaView | null;
  now?: number;
}

/**
 * Do not disturb (Figma 212:2160): the Control Center's own switch, with an
 * end. The core keeps the end, so it works while the page sleeps. Windows
 * tells no app how many notifications it holds, so this has the time left
 * in that place.
 */
export function QuietWidget({ size, calendar, core, state: fixed, agenda: fixedAgenda, now: fixedNow }: QuietWidgetProps) {
  const state = useQuiet(core, fixed, fixedNow);
  const { quiet, until, now, set, setUntil } = state;
  const event = eventNow(useHeard(size === "S" ? undefined : core.agenda, fixedAgenda), now);
  // Which length was pressed; an hour from then isn't an hour from now.
  const [picked, setPicked] = useState<{ minutes: number; to: number } | null>(null);
  // Until Windows has answered nothing here says "off" (KD-249).
  const waiting = quiet === null || quiet.pending;
  const on = quiet?.on ?? false;
  const kaleo = quiet?.windows === false && !quiet.pending;
  const title = kaleo ? "Kaleo Dock quiet" : "Do not disturb";
  const toggle = <Switch on={on && !waiting} label={title} disabled={quiet === null} off={quiet?.pending ?? false} onChange={set} />;
  const left = until ? quietLeft(until, now) : null;
  const ends = event && until?.to === event.end ? `Ends with your event, ${event.title}` : null;
  const about = waiting ? "Windows hasn’t answered yet" : on ? (ends ?? left ?? "Until you turn it off") : kaleo ? "Only Kaleo Dock would be quiet" : "Notifications show as usual";

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="bell-off" title={title} />
        <span className="kl-stack kl-gap-4">
          <span className="kd-w-display-s">{quietText(calendar, state)}</span>
          <span className="kd-w-label">{waiting ? "for Windows" : on ? (left ?? "No end set") : "All as usual"}</span>
        </span>
        <span className="kl-foot kl-between">
          <span className="kd-w-label">{waiting ? "" : on ? "On" : "Off"}</span>
          {toggle}
        </span>
      </div>
    );
  }

  const chip = (words: string, to: () => number, pressed: boolean, wall?: number) => (
    <ChipButton
      key={words}
      icon="hourglass"
      pressed={pressed}
      disabled={quiet === null}
      off={quiet?.pending ?? false}
      onClick={() => {
        setUntil(pressed && until ? until.to : to(), wall);
      }}
    >
      {words}
    </ChipButton>
  );
  const length = (words: string, minutes: number) =>
    chip(
      words,
      () => {
        const to = Date.now() + minutes * MINUTE;
        setPicked({ minutes, to });
        return to;
      },
      until !== null && (picked?.to === until.to ? picked.minutes === minutes : Math.round((until.to - until.from) / MINUTE) === minutes),
    );
  const dawn = morning(now);
  const chips = (
    <span className="kl-actions">
      {length("30 min", 30)}
      {event ? chip(`Until ${timeText(calendar, event.end)}`, () => event.end, until?.to === event.end) : length(lengthText(60), 60)}
      {chip("Until morning", () => dawn.at, until?.to === dawn.at, dawn.wall)}
    </span>
  );
  const headline = until && !waiting ? `On until ${timeText(calendar, until.to)}` : quietText(calendar, state);

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="bell-off" title={title}>
          {toggle}
        </Head>
        <span className="kl-stack kl-gap-4">
          <span className="kd-w-display-s">{headline}</span>
          <span className="kd-w-label kl-cut">{about}</span>
        </span>
        <span className="kl-foot">{chips}</span>
      </div>
    );
  }

  const allowed = (icon: GlyphName, words: string) => (
    <span className="kl-title kd-w-label kl-ink">
      <Glyph name={icon} />
      <span>{words}</span>
    </span>
  );
  return (
    <div className="kl kl-quiet-l" data-size="L">
      <Head icon="bell-off" title={title}>
        {toggle}
      </Head>
      <span className="kl-stack kl-gap-4">
        <span className="kd-w-display-m">{headline}</span>
        <span className="kd-w-label kl-cut">{about}</span>
      </span>
      {chips}
      <Well className="kl-allowed">
        <span className="kd-w-label">Still allowed while it is on</span>
        {allowed("alarm", "Alarms and timers in Kaleo Dock")}
        {kaleo ? allowed("bell", "Everything else in Windows") : allowed("bell", "Apps on Windows’ priority list")}
      </Well>
      <span className="kl-foot kl-between">
        <span className="kd-w-label">{kaleo ? "Windows has its own switch" : "The rest waits in the notification center"}</span>
        <TextButton
          onClick={() => {
            core.openSettings?.("doNotDisturb");
          }}
        >
          Settings
        </TextButton>
      </span>
    </div>
  );
}
