// The only module that talks to the Rust core. Components get a `DockCore`
// so tests can pass a fake one.
import { commands, events } from "./bindings";
import type { AppIcon, DockAppInfo, DockPlacement } from "./bindings";

export type { AppIcon, DockAppInfo, DockPlacement };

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
  getApps: () => Promise<DockAppInfo[]>;
  onApps: (listener: (apps: DockAppInfo[]) => void) => Promise<() => void>;
  getAppIcons: () => Promise<AppIcon[]>;
  onAppIcons: (listener: (icons: AppIcon[]) => void) => Promise<() => void>;
  /** Focus, step through, minimise or launch. */
  clickApp: (key: string) => Promise<void>;
  /** Start another copy. */
  launchApp: (key: string) => Promise<void>;
  openAppMenu: (key: string) => Promise<void>;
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
  getApps: () => commands.getApps(),
  onApps: (listener) =>
    events.appsChanged.listen((event) => {
      listener(event.payload);
    }),
  getAppIcons: () => commands.getAppIcons(),
  onAppIcons: (listener) =>
    events.appIconsAdded.listen((event) => {
      listener(event.payload);
    }),
  clickApp: (key) => commands.clickApp(key),
  launchApp: (key) => commands.launchApp(key),
  openAppMenu: (key) => commands.openAppMenu(key),
};
