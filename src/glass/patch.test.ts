import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PATCHES, colourOf, drawPatches, patchesOf } from "./patch";
import type { Line } from "./patch";

/** jsdom lays nothing out: an element is where its `data-at` says, its words with it. */
function boxOf(element: Element | null): DOMRect {
  const [left = 0, top = 0, right = 0, bottom = 0] = (element?.closest("[data-at]")?.getAttribute("data-at") ?? "").split(" ").map(Number);
  return new DOMRect(left, top, right - left, bottom - top);
}

beforeEach(() => {
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    return boxOf(this);
  });
  vi.spyOn(Range.prototype, "getClientRects").mockImplementation(function (this: Range) {
    const { startContainer: at } = this;
    return [boxOf(at instanceof Element ? at : at.parentElement)] as unknown as DOMRectList;
  });
  Object.defineProperty(HTMLElement.prototype, "offsetWidth", { configurable: true, get: () => 344 });
});
afterEach(() => {
  vi.restoreAllMocks();
  Reflect.deleteProperty(HTMLElement.prototype, "offsetWidth");
  document.body.replaceChildren();
});

const GUARD = "rgb(251, 250, 247)";

function patches(html: string, { help = 26, alone = [], at = "100 50 444 214" }: { help?: number; alone?: readonly Line[]; at?: string } = {}) {
  document.body.innerHTML = `<div class="kd-widget" data-at="${at}">${html}<span class="${PATCHES}"></span></div>`;
  const surface = document.querySelector<HTMLElement>(".kd-widget");
  const layer = document.querySelector<HTMLElement>(`.${PATCHES}`);
  if (!surface || !layer) throw new Error("nothing drawn");
  return patchesOf(surface, layer, GUARD, help, alone).map(({ left, top, right, bottom }) => [left, top, right, bottom]);
}

const line = (at: string, rest = "") => `<p style="font-size:12px;${rest}" data-at="${at}">Set your city</p>`;

describe("the patches right behind a widget's texts (KD-484)", () => {
  it("are one a line, past its letters on every side, from the widget's own corner", () => {
    expect(patches(line("120 70 200 86") + line("120 90 260 106"))).toEqual([
      [8, 14, 112, 42],
      [8, 34, 172, 62],
    ]);
  });

  it("leave out a line the core says reads on the glass alone", () => {
    // Its box is there; the second line is in none.
    const html = line("120 70 200 86") + line("120 90 260 106");
    expect(patches(html, { alone: [[16, 16, 104, 40]] })).toEqual([[8, 34, 172, 62]]);
    // Only a part of it reads: it has one.
    expect(patches(line("120 70 200 86"), { alone: [[16, 16, 60, 40]] })).toHaveLength(1);
  });

  it("leave out what stands on a ground of its own that does as much", () => {
    const on = (background: string, help = 26) => patches(`<div style="background:${background}">${line("120 70 200 86")}</div>`, { help });
    expect(on("rgb(20, 20, 20)")).toEqual([]);
    expect(on("linear-gradient(red, blue)")).toEqual([]);
    expect(on("rgba(251, 250, 247, 0.3)")).toEqual([]);
    // Too thin, or another colour.
    expect(on("rgba(251, 250, 247, 0.3)", 40)).toHaveLength(1);
    expect(on("rgba(0, 0, 0, 0.3)")).toHaveLength(1);
  });

  it("leave out what isn't seen, and the patches themselves", () => {
    expect(patches(line("120 70 200 86", "visibility:hidden") + line("120 70 200 86", "display:none") + line("120 70 200 86", "opacity:0"))).toEqual([]);
    expect(patches(`<img alt="" data-at="120 70 200 86">`)).toEqual([]);
  });

  it("stop where a line is cut off", () => {
    expect(patches(`<div style="overflow:hidden" data-at="120 60 180 100">${line("120 70 400 86")}</div>`)).toEqual([[8, 14, 92, 42]]);
  });

  it("have one behind a sign, and none behind a ring or a line that is no text", () => {
    expect(patches(`<svg class="kd-icon" data-at="120 70 136 86"></svg>`)).toEqual([[10, 10, 46, 46]]);
    expect(patches(`<svg class="kl-ring" data-at="120 70 136 86"></svg>`)).toEqual([]);
  });

  it("have one behind a song's bars, a sign of the Island's own (KD-543)", () => {
    expect(patches('<span class="island-bars" data-at="120 70 150 86"><i style="background:rgb(35, 67, 128)"></i></span>')).toEqual([[10, 10, 60, 46]]);
  });

  it("are one along a row of numbers, today's own ground in it, and end with the last that needs one", () => {
    const day = (left: number, rest = "") => `<div style="${rest}">${line(`${String(left)} 70 ${String(left + 12)} 86`)}</div>`;
    const today = "background:rgb(20, 40, 160)";
    expect(patches(day(120) + day(160) + day(200, today) + day(240))).toEqual([[8, 14, 164, 42]]);
    expect(patches(day(120) + day(160) + day(200, today))).toEqual([[8, 14, 84, 42]]);
    // Too far from each other, or a big figure beside a small word.
    expect(patches(day(120) + day(200))).toHaveLength(2);
    expect(patches(line("120 60 160 100", "font-size:36px") + line("170 76 220 92"))).toHaveLength(2);
  });

  it("are the same where the widget is drawn at another size", () => {
    // Twice as large, as while it is picked up.
    expect(patches(line("140 90 300 122"), { at: "100 50 788 378" })).toEqual([[8, 14, 112, 42]]);
  });

  it("are drawn once, and again only where they changed", () => {
    patches(line("120 70 200 86"));
    const surface = document.querySelector<HTMLElement>(".kd-widget");
    const layer = document.querySelector<HTMLElement>(`.${PATCHES}`);
    if (!surface || !layer) throw new Error("nothing drawn");
    layer.style.color = GUARD;
    layer.style.setProperty("--kd-help", "26%");
    drawPatches(surface, layer, []);
    const [first] = layer.children;
    expect(layer.children).toHaveLength(1);
    drawPatches(surface, layer, []);
    expect(layer.children[0]).toBe(first);
    drawPatches(surface, layer, [[0, 0, 344, 164]]);
    expect(layer.children).toHaveLength(0);
  });
});

describe("a colour as the browser says it", () => {
  it("is read whole from rgb and srgb, and of any other only how opaque it is", () => {
    expect(colourOf("rgb(20, 30, 40)")).toEqual([20, 30, 40, 1]);
    expect(colourOf("rgba(20, 30, 40, 0.5)")).toEqual([20, 30, 40, 0.5]);
    expect(colourOf("color(srgb 1 0 0.2 / 0.3)")).toEqual([255, 0, 51, 0.3]);
    expect(colourOf("oklab(0.6 0.1 -0.05 / 0.95)")).toEqual([NaN, NaN, NaN, 0.95]);
    expect(colourOf("transparent")).toBeNull();
  });
});
