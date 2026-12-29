// What the dock's page loads of the local widgets at start: which kinds
// there are. Their tiles come with the first one in the dock (tiles.test.ts).
import { StillLoading } from "../FirstWords";
import { Suspense, lazy } from "react";
import type { LocalKind, TileProps } from "./tiles";

/** Each kind by the name the menus and Narrator give it. */
export const LOCAL_NAMES: Record<LocalKind, string> = {
  timer: "Timer",
  worldClock: "World clock",
  calculator: "Calculator",
  unitConverter: "Unit converter",
  clock: "Clock",
  alarm: "Alarm",
  sun: "Sunrise and sunset",
  timeUntil: "Time until",
  timeZones: "Time zones",
  trip: "Trip countdown",
  todos: "To-dos",
  quickNote: "Quick note",
  stickyNote: "Sticky note",
  holidays: "Holidays",
  breakReminder: "Break reminder",
  water: "Water",
  standUp: "Stand up",
  breathing: "Breathing",
  eyeRest: "Eye rest",
  jsonFormatter: "JSON formatter",
  base64: "Base64",
  uuid: "UUID",
  colourPicker: "Colour picker",
  colourCodes: "Colour codes",
  palette: "Palette",
  contrastChecker: "Contrast checker",
  brightness: "Brightness",
  warmScreen: "Warm screen",
  uptime: "Uptime",
  networkSpeed: "Network speed",
  wifi: "Wi-Fi",
  bluetooth: "Bluetooth",
  headphoneBattery: "Headphone battery",
  controllerBattery: "Controller battery",
  gpu: "GPU",
  gpuTemperature: "GPU temperature",
  diskSpace: "Disk space",
  batteryHealth: "Battery health",
  month: "Month",
  quoteOfTheDay: "Quote of the day",
  wordOfTheDay: "Word of the day",
  miniPlayer: "Mini player",
  volume: "Volume",
  audioOutput: "Audio output",
  sleepTimer: "Sleep timer",
  recentlyPlayed: "Recently played",
  waveform: "Waveform",
  doNotDisturb: "Do not disturb",
  sessionTimer: "Session timer",
  gameLibrary: "Game library",
  downloadQueue: "Download queue",
  downloads: "Downloads",
  screenshots: "Screenshots",
  screenshot: "Screenshot",
  pinnedFiles: "Pinned files",
  recentFiles: "Recent files",
  quickLauncher: "Quick launcher",
  search: "Search",
  commands: "Commands",
  screenTime: "Screen time",
  gitBranch: "Git branch",
  devServers: "Dev servers",
  portMonitor: "Port monitor",
  claudeCode: "Claude Code usage",
  clipboardHistory: "Clipboard history",
  dockerContainers: "Docker containers",
  ruler: "Ruler",
  referenceImage: "Reference image",
  exportProgress: "Export progress",
  micLevel: "Mic level",
  notifications: "Notifications",
  fileShelf: "File shelf",
};

export function isLocal(kind: string): kind is LocalKind {
  return Object.hasOwn(LOCAL_NAMES, kind);
}

const Tile = lazy(async () => ({ default: (await import("./tiles")).LocalTile }));

/** A local widget's tile in the dock (DockWidgets.tsx). */
export function LocalTile(props: TileProps & { kind: LocalKind }) {
  return (
    <Suspense fallback={<StillLoading>{props.frame({ label: "Widget, loading", children: <span className="dock-w-figure">–</span> })}</StillLoading>}>
      <Tile {...props} />
    </Suspense>
  );
}
