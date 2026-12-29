import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { drawPanels, drawPill, panels, panelsOf } from "./panel";
import type { Ground, Piece } from "./panel";
import { PATCHES } from "./patch";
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
  Object.defineProperty(HTMLElement.prototype, "offsetHeight", { configurable: true, get: () => 164 });
});
afterEach(() => {
  vi.restoreAllMocks();
  Reflect.deleteProperty(HTMLElement.prototype, "offsetWidth");
  Reflect.deleteProperty(HTMLElement.prototype, "offsetHeight");
  document.body.replaceChildren();
});

type Four = [left: number, top: number, right: number, bottom: number];
const text = ([left, top, right, bottom]: Four, rest: Partial<Piece> = {}): Piece => ({ left, top, right, bottom, part: null, needs: true, ...rest });
const well = ([left, top, right, bottom]: Four, rest: Partial<Ground> = {}): Ground => ({ left, top, right, bottom, ...rest });
const sides = (pieces: Piece[], grounds: Ground[] = []) => panels(pieces, grounds, 344, 164).map(({ left, top, right, bottom }) => [left, top, right, bottom]);

describe("the panels behind a widget's texts (KD-484)", () => {
  it("are one a block, with air on every side", () => {
    expect(sides([text([30, 30, 120, 42]), text([30, 50, 200, 62])])).toEqual([[20, 22, 210, 70]]);
  });

  it("are two where the blocks are apart", () => {
    expect(sides([text([30, 20, 120, 32]), text([30, 110, 200, 122])])).toEqual([
      [20, 12, 130, 40],
      [20, 102, 210, 130],
    ]);
  });

  it("hold a line's name and its value at the other end together", () => {
    const line = {};
    expect(sides([text([30, 30, 80, 42], { part: line }), text([280, 30, 310, 42], { part: line })])).toEqual([[20, 22, 320, 50]]);
  });

  it("never reach over the widget's rim", () => {
    expect(sides([text([10, 10, 334, 154])])).toEqual([[4, 4, 340, 160]]);
  });

  it("have none where every text of the block reads, and one under all of it where one doesn't", () => {
    const [name, value] = [text([30, 30, 120, 42], { needs: false }), text([30, 50, 200, 62], { needs: false })];
    expect(sides([name, value])).toEqual([]);
    expect(sides([name, { ...value, needs: true }])).toEqual([[20, 22, 210, 70]]);
  });

  it("stay beside a well and never go under it", () => {
    const [panel] = sides([text([30, 30, 120, 42])], [well([130, 10, 300, 80])]);
    expect(panel).toEqual([20, 22, 127, 50]);
    // Two texts with a well between them are no block.
    expect(sides([text([30, 30, 120, 42]), text([30, 70, 120, 82])], [well([20, 54, 330, 58])])).toHaveLength(2);
  });

  it("take in the well they are a pair with, as in Holidays", () => {
    expect(sides([text([30, 30, 120, 42])], [well([126, 20, 300, 80], { well: true })])).toEqual([[20, 12, 310, 88]]);
  });

  it("take in what is too near for air above the letters, as in Convert", () => {
    expect(sides([text([30, 88, 120, 98])], [well([20, 20, 320, 80])])).toEqual([[10, 12, 330, 106]]);
    // With room for it they stand below the well.
    expect(sides([text([30, 92, 120, 102])], [well([20, 20, 320, 80])])).toEqual([[20, 84, 130, 110]]);
  });

  it("have as much air above as below, whatever is near on one side", () => {
    for (const top of [88, 90, 92, 96, 110]) {
      const [[, above = 0, , below = 0] = []] = sides([text([30, top, 120, top + 10])], [well([20, 20, 320, 80])]);
      const from = above < 80 ? 20 : top;
      expect(from - above).toBeCloseTo(below - top - 10);
      expect(from - above).toBeGreaterThanOrEqual(6.5);
    }
  });

  it("end on one line under each other where they nearly do", () => {
    const [upper = [], lower = []] = sides([text([30, 20, 120, 32]), text([36, 110, 126, 122])]);
    expect([upper[0], upper[2]]).toEqual([lower[0], lower[2]]);
  });

  it("are round under a ring, with what is in it", () => {
    const [disc, ...more] = panels([text([80, 60, 120, 80])], [well([50, 20, 150, 120], { round: true })], 344, 164);
    expect(disc).toEqual({ left: 50, top: 20, right: 150, bottom: 120, radius: 50 });
    expect(more).toEqual([]);
  });

  it("hold a row of pictures and the names under it, also where one has two lines", () => {
    const pictures = [well([20, 40, 92, 108]), well([100, 40, 172, 108]), well([180, 40, 252, 108])];
    const names = [text([20, 114, 68, 126]), text([100, 114, 130, 126]), text([100, 128, 142, 140]), text([180, 114, 248, 126])];
    expect(sides(names, pictures)).toEqual([[10, 32, 262, 148]]);
  });

  it("are less round where a corner would take from a letter", () => {
    const [panel] = panels([text([5, 30, 120, 42])], [], 344, 164);
    // 1 px beside the letters, at the widget's rim, and 8 px above them.
    expect(panel).toMatchObject({ left: 4, top: 22, radius: 13 });
  });

  it("have a gap between two of them", () => {
    const [upper = [], lower = []] = sides([text([30, 20, 120, 32]), text([30, 70, 200, 82])]);
    expect(Number(lower[1]) - Number(upper[3])).toBeGreaterThanOrEqual(3);
  });
});

describe("the closed Island's panel", () => {
  it("is as round as the pill and as far in on every side", () => {
    const [pill, layer] = [document.createElement("div"), document.createElement("span")];
    drawPill(pill, layer);
    const { left, top, width, height, borderRadius } = (layer.firstElementChild as HTMLElement).style;
    expect({ left, top, width, height, borderRadius }).toEqual({ left: "4px", top: "4px", width: "336px", height: "156px", borderRadius: "78px" });
  });
});

describe("what a widget's panels are made of", () => {
  const GUARD = "rgb(251, 250, 247)";
  function drawn(html: string, alone: readonly Line[] = []) {
    document.body.innerHTML = `<div class="kd-widget" data-at="100 50 444 214">${html}<span class="${PATCHES}"></span></div>`;
    const surface = document.querySelector<HTMLElement>(".kd-widget");
    const layer = document.querySelector<HTMLElement>(`.${PATCHES}`);
    if (!surface || !layer) throw new Error("nothing drawn");
    return panelsOf(surface, layer, GUARD, 26, alone).map(({ left, top, right, bottom }) => [left, top, right, bottom]);
  }

  it("have the air of each line's own letters, not of the ones before it (KD-547)", () => {
    // "a yard" stands in the first line and "sea" in the second.
    vi.spyOn(Range.prototype, "getClientRects").mockImplementation(function (this: Range) {
      const [first, second] = [new DOMRect(130, 90, 60, 20), new DOMRect(130, 110, 60, 20)];
      const lines = this.startOffset >= 7 ? [second] : this.endOffset <= 6 ? [first] : [first, second];
      return lines as unknown as DOMRectList;
    });
    const two = drawn('<span data-at="130 90 190 130" style="font-size: 10px">a yard sea</span>');
    const one = drawn('<span data-at="130 90 190 130" style="font-size: 10px">a yard yes</span>');
    // The tail of the y in the last line, and none where there is none.
    expect((one[0]?.[3] ?? 0) - (two[0]?.[3] ?? 0)).toBeCloseTo(0.7);
  });
  const words = (at: string, rest = "") => `<p style="font-size:16px;${rest}" data-at="${at}">Set your city</p>`;

  it("are the letters, from the widget's own corner", () => {
    expect(drawn(words("130 80 220 96") + words("130 100 300 116"))).toEqual([[20, 23.8, 210, 74]]);
  });

  it("hold the mark before an event, which is drawn on its row, as in Calendar", () => {
    expect(drawn(`<div class="kd-on-bar" data-at="119 80 300 96">${words("130 80 220 96")}</div>`)).toEqual([[9, 22, 210, 54]]);
  });

  it("are drawn again where only the corner changes", () => {
    drawn(words("105 80 220 96"));
    const [surface, layer] = [document.querySelector<HTMLElement>(".kd-widget"), document.querySelector<HTMLElement>(`.${PATCHES}`)];
    const corner = (at: string) => {
      surface?.querySelector("p")?.setAttribute("data-at", at);
      if (surface && layer) drawPanels(surface, layer, []);
      const { left, width, borderRadius } = (layer?.firstElementChild as HTMLElement).style;
      return { left, width, borderRadius };
    };
    const [near, far] = [corner("105 80 220 96"), corner("107 80 220 96")];
    expect(far).toMatchObject({ left: near.left, width: near.width });
    expect(far.borderRadius).not.toBe(near.borderRadius);
  });

  it("leave out a block that reads on the glass alone, and what isn't seen", () => {
    expect(drawn(words("130 80 220 96"), [[28, 28, 122, 48]])).toEqual([]);
    expect(drawn(words("130 80 220 96", "visibility:hidden") + words("130 80 220 96", "display:none") + words("130 80 220 96", "opacity:0"))).toEqual([]);
  });

  it("have a chip on them with air round it, and no panel for a chip alone", () => {
    const chip = `<b style="background:rgb(251, 250, 247)" data-at="360 76 420 100">2 today</b>`;
    expect(drawn(`<div data-at="130 76 420 100">${words("130 80 220 96")}${chip}</div>`)).toEqual([[20, 18, 330, 58]]);
    expect(drawn(chip)).toEqual([]);
  });
});
