import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { IconBehind } from "../ipc/bindings";
import { behindLine, drawNamed, NAMED, namedOf } from "./named";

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
  Object.defineProperty(HTMLElement.prototype, "offsetWidth", { configurable: true, get: () => 380 });
});
afterEach(() => {
  vi.restoreAllMocks();
  Reflect.deleteProperty(HTMLElement.prototype, "offsetWidth");
  document.body.replaceChildren();
});

const name = (left: number, top: number, right: number, bottom: number, more: Partial<IconBehind> = {}): IconBehind => ({ left, top, right, bottom, colour: [40, 44, 60], strength: 100, seen: null, ...more });
const line = (at: string) => `<p style="font-size:12px" data-at="${at}">A song</p>`;

/** Drawn 380 wide, its left edge at 50 in the window. */
function surface(html: string): [HTMLElement, HTMLElement] {
  document.body.innerHTML = `<div class="island-content" data-at="50 0 430 108">${html}<span class="${NAMED}"></span></div>`;
  const content = document.querySelector<HTMLElement>(".island-content");
  const layer = document.querySelector<HTMLElement>(`.${NAMED}`);
  if (!content || !layer) throw new Error("nothing drawn");
  return [content, layer];
}

describe("what covers an icon's name behind a line (KD-570)", () => {
  const LINE = { left: 100, top: 20, right: 220, bottom: 32 };

  it("is nothing behind a line without a name", () => {
    expect(behindLine(LINE, [])).toEqual([]);
    // Under it, above it, beside it.
    expect(behindLine(LINE, [name(100, 40, 220, 60), name(100, 0, 220, 14), name(260, 20, 300, 32)])).toEqual([]);
  });

  it("reaches only as far along the line as the name does", () => {
    const [one, ...more] = behindLine(LINE, [name(100, 24, 130, 40)]);
    expect(more).toEqual([]);
    expect(one?.left).toBe(93);
    // As far as the name, and no more than one step on.
    expect(one?.right).toBeGreaterThanOrEqual(130);
    expect(one?.right).toBeLessThanOrEqual(143);
    expect([one?.top, one?.bottom]).toEqual([20, 40]);
  });

  it("doesn't cut a name through its letters", () => {
    // Its line begins behind the words and ends 9 px under their patch.
    expect(behindLine(LINE, [name(100, 28, 220, 48)])[0]?.bottom).toBe(48);
    // A picture's edge may stay, and so may a name that goes on for long.
    expect(behindLine(LINE, [name(100, 28, 220, 48, { strength: 60 })])[0]?.bottom).toBe(39);
    expect(behindLine(LINE, [name(100, 28, 220, 88)])[0]?.bottom).toBe(39);
  });

  it("is one for each of two names, and one for two that touch", () => {
    expect(behindLine(LINE, [name(100, 20, 116, 32), name(190, 20, 220, 32)])).toHaveLength(2);
    expect(behindLine(LINE, [name(100, 20, 160, 32), name(160, 20, 220, 32)])).toHaveLength(1);
  });

  it("has the glass's own colour at each place, and a name's over a picture's", () => {
    const found = behindLine(LINE, [name(90, 20, 160, 32, { colour: [10, 20, 30] }), name(160, 20, 230, 32, { colour: [50, 60, 70] }), name(90, 20, 230, 32, { colour: [1, 1, 1], strength: 60 })]);
    expect(found.map(({ colours }) => colours.at(0))).toEqual(["rgb(1 1 1 / 60%)", "rgb(10 20 30 / 100%)"]);
    // The last one is on top.
    const one = found.at(-1);
    expect(one?.colours.at(0)).toBe("rgb(10 20 30 / 100%)");
    expect(one?.colours.at(-1)).toBe("rgb(50 60 70 / 100%)");
  });

  it("is measured where the surface rests in its window", () => {
    const [content, layer] = surface(line("150 20 230 32") + line("150 40 230 52"));
    // The name is behind the first line alone: 100 into the surface.
    const at = namedOf(content, layer, [name(150, 20, 230, 32)], 50);
    expect(at).toHaveLength(1);
    expect([at[0]?.left, at[0]?.top, at[0]?.bottom]).toEqual([93, 16, 36]);
    // The same name, the surface somewhere else: a half of the split Island.
    expect(namedOf(content, layer, [name(150, 20, 230, 32)], 250)).toEqual([]);
  });

  it("is behind what reads on a picture only where it doesn't read there", () => {
    // Behind dark ink: the sign needs 3 to 1, the words 4.5.
    const seen = (grey: number): Partial<IconBehind> => ({ strength: 60, seen: [[grey, grey, grey], [250, 250, 250]] });
    const has = (body: string, grey: number) => {
      const [content, layer] = surface(body);
      return namedOf(content, layer, [name(140, 10, 240, 40, seen(grey))], 50).length;
    };
    const sign = '<svg class="kd-icon" style="color:rgb(20, 20, 20)" data-at="150 20 166 36"></svg>';
    expect([has(sign, 60), has(sign, 110), has(sign, 200)]).toEqual([1, 0, 0]);
    const words = `<div style="color:rgb(20, 20, 20)">${line("150 20 230 32")}</div>`;
    expect([has(words, 60), has(words, 110), has(words, 200)]).toEqual([1, 1, 0]);
    // A song's bars are drawn by what is in them.
    const bars = '<span class="island-bars" data-at="150 20 180 36"><i style="background:rgb(20, 20, 20)"></i></span>';
    expect([has(bars, 60), has(bars, 200)]).toEqual([1, 0]);
  });

  it("is as small as what it helps in the row under a song: its times and how far it is", () => {
    const document = name(100, 10, 200, 60, { strength: 60, seen: [[240, 240, 240], [250, 250, 250]] });
    const of = (body: string) => {
      const [content, layer] = surface(`<span class="island-row" style="color:rgb(230, 230, 230)">${body}</span>`);
      return namedOf(content, layer, [document], 50).map(({ top, bottom, fine }) => [top, bottom, fine]);
    };
    // The line is 4 high in a place of 16 that takes the pointer.
    const track = (ink: string) => of(`<span class="island-track" data-at="150 20 250 36"><b data-at="150 26 250 30"><i style="background:${ink}"></i></b></span>`);
    expect(track("rgb(157, 189, 255)")).toEqual([[23.5, 32.5, true]]);
    // The part that has run reads on the picture as it is.
    expect(track("rgb(40, 87, 178)")).toEqual([]);
    expect(of('<span class="island-figure" style="font-size:12px" data-at="150 22 180 34">3:58</span>')).toEqual([[19, 37, true]]);
  });

  it("ends where the picture ends, under a song's line (KD-590)", () => {
    // Two documents under it, 28 apart: the line between them has none.
    const seen = { strength: 60, seen: [[240, 240, 240], [250, 250, 250]] } as Partial<IconBehind>;
    const documents = [name(173, 10, 221, 60, seen), name(249, 10, 297, 60, seen)];
    const [content, layer] = surface('<span class="island-track" data-at="150 20 350 36"><b data-at="150 26 350 30"><i style="background:rgb(157, 189, 255)"></i></b></span>');
    expect(namedOf(content, layer, documents, 50).map(({ left, right }) => [left, right])).toEqual([[123, 171], [199, 247]]);
  });

  it("is as round as a clock's face (KD-595)", () => {
    const [content, layer] = surface('<svg class="kd-clock-face" style="color:rgb(230, 230, 230)" data-at="150 20 250 120"></svg>' + line("260 20 340 32"));
    const [face, words] = namedOf(content, layer, [name(100, 0, 400, 140)], 50);
    expect(face?.round).toEqual({ x: 150, y: 70, radius: 50 });
    expect(words?.round).toBeUndefined();
    drawNamed(content, layer, [name(100, 0, 400, 140)], 50);
    // Its own box starts 7 before the face's.
    expect([...layer.children].map((box) => (box as HTMLElement).style.maskImage)).toEqual(["radial-gradient(circle at 57px 57px, black 48px, transparent 51px)", ""]);
  });

  it("is behind the words on a tile's thin well, and not under a ground of their own", () => {
    const words = line("150 20 230 32");
    const behind = [name(150, 20, 230, 32)];
    const [tile, layer] = surface(`<div class="island-tile" style="background:rgba(255, 255, 255, 0.2)">${words}</div>`);
    expect(namedOf(tile, layer, behind, 50)).toHaveLength(1);
    const [solid, other] = surface(`<div style="background:rgb(20, 20, 20)">${words}</div><div class="kd-np-art">${words}</div>`);
    expect(namedOf(solid, other, behind, 50)).toEqual([]);
  });

  it("is behind a chip's words, whose ground is thin and drawn as a gradient", () => {
    const words = line("150 20 230 32");
    const on = (ground: string) => {
      const [chip, layer] = surface(`<span class="kd-chip" style="background-image:${ground}">${words}</span>`);
      return namedOf(chip, layer, [name(150, 20, 230, 32)], 50).length;
    };
    const thin = "linear-gradient(rgba(14, 16, 20, 0.3), rgba(14, 16, 20, 0.3))";
    expect(on(`${thin}, linear-gradient(rgba(14, 16, 20, 0.45), rgba(14, 16, 20, 0.45))`)).toBe(1);
    expect(on("linear-gradient(rgb(14, 16, 20), rgba(14, 16, 20, 0.2))")).toBe(1);
    // One of them whole is a ground, and so is a picture.
    expect(on(`${thin}, linear-gradient(rgb(14, 16, 20), rgb(14, 16, 20))`)).toBe(0);
    expect(on("url(paper.png)")).toBe(0);
  });

  it("is behind the note where a song has no cover, and not under a cover", () => {
    const note = '<svg class="kd-icon" style="color:rgb(230, 230, 230)" data-at="150 20 170 40"></svg>';
    const has = (art: string) => {
      const [song, layer] = surface(`<span class="${art}">${note}</span>`);
      return namedOf(song, layer, [name(150, 20, 230, 32)], 50).length;
    };
    expect([has("kd-np-art kd-np-art-none"), has("kd-np-art")]).toEqual([1, 0]);
  });

  it("is a narrow one behind a widget's bars, and none where they are seen on the picture", () => {
    const document = name(100, 10, 200, 60, { strength: 60, seen: [[240, 240, 240], [250, 250, 250]] });
    for (const bar of ["kd-np-track", "kd-mem-bar", "kd-cpu-meter-track", "kl-bar"]) {
      const of = (ink: string) => {
        const [widget, layer] = surface(`<span class="${bar}" data-at="150 26 250 30"><span style="background:${ink}"></span><span></span></span>`);
        return namedOf(widget, layer, [document], 50).map(({ top, bottom, fine }) => [top, bottom, fine]);
      };
      expect(of("rgb(157, 189, 255)"), bar).toEqual([[23.5, 32.5, true]]);
      expect(of("rgb(40, 87, 178)"), bar).toEqual([]);
    }
  });

  it("covers a picture with no more of the glass's colour than the line needs, a button's thin ground counted", () => {
    const document = name(140, 10, 240, 40, { colour: [14, 16, 20], strength: 60, seen: [[14, 16, 20], [205, 205, 205]] });
    const strength = (ink: string, ground: string) => {
      const [content, layer] = surface(`<button style="color:${ink};background-color:${ground}">${line("150 20 230 32")}</button>`);
      return namedOf(content, layer, [document], 50)[0]?.colours[0]?.split(" / ")[1];
    };
    expect(strength("rgb(244, 241, 234)", "transparent")).toBe("60%)");
    // The button lets the ink through its own ground: more has to go under it.
    expect(strength("rgb(226, 222, 214)", "rgba(244, 241, 234, 0.2)")).toBe("80%)");
    expect(strength("rgb(60, 60, 60)", "transparent")).toBe("100%)");
  });

  it("is behind the letters in a drawing, as a compass has them", () => {
    const has = (letter: string) => {
      const [content, layer] = surface(`<svg data-at="140 10 220 90"><text data-at="175 20 185 32" ${letter}>N</text></svg>`);
      return namedOf(content, layer, [name(100, 22, 240, 38)], 50).map(({ left, right }) => [left, right]);
    };
    expect(has("")).toEqual([[118, 142]]);
    expect(has('style="display:none"')).toEqual([]);
  });

  it("is drawn once, and gone with the name", () => {
    const [content, layer] = surface(line("150 20 230 32"));
    drawNamed(content, layer, [name(150, 20, 230, 32)], 50);
    const [first] = layer.children;
    expect(layer.children).toHaveLength(1);
    drawNamed(content, layer, [name(150, 20, 230, 32)], 50);
    expect(layer.children[0]).toBe(first);
    drawNamed(content, layer, [], 50);
    expect(layer.children).toHaveLength(0);
  });
});
