import { useMemo } from "react";
import { Small } from "../../dock/Small";
import { CREDIT, dayOf, useHistory, yearWord } from "./history";
import { localesOf } from "../../tray/clock";
import { dates } from "../../zone/dates";
import { apart } from "../apart";
import { figure, lineOf, useLatency } from "./latency";
import { Figure, TileIcon, labelled } from "./tile";
import { told } from "./words";
import { useMinute } from "../useMinute";
import type { TileProps } from "./tile";

/** The day's event; a press opens its article. */
export function HistoryTile({ core: { history }, calendar, frame, now: fixed }: TileProps) {
  const now = useMinute(fixed);
  const reading = useHistory(history, now);
  const days = useMemo(() => dates(localesOf(calendar.locale), { day: "numeric", month: "short" }), [calendar.locale]);
  const first = reading?.value?.events[0];
  if (!first) {
    const say = told(reading, now);
    return frame({
      label: labelled("On this day", say),
      children: (
        <>
          <TileIcon name="calendar-today" />
          {say ? <Figure say={say} /> : <Small forms={["History", "Then"]} />}
        </>
      ),
    });
  }
  const { at, today } = dayOf(reading.value, now);
  const date = apart(days.format(at));
  return frame({
    label: `${today ? "On this day" : date} in ${yearWord(first.year)}: ${first.text} ${CREDIT}`,
    onPress: () => {
      history.open(first.link);
    },
    children: (
      <>
        <TileIcon name="calendar-today" />
        <span className="dock-w-label kd-on-ink">{today ? yearWord(first.year) : `${date} ${yearWord(first.year)}`}</span>
        <span className="dock-w-label kd-on-dock-story" dir="auto">{first.text}</span>
        <Small forms={[today ? yearWord(first.year) : date]} />
      </>
    ),
  });
}

export function LatencyTile({ id, core: { latency }, frame }: TileProps) {
  const { host, reading } = useLatency(id, latency);
  const known = reading?.value && reading.health === "good" ? lineOf(reading.value.samples).now : null;
  const words = known === null ? null : `${figure(known)} ms`;
  return frame({
    label: host === "" ? "Latency, no server yet" : `Latency, ${host}, ${words ?? "no answer"}`,
    children: (
      <>
        <TileIcon name="globe" />
        {words !== null ? (
          <Figure value={known === null ? null : figure(known)} tail=" ms" />
        ) : (
          <span className="dock-w-label">
            {host === "" ? "No server yet" : reading?.health === "offline" ? "Offline" : reading?.health === "refused" ? "Not found" : reading ? "No answer" : ""}
          </span>
        )}
        {host === "" && <Small forms={["No server", "None"]} />}
        {words === null && host !== "" && reading && <Small forms={[reading.health === "offline" ? "Offline" : reading.health === "refused" ? "Not found" : "No answer"]} />}
      </>
    ),
  });
}
