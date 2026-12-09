// The only module that talks to the Rust core. Components get a `DockCore`
// so tests can pass a fake one.
import { commands, events } from "./bindings";
import type { DockPlacement } from "./bindings";

export type { DockPlacement };

export interface DockCore {
  getPlacement: () => Promise<DockPlacement>;
  onPlacement: (listener: (placement: DockPlacement) => void) => Promise<() => void>;
  ready: () => Promise<void>;
  settled: () => Promise<void>;
  openMenu: () => Promise<void>;
  setActive: (active: boolean) => Promise<void>;
  reportHoverFrame: (latencyUs: number) => Promise<void>;
  /** The dock was launched again while running. */
  onPulse: (listener: () => void) => Promise<() => void>;
}

export const tauriCore: DockCore = {
  getPlacement: () => commands.getDockPlacement(),
  onPlacement: (listener) =>
    events.dockPlacementChanged.listen((event) => {
      listener(event.payload);
    }),
  ready: () => commands.dockReady(),
  settled: () => commands.dockSettled(),
  openMenu: () => commands.openDockMenu(),
  setActive: (active) => commands.setDockActive(active),
  reportHoverFrame: (latencyUs) => commands.reportHoverFrame(latencyUs),
  onPulse: (listener) =>
    events.dockPulse.listen(() => {
      listener();
    }),
};
