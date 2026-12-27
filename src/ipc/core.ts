// The only module that talks to the Rust core. Components get a `DockCore`
// so tests can pass a fake one.
import { lazy } from "react";
import { commands, events } from "./bindings";
import type { Solid } from "./bindings";
import { restingSlotPx } from "../dock/usePreviewTrigger";
import type { LicenseCore } from "../license/LicenseWindow";
import type { SettingsCore } from "../settings/core";
import type { GlassSource } from "../glass/follow";
import type { ScenesCore, ScenesView } from "../scenes/core";
import { sceneTile } from "../scenes/core";
import type { SolidSource } from "../styles/solid";
import type { ZoneSource } from "../zone/zone";
import type { KeepAwakeCore } from "../widgets/KeepAwakeWidget";
import type { RecycleBinCore } from "../widgets/RecycleBinWidget";
import type { NowPlayingCore } from "../widgets/nowPlaying";
import type { WeatherCore } from "../widgets/useWeather";
import type { LocalCore } from "../widgets/local/core";
import type { CommandCore } from "../widgets/local/commands";
import type { SavedCore, Unsaved } from "../widgets/local/saved";
import type { OnlineCore } from "../widgets/online/core";
import { tauriOnlineCore } from "../widgets/online/tauri";
import type { AgendaCore } from "../widgets/NextEventWidget";
import type { IslandCore } from "../island/Island";
import type { NotificationsListCore } from "../notifications/BellPanel";
import type { BellCore } from "../notifications/bellCore";
import type { ShelfCore } from "../shelf/shelfCore";
import type { PrivacyCore } from "../privacy/privacyCore";
import type { LanguageCore, LanguageListCore } from "../language/languageCore";
import type { FocusTimers } from "../island/timer";
import { addMinute, entry, runningEntry, toggle } from "../widgets/focus";
import type { NextEventRowCore } from "../island/NextEventRow";
import type { ToastCore } from "../notifications/ToastWindow";
import type { Note, SessionEnded } from "../notifications/types";
import { physical } from "../island/shape";
import type { IconDragCore } from "../tray/useIconDrag";
import type { WallpapersCore } from "../wallpapers/core";
import type {
  ScenesView as BoundScenes,
  AlarmAnswer_Serialize,
  HiddenWidgetChoice,
  WidgetsView,
  FileList,
  ExportView_Serialize,
  MemoryView,
  CpuView,
  BatteryWidgetView_Serialize,
  AppClick,
  AppDragEnd,
  AppIcon,
  ControlView_Serialize as ControlView,
  PanelOpener,
  PageFit,
  PanelFrame,
  PanelView,
  PxRect,
  RadioTile,
  SearchApp,
  SearchCalc,
  SearchChoice,
  SearchResults_Serialize as SearchResults,
  SearchWindowHit,
  SettingsTile,
  DockAppInfo,
  DockPatches,
  DockPlacement,
  DockTexts,
  FlyoutView,
  SwitcherBox,
  SwitcherView,
  GlassLook,
  HiddenWidget,
  IconDragOver,
  IconSlot,
  IconWindow,
  KeysPlace,
  KeysTo,
  MenuApp,
  MenuIcon,
  MenuItem,
  MenuSection,
  MenuView,
  MenuWidget,
  MirroredIcon_Serialize as MirroredIcon,
  PreviewTile,
  TrayTile,
  TrayView_Serialize as TrayView,
  WindowPreview,
  ToastNote,
} from "./bindings";

/** Sizes and dates are always there; the bindings can't say so. */
async function readFiles(list: FileList, count: boolean) {
  const { files, coming, today, todayBytes, folderBytes, folderMore, off } = await commands.readFiles(list, count, new Date().setHours(0, 0, 0, 0));
  return {
    files: files.map((file) => ({ ...file, bytes: file.bytes ?? 0, at: file.at ?? 0 })),
    coming: coming.map((part) => ({ ...part, bytes: part.bytes ?? 0 })),
    today,
    todayBytes: todayBytes ?? 0,
    folder: folderBytes === null ? null : { bytes: folderBytes, whole: !folderMore },
    off,
  };
}

/** Dates are always there; the bindings can't say so. */
const fromExport = ({ bytes, speed, started, ended, ...one }: ExportView_Serialize) => ({
  ...one,
  bytes: bytes ?? 0,
  speed,
  started: started ?? 0,
  ended: ended ?? 0,
});

async function readGames() {
  const { games, sessions, playing } = await commands.readGames();
  return { games, sessions: sessions.map((one) => ({ ...one, from: one.from ?? 0, to: one.to ?? 0 })), playing };
}

export type {
  AppClick,
  AppDragEnd,
  AppIcon,
  ControlView,
  PanelOpener,
  PageFit,
  PanelFrame,
  PanelView,
  PxRect,
  RadioTile,
  SearchApp,
  SearchCalc,
  SearchChoice,
  SearchResults,
  SearchWindowHit,
  SettingsTile,
  DockAppInfo,
  DockPlacement,
  FlyoutView,
  SwitcherBox,
  SwitcherView,
  GlassLook,
  HiddenWidget,
  IconDragOver,
  IconSlot,
  IconWindow,
  KeysPlace,
  KeysTo,
  MirroredIcon,
  MenuApp,
  MenuIcon,
  MenuItem,
  MenuSection,
  MenuView,
  MenuWidget,
  PreviewTile,
  TrayTile,
  TrayView,
  WindowPreview,
};

/** Where app icons come from: every Kaleo window that shows apps. */
export interface IconSource {
  getAppIcons: () => Promise<AppIcon[]>;
  onAppIcons: (listener: (icons: AppIcon[]) => void) => Promise<() => void>;
}

export interface DockCore extends IconSource {
  getPlacement: () => Promise<DockPlacement>;
  onPlacement: (listener: (placement: DockPlacement) => void) => Promise<() => void>;
  /** A frame was drawn; `true` once the core counts the dock as on screen. */
  ready: () => Promise<boolean>;
  settled: () => Promise<void>;
  /** The glass finished sliding out past the screen edge (`hidden`) or back in. */
  slid: (hidden: boolean) => Promise<void>;
  /** The dock's own menu (right-click on the glass, or the keyboard). */
  openMenu: (keyboard: boolean) => Promise<void>;
  /**
   * A press on the dock that is not a right-click: an open menu closes.
   * `onIcon`: on another app's icon, which may be dragged into Hidden icons.
   */
  /**
   * A press on the dock: `onIcon` when on another app's icon, `opener`
   * when on a tile or the chevron, which opens a panel.
   */
  dockPressed: (onIcon: boolean, opener: PanelOpener | null) => Promise<void>;
  /** Esc: the keyboard goes back to the window that had it. */
  returnKeyboard: () => Promise<void>;
  /** F6 (Shift+F6: `back`) with the keyboard at `from`: on to the next of the dock, the Island and the widgets. */
  keysOn: (from: KeysPlace, back: boolean) => Promise<void>;
  setActive: (active: boolean) => Promise<void>;
  /**
   * What the dock draws beyond its glass: a drag's lift (`lifted`) and the
   * magnified icons (physical px, from the window's top left). The window
   * takes the pointer on the glass and these only.
   */
  setRaised: (lifted: boolean, icons: PxRect[]) => Promise<void>;
  reportHoverFrame: (latencyUs: number) => Promise<void>;
  /** Whether the dock follows reduced motion; logged by the core. */
  reportMotion: (reduced: boolean) => Promise<void>;
  /** The page in its window, for the log: its sizes, the scale and how far it reaches past the window (KD-265). */
  reportPageFit?: (fit: PageFit) => Promise<void>;
  /** How far from the dock's end the tray begins, in physical px. */
  reportTray: (px: number) => Promise<void>;
  /** Where the dock's texts are; what stands right behind each of them comes back (KD-479). */
  reportTexts: (texts: DockTexts) => Promise<DockPatches>;
  /** That changed. */
  onPatches: (listener: (patches: DockPatches) => void) => Promise<() => void>;
  /** The dock was launched again while running. */
  onPulse: (listener: () => void) => Promise<() => void>;
  /** The dock shortcut was pressed: focus goes to the apps. */
  onFocusApps: (listener: () => void) => Promise<() => void>;
  /** Win+T, Win+B or Win+Alt+N brought the dock forward: focus goes where it says. */
  onKeysToDock: (listener: (to: KeysTo) => void) => Promise<() => void>;
  getApps: () => Promise<DockAppInfo[]>;
  onApps: (listener: (apps: DockAppInfo[]) => void) => Promise<() => void>;
  /** A click: the core decides from Windows as it is when it lands. */
  clickApp: (key: string, click: AppClick) => Promise<void>;
  /** The app menu beside its slot; `windowMenu` with Shift held. */
  openAppMenu: (key: string, anchor: PxRect, keyboard: boolean, windowMenu: boolean) => Promise<void>;
  /** A menu of the apps without room in the dock, beside `anchor`; or closes it. */
  openMoreApps: (keys: string[], anchor: PxRect, keyboard: boolean) => Promise<void>;
  /** What the dock has no room for: the apps behind "More apps", and the tray icons behind the Hidden icons arrow. */
  reportBehind: (apps: string[], icons: number[]) => Promise<void>;
  /** The Start button: opens the Start menu, as the Windows key does. */
  openStart: () => Promise<void>;
  /** Show desktop: every window out of the way, or back. */
  showDesktop: () => Promise<void>;
  /**
   * The Search button: Start search opens lined up with the Start button
   * (`start`, physical px) and takes the keyboard, or closes if open.
   */
  openSearch: (start: PxRect, keyboard: boolean) => Promise<void>;
  /** Show the previews of an app's windows next to its slot (physical px). */
  showPreview: (key: string, anchor: PxRect) => Promise<void>;
  /** Close the previews soon, unless the pointer arrives on them. */
  hidePreview: () => Promise<void>;
  /**
   * A file is being dragged over the dock, at this point of the page (CSS
   * pixels), or has left it or been dropped (`null`). Told only when the
   * file has moved.
   */
  onFileOver?: (listener: (at: { x: number; y: number; visit: number } | null) => void) => Promise<() => void>;
  /**
   * The app whose icon the dragged file is on, with its slot (physical
   * px), or `null` for none. A rest there brings its window forward.
   */
  fileOnIcon?: (key: string | null, anchor: PxRect | null, visit: number) => Promise<void>;
  /** The app's tooltip beside its slot (physical px); not while a menu or previews show. */
  showTooltip: (key: string, anchor: PxRect) => Promise<void>;
  /** The pointer left or pressed: the tooltip goes. */
  hideTooltip: () => Promise<void>;
  /** How far a press may move, in physical px each way, and stay a click. */
  getDragThreshold: () => Promise<number>;
  /** A drag of an app began: Esc cancels it until `dragApp`. */
  dragStarted: () => Promise<void>;
  /** A drag ended: the core moves the app and saves the pins, or logs why not. */
  dragApp: (key: string, end: AppDragEnd) => Promise<void>;
  /**
   * The dragged app is off the dock: the core shows it by the pointer
   * (`key`), or takes it away (`null`, back on the dock).
   */
  dragOutside: (key: string | null) => Promise<void>;
  /** Esc was pressed during the drag. */
  onDragEscape: (listener: () => void) => Promise<() => void>;
}

/** Other apps' mirrored icons, in the dock and in Hidden icons. */
export interface IconCore extends IconDragCore {
  /** All of them, those in the dock first, and every change. */
  getTrayIcons: () => Promise<MirroredIcon[] | null>;
  onTrayIcons: (listener: (icons: MirroredIcon[] | null) => void) => Promise<() => void>;
  /** A click on a mirrored icon, to its app; `menu` for the right button. */
  clickTrayIcon: (id: number, menu: boolean) => Promise<void>;
  /** Moved from the keyboard: to `slot`, saved. */
  placeTrayIcon: (id: number, slot: IconSlot) => Promise<void>;
}

/**
 * The "Windows taskbar" tile, where the dock can't show other apps' tray
 * icons (no tray the core can mirror): the pointer on it holds the
 * Windows taskbar up.
 */
export interface WindowsTrayCore {
  /** Whether this Windows needs the tile in place of other apps' icons. */
  needed: () => Promise<boolean>;
  /** The pointer came onto the tile (`true`) or left it. */
  pointer: (on: boolean) => Promise<void>;
  /** Enter (`keyboard`) or a tap or click on the tile: the taskbar comes up. */
  open: (keyboard: boolean) => Promise<void>;
}

/** What the tray tiles ask of the core. */
export interface TrayCore extends IconCore {
  getTray: () => Promise<TrayView | null>;
  onTray: (listener: (tray: TrayView) => void) => Promise<() => void>;
  /** The sound tile's slider or wheel, 0 to 100. */
  setVolume: (percent: number) => Promise<void>;
  /** The sound tile's speaker. */
  setMuted: (muted: boolean) => Promise<void>;
  /**
   * A click on a tile (or Enter on it): Wi-Fi, sound and battery open the
   * Control Center above it (`anchor`, physical px), or close it if it is
   * open from that tile.
   */
  openTile: (tile: TrayTile, anchor: PxRect, keyboard: boolean) => Promise<void>;
  /**
   * The bell (Figma 463:27308): its state, and a click on it, which opens
   * the notifications list above it or closes it. Missing where there is
   * no bell: the tray then has no bell tile.
   */
  bell?: BellCore;
  openBell?: (anchor: PxRect, keyboard: boolean) => Promise<void>;
  /**
   * The "in use" dots (Figma 462:27378): which app uses the camera, the
   * microphone or location. Missing where they can't be read: the tray
   * then has no such tile.
   */
  privacy?: PrivacyCore;
  /**
   * The input language (Figma 462:27428): the installed keyboard layouts,
   * and a click on the tile, which opens their list above it or closes
   * it. Missing where there is none: the tray then has no language tile.
   */
  language?: LanguageCore;
  openLanguage?: (anchor: PxRect, keyboard: boolean) => Promise<void>;
  /**
   * The "Windows taskbar" tile in place of other apps' icons, where this
   * Windows needs it. Missing: the tray never has it.
   */
  windowsTray?: WindowsTrayCore;
  /** The panel open now, and every change: its tile shows Panel = Open. */
  getPanel: () => Promise<PanelView | null>;
  onPanel: (listener: (panel: PanelView | null) => void) => Promise<() => void>;
  /** The clock's menu beside it (physical px), with "Show seconds". */
  openClockMenu: (anchor: PxRect, keyboard: boolean) => Promise<void>;
  /** The battery or sound tile's two-line tooltip beside it (physical px). */
  showTooltip: (tile: TrayTile, anchor: PxRect) => Promise<void>;
  hideTooltip: () => Promise<void>;
  /** The tiles in a new order (all four, as saved): shown and saved. */
  setTrayOrder: (order: TrayTile[]) => Promise<void>;
  /** A mirrored icon's tooltip beside it (physical px). */
  showIconTooltip: (id: number, anchor: PxRect) => Promise<void>;
  /**
   * The chevron before the icons: Hidden icons opens above it, or closes.
   * `dragging`: an icon rests on it mid-drag, so it opens without taking
   * the keyboard.
   */
  openHiddenIcons: (anchor: PxRect, keyboard: boolean, dragging: boolean) => Promise<void>;
}

/** What the Control Center, the clock's flyout and Hidden icons ask of the core. */
export interface ControlCore extends IconCore {
  getPanel: () => Promise<PanelView | null>;
  onPanel: (listener: (panel: PanelView | null) => void) => Promise<() => void>;
  getTray: () => Promise<TrayView | null>;
  onTray: (listener: (tray: TrayView) => void) => Promise<() => void>;
  getControl: () => Promise<ControlView | null>;
  onControl: (listener: (control: ControlView | null) => void) => Promise<() => void>;
  /**
   * Panel `seq` is laid out at this size (CSS px): the core places and
   * shows it. For a size that changed while it shows, `glide` is how many
   * ms the page takes to get there; it starts once this has answered.
   */
  panelDrawn: (seq: number, width: number, height: number, glide: number, look: GlassLook) => Promise<void>;
  /** Esc: the panel closes. */
  closePanel: (seq: number) => Promise<void>;
  /** Panel `seq` has faded out (stage `leave`): its window can go. */
  panelLeft: (seq: number) => Promise<void>;
  setRadio: (radio: RadioTile, on: boolean) => Promise<void>;
  setVolume: (percent: number) => Promise<void>;
  setMuted: (muted: boolean) => Promise<void>;
  setMicMuted: (muted: boolean) => Promise<void>;
  /** Windows' Do Not Disturb (or Kaleo-only quiet where it can't be switched). */
  setQuiet: (on: boolean) => Promise<void>;
  /** Kaleo's own warm tint over the screen. */
  setWarmScreen: (on: boolean) => Promise<void>;
  setBrightness: (percent: number) => Promise<void>;
  /** A playback device's id, from `ControlView.outputs`. */
  setOutput: (id: string) => Promise<void>;
  /** A tile Windows lets no app switch: its page in Windows Settings. */
  openSettings: (tile: SettingsTile) => Promise<void>;
  /** The bell's list, for the notifications panel. Missing where there is none. */
  notifications?: NotificationsListCore;
  /** The File shelf, for its flyout. Missing where there is none. */
  shelf?: ShelfCore;
  /** The keyboard layouts, for the language tile's list. Missing where there is none. */
  language?: LanguageListCore;
}

/** What any panel's page asks of the core: what is open, its size, Esc and its fade out. */
export type PanelCore = Pick<ControlCore, "getPanel" | "onPanel" | "panelDrawn" | "closePanel" | "panelLeft">;

/** What Start search asks of the core. */
export interface SearchCore extends PanelCore, IconSource {
  /** What the query finds; with an empty query the pinned apps, or every app (`all`). */
  search: (query: string, all: boolean) => Promise<SearchResults>;
  /** The Start menu's list was read again: ask again. */
  onIndex: (listener: () => void) => Promise<() => void>;
  /** Icons for these keys (the rows on screen), sent as they load. */
  loadIcons: (keys: string[]) => Promise<void>;
  onSearchIcons: (listener: (icons: AppIcon[]) => void) => Promise<() => void>;
  /** Enter or a click: search closes and this happens. */
  choose: (choice: SearchChoice) => Promise<void>;
  /** What the Commands widget's commands do, for the same ones in search. */
  commands?: CommandCore;
}

/** What a menu's card asks of the core. */
export interface MenuCore {
  getMenu: () => Promise<MenuView | null>;
  onMenu: (listener: (menu: MenuView | null) => void) => Promise<() => void>;
  /** Menu `seq` is painted: the core reveals the card. */
  menuDrawn: (seq: number) => Promise<void>;
  /** A row chosen, or `null` (Esc). */
  choose: (seq: number, id: number | null) => Promise<void>;
}

/** What the tooltip asks of the core. */
export interface FlyoutCore {
  getFlyout: () => Promise<FlyoutView | null>;
  onFlyout: (listener: (view: FlyoutView | null) => void) => Promise<() => void>;
  /** Tooltip `seq` is laid out at this size (CSS px): the core sizes, places and shows it. */
  flyoutDrawn: (seq: number, width: number, height: number) => Promise<void>;
}

/** What Kaleo's Alt+Tab switcher asks of the core. */
export interface SwitcherCore {
  getSwitcher: () => Promise<SwitcherView | null>;
  onSwitcher: (listener: (view: SwitcherView | null) => void) => Promise<() => void>;
  /** Switcher `seq` is laid out at this size (CSS px), with these boxes for the windows' pictures, `pageMs` after the page heard of it: the core sizes, places and shows it. */
  switcherDrawn: (seq: number, width: number, height: number, boxes: SwitcherBox[], pageMs: number) => Promise<void>;
  /** The pointer moved on the card of window `id`, or pressed it (`down`): the core chooses it once the pointer has really moved. */
  pointSwitcher: (id: string, down: boolean) => Promise<void>;
  /** The card of window `id` was clicked: it comes forward. */
  chooseInSwitcher: (id: string) => Promise<void>;
  /** The close button of window `id`: its card goes once it has closed. */
  closeInSwitcher: (id: string) => Promise<void>;
}

/** What the window previews ask of the core. */
export interface PreviewCore extends IconSource {
  getPreview: () => Promise<WindowPreview | null>;
  onPreview: (listener: (preview: WindowPreview | null) => void) => Promise<() => void>;
  /** Layout `seq` is painted: the core shows the window and thumbnails. */
  previewDrawn: (seq: number) => Promise<void>;
  scrollPreview: (first: number) => Promise<void>;
  setPreviewHovered: (on: boolean) => Promise<void>;
  focusWindow: (id: string) => Promise<void>;
  closeWindow: (id: string) => Promise<void>;
  /** The pointer is on window `id`'s tile, or left the tiles (`null`): Peek. */
  peekPreview: (id: string | null) => Promise<void>;
  hidePreview: () => Promise<void>;
}

const fromAnswer = ({ widget, at, ring, again }: AlarmAnswer_Serialize) => ({ widget, at: at ?? 0, ring, again });

export const tauriCore: DockCore = {
  getPlacement: () => commands.getDockPlacement(),
  onPlacement: (listener) =>
    events.dockPlacementChanged.listen((event) => {
      listener(event.payload);
    }),
  ready: () => commands.dockReady(),
  settled: () => commands.dockSettled(),
  slid: (hidden) => commands.dockSlid(hidden),
  openMenu: (keyboard) => commands.openDockMenu(keyboard),
  dockPressed: (onIcon, opener) => commands.dockPressed(onIcon, opener),
  returnKeyboard: () => commands.returnKeyboard(),
  keysOn: (from, back) => commands.keysOn(from, back),
  setActive: (active) => commands.setDockActive(active),
  setRaised: (lifted, icons) => commands.setDockRaised(lifted, icons),
  reportHoverFrame: (latencyUs) => commands.reportHoverFrame(latencyUs),
  reportMotion: (reduced) => commands.reportMotion(reduced),
  reportPageFit: (fit) => commands.reportPageFit(fit),
  reportTray: (px) => commands.reportTray(px),
  reportTexts: (texts) => commands.reportDockTexts(texts),
  onPatches: (listener) =>
    events.dockPatchesChanged.listen((event) => {
      listener(event.payload);
    }),
  onPulse: (listener) =>
    events.dockPulse.listen(() => {
      listener();
    }),
  onFocusApps: (listener) =>
    events.focusApps.listen(() => {
      listener();
    }),
  onKeysToDock: (listener) =>
    events.keysToDock.listen((event) => {
      listener(event.payload);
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
  clickApp: (key, click) => commands.clickApp(key, click),
  openAppMenu: (key, anchor, keyboard, windowMenu) => commands.openAppMenu(key, anchor, keyboard, windowMenu),
  openMoreApps: (keys, anchor, keyboard) => commands.openMoreApps(keys, anchor, keyboard),
  reportBehind: (apps, icons) => commands.reportBehind(apps, icons),
  openStart: () => commands.openStart(),
  showDesktop: () => commands.showDesktop(),
  openSearch: (start, keyboard) => commands.openSearch(start, keyboard),
  showPreview: (key, anchor) => commands.showPreview(key, anchor),
  hidePreview: () => commands.hidePreview(),
  // The core speaks in the window's physical pixels.
  onFileOver: (listener) =>
    events.dockDragOver.listen(({ payload }) => {
      const ratio = window.devicePixelRatio || 1;
      listener(payload ? { x: (payload.x ?? 0) / ratio, y: (payload.y ?? 0) / ratio, visit: payload.visit } : null);
    }),
  fileOnIcon: (key, anchor, visit) => commands.dockDragIcon(key, anchor, visit),
  showTooltip: (key, anchor) => commands.showTooltip(key, anchor),
  hideTooltip: () => commands.hideTooltip(),
  getDragThreshold: () => commands.getDragThreshold(),
  dragStarted: () => commands.dragStarted(),
  dragApp: (key, end) => commands.dragApp(key, end),
  dragOutside: (key) => commands.dragOutside(key),
  onDragEscape: (listener) =>
    events.dragEscape.listen(() => {
      listener();
    }),
};

/**
 * What is drawn solid, for every page: for Settings and the license window
 * (`windows`) also where Windows' blur stays black.
 */
export const tauriSolid = (page: keyof Solid): SolidSource => ({
  getSolid: async () => (await commands.getSolid())[page],
  onSolid: (listener) =>
    events.solidChanged.listen((event) => {
      listener(event.payload[page]);
    }),
});

/** The PC's clock and its time zone, for every page. */
export const tauriZone: ZoneSource = {
  onTimeSet: (listener) => events.timeSet.listen(listener),
  isRight: (seen, putRight) => commands.pageZone(seen, putRight),
};

/** The user's glass, for every page. */
export const tauriGlass: GlassSource = {
  readGlass: () => commands.readGlass(),
  onGlass: (listener) =>
    events.glassChanged.listen((event) => {
      listener(event.payload);
    }),
  readFrost: () => commands.readFrost(),
};

/** The core leaves nothing out, but the event's type says it may. */
const scenesView = (view: BoundScenes): ScenesView => ({
  ...view,
  on: view.on ?? null,
  scenes: view.scenes.map((scene) => ({ ...scene, when: scene.when ?? null })),
});

/** The Scene that is on, for every page. */
export const tauriScenes: ScenesCore = {
  read: async () => scenesView(await commands.readScenes()),
  listen: (next) =>
    events.scenesChanged.listen((event) => {
      next(scenesView(event.payload));
    }),
  turnOn: (scene) => {
    send(commands.switchScene(scene));
  },
  setQuiet: (scene, on) => {
    send(commands.setSceneQuiet(scene, on));
  },
  setKeys: (on) => {
    send(commands.setSceneKeys(on));
  },
  setWhen: (scene, when) => {
    send(commands.setSceneWhen(scene, when));
  },
  setGames: (on) => {
    send(commands.setSceneGames(on));
  },
  apps: () => commands.readSceneApps(),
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
  peekPreview: (id) => commands.peekPreview(id),
  hidePreview: () => commands.hidePreview(),
};

export const tauriMenuCore: MenuCore = {
  getMenu: () => commands.getMenu(),
  onMenu: (listener) =>
    events.menuChanged.listen((event) => {
      listener(event.payload);
    }),
  menuDrawn: (seq) => commands.menuDrawn(seq),
  choose: (seq, id) => commands.menuChoose(seq, id),
};

export const tauriFlyoutCore: FlyoutCore = {
  getFlyout: () => commands.getFlyout(),
  onFlyout: (listener) =>
    events.flyoutChanged.listen((event) => {
      listener(event.payload);
    }),
  flyoutDrawn: (seq, width, height) => commands.flyoutDrawn(seq, width, height),
};

export const tauriSwitcherCore: SwitcherCore = {
  getSwitcher: () => commands.getSwitcher(),
  onSwitcher: (listener) =>
    events.switcherChanged.listen((event) => {
      listener(event.payload);
    }),
  switcherDrawn: (seq, width, height, boxes, pageMs) => commands.switcherDrawn(seq, width, height, boxes, pageMs),
  pointSwitcher: (id, down) => commands.pointSwitcher(id, down),
  chooseInSwitcher: (id) => commands.chooseInSwitcher(id),
  closeInSwitcher: (id) => commands.closeInSwitcher(id),
};

export const tauriTray: TrayCore = {
  getTray: () => commands.getTray(),
  onTray: (listener) =>
    events.trayChanged.listen((event) => {
      listener(event.payload);
    }),
  setVolume: (percent) => commands.setVolume(percent),
  setMuted: (muted) => commands.setMuted(muted),
  openTile: (tile, anchor, keyboard) => commands.openTrayTile(tile, anchor, keyboard),
  bell: {
    read: () => commands.notificationsBell(),
    listen: (hear) =>
      events.notificationBell.listen((event) => {
        hear(event.payload);
      }),
  },
  openBell: (anchor, keyboard) => commands.openBell(anchor, keyboard),
  privacy: {
    read: () => commands.privacyView(),
    listen: (hear) =>
      events.privacyChanged.listen((event) => {
        hear(event.payload);
      }),
    showFlyout: (anchor) => commands.showPrivacyFlyout(anchor),
    openSettings: () => commands.privacyOpenSettings(),
  },
  language: {
    read: () => commands.languageView(),
    listen: (hear) =>
      events.languageChanged.listen((event) => {
        hear(event.payload);
      }),
  },
  openLanguage: (anchor, keyboard) => commands.openLanguage(anchor, keyboard),
  windowsTray: {
    needed: () => commands.windowsTrayNeeded(),
    pointer: (on) => commands.windowsTrayPointer(on),
    open: (keyboard) => commands.windowsTrayOpen(keyboard),
  },
  getPanel: () => commands.getPanel(),
  onPanel: (listener) =>
    events.panelChanged.listen((event) => {
      listener(event.payload);
    }),
  openClockMenu: (anchor, keyboard) => commands.openClockMenu(anchor, keyboard),
  showTooltip: (tile, anchor) => commands.showTileTooltip(tile, anchor),
  hideTooltip: () => commands.hideTooltip(),
  setTrayOrder: (order) => commands.setTrayOrder(order),
  getTrayIcons: () => commands.getTrayIcons(),
  onTrayIcons: (listener) =>
    events.trayIconsChanged.listen((event) => {
      listener(event.payload);
    }),
  clickTrayIcon: (id, menu) => commands.clickTrayIcon(id, menu),
  placeTrayIcon: (id, slot) => commands.placeTrayIcon(id, slot),
  dragTrayIcon: (id, from, x, y) => commands.dragTrayIcon(id, from, x, y),
  iconDropSlot: (slot) => commands.iconDropSlot(slot),
  endTrayIconDrag: (id, from, x, y, own) => commands.endTrayIconDrag(id, from, x, y, own),
  onIconDragged: (listener) =>
    events.iconDragged.listen((event) => {
      listener(event.payload);
    }),
  showIconTooltip: (id, anchor) => commands.showIconTooltip(id, anchor),
  openHiddenIcons: (anchor, keyboard, dragging) => commands.openHiddenIcons(anchor, keyboard, dragging),
};

/** The File shelf (src/shelf): its widget, its tile in the dock and its flyout. */
const tauriShelf: ShelfCore = {
  read: async () => {
    const view = await commands.shelfRead();
    return view && { ...view, items: view.items.map(({ thumb, ...item }) => (thumb ? { ...item, thumb } : item)) };
  },
  listen: (hear) =>
    events.shelfChanged.listen(() => {
      hear();
    }),
  add: (paths) => commands.shelfAdd(paths),
  remove: (path) => {
    void commands.shelfRemove(path);
  },
  clearAll: () => {
    void commands.shelfClear();
  },
  dragOut: (path) => {
    void commands.shelfDrag(path);
  },
  // The core speaks in the window's physical pixels.
  dropped: (hear) =>
    events.shelfDropped.listen(({ payload }) => {
      const ratio = window.devicePixelRatio || 1;
      hear((payload.x ?? 0) / ratio, (payload.y ?? 0) / ratio);
    }),
  takeDropped: () => {
    void commands.shelfTakeDropped();
  },
  // Where a dropped file is taken, so a dragged one is told "copy" there
  // and nowhere else (src/shelf/dropPlaces.ts).
  placesAsked: (hear) =>
    events.dropPlacesAsked.listen(() => {
      hear();
    }),
  sayPlaces: (places) => {
    void commands.dropPlaces(places);
  },
  // The dock's page is told where a dragged file is, each time it moves.
  fileMoved: (hear) =>
    events.dockDragOver.listen(({ payload }) => {
      if (payload) hear();
    }),
  openFlyout: (anchor, keyboard) => {
    void commands.openShelf(anchor, keyboard);
  },
};

/** The bell's list, in the notifications panel (src/notifications/BellPanel.tsx). */
const tauriNotificationsList: NotificationsListCore = {
  read: (fresh) => commands.notificationsList(fresh),
  // The bell changes when one of Kaleo's own comes or goes and when Do
  // Not Disturb switches: the list asks again, without reading Windows.
  listen: (hear) =>
    events.notificationBell.listen(() => {
      hear();
    }),
  dismiss: (keys) => commands.notificationsClear(keys),
  clearAll: () => commands.notificationsClearAll(),
  closed: () => {
    void commands.notificationsListClosed();
  },
  setQuiet: (on) => {
    void commands.setQuiet(on);
  },
  openSettings: () => {
    void commands.notificationsOpenSettings();
  },
  openAccess: () => {
    void commands.notificationsOpenAccess();
  },
};

/** The keyboard layouts (src/language), for the list in the popups' window. */
const tauriLanguageList: LanguageListCore = {
  read: () => commands.languageView(),
  listen: (hear) =>
    events.languageChanged.listen((event) => {
      hear(event.payload);
    }),
  pick: (id) => commands.languageSwitch(id),
  openSettings: () => commands.languageOpenSettings(),
};

export const tauriControlCore: ControlCore = {
  notifications: tauriNotificationsList,
  shelf: tauriShelf,
  language: tauriLanguageList,
  getTrayIcons: tauriTray.getTrayIcons,
  onTrayIcons: tauriTray.onTrayIcons,
  clickTrayIcon: tauriTray.clickTrayIcon,
  placeTrayIcon: tauriTray.placeTrayIcon,
  dragTrayIcon: tauriTray.dragTrayIcon,
  iconDropSlot: tauriTray.iconDropSlot,
  endTrayIconDrag: tauriTray.endTrayIconDrag,
  onIconDragged: tauriTray.onIconDragged,
  getPanel: tauriTray.getPanel,
  onPanel: tauriTray.onPanel,
  getTray: tauriTray.getTray,
  onTray: tauriTray.onTray,
  getControl: () => commands.getControl(),
  onControl: (listener) =>
    events.controlChanged.listen((event) => {
      listener(event.payload);
    }),
  panelDrawn: (seq, width, height, glide, look) => commands.panelDrawn(seq, width, height, glide, look),
  closePanel: (seq) => commands.closePanel(seq),
  panelLeft: (seq) => commands.panelLeft(seq),
  setRadio: (radio, on) => commands.setRadio(radio, on),
  setVolume: tauriTray.setVolume,
  setMuted: tauriTray.setMuted,
  setMicMuted: (muted) => commands.setMicMuted(muted),
  setQuiet: (on) => commands.setQuiet(on),
  setWarmScreen: (on) => commands.setWarmScreen(on),
  setBrightness: (percent) => commands.setBrightness(percent),
  setOutput: (id) => commands.setOutput(id),
  openSettings: (tile) => commands.openSettingsTile(tile),
};

/** For the log: this part of a page couldn't be drawn. */
export const tauriFault = (what: string, why: string): void => {
  void commands.pageFault(what, why);
};

/** The user is using this page (src/used.ts). */
export const tauriUsed = (): void => {
  void commands.pageUsed();
};

/** The core's copies of what widgets keep (src/widgets/local/saved.ts). */
export const tauriSaved: SavedCore = {
  saveWidget: (key, value, at) => commands.saveWidget(key, value, at),
  savedWidgets: async () => (await commands.savedWidgets()).map(({ key, value, at }) => ({ key, value, at: at ?? 0 })),
};

/** What the desktop widgets' page asks of the core. */
export interface WidgetsCore {
  getWidgets: () => Promise<WidgetsView | null>;
  onWidgets: (listener: (view: WidgetsView | null) => void) => Promise<() => void>;
  /** What widgets keep that couldn't be written to the disk yet. */
  getUnsaved: () => Promise<Unsaved | null>;
  onUnsaved: (listener: (unsaved: Unsaved | null) => void) => Promise<() => void>;
  /** The widgets are painted: the window shows. `byClock` where the page was
   * given no frame, and only has them. */
  drawn: (byClock: boolean) => Promise<void>;
  /** A drag began or ended: the window's clip comes off or goes back. */
  dragging: (dragging: boolean) => Promise<void>;
  /** A widget dropped at (`x`, `y`), DIP from the work area's top-left. */
  move: (id: number, x: number, y: number) => Promise<void>;
  /** A widget's menu, at the pointer. */
  openMenu: (id: number, keyboard: boolean) => Promise<void>;
  /** F6 brought the keyboard to this widget. */
  onKeysToWidget: (listener: (id: number) => void) => Promise<() => void>;
  keysOn: (from: KeysPlace, back: boolean) => Promise<void>;
  /** Esc: the keyboard goes back to the window that had it. */
  returnKeyboard: () => Promise<void>;
  /** The PC's memory now, with up to `apps` apps holding the most. */
  readMemory: (apps: number) => Promise<MemoryView | null>;
  /** The processor now; `apps` asks for the busiest app too. */
  readCpu: (apps: boolean) => Promise<CpuView | null>;
  /** The battery now, or null on a PC without one. */
  readBattery: () => Promise<BatteryWidgetView_Serialize | null>;
  /** Battery saver's page in Windows Settings. */
  openBatterySaver: () => void;
  keepAwake: KeepAwakeCore;
  recycleBin: RecycleBinCore;
  nowPlaying: NowPlayingCore;
  weather: WeatherCore;
  agenda: AgendaCore;
  /** A Focus round or break ran out by itself: Kaleo's toast for it. */
  sessionEnded?: (session: SessionEnded) => void;
  local: LocalCore;
  online: OnlineCore;
}

/** What the dock's tiles of pinned widgets ask of the core. */
export interface DockWidgetsCore {
  getWidgets: () => Promise<WidgetsView | null>;
  onWidgets: (listener: (view: WidgetsView | null) => void) => Promise<() => void>;
  /** A tile's menu ("Unpin from dock") beside it. */
  openMenu: (id: number, anchor: PxRect, keyboard: boolean) => Promise<void>;
  /** The list of the widgets without room, beside the "+3" tile, or closes it; what was chosen in it. */
  openMoreWidgets: (widgets: HiddenWidget[], anchor: PxRect, keyboard: boolean) => Promise<HiddenWidgetChoice | null>;
  /** That list follows while it is open. */
  reportMoreWidgets: (widgets: HiddenWidget[]) => Promise<void>;
  readMemory: (apps: number) => Promise<MemoryView | null>;
  readCpu: (apps: boolean) => Promise<CpuView | null>;
  readBattery: WidgetsCore["readBattery"];
  keepAwake: Pick<KeepAwakeCore, "read" | "listen" | "start" | "stop">;
  recycleBin: Pick<RecycleBinCore, "read" | "open">;
  nowPlaying: Pick<NowPlayingCore, "read" | "listen" | "press">;
  weather: Pick<WeatherCore, "read" | "backOnline">;
  local: LocalCore;
  online: OnlineCore;
}

/** The apps Windows' Start menu lists. */
const startApps: NonNullable<LocalCore["apps"]> = {
  list: () => commands.readApps(),
  icon: (id) => commands.readAppIcon(id),
  open: (id) => {
    void commands.launchApp(id);
  },
};

/** A timer ran out: Kaleo's toast for it, posted once however many pages tell it. */
const sessionEnded = ({ kind, key, minutes, endedAt }: SessionEnded) => {
  void commands.sessionEnded(kind, key, minutes, endedAt);
};

export const tauriWidgetsCore: WidgetsCore = {
  sessionEnded,
  getWidgets: () => commands.getWidgets(),
  onWidgets: (listener) =>
    events.widgetsChanged.listen((event) => {
      listener(event.payload);
    }),
  getUnsaved: () => commands.unsavedWidgets(),
  onUnsaved: (listener) =>
    events.widgetsUnsaved.listen((event) => {
      listener(event.payload);
    }),
  drawn: (byClock) => commands.widgetsDrawn(byClock),
  dragging: (dragging) => commands.dragWidget(dragging),
  move: (id, x, y) => commands.moveWidget(id, x, y),
  openMenu: (id, keyboard) => commands.openWidgetMenu(id, keyboard),
  onKeysToWidget: (listener) =>
    events.keysToWidget.listen((event) => {
      listener(event.payload);
    }),
  keysOn: (from, back) => commands.keysOn(from, back),
  returnKeyboard: () => commands.returnKeyboard(),
  readMemory: (apps) => commands.readMemory(apps),
  readCpu: (apps) => commands.readCpu(apps),
  readBattery: () => commands.readBattery(),
  openBatterySaver: () => {
    void commands.openSettingsTile("batterySaver");
  },
  keepAwake: {
    read: () => commands.readKeepAwake(),
    listen: (listener) =>
      events.keepAwakeChanged.listen((event) => {
        listener(event.payload);
      }),
    start: (minutes) => {
      void commands.startKeepAwake(minutes);
    },
    stop: () => {
      void commands.stopKeepAwake();
    },
    setSwitches: (switches) => {
      void commands.setKeepAwakeOptions(switches);
    },
  },
  recycleBin: {
    read: () => commands.readRecycleBin(),
    open: () => {
      void commands.openRecycleBin();
    },
    empty: () => {
      void commands.emptyRecycleBin();
    },
  },
  nowPlaying: {
    read: () => commands.readNowPlaying(),
    listen: (listener) =>
      events.nowPlayingChanged.listen((event) => {
        listener(event.payload);
      }),
    press: (button) => {
      void commands.pressMediaButton(button);
    },
    readSound: () => commands.getTray().then((tray) => tray?.sound ?? null),
    listenSound: (listener) =>
      events.trayChanged.listen((event) => {
        listener(event.payload.sound ?? null);
      }),
    setMuted: (muted) => {
      void commands.setMuted(muted);
    },
    apps: startApps,
  },
  weather: {
    read: (latitude, longitude) => commands.readWeather(latitude, longitude),
    backOnline: () => commands.weatherBackOnline(),
    search: (query) => commands.searchCities(query),
    takeKeyboard: () => {
      void commands.widgetsTakeKeyboard();
    },
  },
  agenda: {
    read: () => commands.readAgenda(),
    listen: (listener) =>
      events.agendaChanged.listen((event) => {
        listener(event.payload);
      }),
    connect: (link) => commands.connectCalendar(link),
    paste: () => commands.pasteCalendarLink(),
    remove: () => commands.removeCalendar(),
    takeKeyboard: () => {
      void commands.widgetsTakeKeyboard();
    },
  },
  online: tauriOnlineCore,
  local: {
    searchCities: (query) => commands.searchCities(query),
    copyText: (text) => commands.copyText(text),
    pasteText: () => commands.pasteText(),
    setRings: (id, rings) =>
      commands.setRings(
        id,
        rings.map((ring) => ({ ...ring, id: ring.id ?? 0, name: ring.name ?? "", wall: ring.wall ?? null })),
      ),
    alarm: {
      stop: (id) => commands.alarmStop(id),
      snooze: (id) => commands.alarmSnooze(id),
      answer: async (id) => {
        const answer = await commands.alarmAnswer(id);
        return answer && fromAnswer(answer);
      },
      onAnswer: (listener) =>
        events.alarmAnswered.listen((event) => {
          listener(fromAnswer(event.payload));
        }),
    },
    readUse: async () => (await commands.readUse()).map(({ from, to }) => ({ from: from ?? 0, to: to ?? 0 })),
    setNudge: async (id, nudge) => {
      await commands.setNudge(id, nudge);
    },
    readScreens: () => commands.readScreens(),
    setScreen: (id, percent) => {
      void commands.setScreen(id, percent);
    },
    readWarm: () => commands.readWarm(),
    setWarm: (on) => {
      void commands.setWarmScreen(on);
    },
    setWarmStrength: (percent) => {
      void commands.setWarmStrength(percent);
    },
    setEvening: async (id, hours) => {
      await commands.setEvening(id, hours);
    },
    readUptime: async (history) => {
      const view = await commands.readUptime(history);
      if (!view) return null;
      const kept = view.history;
      return {
        since: view.since ?? 0,
        restart: view.restart,
        history: kept && { sleeps: kept.sleeps, on: kept.on.map(({ from, to }) => ({ from: from ?? 0, to: to ?? 0 })) },
      };
    },
    month: {
      read: () => commands.readMonth(),
      listen: (hear) =>
        events.agendaChanged.listen(() => {
          hear();
        }),
      connect: (link) => commands.connectCalendar(link),
      paste: () => commands.pasteCalendarLink(),
      remove: async () => {
        await commands.removeCalendar();
      },
    },
    readNetwork: async (since) =>
      (await commands.readNetwork(since)).map((link) => ({
        ...link,
        most: link.most ?? 0,
        trace: link.trace.map(({ at, down, up }) => ({ at: at ?? 0, down: down ?? 0, up: up ?? 0 })),
      })),
    readRouter: () => commands.readRouter(),
    readRadios: () => commands.readRadios(),
    setRadio: (radio, on) => {
      void commands.setRadio(radio, on);
    },
    readNearby: () => commands.readNearby(),
    joinNetwork: (profile) => commands.joinNetwork(profile),
    readDevices: () => commands.readDevices(),
    linkDevice: (id, on) => commands.linkDevice(id, on),
    readGpu: (apps) => commands.readGpu(apps),
    readDisks: () => commands.readDisks(),
    readContents: () => commands.readContents(),
    readCapacity: () => commands.readCapacity(),
    playing: {
      read: () => commands.readNowPlaying(),
      listen: (listener) =>
        events.nowPlayingChanged.listen((event) => {
          listener(event.payload);
        }),
      press: (button) => {
        void commands.pressMediaButton(button);
      },
    },
    seek: (ms) => commands.seekMedia(ms),
    volume: {
      read: async () => (await commands.getTray())?.sound ?? null,
      listen: (listener) =>
        events.trayChanged.listen((event) => {
          listener(event.payload.sound ?? null);
        }),
      set: (percent) => {
        void commands.setVolume(percent);
      },
      mute: (muted) => {
        void commands.setMuted(muted);
      },
    },
    readSounds: (apps) => commands.readSounds(apps),
    setAppVolume: (id, percent) => {
      void commands.setAppVolume(id, percent);
    },
    setOutput: (id) => {
      void commands.setOutput(id);
    },
    readSleep: async () => {
      const { from, to, ...rest } = await commands.readSleepTimer();
      return { ...rest, on: from === null || to === null ? null : { from, to } };
    },
    startSleep: (minutes, fade) => {
      void commands.startSleepTimer(minutes, fade);
    },
    stopSleep: () => {
      void commands.stopSleepTimer();
    },
    fadeSleep: (fade) => {
      void commands.fadeSleepTimer(fade);
    },
    readPlayed: async () => {
      const { tracks, times } = await commands.readPlayed();
      return { tracks: tracks.map((one) => ({ ...one, at: one.at ?? 0 })), times: times.map(({ from, to }) => ({ from: from ?? 0, to: to ?? 0 })) };
    },
    mixer: {
      obs: tauriOnlineCore.obs,
      watch: async () => {
        await commands.watchMix(true);
        return null;
      },
      leave: () => {
        void commands.watchMix(false);
      },
      listen: (listener) =>
        events.mixChanged.listen((event) => {
          listener(event.payload);
        }),
      mute: (name, muted) => commands.muteInObs(name, muted),
    },
    wave: {
      watch: async () => {
        await commands.watchWave();
        return null;
      },
      listen: (listener) =>
        events.waveChanged.listen((event) => {
          listener(event.payload);
        }),
    },
    quiet: {
      read: async () => (await commands.getTray())?.quiet ?? null,
      listen: (listener) =>
        events.trayChanged.listen((event) => {
          listener(event.payload.quiet);
        }),
      set: (on) => {
        void commands.setQuiet(on);
      },
    },
    readQuietUntil: async () => {
      const until = await commands.readQuietUntil();
      return { until: until && { from: until.from ?? 0, to: until.to ?? 0 } };
    },
    setQuietUntil: (to, wall) => {
      void commands.setQuietUntil(to, wall ?? null);
    },
    games: {
      read: readGames,
      listen: (listener) =>
        events.gamesChanged.listen(() => {
          void readGames().then(listener);
        }),
      art: (id) => commands.readGameArt(id),
      start: (id) => {
        void commands.startGame(id);
      },
    },
    openStore: (store, downloads) => {
      void commands.openGameStore(store, downloads);
    },
    readDownloads: async () => {
      const all = await commands.readDownloads();
      return all.map((one) => ({ ...one, had: one.had ?? 0, wanted: one.wanted ?? 0 }));
    },
    apps: startApps,
    notifications: {
      read: async (fresh) => {
        const view = await commands.notificationsWidget(fresh);
        return (
          view && {
            ...view,
            rows: view.rows.map((row) => ({ ...row, atMs: row.atMs ?? 0 })),
          }
        );
      },
      listen: (hear) => events.notificationsChanged.listen(hear),
      clear: async (keys) => {
        await commands.notificationsClear(keys);
      },
      openAccess: () => {
        void commands.notificationsOpenAccess();
      },
      apps: startApps,
    },
    readUsage: async () => {
      const { apps, slots } = await commands.readUsage();
      return { apps, slots: slots.map((slot) => ({ ...slot, at: slot.at ?? 0 })) };
    },
    unread: (list) => commands.listUnread(list),
    find: {
      quick: (query) => commands.findQuick(query),
      files: (query) => commands.findFiles(query),
      open: ({ id, kind }) => {
        void commands.openFound(id, kind);
      },
      web: (query, engine) => {
        void commands.searchWeb(query, engine);
      },
    },
    openSearch: (tile) => {
      void commands.openSearch(restingSlotPx(tile), false);
    },
    oneShot: (act) => commands.runOneShot(act),
    emptyBin: () => {
      void commands.emptyRecycleBin();
    },
    mic: {
      read: async () => ({ muted: await commands.readMic() }),
      mute: (muted) => {
        void commands.muteMic(muted);
      },
    },
    theme: {
      read: async () => ({ dark: await commands.readTheme() }),
      set: (dark) => commands.setTheme(dark),
    },
    git: {
      read: async (folders) => {
        const asked = folders.split("\n").filter((folder) => folder !== "");
        const repos = await commands.readRepos(asked);
        return Object.fromEntries(
          asked.map((folder, at) => {
            const repo = repos[at];
            if (!repo) return [folder, null];
            const { ahead, behind, files, last, ...rest } = repo;
            return [
              folder,
              {
                ...rest,
                apart: ahead === null || behind === null ? null : { ahead, behind },
                files: files.map(({ path, added, removed }) => ({ path, lines: added === null || removed === null ? null : { added, removed } })),
                last: last && { ...last, at: last.at ?? 0 },
              },
            ];
          }),
        );
      },
      pick: () => commands.pickRepo(),
    },
    ports: {
      read: () => commands.readPorts(),
      open: (port) => {
        void commands.openPort(port);
      },
    },
    readClaude: async () => {
      const { found, quarters, block } = await commands.readClaude();
      const count = (value: number | null) => value ?? 0;
      return {
        found,
        quarters: quarters.map(({ at, tokens, cached }) => ({ at: count(at), tokens: count(tokens), cached: count(cached) })),
        block: block && { from: count(block.from), to: count(block.to), tokens: count(block.tokens), cached: count(block.cached) },
      };
    },
    shelf: tauriShelf,
    clips: {
      read: async (search) => {
        const view = await commands.readClips(search);
        return { ...view, clips: view.clips.map((clip) => ({ ...clip, at: clip.at ?? 0 })) };
      },
      listen: (hear) => events.clipsChanged.listen(hear),
      copy: (id) => commands.copyClip(id),
      pin: (id, pinned) => {
        void commands.pinClip(id, pinned);
      },
      pause: (paused) => {
        void commands.pauseClips(paused);
      },
      clear: () => {
        void commands.clearClips();
      },
    },
    readDocker: async () => {
      const all = await commands.readDocker();
      return { containers: all };
    },
    ruler: {
      read: () => commands.readRuler(),
      listen: (hear) =>
        events.rulerChanged.listen(({ payload }) => {
          hear(payload);
        }),
      measure: () => {
        void commands.measure();
      },
      arm: (on) => commands.armRuler(on),
    },
    reference: {
      read: () => commands.readReference(),
      listen: (hear) =>
        events.referenceChanged.listen(() => {
          void commands.readReference().then(hear);
        }),
      picture: (side) => commands.readReferencePicture(side),
      pick: () => commands.pickReference(),
      drop: () => commands.dropReference(),
      arm: (on) => commands.armReference(on),
      set: (to) => {
        void commands.setReference({ opacity: null, through: null, top: null, shown: null, ...to });
      },
    },
    exports: {
      read: async () => (await commands.readExports()).map(fromExport),
      listen: (hear) =>
        events.exportsChanged.listen(() => {
          void commands.readExports().then((all) => {
            hear(all.map(fromExport));
          });
        }),
      folders: () => commands.readExportFolders(),
      addFolder: () => commands.addExportFolder(),
      removeFolder: (id) => commands.removeExportFolder(id),
      show: (id) => {
        void commands.showExport(id);
      },
      dismiss: (id) => {
        void commands.dismissExport(id);
      },
    },
    files: {
      downloads: (count) => readFiles("downloads", count),
      screenshots: (count) => readFiles("screenshots", count),
      pinned: () => readFiles("pinned", false),
      recent: () => readFiles("recent", false),
      // Sharp on a denser screen, too.
      picture: (id, side) => commands.readShot(id, Math.ceil(side * Math.min(2, window.devicePixelRatio))),
      open: (id) => {
        void commands.openFile(id);
      },
      show: (id) => {
        void commands.showFile(id);
      },
      copy: (id) => commands.copyFile(id),
      openFolder: (list) => {
        void commands.openFilesFolder(list);
      },
      pick: () => {
        void commands.pickPins();
      },
      unpin: (id) => {
        void commands.unpinFile(id);
      },
      dropped: (listener) =>
        events.filesDropped.listen(({ payload }) => {
          listener((payload.x ?? 0) / window.devicePixelRatio, (payload.y ?? 0) / window.devicePixelRatio);
        }),
      pinDropped: () => {
        void commands.pinDropped();
      },
      placesAsked: (hear) =>
        events.dropPlacesAsked.listen(() => {
          hear();
        }),
      sayPlaces: (places) => {
        void commands.dropPlaces(places);
      },
    },
    agenda: {
      read: () => commands.readAgenda(),
      listen: (listener) =>
        events.agendaChanged.listen((event) => {
          listener(event.payload);
        }),
    },
    openSettings: (link) => {
      void commands.openSettingsTile(link);
    },
    takeKeyboard: () => {
      void commands.widgetsTakeKeyboard();
    },
  },
};

export const tauriDockWidgetsCore: DockWidgetsCore = {
  getWidgets: tauriWidgetsCore.getWidgets,
  onWidgets: tauriWidgetsCore.onWidgets,
  openMenu: (id, anchor, keyboard) => commands.openDockWidgetMenu(id, anchor, keyboard),
  openMoreWidgets: (widgets, anchor, keyboard) => commands.openMoreWidgets(widgets, anchor, keyboard),
  reportMoreWidgets: (widgets) => commands.reportMoreWidgets(widgets),
  readMemory: tauriWidgetsCore.readMemory,
  readCpu: tauriWidgetsCore.readCpu,
  readBattery: tauriWidgetsCore.readBattery,
  keepAwake: tauriWidgetsCore.keepAwake,
  recycleBin: tauriWidgetsCore.recycleBin,
  nowPlaying: tauriWidgetsCore.nowPlaying,
  weather: tauriWidgetsCore.weather,
  local: tauriWidgetsCore.local,
  online: tauriOnlineCore,
};

/** A toast as the core gives it: a date that is no number shows as none. */
const toastNote = (note: ToastNote | null): Note | null =>
  note
    ? {
        ...note,
        atMs: note.atMs ?? 0,
        rows: note.rows.map((row) => ({ label: row.label, atMs: row.atMs ?? 0 })),
      }
    : null;

/** The toast's window (src-tauri/src/notifications.rs). */
export const tauriToastCore: ToastCore = {
  read: () => commands.toastNow().then(toastNote),
  listen: (next) =>
    events.notificationToast.listen((event) => {
      next(toastNote(event.payload));
    }),
  act: (id, action) => commands.toastAction(id, action),
  dismiss: (id) => commands.toastDismiss(id),
  done: () => commands.toastDone(),
  surface: (parts, resting) => commands.toastHit(physical(parts, window.devicePixelRatio || 1), resting),
  onLook: (listener) =>
    events.toastLook.listen((event) => {
      listener(event.payload);
    }),
  getLook: () => commands.toastLook(),
  lookDrawn: () => commands.toastLookDrawn(),
  onInput: (listener) =>
    events.toastInput.listen((event) => {
      // The core speaks in the window's physical pixels.
      const ratio = window.devicePixelRatio || 1;
      listener({ ...event.payload, x: event.payload.x / ratio, y: event.payload.y / ratio });
    }),
  leave: () => commands.toastLeave(),
};

/** The Focus timers as the Island reads and acts on them: lane 2's own functions. */
const focusTimers: FocusTimers = { runningEntry, entry, addMinute, toggle };

/** "Next event on the Island", the row in Settings (src/island/NextEventRow.tsx). */
export const tauriNextEventRowCore: NextEventRowCore = {
  read: () => commands.islandNextEvent(),
  listen: (hear) =>
    events.islandNextEventChanged.listen((event) => {
      hear(event.payload);
    }),
  set: (on) => {
    void commands.setIslandNextEvent(on);
  },
};

/** The Island: what plays, and its window shown or hidden. */
export const tauriIslandCore: IslandCore = {
  agenda: {
    read: tauriWidgetsCore.agenda.read,
    listen: tauriWidgetsCore.agenda.listen,
    shown: {
      read: () => commands.islandNextEvent(),
      listen: (hear) =>
        events.islandNextEventChanged.listen((event) => {
          hear(event.payload);
        }),
    },
  },
  nowPlaying: {
    read: tauriWidgetsCore.nowPlaying.read,
    listen: tauriWidgetsCore.nowPlaying.listen,
  },
  tray: {
    read: () => commands.getTray(),
    listen: (listener) =>
      events.trayChanged.listen((event) => {
        listener(event.payload);
      }),
  },
  apps: {
    read: () => commands.getApps(),
    listen: (listener) =>
      events.appsChanged.listen((event) => {
        listener(event.payload);
      }),
    icon: async (key) => (await commands.getAppIcons()).find((icon) => icon.key === key)?.url ?? null,
    // The app list comes before an app's icon is made: the launch
    // message takes the icon from here when its first ask found none.
    onIcons: (listener) =>
      events.appIconsAdded.listen((event) => {
        listener(event.payload);
      }),
  },
  minutesToFull: () => commands.readMinutesToFull(),
  // When Do Not Disturb ends by itself, for the Island's "Until 21:49".
  quietUntil: {
    read: () => commands.islandQuietUntil(),
    listen: (listener) =>
      events.islandQuietUntil.listen((event) => {
        listener(event.payload);
      }),
  },
  // A timer the Island shows ran out: Kaleo's toast for it, posted once.
  sessionEnded,
  // A Scene that starts with a timer came on: the Island's page starts it.
  onStartTimer: (listener) =>
    events.islandStartTimer.listen(() => {
      listener();
    }),
  // The ask itself is kept in the core until this page takes it, once.
  takeStartTimer: async () => {
    const ask = await commands.islandTakeTimer();
    return ask && { minutes: ask.minutes, focusWidget: ask.focusWidget ?? null };
  },
  live: (live) => commands.islandLive(live),
  onShown: (listener) =>
    events.islandShown.listen((event) => {
      listener(event.payload);
    }),
  // The Island steps aside for windows (KD-419): what the app knows of its
  // place, and that something lasting is live.
  way: {
    read: () => commands.islandWay(),
    listen: (listener) =>
      events.islandWay.listen((event) => {
        listener(event.payload);
      }),
  },
  waits: (waits) => commands.islandWaits(waits),
  wake: {
    at: (atMs) => commands.islandWakeAt(atMs),
    listen: (listener) =>
      events.islandTurn.listen(() => {
        listener();
      }),
  },
  onLook: (listener) =>
    events.islandLook.listen((event) => {
      listener(event.payload);
    }),
  getLook: () => commands.islandLook(),
  lookDrawn: () => commands.islandLookDrawn(),
  controls: {
    surface: (parts, resting) =>
      commands.islandHit(physical(parts, window.devicePixelRatio || 1), resting),
    onInput: (listener) =>
      events.islandInput.listen((event) => {
        // The core speaks in the window's physical pixels.
        const ratio = window.devicePixelRatio || 1;
        listener({ ...event.payload, x: event.payload.x / ratio, y: event.payload.y / ratio });
      }),
    media: (button) => commands.pressMediaButton(button),
    volume: (percent) => commands.setVolume(percent),
    quietOff: () => commands.setQuiet(false),
    quietOn: () => commands.setQuiet(true),
    // Lane 2's Focus timers, by their own functions: the Island shows a
    // paused one, acts on them (+1 min, pause), and names each by its
    // widget, as the widget itself does when it tells its end.
    timers: focusTimers,
    panel: (open) => commands.islandPanel(open),
    onPanelClosed: (listener) =>
      events.islandPanelClosed.listen(() => {
        listener();
      }),
    keys: {
      onHere: (listener) =>
        events.keysToIsland.listen(() => {
          listener();
        }),
      on: (back) => commands.keysOn("island", back),
      giveBack: () => commands.returnKeyboard(),
    },
    open: (link) => commands.islandOpenLink(link),
    scene: {
      read: async () => sceneTile(await tauriScenes.read()),
      listen: (next) =>
        tauriScenes.listen((view) => {
          next(sceneTile(view));
        }),
      open: () => commands.openScenes(),
    },
  },
};

/** The license window's core (src-tauri/src/license.rs). */
export const tauriLicenseCore: LicenseCore = {
  read: () => commands.readLicense(),
  listen: (next) => events.licenseChanged.listen((event) => {
    next(event.payload);
  }),
  activate: (key) => commands.activateLicense(key),
  check: () => commands.checkLicense(),
  free: () => commands.freeLicense(),
  size: (height) => {
    void commands.licenseSize(height).catch(() => undefined);
  },
  close: () => {
    void commands.closeLicense().catch(() => undefined);
  },
  startDock: () => {
    void commands.startLicensed().catch(() => undefined);
  },
  open: (link) => {
    void commands.openLicenseLink(link).catch(() => undefined);
  },
  onStartedAgain: (listener) =>
    events.dockPulse.listen(() => {
      listener();
    }),
};

/** A command the page doesn't wait for. */
function send(command: Promise<unknown>) {
  void command.catch(() => undefined);
}

/** The Wallpapers page of the Settings window. */
export const tauriWallpapersCore: WallpapersCore = {
  read: () => commands.readWallpapers(),
  listen: (next) =>
    events.wallpapersChanged.listen((event) => {
      next(event.payload);
    }),
  change: (change) => {
    send(commands.changeWallpapers(change));
  },
  chooseFolder: (scene) => {
    send(commands.chooseWallpaperFolder(scene));
  },
  picture: (id) => commands.wallpaperPicture(id).catch(() => null),
};

export const tauriSettingsCore: SettingsCore = {
  read: () => commands.readSettings(),
  listen: (next) =>
    events.settingsChanged.listen((event) => {
      next(event.payload);
    }),
  change: (change) => {
    send(commands.changeSetting(change));
  },
  drawn: () => {
    send(commands.settingsDrawn());
  },
  drag: (start) => {
    send(commands.dragSettings(start));
  },
  pressed: () => {
    send(commands.settingsPressed());
  },
  minimise: () => {
    send(commands.minimiseSettings());
  },
  close: () => {
    send(commands.closeSettings());
  },
  copyDiagnostics: () => {
    send(commands.copyDiagnostics());
  },
  scenes: tauriScenes,
  wallpapers: tauriWallpapersCore,
  quit: () => {
    send(commands.quitFromSettings());
  },
  calendar: {
    read: tauriWidgetsCore.agenda.read,
    listen: tauriWidgetsCore.agenda.listen,
    remove: () => {
      send(commands.removeCalendar());
    },
  },
  nextEvent: tauriNextEventRowCore,
  writeFeedback: () => commands.writeFeedback(),
  copyAddress: () => {
    send(commands.copySupportAddress());
  },
  library: {
    read: () => commands.readLibrary(),
    // The widgets are saved with the settings.
    listen: (next) =>
      events.settingsChanged.listen(() => {
        void commands.readLibrary().then(next);
      }),
    add: (kind, place) => {
      send(commands.addFromLibrary(kind, place));
    },
    place: (id, size) =>
      commands.placeWaiting(id, size).catch(() => ({ kind: "refused" as const })),
    remove: (id) => {
      send(commands.removeWaiting(id));
    },
    doing: {
      keepAwake: tauriWidgetsCore.keepAwake,
      readWarm: () => commands.readWarm(),
      readSleep: tauriWidgetsCore.local.readSleep,
      readQuietUntil: tauriWidgetsCore.local.readQuietUntil,
      clips: {
        paused: () => commands.clipsPaused(),
        listen: (hear) => events.clipsChanged.listen(hear),
      },
      alarm: tauriWidgetsCore.local.alarm,
    },
    // Loaded when the library first draws a preview, so no other page
    // carries every widget.
    Face: lazy(async () => ({ default: (await import("../widgets/Desktop")).Widget })),
  },
  update: {
    read: () => commands.readUpdate(),
    listen: (next) =>
      events.updateChanged.listen((event) => {
        next(event.payload);
      }),
    check: () => {
      send(commands.checkUpdate());
    },
    restart: () => {
      send(commands.restartToUpdate());
    },
  },
  license: {
    read: tauriLicenseCore.read,
    listen: tauriLicenseCore.listen,
    enterKey: () => {
      send(commands.openLicense());
    },
    free: tauriLicenseCore.free,
    open: tauriLicenseCore.open,
  },
};

export const tauriSearchCore: SearchCore = {
  getPanel: tauriControlCore.getPanel,
  onPanel: tauriControlCore.onPanel,
  panelDrawn: tauriControlCore.panelDrawn,
  closePanel: tauriControlCore.closePanel,
  panelLeft: tauriControlCore.panelLeft,
  getAppIcons: () => commands.getAppIcons(),
  onAppIcons: tauriCore.onAppIcons,
  search: (query, all) => commands.searchQuery(query, all),
  onIndex: (listener) =>
    events.searchIndexChanged.listen(() => {
      listener();
    }),
  loadIcons: (keys) => commands.searchIcons(keys),
  onSearchIcons: (listener) =>
    events.searchIconsAdded.listen((event) => {
      listener(event.payload);
    }),
  choose: (choice) => commands.searchChoose(choice),
  commands: tauriWidgetsCore.local,
};
