import type { AgendaView, LinkAnswer, MixView, PxRect } from "../../ipc/bindings";
import type { NotificationsCore } from "../../notifications/widgetCore";
import type { ShelfCore } from "../../shelf/shelfCore";
import type { NowPlayingCore } from "../nowPlaying";
import type { ObsCore } from "../online/obs";
import type { CitySearch } from "./spots";

/** A sound to come: once for a timer, over and over until it is stopped for an alarm. */
export interface Ring {
  /** Date.now() milliseconds. */
  at: number;
  /** What the clock on the wall shows then (zone/moments.ts), for one that goes by that: the core follows the PC into another zone. */
  wall?: number | null;
  /** Which of the widget's alarms, so each is missed once; none for a timer. */
  id?: number;
  alarm: boolean;
  /** What an alarm is called, for the toast that says it rings. */
  name?: string;
}

/** What the user said to a widget's alarm, in Date.now() milliseconds. */
export interface AlarmAnswer {
  widget: number;
  at: number;
  /** The alarm that rang, by the time it was set for; null if none did. */
  ring: number | null;
  /** When it rings again, if it was snoozed. */
  again: number | null;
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
  /** Sounds again after each further `every` without that rest. */
  again: boolean;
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
  /** What it goes over, as the Control Center's first tile has it. */
  over: "wifi" | "cable" | "cellular" | "other";
  /** The internet goes over this one, a VPN's included. */
  main: boolean;
  /** The network's name, as Windows shows it. */
  name: string;
  /** Wi-Fi with encryption; null when Windows doesn't say. */
  secured: boolean | null;
  /** Wi-Fi's or a phone network's signal, 0 to 5. */
  bars: number | null;
  internet: boolean;
  /** Bits a second the adapter agreed on; 0 for one that is only software. */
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

/** A moment on a chart. */
export interface Past {
  /** Milliseconds ago. */
  ago: number;
  value: number;
}

/** The graphics card (src-tauri/src/local/gpu.rs). Null where its driver doesn't say. */
export interface Gpu {
  /** "GeForce RTX 3070", or empty. */
  name: string;
  /** 0 to 100, the busiest of its engines. */
  load: number;
  mhz: number | null;
  /** Megabytes in use, and all there are. */
  usedMb: number;
  memoryMb: number;
  /** It has no memory of its own and uses the PC's. */
  shared: boolean;
  /** In °C, now and where the card starts to slow itself down. */
  heat: number | null;
  limit: number | null;
  /** Switched off while the PC's other card does the work. */
  resting: boolean;
  /** Of the most it may draw, 0 to 100. */
  power: number | null;
  /** Turns a minute. */
  fan: number | null;
  /** The last minute's load and the last ten minutes' heat, oldest first. */
  loads: readonly Past[];
  heats: readonly Past[];
  /** The busiest apps, when asked for. The icon is a data address. */
  apps: readonly { name: string; icon: string | null; load: number }[];
}

/** A drive in the PC (src-tauri/src/local/disks.rs), Windows' own first. */
export interface Disk {
  /** "C:" */
  letter: string;
  /** The name the user gave it, or empty. */
  name: string;
  freeMb: number;
  sizeMb: number;
}

/** What is on Windows' drive. */
export interface DiskContents {
  /** In the Recycle Bin, on every drive. */
  binMb: number | null;
  /** By kind; null until the folders have been counted, which takes a minute or two. */
  counted: { appsMb: number; mediaMb: number } | null;
}

/** How much the battery still holds (src-tauri/src/local/capacity.rs). */
export interface Capacity {
  /** 0 to 100. */
  health: number;
  cycles: number | null;
  /** Thousandths of a watt-hour; null where Windows doesn't give them. */
  sizes: { full: number; designed: number } | null;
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
export type SettingsLink = "display" | "nightLight" | "windowsUpdate" | "wifi" | "bluetooth" | "location" | "storage" | "doNotDisturb";

/** The calendar the user linked, a month either way (src-tauri/src/calendar.rs). */
export interface MonthCore {
  read: () => Promise<AgendaView>;
  /** Hears when the calendar was read again, set or removed. */
  listen: (hear: () => void) => Promise<() => void>;
  /** Reads the calendar at the link and keeps it. */
  connect: (link: string) => Promise<LinkAnswer>;
  /** The link on the clipboard, if it holds one. */
  paste: () => Promise<string | null>;
  remove: () => Promise<void>;
}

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

/** What a search found among the user's files. */
export interface FoundFiles {
  found: Found[];
  /** False when there are more files than Search reads. */
  all: boolean;
}

export type WebSearch = "google" | "bing" | "duckDuckGo";

/** What nothing else in the app does yet: the lock screen, sleep, emptying the clipboard, a File Explorer window. */
/** Something the user copied (src-tauri/src/local/clips): the start of its text. */
export interface Clip {
  id: number;
  text: string;
  /** There is more than the text here. */
  cut: boolean;
  at: number;
  pinned: boolean;
}

/** Clipboard history, the last one first. The core keeps it in memory only. */
export interface Clips {
  paused: boolean;
  /** How many there are, found or not. */
  kept: number;
  /** No more can be pinned. */
  full: boolean;
  clips: readonly Clip[];
}

export interface ClipsCore {
  /** The ones with all the words of `search` in them. */
  read: (search: string) => Promise<Clips | null>;
  /** Hears that something was copied, pinned, paused or cleared. */
  listen: (hear: () => void) => Promise<() => void>;
  /** Puts one back on the clipboard; false when it can't. */
  copy: (id: number) => Promise<boolean>;
  pin: (id: number, pinned: boolean) => void;
  pause: (paused: boolean) => void;
  /** Forgets all of them, the pinned ones too. */
  clear: () => void;
}

export type OneShot = "lock" | "sleep" | "forget" | "explorer";

/** A file that isn't as in the last commit; no lines for a picture. */
export interface RepoChange {
  path: string;
  lines: { added: number; removed: number } | null;
}

/** A folder git keeps track of (src-tauri/src/local/git). */
export interface Repo {
  /** The folder's name. */
  name: string;
  /** The branch, or the start of the commit's id without one. */
  branch: string;
  /** Not on any branch. */
  loose: boolean;
  /** What it is compared with: "main", or "origin" on that one itself. */
  base: string | null;
  /** Commits only this branch has, and only the other one, as last fetched. */
  apart: { ahead: number; behind: number } | null;
  /** Null when the folder is too big to look through. */
  changed: number | null;
  files: readonly RepoChange[];
  last: { title: string; author: string; mine: boolean; at: number } | null;
}

/** By the folder asked for; null where there is no repository. */
export type Repos = Readonly<Record<string, Repo | null>>;

/** A program that waits for connections (src-tauri/src/local/ports.rs). */
export interface Port {
  port: number;
  pid: number;
  /** "node" */
  program: string;
  /** "next dev", when that says more. */
  runs: string | null;
  /** Its project's folder. */
  project: string | null;
  /** When it was started. */
  since: number | null;
  kind: "web" | "database" | "other";
  /** Something a developer would have started. */
  dev: boolean;
  /** One of Windows' own. */
  windows: boolean;
}

/** `cached` were read again from the cache, which counts far less. */
export interface Tokens {
  tokens: number;
  cached: number;
}

/** What Claude Code used on this PC (src-tauri/src/local/claude.rs). */
export interface ClaudeUse {
  /** False when it was never used here. */
  found: boolean;
  /** By the quarter of an hour, over two weeks, the oldest first. */
  quarters: readonly (Tokens & { at: number })[];
  /** The five hours going on. */
  block: (Tokens & { from: number; to: number }) | null;
}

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

/** A list a widget keeps in a file on this PC (src-tauri/src/local/kept.rs). */
export type KeptList = "pins" | "usage" | "games" | "played" | "exports" | "reference";

/** What the local widgets ask of the core. Everything else they work out in the page. */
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
  /** The user's answers to alarms that ring. The toast gives them too, so a widget keeps what it hears from here, not its own press. */
  alarm?: {
    stop: (id: number) => Promise<void>;
    /** It rings again in ten minutes. */
    snooze: (id: number) => Promise<void>;
    /** The last answer to widget `id`'s alarm: its page may have been let go when it was given. */
    answer: (id: number) => Promise<AlarmAnswer | null>;
    onAnswer: (listener: (answer: AlarmAnswer) => void) => Promise<() => void>;
  };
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
  /** The graphics card; null inside in a PC without one. `apps` asks for the ones that use it too. */
  readGpu?: (apps: boolean) => Promise<{ card: Gpu | null } | null>;
  readDisks?: () => Promise<readonly Disk[] | null>;
  /** Asking starts a count of the folders on Windows' drive, a few times a day at most. */
  readContents?: () => Promise<DiskContents | null>;
  /** The battery; null inside in a PC without one. `report` asks for Windows' report too. */
  readCapacity?: () => Promise<{ battery: Capacity | null } | null>;
  month?: MonthCore;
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
  /** Windows' notifications and Kaleo's own (src/notifications/). */
  notifications?: NotificationsCore;
  /** OBS' own levels, for Mic level (src-tauri/src/local/mixer.rs). */
  mixer?: {
    /** The connection every OBS widget shares. */
    obs: ObsCore;
    /** Asks for levels for the next few seconds. */
    watch: () => Promise<null>;
    /** No Mic level can be seen here any more. */
    leave: () => void;
    /** Null while OBS isn't open. */
    listen: (listener: (mix: MixView | null) => void) => Promise<() => void>;
    /** Whether OBS did it. */
    mute: (name: string, muted: boolean) => Promise<boolean>;
  };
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
  /** Do not disturb until `to`; `wall` is what the clock shows then, for an end that goes by the clock, like the morning. */
  setQuietUntil?: (to: number, wall?: number) => void;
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
    /**
     * Where a dropped file is taken, for the core: it tells a dragged
     * file "copy" there and "no drop" on the rest of the window
     * (src/shelf/dropPlaces.ts). Without these a drop is never handed
     * over on Windows.
     */
    placesAsked?: (hear: () => void) => Promise<() => void>;
    sayPlaces?: (places: PxRect[]) => void;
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
  /** Whether a list on this PC can't be read in this run; known after three seconds at most. */
  unread?: (list: KeptList) => Promise<boolean>;
  find?: {
    /** Apps and pages of Windows Settings. */
    quick: (query: string) => Promise<Found[]>;
    /** The user's files, by name; the first question of a search takes a moment. */
    files: (query: string) => Promise<FoundFiles>;
    open: (found: Found) => void;
    /** Opens the browser with the words. */
    web: (query: string, engine: WebSearch) => void;
  };
  /** The dock's own Start search, over the tile that was pressed. */
  openSearch?: (tile: Element) => void;
  /** False when Windows didn't take it. */
  oneShot?: (act: OneShot) => Promise<boolean>;
  emptyBin?: () => void;
  clips?: ClipsCore;
  /** The File shelf (src/shelf): links to files parked for later. */
  shelf?: ShelfCore;
  /** Whether the microphone is off for every app; null inside without one. */
  mic?: {
    read: () => Promise<{ muted: boolean | null }>;
    mute: (muted: boolean) => void;
  };
  /** Windows' light and dark; null inside with a contrast theme on. Setting it stays, like Windows' own switch. */
  theme?: {
    read: () => Promise<{ dark: boolean | null }>;
    set: (dark: boolean) => Promise<boolean>;
  };
  git?: {
    /** The folders asked for, one a line. */
    read: (folders: string) => Promise<Repos | null>;
    /** Windows' own dialog for a folder; null when it is closed. */
    pick: () => Promise<string | null>;
  };
  ports?: {
    read: () => Promise<Port[] | null>;
    /** Opens the page of a port on this PC. */
    open: (port: number) => void;
  };
  readClaude?: () => Promise<ClaudeUse | null>;
}
