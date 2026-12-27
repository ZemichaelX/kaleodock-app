import type { WidgetKind, WidgetsView } from "../../ipc/bindings";
import type { DockWidgetsCore, WidgetsCore } from "../../ipc/core";
import { sampleCore, sampleDock } from "../../library/sample";
import type { Files, LocalCore } from "../local/core";
import { quietOnlineCore } from "../online/quiet";

/**
 * A PC on the day Kaleo is set up, as the core answers there: a desktop
 * with nothing connected. No internet, battery, Bluetooth, Wi-Fi, second
 * screen or microphone, no account, and nothing played, copied or opened
 * yet. The one screen can't be dimmed, and the graphics are the
 * processor's own, which say no temperature. Memory, processor and drives
 * are there on every PC (library/sample.ts).
 */
const nothing = () => undefined;
const unheard = () => Promise.resolve(nothing);
const yes = <T,>(value: T) => () => Promise.resolve(value);

/** When the PC started: the evening before, so the widget names the day too. */
const STARTED = Date.now() - 27 * 3_600_000;
const offline = () => Promise.resolve({ value: null, updatedMs: 0, health: "offline" as const, nextMs: Date.now() + 3_600_000 });
const out = yes({ state: "out" as const, failure: null });
const noFiles: Files = { files: [], coming: [], today: 0, todayBytes: 0, folder: { bytes: 0, whole: true }, off: false };
const agenda = { connected: false, name: null, updatedMs: null, failed: false, events: [] };

const online: WidgetsCore["online"] = {
  ...quietOnlineCore,
  github: { ...quietOnlineCore.github, account: out, streak: offline, pulls: offline, repos: offline, checks: offline, branches: offline, stars: offline },
  obs: { ...quietOnlineCore.obs, account: out, status: offline, act: yes(false) },
  money: { ...quietOnlineCore.money, rates: offline },
  feeds: { ...quietOnlineCore.feeds, stories: offline, find: yes({ result: "notReached" }), page: yes(null) },
  meetings: { ...quietOnlineCore.meetings, read: yes(agenda), connect: yes("notLoaded"), paste: yes(null), remove: yes(undefined) },
  history: { ...quietOnlineCore.history, day: offline, backOnline: yes(undefined) },
  latency: { trend: offline, find: yes({ result: "offline" }), backOnline: yes(undefined) },
  weather: { ...quietOnlineCore.weather, read: offline, search: sampleCore.local.searchCities },
  vercel: { ...quietOnlineCore.vercel, account: out, sites: offline, deploys: offline },
  netlify: { ...quietOnlineCore.netlify, account: out, sites: offline, deploys: offline },
};

/** What Windows 11 comes with: no Steam, no Docker, no Spotify. */
const apps = [
  { id: "aumid:microsoft.zunemusic_8wekyb3d8bbwe!microsoft.zunemusic", name: "Media Player", pinned: false },
  { id: "aumid:microsoft.gamingapp_8wekyb3d8bbwe!microsoft.xbox.app", name: "Xbox", pinned: false },
  { id: "aumid:microsoft.screensketch_8wekyb3d8bbwe!app", name: "Snipping Tool", pinned: false },
  { id: "aumid:microsoft.windows.explorer", name: "File Explorer", pinned: true },
  { id: "aumid:msedge", name: "Microsoft Edge", pinned: true },
];

const known = sampleCore.local;
const local: LocalCore = {
  ...known,
  apps: { list: yes(apps), icon: yes(null), open: nothing },
  oneShot: yes(true),
  openSettings: nothing,
  readUse: yes([]),
  setNudge: yes(undefined),
  readScreens: yes({ screens: [], adapts: null }),
  readUptime: yes({ since: STARTED, restart: false, history: { sleeps: 0, on: [{ from: STARTED, to: Date.now() }] } }),
  readNetwork: yes([]),
  readRouter: yes({ ms: null }),
  readRadios: yes({ wifi: null, bluetooth: null }),
  readNearby: yes({ state: "off", networks: [] }),
  joinNetwork: yes(false),
  readDevices: yes({ devices: [], pads: [] }),
  linkDevice: yes(false),
  readGpu: yes({
    card: { name: "Integrated graphics", load: 4, mhz: null, usedMb: 600, memoryMb: 8_100, shared: true, heat: null, limit: null, resting: false, power: null, fan: null, loads: [{ ago: 0, value: 4 }], heats: [], apps: [] },
  }),
  readCapacity: yes({ battery: null }),
  month: { read: yes(agenda), listen: unheard, connect: yes("notLoaded"), paste: yes(null), remove: yes(undefined) },
  notifications: { read: yes({ access: "denied", quiet: false, quietUntilMs: null, rows: [] }), clear: nothing, openAccess: nothing },
  mixer: { obs: online.obs, watch: yes(null), leave: nothing, listen: unheard, mute: yes(false) },
  playing: { read: yes(null), listen: unheard, press: nothing },
  seek: yes(false),
  readSounds: yes({ outputs: [{ id: "1", name: "Speakers", kind: "speakers", by: "builtIn", main: true }], apps: [] }),
  readSleep: yes({ on: null, minutes: null, fade: true, keptOn: null }),
  readPlayed: yes({ tracks: [], times: [] }),
  wave: { watch: yes(null), listen: unheard },
  quiet: { read: yes({ on: false, windows: true, pending: false }), listen: unheard, set: nothing },
  readQuietUntil: yes({ until: null }),
  agenda: { read: yes(agenda), listen: unheard },
  games: { read: yes({ games: [], sessions: [], playing: null }), listen: unheard, art: yes(null), start: nothing },
  readDownloads: yes([]),
  files: {
    downloads: yes(noFiles),
    screenshots: yes(noFiles),
    pinned: yes(noFiles),
    recent: yes(noFiles),
    picture: yes(null),
    open: nothing,
    show: nothing,
    copy: yes(false),
    openFolder: nothing,
    pick: nothing,
    unpin: nothing,
    dropped: unheard,
    pinDropped: nothing,
  },
  readUsage: yes({ apps: [], slots: [] }),
  unread: yes(false),
  mic: { read: yes({ muted: null }), mute: nothing },
  git: { read: yes({}), pick: yes(null) },
  // Windows' own are always there.
  ports: { read: yes([{ port: 135, pid: 4, program: "svchost", runs: null, project: null, since: null, kind: "other", dev: false, windows: true }]), open: nothing },
  readClaude: yes({ found: false, quarters: [], block: null }),
  shelf: { ...known.shelf, read: yes({ items: [], count: "No files", total: "", summary: "" }), listen: unheard, remove: nothing, clearAll: nothing },
  clips: { read: yes({ paused: false, kept: 0, full: false, clips: [] }), listen: unheard, copy: yes(false), pin: nothing, pause: nothing, clear: nothing },
  readDocker: yes({ containers: null }),
  ruler: { read: yes(null), listen: unheard, measure: nothing, arm: yes(true) },
  reference: {
    read: yes({ name: null, key: "", opacity: 60, through: false, top: true, shown: false }),
    listen: unheard,
    picture: yes(null),
    pick: yes(false),
    drop: yes(false),
    arm: yes(true),
    set: nothing,
  },
  exports: { read: yes([]), listen: unheard, folders: yes([]), addFolder: yes(undefined), removeFolder: yes(undefined), show: nothing, dismiss: nothing },
};

export const bareCore: WidgetsCore = {
  ...sampleCore,
  readBattery: yes(null),
  keepAwake: {
    ...sampleCore.keepAwake,
    read: yes({ on: false, minutes: null, startedMs: null, untilMs: null, switches: { screenOn: true, pluggedOnly: false, stopOnLock: true }, paused: false }),
  },
  recycleBin: { ...sampleCore.recycleBin, read: yes({ bytes: 0, items: 0, oldestMs: null, latest: [] }) },
  nowPlaying: { ...sampleCore.nowPlaying, read: yes(null), apps: { list: yes(apps), open: nothing } },
  weather: { ...sampleCore.weather, read: offline, search: known.searchCities },
  agenda: { ...sampleCore.agenda, read: yes(agenda) },
  online,
  local,
};

export const bareDock = (kind: WidgetKind, calendar: WidgetsView["calendar"]): DockWidgetsCore => {
  const { readMemory, readCpu, readBattery, keepAwake, recycleBin, nowPlaying, weather } = bareCore;
  const dock = sampleDock(kind, calendar);
  // Not a preview's id: those have a city and made-up picks.
  const getWidgets = () => dock.getWidgets().then((view) => view && { ...view, items: view.items.map((item) => ({ ...item, id: 1 })), dock: [1] });
  return { ...dock, getWidgets, readMemory, readCpu, readBattery, keepAwake, recycleBin, nowPlaying, weather, local, online };
};
