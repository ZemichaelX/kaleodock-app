import type { AppWanted, AppsCore } from "./openApp";
import { APPS, useOpenApp } from "./openApp";
import { TextButton } from "./parts";

/** The one press such a card needs, or what the press found missing. */
export function OpenApp({ core, wanted, short }: { core: AppsCore; wanted: AppWanted; short?: boolean }) {
  const { open, missing } = useOpenApp(core, wanted);
  if (missing) {
    return (
      <span className="kd-w-label kl-say" role="status">
        {missing}
      </span>
    );
  }
  if (!open) return null;
  const { words, short: few } = APPS[wanted];
  return <TextButton onClick={open}>{short ? few : words}</TextButton>;
}
