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
// The widgets' own tests draw every face in every state; each is written down
// (src/readable/states.setup.ts) and drawn again by a real browser with the
// app's styles (src/readable/page.ts). It takes about a minute, two with --write, needs Chrome
// or Edge (CHROME says where, if it isn't found) and nothing online.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createServer } from "vite";

const FILE = "crates/core/src/glass/texts.rs";
const PLACES = ["S", "M", "L", "dock"];
const TONES = ["light", "dark"];
/** Its texts are in the colours the user checks: they are what it shows. */
const THEIR_OWN = new Set(["contrastChecker"]);
const LEAST = 4.5;

const tokens = readFileSync("src/styles/tokens.css", "utf8");
const scenes = [...tokens.matchAll(/^\[data-scene="(\w+)"\] \{/gm)].map(([, name]) => name);
const folder = mkdtempSync(join(tmpdir(), "readable-"));

/** Every face the tests draw, as a line each. */
function drawn() {
  const out = mkdtempSync(join(folder, "states-"));
  const run = ["node_modules/vitest/vitest.mjs", "run", "--config", "src/readable/vitest.config.ts", "--reporter", "dot"];
  try {
    // In one time zone, so a time is as wide on every computer.
    execFileSync(process.execPath, run, { env: { ...process.env, READABLE_OUT: out, TZ: "UTC" }, encoding: "utf8", maxBuffer: 2 ** 26 });
  } catch ({ stdout, message }) {
    throw new Error(`a widget's own test failed, so its faces aren't all here:\n${stdout || message}`);
  }
  return new Set(readdirSync(out).flatMap((name) => readFileSync(join(out, name), "utf8").trim().split("\n")));
}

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

/** A browser page, over Chrome's own protocol. */
async function browser() {
  const found = [process.env.CHROME, "/opt/pw-browsers/chromium", "/usr/bin/google-chrome", "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"].find((path) => path && existsSync(path));
  if (!found) throw new Error("no Chrome or Edge was found: say where with CHROME");
  const chrome = spawn(found, ["--headless=new", "--no-sandbox", "--no-first-run", "--disable-background-networking", "--disable-component-update", "--disable-sync", "--remote-debugging-port=0", `--user-data-dir=${join(folder, "chrome")}`, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
  const address = await new Promise((done, fail) => {
    let said = "";
    chrome.stderr.on("data", (part) => {
      said += part;
      const at = /DevTools listening on ws:\/\/([^/]+)\//.exec(said);
      if (at) done(at[1]);
    });
    chrome.once("exit", () => fail(new Error(`the browser ended: ${said}`)));
  });
  const open = async (url) => {
    const { webSocketDebuggerUrl } = await (await fetch(`http://${address}/json/new?about:blank`, { method: "PUT" })).json();
    const socket = new WebSocket(webSocketDebuggerUrl);
    await new Promise((done, fail) => { socket.onopen = done; socket.onerror = fail; });
    const waits = new Map();
    let turn = 0;
    socket.onmessage = ({ data }) => {
      const { id, result, error } = JSON.parse(data);
      if (id) waits.get(id)?.({ result, error });
      waits.delete(id);
    };
    const send = (method, params) => new Promise((done, fail) => {
      waits.set(++turn, ({ result, error }) => (error ? fail(new Error(error.message)) : done(result)));
      socket.send(JSON.stringify({ id: turn, method, params }));
    });
    const run = async (expression) => {
      const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
      return result.value;
    };
    await send("Emulation.setDeviceMetricsOverride", { width: 1500, height: 2400, deviceScaleFactor: 1, mobile: false });
    await send("Page.navigate", { url });
    await run("new Promise((done) => { const wait = () => (window.readable ? Promise.all([...document.fonts].map((font) => font.load())).then(() => done()) : setTimeout(wait, 50)); wait(); })");
    return run;
  };
  const ended = new Promise((done) => chrome.once("exit", done));
  return {
    open,
    // Its helpers let go of the folder a moment after it.
    close: async () => {
      chrome.kill();
      await ended;
    },
  };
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
const plain = ({ light, dark }) => Object.fromEntries(Object.entries({ light, dark }).map(([tone, { ink, ground }]) => [tone, { ink: colour(ink), ground: colour(ground) }]));

const PAGE = { light: [251, 250, 247], dark: [14, 16, 20] };
/** What can be under a widget's text: the glass over any grey and some colours. */
const BASES = [...Array.from({ length: 18 }, (_, at) => Array(3).fill(at * 15)), [90, 150, 220], [200, 60, 40], [40, 120, 60], [230, 200, 60]];

/** Whether `one` is at least as hard to read as `other`, wherever that is hard. */
function covers(one, other) {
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

/** The boxes a line is kept in are this fine, in CSS pixels. */
const GRAIN = 4;
const snapped = ({ x, y, width, height }) => [Math.max(0, Math.floor(x / GRAIN)), Math.max(0, Math.floor(y / GRAIN)), Math.ceil((x + width) / GRAIN), Math.ceil((y + height) / GRAIN)];

const inOrder = (boxes) => [...boxes].sort((a, b) => a[1] - b[1] || a[0] - b[0] || a[3] - b[3] || a[2] - b[2]);

function written(texts, sets, lines) {
  const rgba = (c) => `[${c.join(", ")}]`;
  const row = (text) => `Text { light: Pair { ink: ${rgba(text.light.ink)}, ground: ${rgba(text.light.ground)} }, dark: Pair { ink: ${rgba(text.dark.ink)}, ground: ${rgba(text.dark.ground)} } }`;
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
//! somewhere are here. A widget that isn't listed yet counts as having all.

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
const chrome = await browser();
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
      if (!found.has(id)) found.set(id, { face, nth, words: text.words, kind, place, pictured: text.pictured });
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
    const { words, kind, place, pictured } = found.get(id);
    const name = `${kind ?? "the tray"} ${place}, "${words.slice(0, 30)}"`;
    if (pictured) wrong.push(`${name} is drawn on a picture or a gradient: this check can't tell its ground`);
    inScenes.get(id).forEach((text, scene) => {
      for (const tone of TONES) {
        const best = contrast(text[tone], PAGE[tone]);
        if (best < LEAST) wrong.push(`${name} has ${best.toFixed(2)}:1 at best, ${tone}, in ${scenes[scene]}`);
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
  const used = [...new Set([...kept.values()].flat())].sort();
  // Where its lines are, each as the kept text that is the closest to it.
  const easy = used.map((id) => ease(inScenes.get(id)));
  const like = new Map(ids.map((id) => {
    const all = used.map((_, nth) => nth).filter((nth) => covers(inScenes.get(used[nth]), inScenes.get(id)));
    return [id, all.sort((a, b) => easy[b] - easy[a])[0]];
  }));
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
  for (let at = 0; at < 4; at += 1) pages.push(await chrome.open(url));
  const write = process.argv.includes("--write");
  const first = drawn();
  let now = write ? null : await made(first);
  const old = existsSync(FILE) ? readFileSync(FILE, "utf8") : "";
  if (now?.source !== old) {
    // A face between two others can stand for less than a frame, so that one
    // run in ten sees it. Only what two runs saw is written; and the file is
    // out of date only if neither that nor all they saw makes it.
    const second = drawn();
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
for (const line of wrong) console.error(`::error::${line}`);
process.exit(wrong.length > 0 ? 1 : 0);
