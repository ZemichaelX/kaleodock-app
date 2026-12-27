// The page of scripts/readable.mjs: draws the faces the tests wrote down with
// the app's own styles, and reads what each text is drawn in and on.
import "@fontsource-variable/funnel-display";
import "@fontsource-variable/funnel-sans";
import "../styles/tokens.css";
import "../styles/base.css";
import "../styles/glass.css";
import "../styles/forced.css";
import { drawCovers, LAYER } from "../glass/cover";
import { drawPanels } from "../glass/panel";
import { drawPatches, PANELS, PATCHES } from "../glass/patch";
import { airOn } from "./air";
import { heldStates, hold } from "./held";
import { laid, signOf, titled, worded } from "./layout";
import type { Fault } from "./layout";
import { marks, over, parse, texts } from "./measure";
import type { Rgba, Text } from "./measure";
import { nameOf, parts, states } from "./parts";
import type { Part } from "./parts";

// Every other stylesheet of the app, so a new one can't be forgotten. The
// widgets' own come with widgets/styles.css, in its order. The bench's belong
// to a page of its own.
import.meta.glob(["../**/*.css", "!../bench/**", "!../widgets/widgets.css", "!../widgets/local/local.css", "!../widgets/online/online.css", "!../notifications/widget.css"], { eager: true });

interface Face {
  place: "S" | "M" | "L" | "dock" | "popup" | "page";
  html: string;
  root?: string;
}

type Both = Pick<Text, "words" | "pictured" | "at" | "mark"> & Record<"light" | "dark", { ink: Rgba; ground: Rgba }>;

/** A face's texts and marks in one tone, and each of its states with the other way round. */
interface Standing {
  texts: Pick<Text, "words" | "ink" | "ground">[];
  parts: Part[];
  /** `off`: it can't be used now. */
  states: { off: boolean; held: boolean; texts: Standing["texts"]; nth: number; name: string; attribute: string; is: Part[]; other: Part[]; words: [string, string]; inks: [Rgba[], Rgba[]] }[];
  /** Texts the browser lays a plate behind. */
  plates: number;
}

declare global {
  interface Window {
    readable: { draw: (faces: readonly Face[], scene: string) => void; read: () => Both[][]; stand: (ground: Rgba, theme?: Readonly<Record<string, string>>) => Standing[]; lay: () => { titled: boolean; faults: Fault[] }[]; signs: () => (readonly [title: string, sign: string] | null)[]; bare: () => string[][]; help: (percent: number, tone: "light" | "dark", crisp: boolean) => void; air: () => { seen: number; faults: string[] }[]; arrives: (picture: string) => Promise<{ words: string; share: number }[][]>; coloured: () => string[][] };
  }
}

const still = document.createElement("style");
still.textContent = `
  html, body { overflow: auto; }
  *, *::before, *::after { pointer-events: auto !important; animation: none !important; transition: none !important; }
  .face { position: relative !important; float: left; margin: 8px; color: var(--kd-ink-primary); }
  /* A window: what is fixed in it stays in it. */
  .face.page { width: 1000px; height: 700px; transform: translateZ(0); }
  .face.menu { width: 280px; }
  .face.previews { width: 900px; height: 300px; }
  /* All of a page of Settings, and not only what fits its window. */
  .face.kd-set { width: 960px; height: auto; }
  .face.kd-set * { overflow: visible !important; }
`;
document.head.append(still);

let drawn: HTMLElement[] = [];

function draw(faces: readonly Face[], scene: string) {
  document.documentElement.dataset.scene = scene;
  drawn = faces.map(({ place, html, root = "" }) => {
    const face = document.createElement("div");
    face.className = `face ${place === "dock" ? "tray" : place === "page" ? `page ${root}` : place === "popup" ? root : "kd-widget kd-glass"}`;
    if (place === "popup") face.dataset.stage = "show";
    else if (place !== "dock" && place !== "page") face.dataset.size = place;
    face.innerHTML = html;
    return face;
  });
  document.body.replaceChildren(...drawn);
}

/** Each face's texts, then its marks, in both tones: the same ones, so in the same order. */
function read(): Both[][] {
  return drawn.map((face) => {
    face.scrollIntoView({ block: "center" });
    const inTone = (tone: "light" | "dark") => {
      face.dataset.tone = tone;
      return [...texts(face), ...marks(face)];
    };
    const dark = inTone("dark");
    return inTone("light").flatMap(({ words, mark = false, pictured, at, ink, ground }, nth) => {
      const other = dark[nth];
      return other && (other.mark ?? false) === mark ? [{ words, mark, pictured, at, light: { ink, ground }, dark: { ink: other.ink, ground: other.ground } }] : [];
    });
  });
}

const held = heldStates();

/** What can be hovered, pressed or have the keyboard, where that has a look. */
const holds = (face: Element) =>
  [...held].flatMap(([state, those]) =>
    [...face.querySelectorAll(those)].filter((element) => !element.matches(":disabled, [aria-disabled='true']")).map((element) => ({ element, attribute: state, turn: () => hold(element, state, face) })),
  );

/** The states already turned over, by all that says how they look: most faces share theirs. */
const turned = new Set<string>();

/** What a rule can ask of an element, without its words. */
const asked = (element: Element) => [element.tagName, ...[...element.attributes].filter(({ name }) => /^(?:class|role|disabled|type|data-(?!is|icon)|aria-(?!label|describedby|controls|activedescendant|value))/.test(name)).map(({ name, value }) => `${name}=${/^[\d.]+$/.test(value) ? "" : value}`)].join(" ");

function first(element: Element, attribute: string, face: Element): boolean {
  let around = "";
  for (let at = element.parentElement; at && at !== face.parentElement; at = at.parentElement) around += ` ${asked(at)} >`;
  const key = `${attribute} ${around} ${held.has(attribute) || attribute === "still" ? [element, ...element.querySelectorAll("*")].map(asked).join(" + ") : element.outerHTML}`;
  return !turned.has(key) && turned.add(key).has(key);
}

const inks = (element: Element) => [element, ...element.querySelectorAll("*")].filter((one) => [...one.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent?.trim())).map((one) => parse(getComputedStyle(one).color));

const said = (face: Element, ground: Rgba, within = face) => texts(face, within).map(({ words, ink, ground: own }) => ({ words, ink: over(ink, ground), ground: over(own, ground) }));

/** Every face over `ground`, with the colours of one of Windows' contrast themes if there is one. */
function stand(ground: Rgba, theme: Readonly<Record<string, string>> = {}): Standing[] {
  for (const [name, value] of Object.entries(theme)) document.documentElement.style.setProperty(name, value);
  return drawn.map((face) => {
    face.scrollIntoView({ block: "center" });
    face.dataset.tone = "light";
    // On its way in or out: as it is once it is there.
    for (const one of face.querySelectorAll<HTMLElement>("[style*='opacity']")) if (Number(one.style.opacity) > 0) one.style.opacity = "1";
    for (const one of face.querySelectorAll<HTMLElement>(":is(.island-content, .island-panel)[data-live='true']")) one.style.opacity = "1";
    return {
      texts: said(face, ground),
      parts: parts(face, ground),
      states: [...states(face), ...holds(face)].filter(({ element, attribute }) => first(element, attribute, face)).map(({ element, attribute, turn }) => {
        const nth = [...face.querySelectorAll("*")].indexOf(element);
        const words = element.textContent;
        const is = parts(face, ground, element);
        const before = inks(element);
        const back = turn();
        const isHeld = held.has(attribute);
        const one = { held: isHeld, texts: isHeld ? said(face, ground, element) : [], off: element.matches(":disabled, [aria-disabled='true']"), nth, name: nameOf(element), attribute, is, other: parts(face, ground, element), words: [words, element.textContent] as [string, string], inks: [before, inks(element)] as [Rgba[], Rgba[]] };
        back();
        return one;
      }),
      plates: [...face.querySelectorAll("*")].filter((one) => getComputedStyle(one).forcedColorAdjust === "auto").length,
    };
  });
}

const BUTTONS = ":is(button, [role='button'], [role='switch'], [role='tab'], [role='checkbox'], [role='radio'], [role='menuitem'], [role='option']):not(:disabled, [aria-disabled='true'])";
/** The one picked of several: pressing it does nothing, so it needs no look for that. */
const PICKED = "[aria-selected='true'], [aria-current]:not([aria-current='false']), [role='radio'][aria-checked='true']";
const LOOKS = ["backgroundColor", "backgroundImage", "borderColor", "boxShadow", "color", "fill", "filter", "opacity", "outline", "scale", "stroke", "textDecorationLine", "transform", "translate", "visibility"] as const;

/** All that shows of a button: its own, what is in it, and the row it lies on. */
const looks = (button: Element) =>
  [button.parentElement, button, ...button.querySelectorAll("*")]
    .flatMap((one) => (one ? [null, "::before", "::after"].map((pseudo) => getComputedStyle(one, pseudo)) : []))
    .map((style) => LOOKS.map((look) => style[look]).join(";"))
    .join("|");

/** The buttons that stay as they are under the pointer or while pressed, one for each look. */
function unmoved(face: Element): Fault[] {
  return [...face.querySelectorAll(BUTTONS)].filter((button) => getComputedStyle(button).visibility === "visible" && button.childNodes.length > 0 && !button.closest("[data-dragging]") && !button.matches(PICKED) && first(button, "still", face)).flatMap((button): Fault[] => {
    const rest = looks(button);
    const held = (state: string) => {
      const back = hold(button, state, face);
      const now = looks(button);
      back();
      return now;
    };
    const [hover, press] = [held("hover"), held("press")];
    const name = `${nameOf(button)} ("${button.getAttribute("aria-label") ?? button.textContent}")`;
    return [...(hover === rest ? [["hover", `${name}: the same under the pointer`] as const] : []), ...(press === hover || press === rest ? [["press", `${name}: the same while it is pressed`] as const] : [])];
  });
}

/** What each face breaks of the rules it is laid out by. */
const lay = () => drawn.map((face) => ({ titled: titled(face), faults: [...("size" in face.dataset ? laid(face) : []), ...worded(face), ...unmoved(face)] }));

/** The sign beside each widget's title. */
const signs = () => drawn.map((face) => ("size" in face.dataset ? signOf(face) : null));

/** The words of each widget that lie on none of its covers (KD-462). */
function bare(): string[][] {
  return drawn.map((face) => {
    if (!("size" in face.dataset)) return [];
    const layer = document.createElement("span");
    layer.className = LAYER;
    face.dataset.backed = "";
    face.append(layer);
    drawCovers(face, layer);
    const boxes = [...layer.children].map((box) => box.getBoundingClientRect());
    const own = face.getBoundingClientRect();
    const missed = texts(face)
      .filter(({ pictured, at }) =>
        !pictured &&
        // What it is drawn on, without the room a longer one has.
        at.slice(0, 1).some((line) => {
          // A line at the widget's very edge has its cover to 6 px of it.
          const [left, top] = [Math.max(line.x, 6), Math.max(line.y, 6)];
          const [right, bottom] = [Math.min(line.x + line.width, own.width - 6), Math.min(line.y + line.height, own.height - 6)];
          if (right <= left || bottom <= top) return false;
          return !boxes.some((box) => box.left - own.left <= left + 1 && box.top - own.top <= top + 1 && box.right - own.left >= right - 1 && box.bottom - own.top >= bottom - 1);
        }),
      )
      .map(({ words }) => words);
    // One name behind one line covers that line, and one beside the widget nothing (KD-576).
    const alone = texts(face)
      .filter(({ pictured }) => !pictured)
      .filter(({ at }) =>
        at.slice(0, 1).some((line) => {
          const [left, right] = [Math.max(line.x, 6), Math.min(line.x + line.width, own.width - 6)];
          const [top, bottom] = [Math.max(line.y, 6), Math.min(line.y + line.height, own.height - 6)];
          if (right <= left || bottom <= top) return false;
          drawCovers(face, layer, [[left, top, right, bottom]]);
          return ![...layer.children].some((box) => {
            const { left: from, right: to } = box.getBoundingClientRect();
            return from - own.left <= left + 1 && to - own.left >= right - 1;
          });
        }),
      )
      .map(({ words }) => `${words} (a name behind it alone)`);
    drawCovers(face, layer, [[-120, 0, -8, own.height], [own.width + 8, 0, own.width + 120, own.height]]);
    const beside = layer.childElementCount > 0 ? ["(a cover for an icon beside it)"] : [];
    layer.remove();
    delete face.dataset.backed;
    return [...missed, ...alone, ...beside];
  });
}

/** The hardest ground for each tone, and the lines of each face on it. */
/** So far apart the parts of a colour are in one that isn't a plain ink (Text::in_colour). */
const COLOURED = 24;
const HARD = { light: [0, 0, 0], dark: [255, 255, 255] } as const;
let shown: { tone: "light" | "dark"; coloured: string[][]; lines: { words: string; left: number; top: number; right: number; bottom: number }[][] } = { tone: "light", coloured: [], lines: [] };

/** Every widget as it is with `percent` help behind its texts (`crisp`: panels, as for a tone picked by hand; else the soft patches of Auto), without glass and letters: only the help is left to see. */
function help(percent: number, tone: "light" | "dark", crisp: boolean): void {
  document.getElementById("help")?.remove();
  for (const face of drawn) {
    face.dataset.tone = tone;
    Object.assign(face.dataset, { help: "", patched: "" });
    face.toggleAttribute("data-panels", crisp);
    face.style.setProperty("--kd-help", `${String(percent)}%`);
    face.querySelector(`:scope > .${PATCHES}`)?.remove();
  }
  shown = {
    tone,
    coloured: drawn.map((face) => texts(face).flatMap(({ words, ink, pictured, ground }) => {
      const [red, green, blue] = ink;
      return !pictured && ground[3] < 0.5 && Math.max(red, green, blue) - Math.min(red, green, blue) > COLOURED ? [words] : [];
    })),
    lines: drawn.map((face) => {
      const own = face.getBoundingClientRect();
      // Words that go on where they are cut off have nothing to be read there,
      // and a field doesn't say where in it the typed ones are.
      const cuts = [face, ...face.querySelectorAll("*")].filter((one) => getComputedStyle(one).overflow !== "visible");
      const fields = [...face.querySelectorAll("input, textarea")].map((one) => one.getBoundingClientRect());
      return texts(face)
        .filter(({ pictured, ground }) => !pictured && ground[3] < 0.01)
        .flatMap(({ words, at }) => {
          const line = at[0];
          if (!line) return [];
          const [x, y] = [own.left + line.x, own.top + line.y];
          if (fields.some((field) => Math.abs(field.left - x) < 1 && Math.abs(field.top - y) < 1)) return [];
          // The letters, without the air above and below them.
          let [left, right, top, bottom] = [x, x + line.width, y + line.height * 0.2, y + line.height * 0.8];
          for (const cut of cuts) {
            const rect = cut.getBoundingClientRect();
            if (rect.left > x + line.width || rect.right < x || rect.top > y + line.height || rect.bottom < y || !cut.textContent.includes(words)) continue;
            [left, right, top, bottom] = [Math.max(left, rect.left), Math.min(right, rect.right), Math.max(top, rect.top), Math.min(bottom, rect.bottom)];
          }
          return right - left > 2 && bottom - top > 2 ? [{ words, left, top, right, bottom }] : [];
        });
    }),
  };
  // Now that the texts are read: a patch would count as the ground of one.
  for (const face of drawn) {
    const layer = document.createElement("span");
    layer.className = crisp ? `${PATCHES} ${PANELS}` : PATCHES;
    face.append(layer);
    (crisp ? drawPanels : drawPatches)(face, layer, []);
  }
  const bare = document.createElement("style");
  bare.id = "help";
  bare.textContent = `
    html, body { background: rgb(${HARD[tone].join(" ")}) !important; }
    .face, .face::before, .face::after { background: none !important; box-shadow: none !important; border-color: transparent !important; backdrop-filter: none !important; }
    .face, .face *:not(.${PATCHES}, .${PATCHES} *) { color: transparent !important; -webkit-text-fill-color: transparent !important; }
    .face :is(svg, img, canvas) { visibility: hidden !important; }
  `;
  document.head.append(bare);
}

/** How much of the glass's own colour is behind each line of `help`, in percent, at the place with the least: read off a picture of the page. */
async function arrives(picture: string) {
  const image = new Image();
  image.src = `data:image/png;base64,${picture}`;
  await image.decode();
  const canvas = Object.assign(document.createElement("canvas"), { width: image.width, height: image.height });
  const brush = canvas.getContext("2d", { willReadFrequently: true });
  if (!brush) throw new Error("no canvas");
  brush.drawImage(image, 0, 0);
  const ground = HARD[shown.tone];
  return drawn.map((face, nth) => {
    const layer = face.querySelector(`:scope > .${PATCHES}`);
    const guard = parse(layer ? getComputedStyle(layer).color : "");
    return (shown.lines[nth] ?? []).map(({ words, left, top, right, bottom }) => {
      const [x, y] = [Math.round(left), Math.round(top)];
      const { data } = brush.getImageData(x, y, Math.max(1, Math.round(right) - x), Math.max(1, Math.round(bottom) - y));
      let share = 100;
      for (let at = 0; at < data.length; at += 4) {
        const green = data[at + 1] ?? 0;
        share = Math.min(share, ((green - ground[1]) / (guard[1] - ground[1])) * 100);
      }
      return { words, share };
    });
  });
}

/**
 * The words of each widget that kept a colour of their own under the help of
 * `help`. The core reckons every word there in the full ink
 * (glass/readable.rs, Pair::in_full_ink), but for one on a ground of its own:
 * a green one it took for read stood there bare (KD-613).
 */
const coloured = () => shown.coloured;

/** The air on the panels of each widget. */
function air() {
  return drawn.map((face) => {
    if (!("size" in face.dataset)) return { seen: 0, faults: [] };
    Object.assign(face.dataset, { help: "", patched: "", panels: "" });
    const layer = document.createElement("span");
    layer.className = `${PATCHES} ${PANELS}`;
    face.append(layer);
    const found = airOn(face, layer);
    layer.remove();
    return found;
  });
}

window.readable = { draw, read, stand, lay, signs, bare, help, arrives, coloured, air };
