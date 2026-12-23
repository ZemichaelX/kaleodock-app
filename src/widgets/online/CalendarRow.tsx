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
  return (
    <Row
      title="Calendar"
      live
      text={
        view.connected
          ? "Your calendar link is kept on this PC. It’s read only while something shows your events."
          : "No calendar. Add yours in a calendar widget, like Next event."
      }
      control={({ describedby }) =>
        view.connected && (
          <Button describedby={describedby} onClick={core.remove}>
            Remove calendar
          </Button>
        )
      }
    />
  );
}
