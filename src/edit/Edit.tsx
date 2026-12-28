import { useEffect } from "react";
import { later } from "../control/later";
import { useCoreValue } from "../ipc/useCoreValue";
import type { EditPanelCore } from "./core";

const load = () => import("./EditCard");
/**
 * Loaded as the menu with "Edit dock" in it opens, so the panel is there at
 * the press. Not with React's `lazy`, which held the first one after a start
 * back for 300 ms (KD-487).
 */
const EditCard = later(async () => ({ default: (await load()).EditCard }));

/** Edit dock's panel in the popups' window, while it is the one that is open. */
export function Edit({ core }: { core: EditPanelCore }) {
  const panel = useCoreValue(core.getPanel, core.onPanel);
  useEffect(() => {
    let live = true;
    let stop: (() => void) | undefined;
    void core
      .onOffered(() => {
        void load().catch(() => undefined);
      })
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      });
    return () => {
      live = false;
      stop?.();
    };
  }, [core]);
  if (panel?.kind !== "edit") return null;
  return <EditCard key={panel.seq} core={core} panel={panel} />;
}
