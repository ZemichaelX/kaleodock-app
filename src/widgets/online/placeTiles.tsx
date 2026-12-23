import { Icon } from "../../design/Icon";
import { CREDIT, useHistory, yearWord } from "./history";
import { figure, lineOf, useLatency } from "./latency";
import { Figure, labelled } from "./tile";
import { told } from "./words";
import { useMinute } from "../useMinute";
import type { TileProps } from "./tile";

/** The day's event; a press opens its article. */
export function HistoryTile({ core: { history }, frame, now: fixed }: TileProps) {
  const now = useMinute(fixed);
  const reading = useHistory(history, now);
  const first = reading?.value?.events[0];
  if (!first) {
    const say = told(reading, now);
    return frame({
      label: labelled("On this day", say),
      children: (
        <>
          <Icon name="calendar-today" size={20} />
          <Figure say={say} />
        </>
      ),
    });
  }
  return frame({
    label: `On this day in ${yearWord(first.year)}: ${first.text} ${CREDIT}`,
    onPress: () => {
      history.open(first.link);
    },
    children: (
      <>
        <Icon name="calendar-today" size={20} />
        <span className="dock-w-label kd-on-ink">{yearWord(first.year)}</span>
        <span className="dock-w-label kd-on-dock-story">{first.text}</span>
      </>
    ),
  });
}

export function LatencyTile({ id, core: { latency }, frame }: TileProps) {
  const { host, reading } = useLatency(id, latency);
  const known = reading?.value && reading.health === "good" ? lineOf(reading.value.samples).now : null;
  const words = known === null ? null : `${figure(known)} ms`;
  return frame({
    label: host === "" ? "Latency" : `Latency, ${host}, ${words ?? "no answer"}`,
    children: (
      <>
        <Icon name="globe" size={20} />
        {words !== null ? (
          <Figure value={words} />
        ) : (
          <span className="dock-w-label">
            {host === "" ? "" : reading?.health === "offline" ? "Offline" : reading?.health === "refused" ? "Not found" : reading ? "No answer" : ""}
          </span>
        )}
      </>
    ),
  });
}
