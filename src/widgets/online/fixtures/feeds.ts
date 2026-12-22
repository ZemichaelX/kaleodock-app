// RSS feed's, Headlines' and Read later's readings for the tests and the
// design shots: Figma's own stories, typed as the commands send them.
import type { Reading } from "../core";
import type { FeedStories, Following, Saved } from "../feeds";

/** Tuesday 22 December 2026, 17:00 in Amsterdam. */
export const FEEDS_NOW = 1_797_955_200_000;
const HOUR = 3_600_000;

type Line = readonly [source: string, title: string, hours: number | null];

function reading(sources: readonly string[], lines: readonly Line[]): Reading<FeedStories> {
  return {
    value: {
      feeds: sources.map((source) => ({ url: addressOf(source), health: "good" })),
      stories: lines.map(([source, title, hours]) => ({
        title,
        source,
        link: `https://example.com/${encodeURIComponent(title)}`,
        feed: sources.indexOf(source),
        at: hours === null ? null : FEEDS_NOW - hours * HOUR,
      })),
    },
    updatedMs: FEEDS_NOW,
    health: "good",
    nextMs: null,
  };
}

export function addressOf(source: string): string {
  return `https://${source.toLowerCase().replaceAll(" ", "-")}.example/feed`;
}

export function following(sources: readonly string[], since = FEEDS_NOW): Following {
  return {
    feeds: sources.map((title) => ({ url: addressOf(title), title, since, section: "top" })),
    read: [],
    section: "top",
  };
}

export const BLOGS = [
  "Small Systems",
  "Notes on Type",
  "The Garden Log",
  "Home Quarters",
  "Tide Tables",
  "Quiet Software",
  "Paper Maps",
  "Slow Bread",
  "Bench Notes",
];

export const blogs = reading(BLOGS, [
  ["Small Systems", "Why I still keep notes in plain text", 2],
  ["Notes on Type", "A field guide to variable fonts", 5],
  ["The Garden Log", "Planting garlic before the first frost", 22],
  ["Home Quarters", "Fixing a squeaky floorboard in ten minutes", 28],
  ["The Garden Log", "Five ways to store winter squash", 47],
  ["Tide Tables", "Reading a harbor chart", 50],
  ["Quiet Software", "Programs that do one thing", 55],
  ["Paper Maps", "Folding a map the old way", 60],
  ["Slow Bread", "A loaf for cold kitchens", 72],
  ["Bench Notes", "Sharpening without a jig", 76],
  ["Bench Notes", "A drawer that closes itself", 80],
  ["Quiet Software", "Settings nobody misses", 90],
  ["Slow Bread", "Rye, two days ahead", 100],
  ["Small Systems", "A backup you can read", 110],
]);

export const PAPERS = ["Harbor Post", "The Meridian", "Northline"];

export const news = reading(PAPERS, [
  ["Harbor Post", "Ferry service adds late sailings for the holidays", 0.2],
  ["The Meridian", "Researchers map an ancient coral reef", 0.67],
  ["Northline", "Museum keeps its doors open late through January", 1],
  ["Harbor Post", "Night bus routes approved for the east side", 2],
  ["The Meridian", "Library extends weekend hours", 3],
  ["Northline", "Old mill bridge reopens to walkers", 4],
  ["Harbor Post", "Fish market moves indoors for winter", 5],
  ["The Meridian", "A new timetable for the coast line", 6],
]);

export const saved: Saved = {
  links: (
    [
      ["How serif headlines came back", "Notes on Type", 12],
      ["How tides are predicted", "The Meridian", 9],
      ["The case for smaller kitchens", "Northline", 7],
      ["A desk from one sheet of plywood", "Home Quarters", 11],
      ["Notes on keeping a field journal", "Small Systems", 8],
      ["What a lighthouse keeper read", "Harbor Post", 1],
    ] as const
  ).map(([title, site, minutes]) => ({
    url: `https://example.com/${encodeURIComponent(title)}`,
    title,
    site,
    minutes,
    bare: false,
  })),
};
