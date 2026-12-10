// The only module that talks to the Rust core. Components get a `DockCore`
// so tests can pass a fake one.
import { commands, events } from "./bindings";
import type {
  AppIcon,
  PxRect,
  DockAppInfo,
  DockPlacement,
  PreviewTile,
  WindowPreview,
} from "./bindings";

export type {
  AppIcon,
  PxRect,
  DockAppInfo,
  DockPlacement,
  PreviewTile,
  WindowPreview,
};

/** Where app icons come from: every Kaleo window that shows apps. */
export interface IconSource {
  getAppIcons: () => Promise<AppIcon[]>;
  onAppIcons: (listener: (icons: AppIcon[]) => void) => Promise<() => void>;
}

export interface DockCore extends IconSource {
  getPlacement: () => Promise<DockPlacement>;
  onPlacement: (
    listener: (placement: DockPlacement) => void,
  ) => Promise<() => void>;
  ready: () => Promise<void>;
  settled: () => Promise<void>;
  openMenu: () => Promise<void>;
  setActive: (active: boolean) => Promise<void>;
  reportHoverFrame: (latencyUs: number) => Promise<void>;
  /** The dock was launched again while running. */
  onPulse: (listener: () => void) => Promise<() => void>;
  /** The dock shortcut was pressed: focus goes to the apps. */
  onFocusApps: (listener: () => void) => Promise<() => void>;
  getApps: () => Promise<DockAppInfo[]>;
  onApps: (listener: (apps: DockAppInfo[]) => void) => Promise<() => void>;
  /** Focus, step through, minimise or launch. */
  clickApp: (key: string) => Promise<void>;
  /** Start another copy. */
  launchApp: (key: string) => Promise<void>;
  openAppMenu: (key: string) => Promise<void>;
  /** The Start button: opens the Start menu, as the Windows key does. */
  openStart: () => Promise<void>;
  /** Show the previews of an app's windows next to its slot (physical px). */
  showPreview: (key: string, anchor: PxRect) => Promise<void>;
  /** Close the previews soon, unless the pointer arrives on them. */
  hidePreview: () => Promise<void>;
}

/** What the window previews ask of the core. */
export interface PreviewCore extends IconSource {
  getPreview: () => Promise<WindowPreview | null>;
  onPreview: (
    listener: (preview: WindowPreview | null) => void,
  ) => Promise<() => void>;
  /** Layout `seq` is painted: the core shows the window and thumbnails. */
  previewDrawn: (seq: number) => Promise<void>;
  scrollPreview: (first: number) => Promise<void>;
  setPreviewHovered: (on: boolean) => Promise<void>;
  focusWindow: (id: string) => Promise<void>;
  closeWindow: (id: string) => Promise<void>;
  hidePreview: () => Promise<void>;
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
  onFocusApps: (listener) =>
    events.focusApps.listen(() => {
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
  openStart: () => commands.openStart(),
  showPreview: (key, anchor) => commands.showPreview(key, anchor),
  hidePreview: () => commands.hidePreview(),
};

export const tauriPreviewCore: PreviewCore = {
  getAppIcons: () => commands.getAppIcons(),
  onAppIcons: tauriCore.onAppIcons,
  getPreview: () => commands.getPreview(),
  onPreview: (listener) =>
    events.previewChanged.listen((event) => {
      listener(event.payload);
    }),
  previewDrawn: (seq) => commands.previewDrawn(seq),
  scrollPreview: (first) => commands.scrollPreview(first),
  setPreviewHovered: (on) => commands.setPreviewHovered(on),
  focusWindow: (id) => commands.focusWindow(id),
  closeWindow: (id) => commands.closeWindow(id),
  hidePreview: () => commands.hidePreview(),
};
