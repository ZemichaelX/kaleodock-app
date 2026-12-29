import { commands } from "../ipc/bindings";
import type { MomentSwitches } from "./SmartMoments";

/** What the Smart moments page reads and changes. */
export interface MomentsCore {
  /** The switches as they are set, and whether a calendar is connected. */
  read: () => Promise<{ switches: MomentSwitches; calendar: boolean; hour12?: boolean }>;
  /** A switch or the hours changed: kept, then applied. */
  save: (switches: MomentSwitches) => void;
}

export const tauriMomentsCore: MomentsCore = {
  read: () => commands.momentsSwitches(),
  save: (switches) => {
    void commands.setMomentsSwitches(switches);
  },
};
