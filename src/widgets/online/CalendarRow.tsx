import type { AgendaView } from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import { Button, Row } from "../../settings/controls";

export interface CalendarRowCore {
  read: () => Promise<AgendaView | null>;
  listen: (next: (view: AgendaView | null) => void) => Promise<() => void>;
  remove: () => void;
}

/**
 * The calendar link's row in Settings: there also once no widget is left to
 * remove it in. The link itself is never shown: whoever has it can read the
 * calendar.
 */
export function CalendarRow({ core }: { core: CalendarRowCore }) {
  const view = useCoreValue(core.read, core.listen);
  if (!view) return null;
  const left = view.connected ? null : view.linkLeft;
  return (
    <Row
      title="Calendar"
      live
      text={
        view.connected
          ? "Your calendar link is kept on this PC. It’s read only while something shows your events."
          : left === "unused"
            ? "Calendar removed, but Windows couldn’t delete its link from this PC. Kaleo Dock won’t use it, and tries again at each start."
            : left === "returns"
              ? "Windows couldn’t delete the calendar link from this PC, so the calendar would come back at the next start. Another program may be using the file."
              : left === "unread"
                ? "Kaleo Dock can’t read your calendar link right now. Quit and start it again."
                : "No calendar. Add yours in a calendar widget, like Next event."
      }
      control={({ describedby }) =>
        (view.connected || (left && left !== "unread")) && (
          <Button describedby={describedby} onClick={core.remove}>
            {left ? "Try again" : "Remove calendar"}
          </Button>
        )
      }
    />
  );
}
