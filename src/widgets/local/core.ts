import type { AgendaView } from "../../ipc/bindings";
import type { NowPlayingCore } from "../NowPlayingWidget";
import type { CitySearch } from "./spots";

/** A sound to come: once for a timer, over and over until it is stopped for an alarm. */
export interface Ring {
  /** Date.now() milliseconds. */
  at: number;
  alarm: boolean;
}

/** The PC in use from one time to another, in Date.now() milliseconds. */
export interface Stretch {
  from: number;
  to: number;
}

/** A sound after so much use of the PC (src-tauri/src/local/activity.rs). */
export interface Nudge {
  /** Minutes of use. */
  every: number;
  /** Minutes away that start it again. */
  rest: number;
  /** Seconds of the pause it asks for, after which it starts over by itself; 0 waits for the user. */
  lasts: number;
  /** The last one the user took by hand, or 0. */
  from: number;
  /** When it was snoozed, and until when. */
  snoozed: [number, number] | null;
  sound: boolean;
}

/** A screen whose brightness can be set. */
export interface ScreenLevel {
  id: number;
  builtIn: boolean;
  /** What the monitor calls itself, or empty. */
  name: string;
  /** "HDMI", or empty. */
  cable: string;
  /** 0 to 100. */
  percent: number;
}

export interface Screens {
  screens: readonly ScreenLevel[];
  /** Windows changes the brightness with the light in the room; null on a PC without a light sensor. */
  adapts: boolean | null;
}

/** Kaleo's warm tint now. */
export interface Warm {
  on: boolean;
  /** When its hours turn it off, or null without hours. */
  offAt: number | null;
}

/** How long Windows has run. */
export interface Uptime {
  since: number;
  /** An update waits for a restart. */
  restart: boolean;
  /** From Windows' event log; null when it wasn't asked for or can't be read. */
  history: { sleeps: number; on: readonly Stretch[] } | null;
}

/** Bits a second up to a moment. */
export interface Speed {
  /** Date.now() milliseconds. */
  at: number;
  down: number;
  up: number;
}

/** A connection in use (src-tauri/src/local/network.rs). */
export interface Link {
  wireless: boolean;
  /** The internet goes over this one. */
  main: boolean;
  /** The network's name, as Windows shows it. */
  name: string;
  /** Wi-Fi with encryption; null when Windows doesn't say. */
  secured: boolean | null;
  /** Wi-Fi's signal, 0 to 5. */
  bars: number | null;
  internet: boolean;
  /** Bits a second the adapter agreed on. */
  most: number;
  /** The last minute, oldest first; the last one is now. */
  trace: readonly Speed[];
  /** Bytes in and out since the time asked for. */
  used: number | null;
}

/** A Wi-Fi network in reach. */
export interface Nearby {
  name: string;
  /** 0 to 100. */
  signal: number;
  secured: boolean;
  /** The settings Windows saved for it, or empty. */
  profile: string;
  connected: boolean;
}

/** `state` says why there are none: location access is off, or Wi-Fi is. */
export interface NearbyNetworks {
  state: "found" | "denied" | "off";
  networks: readonly Nearby[];
}

/** "disabled": off by a switch on the PC or airplane mode. */
export type RadioState = "on" | "off" | "disabled";

/** Null for a radio the PC doesn't have. */
export interface Radios {
  wifi: RadioState | null;
  bluetooth: RadioState | null;
}

export type DeviceKind = "headphones" | "speaker" | "keyboard" | "mouse" | "controller" | "phone" | "computer" | "other";

/** A paired Bluetooth device (src-tauri/src/local/bluetooth.rs). */
export interface Device {
  id: number;
  name: string;
  kind: DeviceKind;
  connected: boolean;
  /** 0 to 100, as it last told Windows, or null. */
  battery: number | null;
  /** Minutes left at the rate it goes down, once that is known. */
  minutes: number | null;
  /** When it last connected. */
  last: number | null;
}

export interface Devices {
  /** The connected ones first, then the last used. */
  devices: readonly Device[];
  /** Xbox controllers: their battery from 0 (empty) to 3 (full), or null on a cable. */
  pads: readonly (number | null)[];
}

/** The PC's volume. */
export interface Level {
  /** 0 to 100. */
  volume: number;
  muted: boolean;
}

/** How a playback device is connected: "screen" is a monitor's own cable, "socket" the PC's headphone socket. */
export type OutputBy = "bluetooth" | "usb" | "screen" | "builtIn" | "socket" | "digital" | "virtual";

/** A playback device plugged in (src-tauri/src/local/sound.rs). */
export interface SoundOutput {
  id: string;
  name: string;
  kind: "headphones" | "speakers" | "screen";
  by: OutputBy;
  /** Sound goes here now. */
  main: boolean;
}

/** One program in Windows' volume mixer; Windows' own sounds are number 0. */
export interface MixerApp {
  id: number;
  name: string;
  icon: string | null;
  /** 0 to 100 of the PC's volume. */
  percent: number;
}

export interface Sounds {
  outputs: readonly SoundOutput[];
  /** Empty when they weren't asked for. */
  apps: readonly MixerApp[];
}

/** The sleep timer, one for the PC (src-tauri/src/local/sleep.rs). */
export interface Sleep {
  /** When it began and when the music pauses, in Date.now() milliseconds; null while it is off. */
  on: { from: number; to: number } | null;
  /** The minutes asked for, or null for the end of the track. */
  minutes: number | null;
  fade: boolean;
  /** The app that didn't take the last pause. */
  keptOn: string | null;
}

/** A track the user listened to (src-tauri/src/local/played.rs). */
export interface PlayedTrack {
  title: string;
  artist: string;
  app: string;
  art: string | null;
  icon: string | null;
  /** When it was last heard, in Date.now() milliseconds. */
  at: number;
}

export interface Played {
  /** The last one first, without the one that plays now. */
  tracks: readonly PlayedTrack[];
  /** When something played over the last two days, the oldest first. */
  times: readonly Stretch[];
}

/** How loud each part of the sound is, 0 to 100, and its beats a minute once they are steady. */
export interface WaveParts {
  bass: number;
  mid: number;
  treble: number;
  beat: number | null;
}

/** The PC's sound for a twelfth of a second (src-tauri/src/local/wave.rs). */
export interface WaveStep {
  /** 0 to 100. */
  level: number;
  /** Once a second. */
  parts: WaveParts | null;
}

/** Do not disturb, as the Control Center has it. */
export interface Quiet {
  on: boolean;
  /** Windows' own; false where only Kaleo Dock can be quiet. */
  windows: boolean;
  /** Windows hasn't answered yet. */
  pending: boolean;
}

/** A page of Windows Settings; "wifi" is Windows' own list of networks. */
export type SettingsLink = "display" | "nightLight" | "windowsUpdate" | "wifi" | "bluetooth" | "location" | "doNotDisturb";

export type GameStore = "steam" | "epic" | "gog" | "xbox" | "other";

export interface Game {
  id: string;
  name: string;
  store: GameStore;
  /** When it was last played; null when nobody knows. */
  played: number | null;
  installing: boolean;
}

/** A game played from one time to another. */
export interface GameSession {
  id: string;
  name: string;
  from: number;
  to: number;
}

export interface Games {
  /** The last played first. */
  games: Game[];
  /** Those of the last eight days, the oldest first. */
  sessions: GameSession[];
  /** The game that runs; its session is the last one, and its end the last time it was noted. */
  playing: string | null;
}

/** A game's picture as a `data:` URL, or only its icon. */
export interface GameArt {
  url: string;
  icon: boolean;
}

/** A game or an update that isn't all there yet. */
export interface Download {
  id: string;
  name: string;
  store: GameStore;
  /** Not installed before. */
  fresh: boolean;
  runs: boolean;
  paused: boolean;
  /** Bytes; `wanted` is 0 when the store doesn't say. */
  had: number;
  wanted: number;
  /** Bytes a second. */
  speed: number | null;
}

/** A file or folder of the user's. */
export interface FileEntry {
  id: string;
  name: string;
  folder: boolean;
  bytes: number;
  /** When it came, was opened or was changed, by the list it is in. */
  at: number;
  /** The folder it is in. */
  place: string | null;
  /** The app that opens it; only for a recent file. */
  app: string | null;
  /** What a pinned folder holds. */
  items: number | null;
  /** Moved, deleted, or on a drive that is away. */
  gone: boolean;
}

/** A file that an app writes, or wrote today, in a watched folder. */
export interface Export {
  id: number;
  name: string;
  bytes: number;
  /** Bytes a second; null until it can be told. */
  speed: number | null;
  /** Paused: not grown for ten seconds, and still open. */
  state: "writing" | "paused" | "done";
  started: number;
  /** 0 until it is done. */
  ended: number;
  /** Done, and the user has seen it. */
  dismissed: boolean;
}

export interface ExportFolder {
  id: string;
  name: string;
  /** Moved, deleted, or on a drive that is away. */
  gone: boolean;
}

/** A download a browser is still writing. */
export interface FilePart {
  id: string;
  /** Null until the browser gives it one. */
  name: string | null;
  bytes: number;
  /** Bytes a second. */
  speed: number | null;
}

export interface Files {
  /** The newest first; pinned files in the order they were pinned. */
  files: FileEntry[];
  coming: FilePart[];
  today: number;
  todayBytes: number;
  /** The whole folder's size, once counted; not `whole` when it has too many files to count. */
  folder: { bytes: number; whole: boolean } | null;
  /** Windows keeps no recent files, by the user's setting. */
  off: boolean;
}

/** A smaller copy of a picture, and the size of the real one. */
export interface Shot {
  url: string;
  wide: number;
  high: number;
}

/** An app on this PC. */
export interface AppName {
  id: string;
  name: string;
}

/** The time apps were in front, over the last two weeks. */
export interface Usage {
  apps: AppName[];
  /** `ms` of one app, by its place in `apps`, in the quarter of an hour from `at`; the oldest first. */
  slots: { at: number; app: number; ms: number }[];
}

export type FoundKind = "app" | "file" | "folder" | "setting";

/** What a search found. */
export interface Found {
  id: string;
  name: string;
  /** The folder a file is in. */
  place: string | null;
  kind: FoundKind;
}

export type WebSearch = "google" | "bing" | "duckDuckGo";

/** What nothing else in the app does yet: the lock screen, sleep, emptying the clipboard, a File Explorer window. */
export type OneShot = "lock" | "sleep" | "forget" | "explorer";

/** What the local widgets ask of the core. Everything else they work out in the page. */
/** A container of the Docker engine on this PC. */
export interface Container {
  id: string;
  name: string;
  image: string;
  /** Docker Compose's project, and what it calls this one in it. */
  project: string | null;
  service: string | null;
  running: boolean;
  /** The ports of this PC that lead to it. */
  ports: number[];
  /** 0 to 100 of all the PC's processors; null until it was read twice. */
  cpu: number | null;
  /** In bytes. */
  memory: number | null;
}

export interface Docker {
  /** The running ones first; null when no engine answers. */
  containers: Container[] | null;
}

/** What Ruler measured, in the screen's own pixels. */
export interface Measure {
  width: number;
  height: number;
}

/** The picture above the user's work: one for the PC. */
export interface Reference {
  /** Without its ending; null until one was picked. */
  name: string | null;
  /** Another one for another file. */
  key: string;
  /** 15 to 100. */
  opacity: number;
  /** Clicks go to what is under it. */
  through: boolean;
  /** Above every other window. */
  top: boolean;
  /** On the screen now. */
  shown: boolean;
}

export interface LocalCore {
  /** The widgets window takes the keyboard, so a field gets the typing. */
  takeKeyboard: () => void;
  /** The app's own city list, on the PC. */
  searchCities: CitySearch;
  /** Puts `text` on the clipboard. */
  copyText: (text: string) => Promise<void>;
  /** The clipboard's text, read when the user asks for it; null if it holds none. */
  pasteText?: () => Promise<string | null>;
  /** The rings widget `id` has coming, in place of the ones it had. The core rings them, so they ring while the page sleeps. */
  setRings?: (id: number, rings: Ring[]) => Promise<void>;
  /** Stops the sound that is ringing. */
  hush?: () => Promise<void>;
  /** When the PC was in use in the last day; kept only while a widget has a nudge. */
  readUse?: () => Promise<Stretch[]>;
  /** The nudge widget `id` wants, in place of the one it had, or none. */
  setNudge?: (id: number, nudge: Nudge | null) => Promise<void>;
  /** The screens that can be dimmed, now. */
  readScreens?: () => Promise<Screens | null>;
  setScreen?: (id: number, percent: number) => void;
  readWarm?: () => Promise<Warm | null>;
  setWarm?: (on: boolean) => void;
  /** How warm it is, 0 to 100. */
  setWarmStrength?: (percent: number) => void;
  /** The hours widget `id` wants the warm tint on over the next days, or none. The core keeps them, so they work while the page sleeps. */
  setEvening?: (id: number, hours: Stretch[] | null) => Promise<void>;
  /** `history` reads the event log too. */
  readUptime?: (history: boolean) => Promise<Uptime | null>;
  openSettings?: (link: SettingsLink) => void;
  /** The connections in use; `since` asks for the bytes used from then on too. */
  readNetwork?: (since: number | null) => Promise<readonly Link[] | null>;
  /** How long the router takes to answer, in milliseconds; null inside when it doesn't. */
  readRouter?: () => Promise<{ ms: number | null } | null>;
  readRadios?: () => Promise<Radios | null>;
  /** The Control Center's own switch. */
  setRadio?: (radio: "wifi" | "bluetooth", on: boolean) => void;
  /** The networks in reach. Only when the user asks: Windows keeps them behind location access. */
  readNearby?: () => Promise<NearbyNetworks>;
  /** Joins by the settings Windows saved; false when it can't. */
  joinNetwork?: (profile: string) => Promise<boolean>;
  readDevices?: () => Promise<Devices | null>;
  /** Connects or disconnects headphones or a speaker; false when it can't. */
  linkDevice?: (id: number, on: boolean) => Promise<boolean>;
  /** What plays, as Now playing reads it. */
  playing?: Pick<NowPlayingCore, "read" | "listen" | "press">;
  /** Moves the track to `ms`; false when the app that plays doesn't take it. */
  seek?: (ms: number) => Promise<boolean>;
  /** The PC's volume, which the core tells about by itself. */
  volume?: {
    read: () => Promise<Level | null>;
    listen: (listener: (level: Level | null) => void) => Promise<() => void>;
    set: (percent: number) => void;
    mute: (muted: boolean) => void;
  };
  /** The playback devices; `apps` asks for the volume mixer too. */
  readSounds?: (apps: boolean) => Promise<Sounds | null>;
  setAppVolume?: (id: number, percent: number) => void;
  /** The Control Center's own switch. */
  setOutput?: (id: string) => void;
  readSleep?: () => Promise<Sleep | null>;
  /** Pauses what plays after `minutes`, or at the end of the track for null. */
  startSleep?: (minutes: number | null, fade: boolean) => void;
  stopSleep?: () => void;
  fadeSleep?: (fade: boolean) => void;
  /** Kept only while a Recently played widget is on the desktop. */
  readPlayed?: () => Promise<Played>;
  wave?: {
    /** Asks for steps for the next few seconds. */
    watch: () => Promise<null>;
    listen: (listener: (step: WaveStep) => void) => Promise<() => void>;
  };
  quiet?: {
    read: () => Promise<Quiet | null>;
    listen: (listener: (quiet: Quiet | null) => void) => Promise<() => void>;
    set: (on: boolean) => void;
  };
  /** When Do not disturb began and ends; null inside when it has no end. */
  readQuietUntil?: () => Promise<{ until: Stretch | null } | null>;
  /** Do not disturb until `to`. */
  setQuietUntil?: (to: number) => void;
  /** The calendar Next event reads. */
  agenda?: {
    read: () => Promise<AgendaView | null>;
    listen: (listener: (view: AgendaView | null) => void) => Promise<() => void>;
  };
  /** The games on this PC. The times are kept only while a Game library or Session timer is on the desktop. */
  games?: {
    read: () => Promise<Games | null>;
    listen: (listener: (games: Games | null) => void) => Promise<() => void>;
    /** Null when there is none; the id "steam" is Steam itself. */
    art: (id: string) => Promise<GameArt | null>;
    start: (id: string) => void;
  };
  /** Opens a store's own app, on its downloads where it can. */
  openStore?: (store: GameStore, downloads: boolean) => void;
  readDownloads?: () => Promise<Download[] | null>;
  /** The user's own files. Only one a list gave can be opened; nothing is changed or deleted. */
  files?: {
    /** `count` asks for the folder's size too. */
    downloads: (count: boolean) => Promise<Files | null>;
    screenshots: (count: boolean) => Promise<Files | null>;
    pinned: () => Promise<Files | null>;
    recent: () => Promise<Files | null>;
    /** `side` is the shorter side it is drawn at. */
    picture: (id: string, side: number) => Promise<Shot | null>;
    open: (id: string) => void;
    /** Shows it in File Explorer. */
    show: (id: string) => void;
    /** Puts the file on the clipboard. */
    copy: (id: string) => Promise<boolean>;
    openFolder: (folder: "downloads" | "screenshots") => void;
    /** Windows' own dialog, for files to pin. */
    pick: () => void;
    unpin: (id: string) => void;
    /** Files were dropped on the widgets, at this place on the page. */
    dropped: (listener: (x: number, y: number) => void) => Promise<() => void>;
    /** Pins the files dropped last. */
    pinDropped: () => void;
  };
  /** The containers of the Docker engine on this PC; nothing here starts or stops one. */
  readDocker?: () => Promise<Docker | null>;
  ruler?: {
    read: () => Promise<Measure | null>;
    listen: (listener: (measure: Measure | null) => void) => Promise<() => void>;
    /** Lets the user drag over something on the screen. */
    measure: () => void;
    /** The shortcut on or off; whether it works now. */
    arm: (on: boolean) => Promise<boolean>;
  };
  exports?: {
    /** Those being written first, the newest first. */
    read: () => Promise<readonly Export[]>;
    /** Hears of a file or a folder that changed. */
    listen: (listener: (exports: readonly Export[]) => void) => Promise<() => void>;
    folders: () => Promise<readonly ExportFolder[]>;
    /** Windows' own dialog. */
    addFolder: () => Promise<void>;
    removeFolder: (id: string) => Promise<void>;
    /** In its folder; with null the first folder that is watched. */
    show: (id: number | null) => void;
    dismiss: (id: number) => void;
  };
  reference?: {
    read: () => Promise<Reference | null>;
    listen: (listener: (reference: Reference | null) => void) => Promise<() => void>;
    /** A small copy, its longer side `side`; null when the picture is gone. */
    picture: (side: number) => Promise<string | null>;
    /** Windows' own dialog. False when Windows can't read what was picked. */
    pick: () => Promise<boolean>;
    /** Takes the picture dropped last. False when there was none. */
    drop: () => Promise<boolean>;
    arm: (on: boolean) => Promise<boolean>;
    set: (to: Partial<Pick<Reference, "opacity" | "through" | "top" | "shown">>) => void;
  };
  /** The apps Windows' Start menu lists, those pinned to the dock first. */
  apps?: {
    list: () => Promise<(AppName & { pinned: boolean })[]>;
    icon: (id: string) => Promise<string | null>;
    /** Brings it to the front, or starts it. */
    open: (id: string) => void;
  };
  /** Kept only while a Screen time or Quick launcher is on the desktop. */
  readUsage?: () => Promise<Usage | null>;
  find?: {
    /** Apps and pages of Windows Settings. */
    quick: (query: string) => Promise<Found[]>;
    /** The user's files, by name; the first question of a search takes a moment. */
    files: (query: string) => Promise<Found[]>;
    open: (found: Found) => void;
    /** Opens the browser with the words. */
    web: (query: string, engine: WebSearch) => void;
  };
  /** The dock's own Start search, over the tile that was pressed. */
  openSearch?: (tile: Element) => void;
  /** False when Windows didn't take it. */
  oneShot?: (act: OneShot) => Promise<boolean>;
  emptyBin?: () => void;
  /** Whether the microphone is off for every app; null inside without one. */
  mic?: {
    read: () => Promise<{ muted: boolean | null }>;
    mute: (muted: boolean) => void;
  };
}
