import type { WeatherHour, WidgetKind, WidgetsView } from "../ipc/bindings";
import type { ShelfView } from "../shelf/types";
import type { DockWidgetsCore, WidgetsCore } from "../ipc/core";
import type { WidgetView } from "../notifications/types";
import type {
  ClaudeUse,
  Export,
  Files,
  Games,
  Played,
  Port,
  Sounds,
  Usage,
} from "../widgets/local/core";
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

/** A few files parked on the shelf, newest first. */
function parked(): ShelfView {
  const file = (name: string, size: string, kind: string, from: string, glyph: ShelfView["items"][number]["glyph"]) => ({
    path: `C:\\Users\\You\\${from}\\${name}`,
    name,
    size,
    detail: `${kind}, ${size}, ${from}`,
    glyph,
    missing: false,
  });
  return {
    items: [
      file("Pitch deck v3.pdf", "4.8 MB", "PDF", "Downloads", "text"),
      file("hero-shot.png", "1.2 MB", "PNG", "Desktop", "image"),
      file("Lease draft.pdf", "312 KB", "PDF", "Documents", "text"),
      file("Q4 invoices.zip", "18.6 MB", "ZIP", "Downloads", "zip"),
    ],
    count: "4 files",
    total: "24.9 MB in 4 files",
    summary: "4 files here",
  };
}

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
  return { fahrenheit: false, mph: false, hours, blocks };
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

function games(): Games {
  const now = Date.now();
  const game = (id: string, name: string, hoursAgo: number) => ({
    id,
    name,
    store: "steam" as const,
    played: now - hoursAgo * HOUR,
    installing: false,
  });
  return {
    games: [
      game("1", "Northline", 0),
      game("2", "Paper Harbour", 20),
      game("3", "Lantern Road", 50),
      game("4", "Small Orbit", 90),
      game("5", "Ridge Runner", 140),
    ],
    sessions: [
      { id: "2", name: "Paper Harbour", from: now - 22 * HOUR, to: now - 20 * HOUR },
      { id: "1", name: "Northline", from: now - 72 * 60_000, to: now },
    ],
    playing: "1",
  };
}

/** Files of a list, the newest first: a name, its size in MB and the hours since. */
function filesOf(
  list: readonly (readonly [string, number, number])[],
  place: string | null = null,
): Files {
  const files = list.map(([name, mb, hours], index) => ({
    id: String(index),
    name,
    folder: !name.includes("."),
    bytes: mb * 1_048_576,
    at: Date.now() - hours * HOUR,
    place,
    app: null,
    items: name.includes(".") ? null : 12,
    gone: false,
  }));
  return {
    files,
    coming: [],
    today: Math.min(3, files.length),
    todayBytes: 61 * 1_048_576,
    folder: { bytes: 8.4 * GB, whole: true },
    off: false,
  };
}

const downloads = () => ({
  ...filesOf([
    ["Invoice March.pdf", 0.4, 0.2],
    ["Moodboard.zip", 48, 1],
    ["Interview.mp3", 12.6, 2],
    ["Budget.xlsx", 0.2, 26],
    ["Poster.png", 3.1, 50],
  ]),
  coming: [
    { id: "part", name: "Site photos.zip", bytes: 119 * 1_048_576, speed: 1_800_000 },
  ],
});

const shots = () =>
  filesOf([
    ["Screenshot 1.png", 1.2, 0.1],
    ["Screenshot 2.png", 0.8, 1.5],
    ["Screenshot 3.png", 2.4, 3],
    ["Screenshot 4.png", 1.1, 27],
  ]);

const pinned = () =>
  filesOf([
    ["Budget.xlsx", 0.2, 26],
    ["Client work", 0, 3],
    ["Brand guide.pdf", 8.2, 70],
    ["Notes.txt", 0.1, 5],
  ]);

/** The app each opens with, as Recent files names it. */
const OPENS: Readonly<Record<string, string>> = {
  docx: "Word",
  xlsx: "Excel",
  pdf: "PDF reader",
  png: "Photos",
};

function recent(): Files {
  const all = filesOf(
    [
      ["Proposal.docx", 0.6, 0.3],
      ["Budget.xlsx", 0.2, 2],
      ["Brand guide.pdf", 8.2, 4],
      ["Trip plan.docx", 0.3, 27],
      ["Poster.png", 3.1, 50],
    ],
    "Documents",
  );
  return {
    ...all,
    files: all.files.map((file) => ({
      ...file,
      app: OPENS[file.name.split(".").at(-1) ?? ""] ?? null,
    })),
  };
}

/** The last hours' notifications, newest first. */
function waiting(): WidgetView {
  const now = Date.now();
  const from = (id: number, app: string, title: string, body: string, minutes: number): WidgetView["rows"][number] => ({
    key: { from: "windows", id },
    app,
    source: null,
    appId: "",
    title,
    body,
    atMs: now - minutes * 60_000,
  });
  return {
    access: "allowed",
    quiet: false,
    quietUntilMs: null,
    rows: [
      from(7, "Mail", "Daniel Okoye", "Are we still on for tonight?", 4),
      from(6, "Notes", "Weekly review", "Reminder for Sunday 10:00", 28),
      from(5, "Files", "Download finished", "Your file is ready to open", 47),
      from(4, "Browser", "Parcel desk", "Your parcel is out for delivery", 96),
      from(3, "Files", "Copy finished", "24 photos copied", 130),
      from(2, "Browser", "Calendar", "Stand-up in 10 minutes", 171),
      from(1, "Notes", "Comment", "Jo left a comment", 214),
    ],
  };
}

const APPS = ["Browser", "Mail", "Music", "Files", "Notes", "Photos"];

/** Today up to now, a quarter of an hour at a time. */
function usage(): Usage {
  const quarter = 15 * 60_000;
  const now = Math.floor(Date.now() / quarter);
  return {
    apps: APPS.map((name) => ({ id: name, name })),
    slots: Array.from({ length: 24 }, (_, index) => ({
      at: (now - 24 + index) * quarter,
      app: [0, 0, 1, 2, 0, 4][index % 6] ?? 0,
      ms: (6 + ((index * 5) % 9)) * 60_000,
    })),
  };
}

/** A page's layout in a few boxes. */
const SKETCH = `data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="200"><rect width="320" height="200" fill="#E8EBEF"/><g fill="#9AA6B5"><rect x="20" y="18" width="70" height="14" rx="4"/><rect x="20" y="52" width="150" height="76" rx="8"/><rect x="186" y="52" width="114" height="34" rx="8"/><rect x="186" y="94" width="114" height="34" rx="8"/><rect x="20" y="144" width="280" height="38" rx="8"/></g></svg>',
)}`;

const clip = (id: number, text: string, minutes: number, isPinned = false) => ({
  id,
  text,
  cut: false,
  at: Date.now() - minutes * 60_000,
  pinned: isPinned,
});

const container = (
  name: string,
  image: string,
  open: number[],
  cpu: number | null,
  megabytes: number | null,
) => ({
  id: name,
  name,
  image,
  project: "shop",
  service: name,
  running: cpu !== null,
  ports: open,
  cpu,
  memory: megabytes === null ? null : megabytes * 1_048_576,
});

function ports(): Port[] {
  const port = (
    number: number,
    program: string,
    runs: string | null,
    kind: Port["kind"],
    hours: number,
  ) => ({
    port: number,
    pid: number + 400,
    program,
    runs,
    project: runs === null ? null : "shop",
    since: Date.now() - hours * HOUR,
    kind,
    dev: true,
    windows: false,
  });
  return [
    port(3000, "node", "next dev", "web", 2),
    port(5173, "node", "vite", "web", 0.6),
    port(5432, "postgres", null, "database", 30),
    port(6379, "redis-server", null, "database", 30),
  ];
}

/** Two weeks of quarters of an hour, busiest today. */
function claude(): ClaudeUse {
  const quarter = 15 * 60_000;
  const now = Math.floor(Date.now() / quarter) * quarter;
  const quarters = Array.from({ length: 14 * 6 }, (_, index) => ({
    at: now - (14 * 6 - 1 - index) * 4 * HOUR,
    tokens: 24_000 + ((index * 37) % 11) * 9_000,
    cached: 310_000,
  }));
  return {
    found: true,
    quarters,
    block: {
      from: now - 2 * HOUR,
      to: now + 3 * HOUR,
      tokens: 186_000,
      cached: 2_100_000,
    },
  };
}

const exported = (): Export[] => [
  {
    id: 2,
    name: "Trailer final.mp4",
    bytes: 1.3 * GB,
    speed: 22 * 1_048_576,
    state: "writing",
    started: Date.now() - 60_000,
    ended: 0,
    dismissed: false,
  },
  {
    id: 1,
    name: "Poster.png",
    bytes: 3.1 * 1_048_576,
    speed: null,
    state: "done",
    started: Date.now() - 21 * 60_000,
    ended: Date.now() - 20 * 60_000,
    dismissed: false,
  },
];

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
    over: "wifi" as const,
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
  song: 1,
  changing: false,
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
    read: () =>
      Promise.resolve({ value: weather(), updatedMs: Date.now(), health: "good", nextMs: Date.now() + 24 * HOUR }),
    backOnline: () => Promise.resolve(),
    search: () => Promise.resolve([]),
    takeKeyboard: nothing,
  },
  agenda: {
    read: () => Promise.resolve(agenda()),
    listen: unheard,
    connect: () => Promise.resolve("notLoaded"),
    paste: () => Promise.resolve(null),
    remove: () => Promise.resolve(),
    takeKeyboard: nothing,
  },
  online: sampleOnlineCore,
  local: {
    // No readUse or setNudge: with them a preview would write to the user's
    // own day (src/widgets/local/activity.ts) or ask for reminders.
    // Any city, somewhere in this PC's time zone, so the sun has a place.
    // The library's previews ask the app's own list instead (Preview.tsx).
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
      connect: () => Promise.resolve("notLoaded"),
      paste: () => Promise.resolve(null),
      remove: () => Promise.resolve(),
    },
    notifications: {
      read: () => Promise.resolve(waiting()),
      clear: nothing,
      openAccess: nothing,
    },
    mixer: {
      obs: sampleOnlineCore.obs,
      watch: () => Promise.resolve(null),
      leave: nothing,
      listen: (listener) => {
        const source = (name: string, db: number, lit: number) => ({ name, db, lit, muted: false, clips: false });
        listener({ mic: source("Studio mic", -12, 80), desktop: source("Desktop audio", -20, 67), other: source("Music", -28, 53) });
        return unheard();
      },
      mute: () => Promise.resolve(true),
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
    games: {
      read: () => Promise.resolve(games()),
      listen: unheard,
      art: () => Promise.resolve(null),
      start: nothing,
    },
    openStore: nothing,
    readDownloads: () =>
      Promise.resolve([
        {
          id: "1",
          name: "Paper Harbour",
          store: "steam",
          fresh: true,
          runs: true,
          paused: false,
          had: 14.2 * GB,
          wanted: 38 * GB,
          speed: 24_000_000,
        },
        {
          id: "2",
          name: "Northline",
          store: "steam",
          fresh: false,
          runs: false,
          paused: false,
          had: 0,
          wanted: 2.1 * GB,
          speed: null,
        },
      ]),
    files: {
      downloads: () => Promise.resolve(downloads()),
      screenshots: () => Promise.resolve(shots()),
      pinned: () => Promise.resolve(pinned()),
      recent: () => Promise.resolve(recent()),
      picture: () => Promise.resolve(null),
      open: nothing,
      show: nothing,
      copy: () => Promise.resolve(false),
      openFolder: nothing,
      pick: nothing,
      unpin: nothing,
      dropped: unheard,
      pinDropped: nothing,
    },
    apps: {
      list: () =>
        Promise.resolve(
          APPS.map((name) => ({ id: name, name, pinned: true })),
        ),
      icon: () => Promise.resolve(null),
      open: nothing,
    },
    readUsage: () => Promise.resolve(usage()),
    find: {
      quick: () => Promise.resolve([]),
      files: () => Promise.resolve({ found: [], all: true }),
      open: nothing,
      web: nothing,
    },
    openSearch: nothing,
    oneShot: () => Promise.resolve(false),
    emptyBin: nothing,
    mic: { read: () => Promise.resolve({ muted: false }), mute: nothing },
    theme: {
      read: () => Promise.resolve({ dark: false }),
      set: () => Promise.resolve(false),
    },
    git: {
      read: () => Promise.resolve(null),
      pick: () => Promise.resolve(null),
    },
    ports: { read: () => Promise.resolve(ports()), open: nothing },
    readClaude: () => Promise.resolve(claude()),
    shelf: {
      read: () => Promise.resolve(parked()),
      listen: () => Promise.resolve(nothing),
      remove: nothing,
      clearAll: nothing,
    },
    clips: {
      read: () =>
        Promise.resolve({
          paused: false,
          kept: 5,
          full: false,
          clips: [
            clip(1, "Meet at the north entrance, 18:30", 2),
            clip(2, "https://kaleodock.com", 9),
            clip(3, "#2F6FED", 24),
            clip(4, "Order 4481", 65, true),
            clip(5, "Thanks, that works for me.", 130),
          ],
        }),
      listen: unheard,
      copy: () => Promise.resolve(false),
      pin: nothing,
      pause: nothing,
      clear: nothing,
    },
    readDocker: () =>
      Promise.resolve({
        containers: [
          container("web", "node:24", [3000], 6.2, 214),
          container("db", "postgres:17", [5432], 1.4, 96),
          container("cache", "redis:8", [6379], 0.3, 18),
          container("worker", "node:24", [], null, null),
        ],
      }),
    ruler: {
      read: () => Promise.resolve({ width: 640, height: 360 }),
      listen: unheard,
      measure: nothing,
      arm: () => Promise.resolve(false),
    },
    reference: {
      read: () =>
        Promise.resolve({
          name: "Layout sketch",
          key: "sample",
          opacity: 60,
          through: true,
          top: true,
          shown: true,
        }),
      listen: unheard,
      picture: () => Promise.resolve(SKETCH),
      pick: () => Promise.resolve(false),
      drop: () => Promise.resolve(false),
      arm: () => Promise.resolve(false),
      set: nothing,
    },
    exports: {
      read: () => Promise.resolve(exported()),
      listen: unheard,
      folders: () =>
        Promise.resolve([{ id: "1", name: "Exports", gone: false }]),
      addFolder: () => Promise.resolve(),
      removeFolder: () => Promise.resolve(),
      show: nothing,
      dismiss: nothing,
    },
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
        away: [], takenOut: [],
        forget: true,
      }),
    onWidgets: unheard,
    openMenu: () => Promise.resolve(),
    openMoreWidgets: () => Promise.resolve(null),
    reportMoreWidgets: () => Promise.resolve(),
    readMemory: sampleCore.readMemory,
    readCpu: sampleCore.readCpu,
    readBattery: sampleCore.readBattery,
    keepAwake: sampleCore.keepAwake,
    recycleBin: sampleCore.recycleBin,
    nowPlaying: sampleCore.nowPlaying,
    weather: sampleCore.weather,
    local: sampleCore.local,
    online: sampleCore.online,
  };
}
