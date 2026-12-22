import type { WeatherHour, WidgetKind, WidgetsView } from "../ipc/bindings";
import type { DockWidgetsCore, WidgetsCore } from "../ipc/core";
import type { Played, Sounds } from "../widgets/local/core";
import { sampleOnlineCore } from "../widgets/online/sample";

/**
 * What the previews show: made-up readings, so browsing the library reads
 * nothing on the PC, goes nowhere online and changes nothing. A widget's
 * own state (a stopwatch's time, a city) is kept by its id, and no widget
 * that is out has this one.
 */
export const PREVIEW_ID = 0;

const HOUR = 3_600_000;
const GB = 1024 ** 3;
const nothing = () => undefined;
const unheard = () => Promise.resolve(nothing);

function weather() {
  const first = Math.floor(Date.now() / HOUR) * HOUR;
  const day = new Date();
  const hours: WeatherHour[] = Array.from({ length: 48 }, (_, at) => ({
    timeMs: first + at * HOUR,
    temperature: 17 - 4 * Math.sin((at * Math.PI) / 12),
    feels: 16 - 4 * Math.sin((at * Math.PI) / 12),
    symbol: at % 24 < 5 ? "partlycloudy_day" : "cloudy",
    rainMm: 0,
    chance: 10,
    wind: 4 + 2 * Math.sin((at * Math.PI) / 12),
    gust: null,
    windFrom: 240,
    uv: at % 24 < 5 ? 2 : 0,
  }));
  const blocks = Array.from({ length: 28 }, (_, at) => ({
    timeMs: new Date(
      day.getFullYear(),
      day.getMonth(),
      day.getDate() + 1,
      at * 6,
    ).getTime(),
    min: 9 + (at % 5),
    max: 15 + (at % 4),
    symbol: at % 8 < 4 ? "partlycloudy_day" : "lightrain",
    chance: at % 8 < 4 ? 10 : 60,
  }));
  return { fahrenheit: false, mph: false, updatedMs: Date.now(), hours, blocks };
}

function agenda() {
  const next = (Math.floor(Date.now() / HOUR) + 1) * HOUR;
  const event = (title: string, from: number, minutes: number) => ({
    title,
    startMs: next + from * HOUR,
    endMs: next + from * HOUR + minutes * 60_000,
    allDay: false,
    location: null,
    notes: null,
    link: null,
    guests: [],
  });
  return {
    connected: true,
    name: "Work",
    updatedMs: Date.now(),
    failed: false,
    events: [
      event("Design review", 0, 45),
      event("Lunch with Sam", 2, 60),
      event("Plan the week", 5, 30),
    ],
  };
}

/** A few devices, and the mixer. Kinds only: a maker's name would read as the user's own. */
function sounds(): Sounds {
  return {
    outputs: [
      { id: "1", name: "Headphones", kind: "headphones", by: "bluetooth", main: true },
      { id: "2", name: "Speakers", kind: "speakers", by: "builtIn", main: false },
      { id: "3", name: "Monitor", kind: "screen", by: "screen", main: false },
    ],
    apps: [
      { id: 1, name: "Music", icon: null, percent: 80 },
      { id: 2, name: "Browser", icon: null, percent: 45 },
      { id: 0, name: "System sounds", icon: null, percent: 30 },
    ],
  };
}

/** The evening's last tracks. */
function played(): Played {
  const heard = (title: string, artist: string, minutes: number) => ({
    title,
    artist,
    app: "Music",
    art: null,
    icon: null,
    at: Date.now() - minutes * 60_000,
  });
  return {
    tracks: [
      heard("Harbour Lights", "Noor Atlas", 6),
      heard("Second Window", "Mara Ilse", 11),
      heard("Slow Ferry", "Ivo Lund", 15),
      heard("Morning Static", "Mara Ilse", 20),
      heard("Copper Rain", "Noor Atlas", 24),
    ],
    times: [{ from: Date.now() - 50 * 60_000, to: Date.now() }],
  };
}

/** On from 08:00 to about 18:00 every day, today so far, and a restart two mornings ago. */
function uptime() {
  const now = new Date();
  const at = (daysAgo: number, hour: number) =>
    new Date(
      now.getFullYear(),
      now.getMonth(),
      now.getDate() - daysAgo,
      hour,
    ).getTime();
  const on = [6, 5, 4, 3, 2, 1].map((day) => ({
    from: at(day, 8),
    to: at(day, 17 + (day % 3)),
  }));
  return {
    since: at(2, 8),
    restart: false,
    history: {
      sleeps: 2,
      on: [
        ...on,
        { from: Math.min(at(0, 8), now.getTime() - HOUR), to: now.getTime() },
      ],
    },
  };
}

/** A minute of traffic up to now, around 84 Mb/s down. */
function link() {
  const now = Date.now();
  return {
    wireless: true,
    main: true,
    name: "Home Wi-Fi",
    secured: true,
    bars: 4,
    internet: true,
    most: 866_000_000,
    trace: Array.from({ length: 60 }, (_, at) => ({
      at: now - (59 - at) * 1000,
      down: 84e6 + 26e6 * Math.sin((59 - at) / 5) * Math.sin((59 - at) / 11),
      up: 12e6 + 4e6 * Math.sin((59 - at) / 7),
    })),
    used: 3.4 * GB,
  };
}

function devices() {
  const paired = { connected: true, minutes: null, last: Date.now() - HOUR };
  return {
    devices: [
      { ...paired, id: 1, name: "Headphones", kind: "headphones" as const, battery: 70, minutes: 9 * 60 },
      { ...paired, id: 2, name: "Keyboard", kind: "keyboard" as const, battery: 85 },
      { ...paired, id: 3, name: "Controller", kind: "controller" as const, battery: 60 },
    ],
    pads: [],
  };
}

const track = () => ({
  title: "Low Tide Study",
  artist: "Mara Ilse",
  app: "Spotify",
  appIcon: null,
  art: null,
  playing: false,
  controls: { previous: true, next: true, toggle: true },
  positionMs: 71_000,
  durationMs: 214_000,
  sampledMs: Date.now(),
});

function graphics() {
  return {
    name: "Graphics card",
    load: 34,
    mhz: 1_905,
    usedMb: 3_400,
    memoryMb: 8_192,
    shared: false,
    heat: 61,
    limit: 87,
    resting: false,
    power: 42,
    fan: 1_320,
    loads: Array.from({ length: 60 }, (_, at) => ({
      ago: (59 - at) * 1_000,
      value: 34 + 14 * Math.sin((59 - at) / 6) * Math.cos((59 - at) / 13),
    })),
    heats: Array.from({ length: 60 }, (_, at) => ({
      ago: (59 - at) * 10_000,
      value: 61 + 5 * Math.sin((59 - at) / 9),
    })),
    apps: [
      { name: "Game", icon: null, load: 22 },
      { name: "Browser", icon: null, load: 7 },
      { name: "Kaleo Dock", icon: null, load: 1 },
    ],
  };
}

const parts: Partial<WidgetsCore> = {
  readMemory: () =>
    Promise.resolve({
      installedMb: 16384,
      totalMb: 16384,
      inUseMb: 10035,
      cachedMb: 3277,
      freeMb: 3072,
      percent: 61,
      apps: [
        { name: "Chrome", icon: null, mb: 2458 },
        { name: "Figma", icon: null, mb: 1638 },
        { name: "VS Code", icon: null, mb: 1126 },
      ],
    }),
  readCpu: () =>
    Promise.resolve({
      percent: 24,
      cores: [42, 18, 31, 66, 22, 12, 28, 19],
      coresPerBar: 1,
      coreCount: 8,
      peak: { percent: 66, core: 4 },
      mhz: 3600,
      gpu: 33,
      top: { name: "Chrome", percent: 9 },
      memoryInUseMb: 10035,
      memoryInstalledMb: 16384,
      memoryPercent: 61,
      history: Array.from({ length: 30 }, (_, at) =>
        Math.round(24 + 12 * Math.sin(at / 2) + 6 * Math.cos(at * 1.7)),
      ),
    }),
  readBattery: () =>
    Promise.resolve({
      percent: 82,
      charging: false,
      plugged: false,
      minutesLeft: 340,
      minutesToFull: null,
      mode: "balanced",
      saver: false,
      unpluggedMinutesAgo: 50,
      history: [
        { minutesAgo: 1440, percent: 64 },
        { minutesAgo: 1100, percent: 38 },
        { minutesAgo: 900, percent: 100 },
        { minutesAgo: 300, percent: 100 },
        { minutesAgo: 0, percent: 82 },
      ],
      health: 94,
      cycles: 212,
    }),
  openBatterySaver: nothing,
  keepAwake: {
    read: () =>
      Promise.resolve({
        on: true,
        minutes: 120,
        startedMs: Date.now() - 20 * 60_000,
        untilMs: Date.now() + 100 * 60_000,
        switches: { screenOn: true, pluggedOnly: false, stopOnLock: true },
        paused: false,
      }),
    listen: unheard,
    start: nothing,
    stop: nothing,
    setSwitches: nothing,
  },
  recycleBin: {
    read: () =>
      Promise.resolve({
        bytes: 4.2 * GB,
        items: 38,
        oldestMs: Date.now() - 40 * 24 * HOUR,
        latest: [
          {
            name: "old-export.zip",
            bytes: 1.8 * GB,
            deletedMs: Date.now() - 2 * HOUR,
            kind: "file" as const,
          },
          {
            name: "Screen recording 2.mp4",
            bytes: 0.9 * GB,
            deletedMs: Date.now() - 26 * HOUR,
            kind: "video" as const,
          },
        ],
      }),
    open: nothing,
    empty: nothing,
  },
  nowPlaying: {
    read: () => Promise.resolve(track()),
    listen: unheard,
    press: nothing,
    readSound: () =>
      Promise.resolve({ volume: 64, muted: false, headphones: false }),
    listenSound: unheard,
    setMuted: nothing,
  },
  weather: {
    read: () => Promise.resolve(weather()),
    search: () => Promise.resolve([]),
    takeKeyboard: nothing,
  },
  agenda: {
    read: () => Promise.resolve(agenda()),
    listen: unheard,
    connect: () => Promise.resolve(null),
    paste: () => Promise.resolve(null),
    remove: () => Promise.resolve(),
    takeKeyboard: nothing,
  },
  online: sampleOnlineCore,
  local: {
    // No readUse or setNudge: with them a preview would write to the user's
    // own day (src/widgets/local/activity.ts) or ask for reminders.
    // Any city, somewhere in this PC's time zone, so the sun has a place.
    searchCities: (name) =>
      Promise.resolve([
        {
          name,
          country: "",
          latitude: 45,
          longitude: -new Date().getTimezoneOffset() / 4,
        },
      ]),
    copyText: () => Promise.resolve(),
    // Only what reads: nothing here dims, tints, sets hours, switches a
    // radio, or looks for networks.
    readScreens: () =>
      Promise.resolve({
        screens: [
          { id: 1, builtIn: true, name: "", cable: "", percent: 70 },
          { id: 2, builtIn: false, name: "", cable: "HDMI", percent: 55 },
        ],
        adapts: null,
      }),
    readWarm: () => Promise.resolve({ on: false, offAt: null }),
    readUptime: () => Promise.resolve(uptime()),
    readNetwork: () => Promise.resolve([link()]),
    readRouter: () => Promise.resolve({ ms: 4 }),
    readRadios: () => Promise.resolve({ wifi: "on", bluetooth: "on" }),
    readDevices: () => Promise.resolve(devices()),
    readGpu: () => Promise.resolve({ card: graphics() }),
    readDisks: () =>
      Promise.resolve([
        { letter: "C:", name: "", freeMb: 218_000, sizeMb: 953_000 },
        { letter: "D:", name: "Games", freeMb: 611_000, sizeMb: 1_907_000 },
      ]),
    readContents: () =>
      Promise.resolve({ binMb: 2_300, counted: { appsMb: 322_000, mediaMb: 187_000 } }),
    readCapacity: () =>
      Promise.resolve({
        battery: { health: 91, cycles: 214, sizes: { full: 51_900, designed: 57_000 } },
      }),
    month: {
      read: () => Promise.resolve(agenda()),
      listen: unheard,
      connect: () => Promise.resolve(null),
      paste: () => Promise.resolve(null),
      remove: () => Promise.resolve(),
    },
    // It plays, or Waveform would have nothing to draw.
    playing: {
      read: () => Promise.resolve({ ...track(), playing: true }),
      listen: unheard,
      press: nothing,
    },
    volume: {
      read: () => Promise.resolve({ volume: 64, muted: false }),
      listen: unheard,
      set: nothing,
      mute: nothing,
    },
    readSounds: () => Promise.resolve(sounds()),
    readSleep: () =>
      Promise.resolve({
        on: { from: Date.now() - 12 * 60_000, to: Date.now() + 18 * 60_000 },
        minutes: 30,
        fade: true,
        keptOn: null,
      }),
    readPlayed: () => Promise.resolve(played()),
    wave: {
      watch: () => Promise.resolve(null),
      // One moment of it, still: a preview moves nothing.
      listen: (listener) => {
        for (let at = 0; at < 46; at += 1) {
          const level = 30 + 28 * Math.sin(at / 2.6) + 22 * Math.sin(at * 1.7);
          listener({
            level: Math.max(6, Math.round(level)),
            parts: at === 45 ? { bass: 72, mid: 48, treble: 31, beat: 92 } : null,
          });
        }
        return unheard();
      },
    },
    quiet: {
      read: () => Promise.resolve({ on: true, windows: true, pending: false }),
      listen: unheard,
      set: nothing,
    },
    readQuietUntil: () =>
      Promise.resolve({
        until: { from: Date.now() - 8 * 60_000, to: Date.now() + 22 * 60_000 },
      }),
    agenda: { read: () => Promise.resolve(agenda()), listen: unheard },
    takeKeyboard: nothing,
  },
};

/**
 * The previews' core. A kind the registry gets later may ask for a part
 * that isn't here: its preview then falls back to its name (Preview.tsx).
 */
export const sampleCore = parts as WidgetsCore;

/** The dock with one widget of `kind` pinned, for its tile. */
export function sampleDock(
  kind: WidgetKind,
  calendar: WidgetsView["calendar"],
): DockWidgetsCore {
  return {
    getWidgets: () =>
      Promise.resolve({
        items: [{ id: PREVIEW_ID, kind, size: "M", x: 0, y: 0 }],
        calendar,
        dock: [PREVIEW_ID],
        held: [],
        waiting: [],
      }),
    onWidgets: unheard,
    openMenu: () => Promise.resolve(),
    readMemory: sampleCore.readMemory,
    readCpu: sampleCore.readCpu,
    nowPlaying: sampleCore.nowPlaying,
    weather: sampleCore.weather,
    local: sampleCore.local,
    online: sampleCore.online,
  };
}
