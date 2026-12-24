// What stands out in a face without being text: its bars, dots, icons, edges
// and switches, each with the colours it is painted in and what lies under
// it. For scripts/forced.mjs, which reads the same face as we draw it and in
// Windows' high contrast.
import { over, parse } from "./measure";
import type { Rgba } from "./measure";

export interface Part {
  /** The element, to say which. */
  name: string;
  /** Its place among the face's elements, the same in every look. */
  nth: number;
  under: Rgba;
  /** Its own fill, its edges and its lines, over what is under it. */
  paints: readonly Rgba[];
  /** With an edge of its own: a border, a ring or an outline. */
  edge: Rgba | null;
  /** How wide that is. */
  wide: number;
  /** Which one holds it. */
  parent: number;
  box: readonly [number, number];
  /** It holds nothing: a mark by itself. */
  leaf: boolean;
  control: boolean;
}

const CLEAR: Rgba = [0, 0, 0, 0];
const CONTROL = "button, input:not([type='range']), textarea, select, [role='button'], [role='switch'], [role='tab'], [role='checkbox'], [role='radio']";

/** Its classes; a drawing's part or an element without any, by what holds it. */
export function nameOf(element: Element): string {
  const own = (element.getAttribute("class") ?? "").trim();
  const name = own ? `.${own.split(/\s+/).join(".")}` : element.tagName.toLowerCase();
  return (!own || own === "kd-icon") && element.parentElement ? `${nameOf(element.parentElement)} ${name}` : name;
}

interface Edge {
  colour: Rgba;
  wide: number;
}

const NONE: Edge = { colour: CLEAR, wide: 0 };

function edgeOf(style: CSSStyleDeclaration): Edge {
  let found = NONE;
  const take = (css: string, width: string) => {
    const [colour, wide] = [parse(css), Number.parseFloat(width)];
    if (wide >= 0.5 && colour[3] > 0.02 && wide >= found.wide) found = { colour, wide };
  };
  for (const side of ["Top", "Right", "Bottom", "Left"] as const) {
    if (style[`border${side}Style`] !== "none") take(style[`border${side}Color`], style[`border${side}Width`]);
  }
  if (style.outlineStyle !== "none") take(style.outlineColor, style.outlineWidth);
  // A ring: a shadow without blur, all around.
  for (const [, colour = "", spread] of style.boxShadow.matchAll(/((?:rgba?|color)\([^)]+\)) 0px 0px 0px ([\d.]+)px/g)) take(colour, spread ?? "0");
  return found;
}

const SHAPES = "path, circle, rect, line, polyline, polygon, ellipse, text";

function paintsOf(element: Element): { fills: Rgba[]; edge: Edge } {
  const fills: Rgba[] = [];
  if (element instanceof SVGElement && element.matches(SHAPES)) {
    const style = getComputedStyle(element);
    // A line has no fill, and what a gradient fills is its own.
    if (style.fill !== "none" && !style.fill.startsWith("url(") && !element.matches("line")) fills.push(faded(parse(style.fill), Number(style.fillOpacity)));
    if (style.stroke !== "none" && Number.parseFloat(style.strokeWidth) > 0) fills.push(faded(parse(style.stroke), Number(style.strokeOpacity)));
    return { fills, edge: NONE };
  }
  let edge = NONE;
  for (const pseudo of [null, "::before", "::after"]) {
    const style = getComputedStyle(element, pseudo);
    if (pseudo && (style.content === "none" || style.content === "normal" || style.display === "none")) continue;
    if (pseudo && (Number(style.opacity) === 0 || Number.parseFloat(style.width) === 0)) continue;
    const own = Number(pseudo ? style.opacity : 1);
    fills.push(faded(parse(style.backgroundColor), own));
    for (const [colour] of style.backgroundImage.matchAll(/(?:rgba?|color)\([^)]+\)/g)) fills.push(faded(parse(colour), own));
    const line = edgeOf(style);
    if (line.wide > edge.wide) edge = { ...line, colour: faded(line.colour, own) };
  }
  return { fills, edge };
}

const faded = (colour: Rgba, opacity: number): Rgba => [colour[0], colour[1], colour[2], colour[3] * opacity];

function shown(element: Element, surface: Element): number {
  let opacity = 1;
  for (let at: Element | null = element; at && at !== surface; at = at.parentElement) {
    const style = getComputedStyle(at);
    if (style.visibility !== "visible" || style.display === "none" || style.clipPath === "inset(50%)") return 0;
    opacity *= Number(style.opacity);
  }
  return opacity;
}

/** What is painted under the middle of `element`, over `ground`. */
function underOf(element: Element, surface: Element, ground: Rgba, x: number, y: number): Rgba {
  // Only a mark can lie on something that doesn't hold it, a knob on its bar.
  const stack = element.childElementCount === 0 && !(element instanceof SVGElement) ? document.elementsFromPoint(x, y) : [];
  const first = stack.indexOf(element);
  const below = first < 0 ? ancestors(element, surface) : stack.slice(first + 1).filter((one) => surface.contains(one) && !element.contains(one));
  let colour = ground;
  for (const one of below.reverse()) {
    if (one instanceof SVGElement && !(one instanceof SVGSVGElement)) continue;
    colour = over(parse(getComputedStyle(one).backgroundColor), colour);
  }
  return colour;
}

function ancestors(element: Element, surface: Element): Element[] {
  const found = [];
  for (let at = element.parentElement; at; at = at.parentElement) {
    found.push(at);
    if (at === surface) break;
  }
  return found;
}

export function parts(surface: Element, ground: Rgba, only?: Element): Part[] {
  const found: Part[] = [];
  const all = [...surface.querySelectorAll("*")];
  for (const [nth, element] of all.entries()) {
    if (only && !only.contains(element)) continue;
    if (element.closest("defs, clipPath, mask, title, style")) continue;
    const box = element.getBoundingClientRect();
    if (box.width < 1 && box.height < 1) continue;
    const opacity = shown(element, surface);
    if (opacity === 0) continue;
    const { fills, edge } = paintsOf(element);
    const seen = fills.filter((fill) => fill[3] > 0.02);
    const control = element.matches(CONTROL);
    const edged = edge.colour[3] >= 0.02;
    if (seen.length === 0 && !edged && !control) continue;
    const under = underOf(element, surface, ground, box.x + box.width / 2, box.y + box.height / 2);
    const on = (colour: Rgba) => over(faded(colour, opacity), under);
    found.push({
      name: nameOf(element),
      nth,
      under,
      paints: [...seen, ...(edged ? [edge.colour] : [])].map(on),
      edge: edged ? on(edge.colour) : null,
      wide: edged ? edge.wide : 0,
      parent: element.parentElement ? all.indexOf(element.parentElement) : -1,
      box: [Math.round(box.width), Math.round(box.height)],
      leaf: element.childElementCount === 0 && element.textContent.trim() === "",
      control,
    });
  }
  return found;
}

/** The states an element can say it is in: turned over, they must look different. */
const SAYS = ["aria-checked", "aria-pressed", "aria-selected"];

/** Every on and off of the face: who says it, and how to turn it over. */
export function states(surface: Element): { element: Element; attribute: string; turn: () => () => void }[] {
  const found: { element: Element; attribute: string; turn: () => () => void }[] = [];
  for (const element of surface.querySelectorAll("*")) {
    for (const { name, value } of element.attributes) {
      const other = SAYS.includes(name) ? (value === "true" ? "false" : "true") : (name === "aria-current" && value !== "false") || (name.startsWith("data-") && (value === "" || value === "true")) ? null : undefined;
      if (other === undefined) continue;
      found.push({
        element,
        attribute: name,
        turn: () => {
          if (other === null) element.removeAttribute(name);
          else element.setAttribute(name, other);
          return () => {
            element.setAttribute(name, value);
          };
        },
      });
    }
    if (element instanceof HTMLInputElement && (element.type === "checkbox" || element.type === "radio")) {
      found.push({
        element: element.closest("label") ?? element,
        attribute: "checked",
        turn: () => {
          const { checked } = element;
          element.checked = !checked;
          return () => {
            element.checked = checked;
          };
        },
      });
    }
  }
  return found;
}
