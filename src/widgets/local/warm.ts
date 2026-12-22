// The warm tint, as Warm screen and its tile switch and name it.
import type { CalendarView } from "../../ipc/bindings";
import { useReading } from "../useReading";
import type { LocalCore, Warm } from "./core";
import type { nightsOf } from "./evening";
import { nextOn, nightNow } from "./evening";
import { useAsked } from "./useAsked";
import { timeText } from "./when";

const nothing = () => Promise.resolve(null);
const same = () => null;

/** The tint, and a switch for it. */
export function useWarm(core: Pick<LocalCore, "readWarm" | "setWarm">, fixed: Warm | undefined): [boolean, (on: boolean) => void] {
  const [view, ask] = useAsked(useReading(core.readWarm ?? nothing, null, same, fixed));
  return [
    view?.on ?? false,
    (on) => {
      core.setWarm?.(on);
      ask({ on, offAt: view?.offAt ?? null });
    },
  ];
}

/** "until 07:00" while it is on, "at 21:00" while it is off; nothing when only the user switches it. */
export function warmWhen(calendar: CalendarView, on: boolean, nights: ReturnType<typeof nightsOf>, now: number): string | undefined {
  const ends = nightNow(nights, now)?.to;
  const starts = nextOn(nights, now);
  if (on) return ends === undefined ? undefined : `until ${timeText(calendar, ends)}`;
  return starts === undefined ? undefined : `at ${timeText(calendar, starts)}`;
}
