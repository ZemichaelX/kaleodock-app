import { fold } from "../language/fold";
import type { LibraryView, LibraryWidget } from "./core";

/** The library’s headings, in order; a kind not listed below goes last. */
const CATEGORIES = [
  "Time",
  "Notes",
  "Health",
  "System",
  "Connections",
  "Media",
  "Games",
  "Files",
  "Streaming",
  "News",
  "Money",
  "Weather",
  "Utilities",
  "Colour",
  "Developer",
] as const;
const REST = "More";

interface Note {
  category: (typeof CATEGORIES)[number];
  /** What it shows, in a line. Searched too. */
  text: string;
}

/**
 * A heading and a line for each kind. The registry (kaleo-core widgets.rs)
 * says which kinds there are: one it adds shows up here without a line
 * until it gets one.
 */
const NOTES: Readonly<Partial<Record<string, Note>>> = {
  date: { category: "Time", text: "Today’s date. L adds the whole month." },
  analogClock: { category: "Time", text: "The time on a clock face." },
  weekNumber: { category: "Time", text: "The week of the year, counted as Windows counts it." },
  nextEvent: { category: "Time", text: "What’s next in the calendar you link." },
  focus: { category: "Time", text: "Rounds of focus and breaks." },
  timer: { category: "Time", text: "Counts down, and tells you when it’s done." },
  clock: { category: "Time", text: "The time and date, and your next alarm." },
  alarm: { category: "Time", text: "Rings at the times you set, on the days you pick." },
  sun: { category: "Time", text: "Sunrise and sunset for your city." },
  timeUntil: { category: "Time", text: "Counts down to the dates you add." },
  timeZones: { category: "Time", text: "A good time to call people in other cities." },
  trip: { category: "Time", text: "Days left until you leave." },
  worldClock: { category: "Time", text: "The time in other cities." },
  holidays: { category: "Time", text: "The next public holidays where you live." },
  month: { category: "Time", text: "The whole month, with a dot on days that have events." },
  quoteOfTheDay: { category: "Time", text: "A line from a book, new each morning." },
  wordOfTheDay: { category: "Time", text: "A new word each day, with what it means." },
  todos: { category: "Notes", text: "What’s left to do, and what’s next." },
  quickNote: { category: "Notes", text: "Type a note right on the desktop." },
  stickyNote: { category: "Notes", text: "Short notes to keep in sight." },
  breakReminder: { category: "Health", text: "Says when it’s time for a break from the PC." },
  water: { category: "Health", text: "Counts today’s glasses against your goal." },
  standUp: { category: "Health", text: "The hours you got up from the PC." },
  breathing: { category: "Health", text: "Slow breaths, four seconds in and six out." },
  eyeRest: { category: "Health", text: "Every 20 minutes, 20 seconds of looking far away." },
  screenTime: { category: "Health", text: "How long you used the PC today, app by app." },
  memory: { category: "System", text: "Memory in use, and the apps using the most." },
  cpu: { category: "System", text: "How busy the processor is." },
  gpu: { category: "System", text: "How busy the graphics card is." },
  gpuTemperature: { category: "System", text: "How hot the graphics card runs." },
  diskSpace: { category: "System", text: "How full your drives are." },
  batteryHealth: { category: "System", text: "How much of its first charge the battery still holds." },
  battery: { category: "System", text: "Charge, time left and battery saver." },
  recycleBin: { category: "System", text: "What’s in the bin, and how much room it takes." },
  headphoneBattery: { category: "System", text: "The charge left in your headphones." },
  controllerBattery: { category: "System", text: "The charge left in your game controllers." },
  networkSpeed: { category: "Connections", text: "What the PC is downloading and uploading now." },
  wifi: { category: "Connections", text: "Your network, its signal and a switch." },
  bluetooth: { category: "Connections", text: "What’s connected, and how much charge it has." },
  nowPlaying: { category: "Media", text: "The song or video playing, with its buttons." },
  miniPlayer: { category: "Media", text: "The track playing, with a bar you can drag." },
  volume: { category: "Media", text: "The PC’s volume. L adds each app’s own." },
  audioOutput: { category: "Media", text: "Where the sound goes, and a switch between them." },
  sleepTimer: { category: "Media", text: "Pauses the music after a while." },
  recentlyPlayed: { category: "Media", text: "The last tracks you listened to." },
  waveform: { category: "Media", text: "The PC’s sound as moving bars." },
  sessionTimer: { category: "Games", text: "How long you’ve played, and when to take a break." },
  gameLibrary: { category: "Games", text: "The games you played last, ready to start." },
  downloadQueue: { category: "Games", text: "Games and updates on their way." },
  downloads: { category: "Files", text: "What you downloaded last, and what’s still coming." },
  screenshots: { category: "Files", text: "The last few screenshots, side by side." },
  screenshot: { category: "Files", text: "Your last screenshot, copied with a press." },
  pinnedFiles: { category: "Files", text: "The files and folders you want close by." },
  recentFiles: { category: "Files", text: "The files you opened last." },
  exportProgress: { category: "Files", text: "Exports from any app, as they’re written." },
  fileShelf: { category: "Files", text: "Park files here, then drag them into any app later." },
  weather: { category: "Weather", text: "The forecast for a city you pick." },
  brightness: { category: "System", text: "Dims the screens that Windows can dim." },
  warmScreen: { category: "System", text: "A warmer screen in the evening." },
  uptime: { category: "System", text: "How long the PC has run since its last restart." },
  doNotDisturb: { category: "Utilities", text: "Keeps notifications quiet, for as long as you pick." },
  quickLauncher: { category: "Utilities", text: "Your apps, one press away." },
  search: { category: "Utilities", text: "Finds apps, your files, settings and the web." },
  commands: { category: "Utilities", text: "One press for things like lock, mute and sleep." },
  ruler: { category: "Utilities", text: "Measures anything on the screen, in pixels." },
  referenceImage: { category: "Utilities", text: "Keeps a picture on top of your work." },
  clipboardHistory: { category: "Utilities", text: "The texts you copied, until you quit." },
  keepAwake: { category: "Utilities", text: "Stops the PC from going to sleep." },
  stopwatch: { category: "Utilities", text: "Counts up, with laps." },
  calculator: { category: "Utilities", text: "Quick sums. Copies the answer." },
  unitConverter: { category: "Utilities", text: "Length, weight, temperature and more." },
  colourPicker: { category: "Colour", text: "Copies the colour you click, anywhere on the screen." },
  colourCodes: { category: "Colour", text: "One colour written as hex, RGB and more." },
  palette: { category: "Colour", text: "A project’s five colours, ready to copy." },
  contrastChecker: { category: "Colour", text: "How well two colours read together." },
  jsonFormatter: { category: "Developer", text: "Checks and tidies the JSON you copied." },
  base64: { category: "Developer", text: "Turns text into Base64, or back." },
  uuid: { category: "Developer", text: "A new random ID to copy." },
  gitBranch: { category: "Developer", text: "Your branch, and what isn’t committed yet." },
  devServers: { category: "Developer", text: "The dev servers running on this PC." },
  portMonitor: { category: "Developer", text: "Which programs listen on which ports." },
  claudeCode: { category: "Developer", text: "The tokens Claude Code used on this PC." },
  dockerContainers: { category: "Developer", text: "Your containers, and how busy they are." },
  githubStreak: { category: "Developer", text: "The days in a row you pushed code to GitHub." },
  githubPulls: { category: "Developer", text: "The pull requests that wait for your review." },
  githubChecks: { category: "Developer", text: "Whether a repo’s latest checks on GitHub pass." },
  githubStars: { category: "Developer", text: "The stars on your GitHub repos." },
  liveTimer: { category: "Streaming", text: "How long you’ve been live in OBS." },
  micLevel: { category: "Streaming", text: "How loud your mic is in OBS, so you never clip." },
  bitrate: { category: "Streaming", text: "What OBS is sending, and how steady it is." },
  droppedFrames: { category: "Streaming", text: "The frames OBS had to drop." },
  recording: { category: "Streaming", text: "Your OBS recording, and the room left on the disk." },
  hourlyForecast: { category: "Weather", text: "The next hours, with their rain." },
  fiveDayForecast: { category: "Weather", text: "The five days ahead." },
  uvIndex: { category: "Weather", text: "How strong the sun is, and when to cover up." },
  wind: { category: "Weather", text: "How hard the wind blows, and from where." },
  exchangeRates: { category: "Money", text: "The European Central Bank’s daily rates." },
  currencyConverter: { category: "Money", text: "An amount in another currency." },
  headlines: { category: "News", text: "The latest from the sites you add." },
  rssFeed: { category: "News", text: "New posts from the feeds you follow." },
  notifications: { category: "News", text: "The notifications you haven’t cleared yet." },
  readLater: { category: "News", text: "Links to read when you have time." },
  calendarToday: { category: "Time", text: "Today’s events in the calendar you link." },
  weekAgenda: { category: "Time", text: "The week ahead in the calendar you link." },
  joinMeeting: { category: "Time", text: "Your next video call, with a button to join it." },
  onThisDay: { category: "News", text: "What happened on this day in other years." },
  latency: { category: "Connections", text: "How long a server takes to answer." },
  buildStatus: { category: "Developer", text: "Whether a branch’s latest build passed." },
  vercelDeploys: { category: "Developer", text: "The latest deploys of a Vercel project." },
  netlifyDeploys: { category: "Developer", text: "The latest deploys of a Netlify site." },
};

export function noteOf(kind: string): string | undefined {
  return NOTES[kind]?.text;
}

function categoryOf(kind: string): string {
  return NOTES[kind]?.category ?? REST;
}

/** All, or only the kinds that are out in one place (Figma 657:92186). */
export type Filter = "all" | "dock" | "desktop";

/** The kinds that are out, by where they are. */
export function whereabouts({ out }: LibraryView): {
  dock: ReadonlySet<string>;
  desktop: ReadonlySet<string>;
} {
  const docked = new Set(out.dock);
  return {
    // One that waits for space on the desktop keeps its tile, and one put
    // in with Edit dock is only there.
    dock: new Set(
      [...out.items, ...out.waiting, ...out.away]
        .filter((item) => docked.has(item.id))
        .map((item) => item.kind),
    ),
    desktop: new Set(out.items.map((item) => item.kind)),
  };
}

export interface Section<Widget extends { kind: string } = LibraryWidget> {
  category: string;
  widgets: Widget[];
}

/** Widgets under the library’s headings, in its order; a heading with none is left out. */
export function underHeadings<Widget extends { kind: string }>(widgets: readonly Widget[]): Section<Widget>[] {
  return [...CATEGORIES, REST]
    .map((category) => ({
      category,
      widgets: widgets.filter(({ kind }) => categoryOf(kind) === category),
    }))
    .filter((section) => section.widgets.length > 0);
}

/**
 * The widgets to list, under their headings. Every word typed has to be
 * somewhere in a widget’s name, line or heading.
 */
export function sections(
  view: LibraryView,
  filter: Filter,
  search: string,
): Section[] {
  const out = whereabouts(view);
  const words = fold(search).split(/\s+/).filter(Boolean);
  const found = view.widgets.filter(({ kind, name }) => {
    if (filter !== "all" && !out[filter].has(kind)) return false;
    const text =
      fold(`${name} ${noteOf(kind) ?? ""} ${categoryOf(kind)}`);
    return words.every((word) => text.includes(word));
  });
  return underHeadings(found);
}
