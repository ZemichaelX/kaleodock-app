// What the dock's page loads of the local widgets at start: which kinds
// there are. Their tiles come with the first one in the dock (tiles.test.ts).
import { Suspense, lazy } from "react";
import type { LocalKind, TileProps } from "./tiles";

const KINDS: Record<LocalKind, true> = {
  timer: true,
  worldClock: true,
  calculator: true,
  unitConverter: true,
  clock: true,
  alarm: true,
  sun: true,
  timeUntil: true,
  timeZones: true,
  trip: true,
  todos: true,
  quickNote: true,
  stickyNote: true,
  holidays: true,
  breakReminder: true,
  water: true,
  standUp: true,
  breathing: true,
  eyeRest: true,
  jsonFormatter: true,
  base64: true,
  uuid: true,
  colourPicker: true,
  colourCodes: true,
  palette: true,
  contrastChecker: true,
  brightness: true,
  warmScreen: true,
  uptime: true,
  networkSpeed: true,
  wifi: true,
  bluetooth: true,
  headphoneBattery: true,
  controllerBattery: true,
  gpu: true,
  gpuTemperature: true,
  diskSpace: true,
  batteryHealth: true,
  month: true,
  quoteOfTheDay: true,
  wordOfTheDay: true,
  miniPlayer: true,
  volume: true,
  audioOutput: true,
  sleepTimer: true,
  recentlyPlayed: true,
  waveform: true,
  doNotDisturb: true,
  sessionTimer: true,
  gameLibrary: true,
  downloadQueue: true,
  downloads: true,
  screenshots: true,
  screenshot: true,
  pinnedFiles: true,
  recentFiles: true,
  quickLauncher: true,
  search: true,
  commands: true,
  screenTime: true,
  gitBranch: true,
  devServers: true,
  portMonitor: true,
  claudeCode: true,
  clipboardHistory: true,
  dockerContainers: true,
  ruler: true,
  referenceImage: true,
  exportProgress: true,
  micLevel: true,
  notifications: true,
  fileShelf: true,
};

export function isLocal(kind: string): kind is LocalKind {
  return Object.hasOwn(KINDS, kind);
}

const Tile = lazy(async () => ({ default: (await import("./tiles")).LocalTile }));

/** A local widget's tile in the dock (DockWidgets.tsx). */
export function LocalTile(props: TileProps & { kind: LocalKind }) {
  return (
    <Suspense fallback={props.frame({ label: "Widget, loading", children: <span className="dock-w-figure">–</span> })}>
      <Tile {...props} />
    </Suspense>
  );
}
