// What text each widget draws, and on what: so the core can tell where on a
// wallpaper it can't be read (crates/core/src/glass/texts.rs).
//
//   node scripts/readable.mjs --write   writes that file again
//   node scripts/readable.mjs           fails if it is out of date, or if a
//                                       text can't be read on any glass
//   node scripts/readable.mjs --contrast-only
//                                       fails only on a text that can't be
//                                       read; a file that differs is noted.
//                                       For CI, whose Chrome is another build
//                                       than the one that writes the file: a
//                                       line's box can fall one 4 px cell over.
//
// Without --write it also fails if a face isn't drawn alike on every page of
// the app as it is built (orders.mjs), can't be made out in Windows' high
// contrast (forced.mjs), isn't laid out as the others are (layout.mjs), has
// less help behind a text than the core counts on (help.mjs), or has letters
// at the edge of a panel (air.mjs).
//
// The widgets' own tests draw every face in every state; each is written down
// (src/readable/states.setup.ts) and drawn again by a real browser with the
// app's styles (src/readable/page.ts). It takes about two minutes, needs Chrome
// or Edge (CHROME says where, if it isn't found) and nothing online.
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createServer } from "vite";
import { aired } from "./air.mjs";
import { browser, drawn, say } from "./faces.mjs";
import { hidden } from "./forced.mjs";
import { helped } from "./help.mjs";
import { crooked } from "./layout.mjs";
import { unalike } from "./orders.mjs";

const FILE = "crates/core/src/glass/texts.rs";
const PLACES = ["S", "M", "L", "dock"];
const TONES = ["light", "dark"];
/** Its texts are in the colours the user checks: they are what it shows. */
const THEIR_OWN = new Set(["contrastChecker"]);
const LEAST = 4.5;
/** A mark in the accent, a ring or a bar: a graphic, so 3:1 (WCAG 1.4.11). */
const LEAST_MARK = 3;

const tokens = readFileSync("src/styles/tokens.css", "utf8");
const scenes = [...tokens.matchAll(/^\[data-scene="(\w+)"\] \{/gm)].map(([, name]) => name);
const folder = mkdtempSync(join(tmpdir(), "readable-"));

function facesOf(lines) {
  // In one order, however the tests were shared out.
  const all = [...lines].sort().map((line) => JSON.parse(line));
  // A face drawn by itself has no kind, but its component had one elsewhere.
  const kinds = new Map();
  for (const { kind, component } of all) if (kind && component) kinds.set(component, new Set([...(kinds.get(component) ?? []), kind]));
  return all.flatMap((state) => {
    const [kind = null, ...more] = state.kind ? [state.kind] : (kinds.get(state.component) ?? []);
    if (more.length > 0) return [];
    // The tray's own tiles are in every dock. A desktop face of no kind isn't a widget's.
    return kind || state.place === "dock" ? [{ ...state, kind }] : [];
  });
}

const DRAWS = (faces, scene) => `readable.draw(${JSON.stringify(faces.map(({ place, html, root }) => ({ place, html, root })))}, ${JSON.stringify(scene)}); readable.read()`;

async function measured(page, faces, scene) {
  const read = [];
  for (let from = 0; from < faces.length; from += 40) read.push(...(await page(DRAWS(faces.slice(from, from + 40), scene))));
  return read;
}

const linear = (c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const light = ([r, g, b]) => 0.2126 * linear(r / 255) + 0.7152 * linear(g / 255) + 0.0722 * linear(b / 255);
const over = (top, under) => [0, 1, 2].map((at) => (top[at] * top[3]) / 255 + under[at] * (1 - top[3] / 255));
function contrast({ ink, ground }, base) {
  const [hi, lo] = [light(over(ink, base)), light(over(ground, base))].sort((a, b) => b - a);
  return (hi + 0.05) / (lo + 0.05);
}
const colour = ([r, g, b, a]) => (a === 0 ? [0, 0, 0, 0] : [r, g, b, a * 255]).map(Math.round);
const plain = ({ light, dark, mark = false }) => ({ ...Object.fromEntries(Object.entries({ light, dark }).map(([tone, { ink, ground }]) => [tone, { ink: colour(ink), ground: colour(ground) }])), mark });

const PAGE = { light: [251, 250, 247], dark: [14, 16, 20] };
/** What can be under a widget's text: the glass over any grey and some colours. */
const BASES = [...Array.from({ length: 18 }, (_, at) => Array(3).fill(at * 15)), [90, 150, 220], [200, 60, 40], [40, 120, 60], [230, 200, 60]];

/** Whether `one` is at least as hard to read as `other`, wherever that is hard: a text only for a text, a mark for a mark. */
function covers(one, other) {
  if (one[0]?.mark !== other[0]?.mark) return false;
  return one.every((text, scene) =>
    TONES.every((tone) => BASES.every((base) => {
      const a = contrast(text[tone], base);
      const b = contrast(other[scene][tone], base);
      return a <= b + 0.005 || b >= 7;
    })),
  );
}

const sum = (list) => list.reduce((all, one) => all + one, 0);
/** How easily a text reads all in all: of two that cover another, the higher is the closer to it. */
const ease = (text) => sum(text.flatMap((scene) => TONES.flatMap((tone) => BASES.map((base) => Math.log(contrast(scene[tone], base))))));

/** So much more contrast on average, as a logarithm: about a tenth. */
const MUCH_EASIER = 0.1;
const isColoured = ([r, g, b]) => Math.max(r, g, b) - Math.min(r, g, b) > 40;

/** The boxes a line is kept in are this fine, in CSS pixels. */
const GRAIN = 4;
const snapped = ({ x, y, width, height }) => [Math.max(0, Math.floor(x / GRAIN)), Math.max(0, Math.floor(y / GRAIN)), Math.ceil((x + width) / GRAIN), Math.ceil((y + height) / GRAIN)];

const inOrder = (boxes) => [...boxes].sort((a, b) => a[1] - b[1] || a[0] - b[0] || a[3] - b[3] || a[2] - b[2]);

function written(texts, sets, lines) {
  const rgba = (c) => `[${c.join(", ")}]`;
  const row = (text) => `Text { light: Pair { ink: ${rgba(text.light.ink)}, ground: ${rgba(text.light.ground)} }, dark: Pair { ink: ${rgba(text.dark.ink)}, ground: ${rgba(text.dark.ground)} }, mark: ${String(text.mark)} }`;
  const list = (key) => (sets.has(key) ? `&[${sets.get(key).join(", ")}]` : "ALL");
  const drawn = [...sets.keys()].flatMap((key) => key.match(/^(\w+)\.popup$/)?.[1] ?? []);
  // An icon dragged off the dock has a tooltip under it and no other text.
  const popups = [...drawn.map((name) => [name, name]), ["dragged icon", "tooltip"]].sort();
  const kinds = [...new Set([...sets.keys()].map((key) => key.split(".")[0]))].filter((kind) => kind && !drawn.includes(kind)).sort();
  const line = ([nth, box]) => `(${nth}, [${box.join(", ")}])`;
  const listed = (key) => (lines.has(key) ? `&[${lines.get(key).map(line).join(", ")}]` : "&[]");
  const named = (kind) => `WidgetKind::${kind[0].toUpperCase()}${kind.slice(1)}`;
  return `//! What each widget's texts are drawn in and on, over its glass. Written by
//! \`node scripts/readable.mjs --write\` from the widgets as a browser draws
//! them. Do not edit.
//!
//! Of the texts a widget has, only the ones that are the hardest to read
//! somewhere are here; so are its marks in the accent (a ring, a bar), which
//! need 3:1. A widget that isn't listed yet counts as having all.

use super::readable::{Pair, Place, Text};
use crate::widgets::WidgetKind;

/// The Scenes, in the order of [\`TEXTS\`]: each has its own accent.
pub(super) const SCENES: [&str; ${scenes.length}] = [${scenes.map((name) => `"${name}"`).join(", ")}];

pub(super) static TEXTS: [[Text; ${texts.length}]; ${scenes.length}] = [
${scenes.map((name, scene) => `    // ${name}\n    [\n${texts.map((text) => `        ${row(text[scene])},`).join("\n")}\n    ],`).join("\n")}
];

/// Every text there is.
pub(super) const ALL: &[usize] = &[${texts.map((_, at) => at).join(", ")}];

/// The tray's own, in every dock.
const TRAY: &[usize] = ${list(".dock")};

/// Each popup's, by its name in \`tone::look_behind\`.
static POPUPS: &[(&str, &[usize])] = &[
${popups.map(([name, as]) => `    ("${name}", ${list(`${as}.popup`)}),`).join("\n")}
];

/// Which of [\`TEXTS\`] the popup \`name\` has.
pub(super) fn of_popup(name: &str) -> &'static [usize] {
    let listed = POPUPS.iter().find(|(listed, _)| *listed == name);
    listed.map_or(ALL, |(_, texts)| texts)
}

/// Which of [\`TEXTS\`] each widget has at S, M, L and in the dock.
static OF: &[(WidgetKind, [&[usize]; 4])] = &[
${kinds.map((kind) => `    (${named(kind)}, [${PLACES.map((place) => list(`${kind}.${place}`)).join(", ")}]),`).join("\n")}
];

/// Where on it each widget's lines stand at S, M and L: which of [\`TEXTS\`]
/// a line reads like, and its left, top, right and bottom from the widget's
/// corner, in [\`GRAIN\`].
static LINES: &[(WidgetKind, [&[Line]; 3])] = &[
${kinds.map((kind) => `    (${named(kind)}, [${PLACES.slice(0, 3).map((place) => listed(`${kind}.${place}`)).join(", ")}]),`).join("\n")}
];

/// A line of a widget: its text, and its box.
pub(super) type Line = (u8, [u8; 4]);
/// The unit of a line's box, in DIP.
pub(super) const GRAIN: f64 = ${GRAIN.toFixed(1)};

/// Where a widget's lines stand; \`None\` where that isn't known.
pub(super) fn lines(kind: WidgetKind, place: Place) -> Option<&'static [Line]> {
    let (_, places) = LINES.iter().find(|(listed, _)| *listed == kind)?;
    match place {
        Place::S => Some(places[0]),
        Place::M => Some(places[1]),
        Place::L => Some(places[2]),
        Place::Dock => None,
    }
}

/// Which of [\`TEXTS\`] a widget has. No widget: the tray's.
pub(super) fn of(kind: Option<WidgetKind>, place: Place) -> &'static [usize] {
    kind.map_or(TRAY, |kind| of_listed(OF, kind, place))
}

/// One that isn't in \`list\` has them all.
pub(super) fn of_listed(
    list: &[(WidgetKind, [&'static [usize]; 4])],
    kind: WidgetKind,
    place: Place,
) -> &'static [usize] {
    let listed = list.iter().find(|(listed, _)| *listed == kind);
    listed.map_or(ALL, |(_, places)| {
        places[match place {
            Place::S => 0,
            Place::M => 1,
            Place::L => 2,
            Place::Dock => 3,
        }]
    })
}
`;
}

const started = Date.now();
const server = await createServer({ configFile: "vite.config.ts", server: { port: 0, strictPort: false, hmr: false, watch: null }, logLevel: "error" });
await server.listen();
const chrome = await browser(folder);
const url = `${server.resolvedUrls.local[0]}src/readable/index.html`;
const pages = [];

/** The file as `lines` make it, and which of their texts can't be read. */
async function made(lines) {
  const faces = facesOf(lines);
  const wrong = [];
  const share = Math.ceil(faces.length / pages.length);
  const read = (await Promise.all(pages.map((page, at) => measured(page, faces.slice(at * share, (at + 1) * share), "desktop")))).flat();

  // Each text that differs, with a face to find it in again.
  const found = new Map();
  const has = new Map();
  read.forEach((texts, face) => {
    const { kind, place } = faces[face];
    const key = `${kind ?? ""}.${place}`;
    if (!has.has(key)) has.set(key, new Map());
    texts.forEach((text, nth) => {
      if (THEIR_OWN.has(kind) && text.light.ground[3] > 0.99) return;
      const id = JSON.stringify(plain(text));
      if (!found.has(id)) found.set(id, { face, nth, words: text.words, mark: text.mark, kind, place, pictured: text.pictured });
      if (!has.get(key).has(id)) has.get(key).set(id, new Map());
      for (const box of text.at.map(snapped)) has.get(key).get(id).set(box.join(), box);
    });
  });
  const ids = [...found.keys()];
  const shown = [...new Set(ids.map((id) => found.get(id).face))];
  const byScene = [];
  await Promise.all(pages.map(async (page, nth) => {
    for (let at = nth; at < scenes.length; at += pages.length) byScene[at] = await measured(page, shown.map((face) => faces[face]), scenes[at]);
  }));
  const inScenes = new Map(ids.map((id) => {
    const { face, nth } = found.get(id);
    return [id, byScene.map((read) => plain(read[shown.indexOf(face)][nth]))];
  }));

  for (const id of ids) {
    const { words, mark, kind, place, pictured } = found.get(id);
    const name = `${kind ?? "the tray"} ${place}, ${mark ? `a mark in the accent (${words.slice(0, 40)})` : `"${words.slice(0, 30)}"`}`;
    if (pictured) wrong.push(`${name} is drawn on a picture or a gradient: this check can't tell its ground`);
    inScenes.get(id).forEach((text, scene) => {
      for (const tone of TONES) {
        const best = contrast(text[tone], PAGE[tone]);
        if (best < (mark ? LEAST_MARK : LEAST)) wrong.push(`${name} has ${best.toFixed(2)}:1 at best, ${tone}, in ${scenes[scene]}`);
      }
    });
  }

  // Of a widget's texts, only the hardest.
  const kept = new Map();
  for (const [key, set] of has) {
    const list = [...set.keys()].filter((id) => !TONES.every((tone) => inScenes.get(id).every((text) => text[tone].ground[3] === 255)));
    const hardest = [];
    for (const id of list) {
      if (hardest.some((other) => covers(inScenes.get(other), inScenes.get(id)))) continue;
      for (let at = hardest.length - 1; at >= 0; at -= 1) if (covers(inScenes.get(id), inScenes.get(hardest[at]))) hardest.splice(at, 1);
      hardest.push(id);
    }
    kept.set(key, hardest);
  }
  const hard = [...new Set([...kept.values()].flat())];
  // Where its lines are, each as the kept text that is the closest to it.
  const closest = (id, among) => {
    const all = among.filter((one) => covers(inScenes.get(one), inScenes.get(id)));
    return all.sort((one, two) => ease(inScenes.get(two)) - ease(inScenes.get(one)))[0];
  };
  // A chip's coloured word that reads much easier than any of them is one of
  // its own: it asked for the glass of a harder text (KD-484).
  const onWidgets = new Set([...has].flatMap(([key, set]) => (/^\w+\.[SML]$/.test(key) ? [...set.keys()] : [])));
  const apart = ids.filter((id) => {
    const near = onWidgets.has(id) && isColoured(inScenes.get(id)[0].light.ink) ? closest(id, hard) : undefined;
    return near !== undefined && ease(inScenes.get(id)) - ease(inScenes.get(near)) > MUCH_EASIER * scenes.length * TONES.length * BASES.length;
  });
  const used = [...hard, ...apart].sort();
  const like = new Map(ids.map((id) => [id, used.indexOf(closest(id, used))]));
  const places = new Map([...has].map(([key, set]) => {
    const boxes = new Map();
    for (const [id, at] of set) {
      // On a ground of its own, whatever is behind the glass.
      if (TONES.every((tone) => inScenes.get(id).every((text) => text[tone].ground[3] === 255))) continue;
      boxes.set(like.get(id), [...(boxes.get(like.get(id)) ?? []), ...at.values()]);
    }
    return [key, [...boxes].sort(([a], [b]) => a - b).flatMap(([nth, list]) => inOrder(new Map(list.map((box) => [box.join(), box])).values()).map((box) => [nth, box]))];
  }));
  const source = written(used.map((id) => inScenes.get(id)), new Map([...kept].map(([key, list]) => [key, list.map((id) => used.indexOf(id)).sort((a, b) => a - b)])), places);
  return { source, wrong, said: `${faces.length} faces of ${new Set(faces.map(({ kind }) => kind)).size - 1} widgets and popups, ${ids.length} texts that differ, ${used.length} kept` };
}

let wrong = [];
try {
  for (let at = 0; at < 4; at += 1) pages.push(await chrome.open(url, "window.readable"));
  const write = process.argv.includes("--write");
  const first = await drawn(folder);
  const alike = write ? null : unalike(first, chrome, folder);
  const plain = write ? null : hidden(first, chrome, url);
  const even = write ? null : crooked(first, chrome, url);
  const help = write ? null : helped(first, folder, url);
  const air = write ? null : aired(first, folder, url);
  // If anything here fails, the browser closes under these: that must not
  // be the error that ends the check, and hide the one that did it.
  for (const beside of [alike, plain, even, help, air]) beside?.catch(() => undefined);
  let now = write ? null : await made(first);
  const old = existsSync(FILE) ? readFileSync(FILE, "utf8") : "";
  if (now?.source !== old) {
    // A face between two others can stand for less than a frame, so that one
    // run in ten sees it. Only what two runs saw is written; and the file is
    // out of date only if neither that nor all they saw makes it.
    const second = await drawn(folder);
    const both = await made(first.intersection(second));
    if (write) writeFileSync(FILE, both.source);
    const all = write || both.source === old ? both : await made(first.union(second));
    now = all.source === old ? all : both;
    if (!write && now.source !== old) {
      const was = old.split("\n");
      const at = now.source.split("\n").findIndex((line, index) => line !== was[index]);
      const where = `first at line ${String(at + 1)}: ${now.source.split("\n")[at]?.trim() ?? ""} (was ${was[at]?.trim() ?? "nothing"})`;
      if (process.argv.includes("--contrast-only")) console.log(`::notice::${FILE} differs as this browser measures it, ${where}`);
      else now.wrong.push(`${FILE} is out of date: node scripts/readable.mjs --write; ${where}`);
    }
  }
  ({ wrong } = now);
  if (plain) {
    const { lines, said } = await plain;
    wrong.push(...lines.map((line) => `high contrast: ${line}`));
    console.log(said);
  }
  if (even) {
    const { lines, said } = await even;
    wrong.push(...lines.map((line) => `layout: ${line}`));
    console.log(said);
  }
  if (help) {
    const { lines, said } = await help;
    wrong.push(...lines.map((line) => `help: ${line}`));
    console.log(said);
  }
  if (air) {
    const { lines, said } = await air;
    wrong.push(...lines.map((line) => `air: ${line}`));
    console.log(said);
  }
  if (alike) {
    const { lines, said } = await alike;
    wrong.push(...lines.map((line) => `not drawn alike ${line}`));
    console.log(said);
  }
  console.log(`${now.said}, ${((Date.now() - started) / 1000).toFixed(0)} s`);
} finally {
  await chrome.close();
  await server.close();
}
// Chrome's helpers can hold its profile a while after it has closed: a
// folder left in the temp directory must not cost the verdict.
try {
  rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
} catch (error) {
  console.log(`could not remove ${folder}: ${String(error)}`);
}
if (wrong.length > 0) await say(wrong.map((line) => `::error::${line}`).join("\n"));
process.exit(wrong.length > 0 ? 1 : 0);
