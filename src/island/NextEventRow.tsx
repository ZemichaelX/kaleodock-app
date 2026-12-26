import { useCoreValue } from "../ipc/useCoreValue";
import { ToggleRow } from "../settings/controls";

/** What the row asks of the core. */
export interface NextEventRowCore {
  read: () => Promise<boolean | null>;
  listen: (hear: (on: boolean | null) => void) => Promise<() => void>;
  set: (on: boolean) => void;
}

/**
 * "Next event on the Island", for Settings, under the Calendar row. On
 * unless the user turned it off. While it is off the Island shows no
 * event and the calendar is not read for it.
 */
export function NextEventRow({ core }: { core: NextEventRowCore }) {
  const on = useCoreValue(core.read, core.listen);
  if (on === null) return null;
  return (
    <ToggleRow
      title="Next event on the Island"
      text="Shows your next event from 30 minutes before it starts. Over a window it shows only for a few seconds, five minutes before and at the start. Off, the Island doesn’t read your calendar."
      on={on}
      onChange={core.set}
    />
  );
}
