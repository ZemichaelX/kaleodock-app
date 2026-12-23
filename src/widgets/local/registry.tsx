// The local widgets themselves, S, M and L. The dock reads tiles.tsx, so
// that its page loads none of these.
import type { ReactNode } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { AlarmWidget } from "./AlarmWidget";
import { Base64Widget } from "./Base64Widget";
import { BatteryHealthWidget } from "./BatteryHealthWidget";
import { DiskWidget } from "./DiskWidget";
import { GpuHeatWidget } from "./GpuHeatWidget";
import { GpuWidget } from "./GpuWidget";
import { BluetoothWidget } from "./BluetoothWidget";
import { BreakWidget } from "./BreakWidget";
import { BreathWidget } from "./BreathWidget";
import { BrightnessWidget } from "./BrightnessWidget";
import { CalculatorWidget } from "./CalculatorWidget";
import { batteryLog } from "./capacity";
import { ClockWidget } from "./ClockWidget";
import { ClipsWidget } from "./ClipsWidget";
import { CodesWidget } from "./CodesWidget";
import { ColourWidget } from "./ColourWidget";
import { ContrastWidget } from "./ContrastWidget";
import { ControllerWidget } from "./ControllerWidget";
import { DockerWidget } from "./DockerWidget";
import { ExportsWidget } from "./ExportsWidget";
import { EyeWidget } from "./EyeWidget";
import { HeadphonesWidget } from "./HeadphonesWidget";
import { HolidaysWidget } from "./HolidaysWidget";
import { JsonWidget } from "./JsonWidget";
import { MonthWidget } from "./MonthWidget";
import { NotificationsWidget } from "../../notifications/NotificationsWidget";
import { UNREAD } from "../../notifications/widgetCore";
import { MicLevelWidget } from "./MicLevelWidget";
import { MiniPlayerWidget } from "./MiniPlayerWidget";
import { NetworkWidget } from "./NetworkWidget";
import { OutputWidget } from "./OutputWidget";
import { PaletteWidget } from "./PaletteWidget";
import { QuickNoteWidget } from "./QuickNoteWidget";
import { QuoteWidget } from "./QuoteWidget";
import { ReferenceWidget } from "./ReferenceWidget";
import { RulerWidget } from "./RulerWidget";
import { SleepWidget } from "./SleepWidget";
import { PlayedWidget } from "./PlayedWidget";
import { QuietWidget } from "./QuietWidget";
import { ClaudeWidget } from "./ClaudeWidget";
import { CommandsWidget } from "./CommandsWidget";
import { DevServersWidget } from "./DevServersWidget";
import { GitWidget } from "./GitWidget";
import { LauncherWidget } from "./LauncherWidget";
import { PortsWidget } from "./PortsWidget";
import { ScreenTimeWidget } from "./ScreenTimeWidget";
import { SearchWidget } from "./SearchWidget";
import { commandStore } from "./commands";
import { repoStore } from "./git";
import { launchStore } from "./launcher";
import { searchStore } from "./search";
import { DownloadedWidget } from "./DownloadedWidget";
import { PinnedWidget } from "./PinnedWidget";
import { RecentWidget } from "./RecentWidget";
import { ScreenshotWidget } from "./ScreenshotWidget";
import { ScreenshotsWidget } from "./ScreenshotsWidget";
import { DownloadsWidget } from "./DownloadsWidget";
import { GamesWidget } from "./GamesWidget";
import { SessionWidget } from "./SessionWidget";
import { sessionStore } from "./games";
import { WaveWidget } from "./WaveWidget";
import { StandWidget } from "./StandWidget";
import { StickyWidget } from "./StickyWidget";
import { SunWidget } from "./SunWidget";
import { TimeUntilWidget } from "./TimeUntilWidget";
import { TimeZonesWidget } from "./TimeZonesWidget";
import { TimerWidget } from "./TimerWidget";
import { TodosWidget } from "./TodosWidget";
import { TripWidget } from "./TripWidget";
import { UnitConverterWidget } from "./UnitConverterWidget";
import { UptimeWidget } from "./UptimeWidget";
import { UuidWidget } from "./UuidWidget";
import { VolumeWidget } from "./VolumeWidget";
import { WarmWidget } from "./WarmWidget";
import { WaterWidget } from "./WaterWidget";
import { WifiWidget } from "./WifiWidget";
import { WordWidget } from "./WordWidget";
import { WorldClockWidget } from "./WorldClockWidget";
import { alarmStore } from "./alarms";
import { breakStore, standStore } from "./breaks";
import { sumStore } from "./calculator";
import type { LocalCore } from "./core";
import { countdownStore } from "./countdowns";
import { skipStore } from "./daily";
import { eyeStore } from "./eyes";
import { regionStore } from "./holidays";
import { pairStore, paletteStore } from "./palettes";
import { stickyStore } from "./stickies";
import { prune } from "./store";
import { timerStore } from "./timers";
import { converterStore } from "./units";
import { uuidStore } from "./uuids";
import { tripStore } from "./trips";
import { worldStore, zonesStore } from "./places";
import type { LocalKind } from "./tiles";
import { ShelfWidget } from "../../shelf/ShelfWidget";
import { NO_SHELF } from "../../shelf/shelfCore";

export type { LocalKind } from "./tiles";
export { isLocal } from "./dock";

export interface FaceProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: LocalCore;
}

interface LocalWidget {
  /** As the menus and Narrator say it. */
  name: string;
  Face: (props: FaceProps) => ReactNode;
  /** The prefix its settings are kept under. */
  keeps?: string;
  /** The prefix of what all of its kind keep together: gone with the last one. */
  shares?: string;
  /**
   * Its face keeps the core told of something (rings, nudges, the evening's
   * tint), so it goes on while the widget waits for room and isn't drawn.
   */
  works?: boolean;
}

/** Every local widget in this folder, by its kind (kaleo-core widgets.rs `WidgetKind`). */
export const LOCAL = {
  timer: {
    name: "Timer",
    Face: ({ core, ...face }) => <TimerWidget {...face} takeKeyboard={core.takeKeyboard} setRings={core.setRings} />,
    keeps: timerStore.prefix,
    works: true,
  },
  worldClock: {
    name: "World clock",
    Face: ({ core, ...face }) => <WorldClockWidget {...face} search={core.searchCities} takeKeyboard={core.takeKeyboard} />,
    keeps: worldStore.prefix,
  },
  calculator: {
    name: "Calculator",
    Face: ({ core, ...face }) => <CalculatorWidget {...face} takeKeyboard={core.takeKeyboard} copyText={core.copyText} />,
    keeps: sumStore.prefix,
  },
  unitConverter: {
    name: "Unit converter",
    Face: ({ core, ...face }) => <UnitConverterWidget {...face} takeKeyboard={core.takeKeyboard} />,
    keeps: converterStore.prefix,
  },
  clock: {
    name: "Clock",
    Face: ({ size, calendar, core }) => <ClockWidget size={size} calendar={calendar} search={core.searchCities} takeKeyboard={core.takeKeyboard} />,
  },
  alarm: {
    name: "Alarm",
    Face: AlarmWidget,
    keeps: alarmStore.prefix,
    works: true,
  },
  sun: {
    name: "Sunrise and sunset",
    Face: ({ size, calendar, core }) => <SunWidget size={size} calendar={calendar} search={core.searchCities} takeKeyboard={core.takeKeyboard} />,
  },
  timeUntil: {
    name: "Time until",
    Face: ({ core, ...face }) => <TimeUntilWidget {...face} takeKeyboard={core.takeKeyboard} />,
    keeps: countdownStore.prefix,
  },
  timeZones: {
    name: "Time zones",
    Face: ({ core, ...face }) => <TimeZonesWidget {...face} takeKeyboard={core.takeKeyboard} />,
    keeps: zonesStore.prefix,
  },
  trip: {
    name: "Trip countdown",
    Face: ({ core, ...face }) => <TripWidget {...face} takeKeyboard={core.takeKeyboard} />,
    keeps: tripStore.prefix,
  },
  // To-dos and notes are the user's own work: they stay when a widget is removed.
  todos: {
    name: "To-dos",
    Face: ({ size, calendar, core }) => <TodosWidget size={size} calendar={calendar} takeKeyboard={core.takeKeyboard} />,
  },
  quickNote: {
    name: "Quick note",
    Face: ({ size, calendar, core }) => <QuickNoteWidget size={size} calendar={calendar} takeKeyboard={core.takeKeyboard} />,
  },
  stickyNote: {
    name: "Sticky note",
    Face: ({ core, ...face }) => <StickyWidget {...face} takeKeyboard={core.takeKeyboard} />,
    keeps: stickyStore.prefix,
  },
  holidays: {
    name: "Holidays",
    Face: ({ core, ...face }) => <HolidaysWidget {...face} takeKeyboard={core.takeKeyboard} />,
    keeps: regionStore.prefix,
  },
  breakReminder: {
    name: "Break reminder",
    Face: BreakWidget,
    keeps: breakStore.prefix,
    works: true,
  },
  // One log of the day for every widget, so a second one doesn't start at nothing.
  water: {
    name: "Water",
    Face: WaterWidget,
    works: true,
  },
  standUp: {
    name: "Stand up",
    Face: StandWidget,
    keeps: standStore.prefix,
    works: true,
  },
  breathing: {
    name: "Breathing",
    Face: ({ size }) => <BreathWidget size={size} />,
  },
  eyeRest: {
    name: "Eye rest",
    Face: EyeWidget,
    keeps: eyeStore.prefix,
    works: true,
  },
  jsonFormatter: {
    name: "JSON formatter",
    Face: ({ size, core }) => <JsonWidget size={size} core={core} />,
  },
  base64: {
    name: "Base64",
    Face: ({ size, core }) => <Base64Widget size={size} core={core} />,
  },
  uuid: {
    name: "UUID",
    Face: UuidWidget,
    keeps: uuidStore.prefix,
  },
  colourPicker: {
    name: "Colour picker",
    Face: ({ size, core }) => <ColourWidget size={size} core={core} />,
  },
  colourCodes: {
    name: "Colour codes",
    Face: CodesWidget,
  },
  palette: {
    name: "Palette",
    Face: PaletteWidget,
    keeps: paletteStore.prefix,
  },
  contrastChecker: {
    name: "Contrast checker",
    Face: ContrastWidget,
    keeps: pairStore.prefix,
  },
  brightness: {
    name: "Brightness",
    Face: ({ size, calendar, core }) => <BrightnessWidget size={size} calendar={calendar} core={core} />,
  },
  // One tint, so one set of hours for every widget.
  warmScreen: {
    name: "Warm screen",
    Face: WarmWidget,
    works: true,
  },
  uptime: {
    name: "Uptime",
    Face: ({ size, calendar, core }) => <UptimeWidget size={size} calendar={calendar} core={core} />,
  },
  networkSpeed: {
    name: "Network speed",
    Face: ({ size, calendar, core }) => <NetworkWidget size={size} calendar={calendar} core={core} />,
  },
  wifi: {
    name: "Wi-Fi",
    Face: ({ size, calendar, core }) => <WifiWidget size={size} calendar={calendar} core={core} />,
  },
  bluetooth: {
    name: "Bluetooth",
    Face: ({ size, calendar, core }) => <BluetoothWidget size={size} calendar={calendar} core={core} />,
  },
  headphoneBattery: {
    name: "Headphone battery",
    Face: ({ size, calendar, core }) => <HeadphonesWidget size={size} calendar={calendar} core={core} />,
  },
  controllerBattery: {
    name: "Controller battery",
    Face: ({ size, core }) => <ControllerWidget size={size} core={core} />,
  },
  gpu: {
    name: "GPU",
    Face: ({ size, calendar, core }) => <GpuWidget size={size} calendar={calendar} core={core} />,
  },
  gpuTemperature: {
    name: "GPU temperature",
    Face: ({ size, calendar, core }) => <GpuHeatWidget size={size} calendar={calendar} core={core} />,
  },
  diskSpace: {
    name: "Disk space",
    Face: ({ size, calendar, core }) => <DiskWidget size={size} calendar={calendar} core={core} />,
  },
  batteryHealth: {
    name: "Battery health",
    Face: ({ id, size, calendar, core }) => <BatteryHealthWidget id={id} size={size} calendar={calendar} core={core} />,
    shares: batteryLog.prefix,
  },
  month: {
    name: "Month",
    Face: ({ size, calendar, core }) => <MonthWidget size={size} calendar={calendar} core={core} />,
  },
  quoteOfTheDay: {
    name: "Quote of the day",
    Face: QuoteWidget,
    keeps: skipStore.prefix,
  },
  wordOfTheDay: {
    name: "Word of the day",
    Face: ({ size }) => <WordWidget size={size} />,
  },
  miniPlayer: {
    name: "Mini player",
    Face: ({ size, core }) => <MiniPlayerWidget size={size} core={core} />,
  },
  volume: {
    name: "Volume",
    Face: ({ size, core }) => <VolumeWidget size={size} core={core} />,
  },
  audioOutput: {
    name: "Audio output",
    Face: ({ size, core }) => <OutputWidget size={size} core={core} />,
  },
  // One timer for the PC, so one entry for every widget.
  sleepTimer: {
    name: "Sleep timer",
    Face: ({ size, calendar, core }) => <SleepWidget size={size} calendar={calendar} core={core} />,
  },
  // The core keeps the list, and forgets it with the last widget.
  recentlyPlayed: {
    name: "Recently played",
    Face: ({ size, core }) => <PlayedWidget size={size} core={core} />,
  },
  waveform: {
    name: "Waveform",
    Face: ({ size, core }) => <WaveWidget size={size} core={core} />,
  },
  doNotDisturb: {
    name: "Do not disturb",
    Face: ({ size, calendar, core }) => <QuietWidget size={size} calendar={calendar} core={core} />,
  },
  // The core keeps the times, and forgets them with the last of the two.
  sessionTimer: {
    name: "Session timer",
    Face: SessionWidget,
    keeps: sessionStore.prefix,
  },
  gameLibrary: {
    name: "Game library",
    Face: ({ size, calendar, core }) => <GamesWidget size={size} calendar={calendar} core={core} />,
  },
  downloadQueue: {
    name: "Download queue",
    Face: ({ size, calendar, core }) => <DownloadsWidget size={size} calendar={calendar} core={core} />,
  },
  downloads: {
    name: "Downloads",
    Face: ({ size, calendar, core }) => <DownloadedWidget size={size} calendar={calendar} core={core} />,
  },
  screenshots: {
    name: "Screenshots",
    Face: ({ size, calendar, core }) => <ScreenshotsWidget size={size} calendar={calendar} core={core} />,
  },
  screenshot: {
    name: "Screenshot",
    Face: ({ size, calendar, core }) => <ScreenshotWidget size={size} calendar={calendar} core={core} />,
  },
  // The core keeps one list for the PC, as with the to-dos.
  pinnedFiles: {
    name: "Pinned files",
    Face: ({ size, calendar, core }) => <PinnedWidget size={size} calendar={calendar} core={core} />,
  },
  recentFiles: {
    name: "Recent files",
    Face: ({ size, calendar, core }) => <RecentWidget size={size} calendar={calendar} core={core} />,
  },
  quickLauncher: {
    name: "Quick launcher",
    Face: ({ id, size, core }) => <LauncherWidget id={id} size={size} core={core} />,
    keeps: launchStore.prefix,
  },
  search: {
    name: "Search",
    Face: ({ id, size, core }) => <SearchWidget id={id} size={size} core={core} />,
    keeps: searchStore.prefix,
  },
  commands: {
    name: "Commands",
    Face: ({ id, size, core }) => <CommandsWidget id={id} size={size} core={core} />,
    keeps: commandStore.prefix,
  },
  // The core keeps the times, and forgets them with the last widget that needs them.
  screenTime: {
    name: "Screen time",
    Face: ({ size, calendar, core }) => <ScreenTimeWidget size={size} calendar={calendar} core={core} />,
  },
  gitBranch: {
    name: "Git branch",
    Face: ({ id, size, calendar, core }) => <GitWidget id={id} size={size} calendar={calendar} core={core} />,
    keeps: repoStore.prefix,
  },
  devServers: {
    name: "Dev servers",
    Face: ({ size, calendar, core }) => <DevServersWidget size={size} calendar={calendar} core={core} />,
  },
  portMonitor: {
    name: "Port monitor",
    Face: ({ size, core }) => <PortsWidget size={size} core={core} />,
  },
  claudeCode: {
    name: "Claude Code usage",
    Face: ({ size, calendar, core }) => <ClaudeWidget size={size} calendar={calendar} core={core} />,
  },
  // Nothing is kept here: the core holds the clips in memory.
  clipboardHistory: {
    name: "Clipboard history",
    Face: ({ size, calendar, core }) => <ClipsWidget size={size} calendar={calendar} core={core} />,
  },
  dockerContainers: {
    name: "Docker containers",
    Face: ({ size, calendar, core }) => <DockerWidget size={size} calendar={calendar} core={core} />,
  },
  // One measurement and one picture for the PC; the core forgets them with the last widget.
  ruler: {
    name: "Ruler",
    Face: ({ size, core }) => <RulerWidget size={size} core={core} />,
  },
  // Links only, kept by the core (src/shelf); nothing is kept here.
  fileShelf: {
    name: "File shelf",
    Face: ({ size, core }) => <ShelfWidget size={size} core={core.shelf ?? NO_SHELF} />,
  },
  exportProgress: {
    name: "Export progress",
    Face: ({ size, calendar, core }) => <ExportsWidget size={size} calendar={calendar} core={core} />,
  },
  micLevel: {
    name: "Mic level",
    Face: ({ size, core }) => <MicLevelWidget size={size} core={core} />,
  },
  notifications: {
    name: "Notifications",
    Face: ({ size, calendar, core }) => <NotificationsWidget size={size} calendar={calendar} core={core.notifications ?? UNREAD} />,
  },
  referenceImage: {
    name: "Reference image",
    Face: ({ size, core }) => <ReferenceWidget size={size} core={core} />,
  },
} satisfies Record<LocalKind, LocalWidget>;

const entryOf = (kind: LocalKind): LocalWidget => LOCAL[kind];

/** A local widget's face on the desktop, for the shell's frame (Desktop.tsx). */
export function LocalFace({ kind, ...face }: FaceProps & { kind: LocalKind }) {
  const { Face } = entryOf(kind);
  return <Face {...face} />;
}

/** Whether a widget of `kind` has work to do while it isn't drawn. */
export function worksUnseen(kind: LocalKind): boolean {
  return entryOf(kind).works ?? false;
}

/** Forgets what removed widgets kept, so a new widget given an old id starts fresh. */
export function pruneLocal(items: readonly { id: number; kind: string }[]): void {
  for (const [kind, { keeps, shares }] of Object.entries<LocalWidget>(LOCAL)) {
    const ids = items.filter((item) => item.kind === kind).map((item) => item.id);
    if (keeps !== undefined) prune(keeps, ids);
    if (shares !== undefined && ids.length === 0) prune(shares, []);
  }
}
