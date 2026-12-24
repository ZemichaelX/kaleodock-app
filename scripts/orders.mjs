// Whether every page of the app draws a face alike. A page gets its
// stylesheets with its code, in the order the build put that code in, so two
// rules that are as strong as each other can go one way on the desktop and the
// other in Settings (KD-145). This draws each face the tests draw with the
// app as it is built:
//
//   - each widget on the desktop's page and in the library's preview;
//   - everything with the stylesheets that come later in one order, and in
//     the opposite one: a page can get them in either.
import { mkdtempSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { build, preview } from "vite";
import { within } from "./faces.mjs";

const START = 60;

/** Before the page's own scripts: a core that answers nothing, and when all the page asked for is here. */
const FIRST = `
  window.__TAURI_INTERNALS__ = { invoke: () => Promise.reject(new Error("no core")), transformCallback: () => 0, unregisterCallback: () => {}, metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } } };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
  let seen = -1, since = 0;
  window.settled = () => {
    const links = [...document.querySelectorAll("link[rel=stylesheet]")];
    if (document.readyState !== "complete" || links.some((link) => !link.sheet)) return false;
    if (links.length !== seen) { seen = links.length; since = performance.now(); }
    return performance.now() - since > 400;
  };
`;

/** In the page: takes its content away and draws faces in it. */
const HELP = String.raw`
  const PROPS = ["display", "position", "color", "background-color", "background-image", "opacity", "visibility", "fill", "stroke", "stroke-width", "border-top-width", "border-right-width", "border-bottom-width", "border-left-width", "border-top-color", "border-radius", "box-shadow", "outline-style", "font-family", "font-size", "font-weight", "font-variant-numeric", "line-height", "letter-spacing", "text-transform", "text-decoration-line", "text-align", "text-overflow", "white-space", "word-break", "overflow-x", "overflow-y", "-webkit-line-clamp", "padding-top", "padding-right", "padding-bottom", "padding-left", "margin-top", "margin-right", "margin-bottom", "margin-left", "row-gap", "column-gap", "flex-direction", "flex-grow", "flex-shrink", "align-items", "align-self", "justify-content", "transform", "mask-image", "z-index", "order", "cursor"];
  document.body.replaceChildren();
  document.documentElement.dataset.scene = "desktop";
  document.documentElement.dataset.theme = "light";
  const still = document.createElement("style");
  still.textContent = "html, body { overflow: auto !important; } *, *::before, *::after { animation: none !important; transition: none !important; caret-color: transparent; } .checked { float: left; position: relative; }";
  document.head.append(still);
  const frame = (face, wrap) => {
    const holder = document.createElement("div");
    holder.className = "checked";
    holder.innerHTML = wrap;
    const inner = holder.querySelector("[data-here]");
    inner.innerHTML = face.html;
    return { holder, inner };
  };
  window.looks = (faces, wraps) => {
    const drawn = faces.map((face, at) => frame(face, wraps[at]));
    document.body.replaceChildren(...drawn.map(({ holder }) => holder));
    return drawn.map(({ inner }) => {
      const corner = inner.getBoundingClientRect();
      const out = [];
      for (const element of inner.querySelectorAll("*")) {
        for (const pseudo of [null, "::before", "::after"]) {
          const style = getComputedStyle(element, pseudo);
          if (pseudo && (style.content === "none" || style.content === "normal")) continue;
          out.push(PROPS.map((prop) => style.getPropertyValue(prop)).join("\u0001"));
        }
        const box = element.getBoundingClientRect();
        out.push([box.x - corner.x, box.y - corner.y, box.width, box.height].map((n) => Math.round(n * 10) / 10).join());
      }
      return out;
    });
  };
  window.names = (face, wrap, at) => {
    const { holder, inner } = frame(face, wrap);
    document.body.replaceChildren(holder);
    let nth = -1;
    for (const element of inner.querySelectorAll("*")) {
      for (const pseudo of [null, "::before", "::after"]) {
        const style = getComputedStyle(element, pseudo);
        if (pseudo && (style.content === "none" || style.content === "normal")) continue;
        nth += 1;
        if (nth === at) return "." + (element.getAttribute("class") ?? element.tagName).trim().split(/\s+/).join(".") + (pseudo ?? "") + ' "' + (element.textContent ?? "").trim().slice(0, 30) + '"';
      }
      nth += 1;
      if (nth === at) return "the box of ." + (element.getAttribute("class") ?? element.tagName).trim().split(/\s+/).join(".");
    }
    return "?";
  };
  window.PROPS = PROPS;
  window.sheets = () => [...document.querySelectorAll("link[rel=stylesheet]")].map((link) => new URL(link.href).pathname);
  window.lay = async (hrefs) => {
    for (const old of document.querySelectorAll("link[rel=stylesheet]")) old.remove();
    for (const href of hrefs) {
      const link = Object.assign(document.createElement("link"), { rel: "stylesheet", href });
      const loaded = new Promise((done, fail) => { link.onload = done; link.onerror = () => fail(new Error(href)); });
      document.head.insertBefore(link, still);
      await loaded;
    }
    await Promise.all([...document.fonts].map((font) => font.load()));
  };
`;

const HERE = "data-here";
const wrapsOf = (face) => {
  const { place, root = "" } = face;
  if (place === "popup") return { one: `<div class="${root}" data-stage="show" ${HERE}></div>` };
  if (place === "dock") return { one: `<div class="tray" ${HERE}></div>`, library: `<div class="kd-set"><div class="kd-lib-dock" inert><div class="tray" ${HERE}></div></div></div>` };
  return {
    one: `<div class="kd-desktop"><div class="kd-widget kd-glass" data-size="${place}" ${HERE}></div></div>`,
    library: `<div class="kd-set"><ul class="kd-lib-grid"><li><div class="kd-widget kd-glass kd-glass-drop kd-lib-preview" data-size="${place}" inert ${HERE}></div></li></ul></div>`,
  };
};

/** A box can fall a part of a pixel off. */
function same(look, other = "") {
  if (look === other) return true;
  const [a, b] = [look, other].map((list) => list.split(",").map(Number));
  if (a.length !== 4 || b.length !== 4) return false;
  return (a[2] < 1 && b[2] < 1) || a.every((value, at) => Math.abs(value - b[at]) <= 1);
}

/** What differs between two pages, one line for each kind of it. */
async function compare(faces, [a, wrapA], [b, wrapB], what) {
  const found = new Map();
  const cards = new Set();
  for (let from = 0; from < faces.length; from += 60) {
    const some = faces.slice(from, from + 60);
    const ask = (page, wrap) => page(`looks(${JSON.stringify(some.map(({ html }) => ({ html })))}, ${JSON.stringify(some.map((face) => wrap(face)))})`);
    const [one, other] = await Promise.all([ask(a, wrapA), ask(b, wrapB)]);
    for (const [nth, face] of some.entries()) {
      const at = one[nth].findIndex((look, index) => !same(look, other[nth][index]));
      if (at < 0) continue;
      const name = `${face.kind ?? face.component ?? "?"} ${face.place}`;
      cards.add(name);
      const props = one[nth][at].split("\u0001");
      const others = (other[nth][at] ?? "").split("\u0001");
      const who = await a(`names(${JSON.stringify({ html: face.html })}, ${JSON.stringify(wrapA(face))}, ${String(at)})`);
      const names = await a("PROPS");
      const which = props.length === 1 ? `${props[0]} and ${others[0]}` : props.flatMap((value, index) => (value === others[index] ? [] : [`${names[index]} ${value} and ${others[index]}`])).join("; ");
      const key = `${who.replace(/ ".*/, "")} ${which}`;
      if (!found.has(key)) found.set(key, `${what}: ${name}, ${who}: ${which}`);
    }
  }
  return { cards: cards.size, lines: [...found.values()] };
}

/** One line for each face that isn't drawn alike everywhere. */
export async function unalike(lines, chrome, folder) {
  const outDir = mkdtempSync(join(folder, "dist-"));
  await build({ configFile: "vite.config.ts", logLevel: "error", build: { outDir, emptyOutDir: false } });
  const server = await preview({ configFile: "vite.config.ts", logLevel: "error", build: { outDir }, preview: { port: 0, strictPort: false, host: "127.0.0.1" } });
  try {
    const url = server.resolvedUrls.local[0] ?? server.resolvedUrls.network[0];
    const open = async (view) => {
      const page = await chrome.open(`${url}index.html${view}`, "window.settled()", { first: FIRST });
      await page(`(() => {${HELP}})()`);
      return page;
    };
    const faces = [...lines].sort().map((line) => JSON.parse(line)).filter(({ place }) => place !== "page");
    const widgets = faces.filter(({ place }) => place !== "popup" && place !== "dock");
    const tiles = faces.filter(({ place }) => place === "dock");
    const [desktop, settings, one, other] = await Promise.all(["?view=widgets", "?view=settings", "", ""].map(open));
    // The library's first preview loads what the desktop has and Settings hasn't.
    const has = await settings("sheets()");
    const onDesktop = await desktop("sheets()");
    await settings(`lay(${JSON.stringify([...has, ...onDesktop.filter((href) => !has.includes(href))])})`);
    const start = await one("sheets()");
    const all = [...new Set([...start, ...onDesktop, ...has, ...everySheet(outDir)])];
    const later = all.filter((href) => !start.includes(href));
    await one(`lay(${JSON.stringify([...start, ...later])})`);
    await other(`lay(${JSON.stringify([...start, ...later.toReversed()])})`);
    const [library, order] = await Promise.all([
      compare(widgets, [desktop, (face) => wrapsOf(face).one], [settings, (face) => wrapsOf(face).library], "on the desktop and in the library"),
      compare(faces, [one, (face) => wrapsOf(face).one], [other, (face) => wrapsOf(face).one], "with the stylesheets in one order and in the other"),
    ]);
    // A tile brings its own there too, once the first one is drawn.
    await settings(`lay(${JSON.stringify([...has, ...all.filter((href) => !has.includes(href))])})`);
    const inDock = await compare(tiles, [one, (face) => wrapsOf(face).one], [settings, (face) => wrapsOf(face).library], "in the dock and in the library");
    return {
      lines: [...library.lines, ...inDock.lines, ...order.lines],
      said: `${faces.length} faces, ${library.cards} cards differ between the desktop and the library, ${inDock.cards} between the dock and the library, ${order.cards} by the order of the stylesheets`,
    };
  } finally {
    // The browser opens a connection ahead that it may never use. Waiting for
    // it to end first is waiting for ever.
    const closed = new Promise((done) => server.httpServer.close(done));
    server.httpServer.closeAllConnections();
    await within(START, "the end of the built app's server", closed);
  }
}

function everySheet(outDir) {
  return readdirSync(join(outDir, "assets")).filter((name) => name.endsWith(".css") && !name.startsWith("bench")).sort().map((name) => `/assets/${name}`);
}
