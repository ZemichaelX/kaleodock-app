import type { LibraryView, LibraryWidget } from "./core";

/** The library’s headings, in order; a kind not listed below goes last. */
const CATEGORIES = [
  "Time",
  "Notes",
  "Health",
  "System",
  "Connections",
  "Media",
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
  weather: { category: "Weather", text: "The forecast for a city you pick." },
  brightness: { category: "System", text: "Dims the screens that Windows can dim." },
  warmScreen: { category: "System", text: "A warmer screen in the evening." },
  uptime: { category: "System", text: "How long the PC has run since its last restart." },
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
    dock: new Set(
      out.items.filter((item) => docked.has(item.id)).map((item) => item.kind),
    ),
    desktop: new Set(out.items.map((item) => item.kind)),
  };
}

export interface Section {
  category: string;
  widgets: LibraryWidget[];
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
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  const found = view.widgets.filter(({ kind, name }) => {
    if (filter !== "all" && !out[filter].has(kind)) return false;
    const text =
      `${name} ${noteOf(kind) ?? ""} ${categoryOf(kind)}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
  return [...CATEGORIES, REST]
    .map((category) => ({
      category,
      widgets: found.filter(({ kind }) => categoryOf(kind) === category),
    }))
    .filter(({ widgets }) => widgets.length > 0);
}
