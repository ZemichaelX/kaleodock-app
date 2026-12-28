// The patches behind the dock's texts (KD-479): where the texts are goes to
// the core, and what it says is drawn under these texts and no others.
import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DockPatches, DockTexts, PatchView } from "../ipc/bindings";
import { drawPatches, follow } from "./patches";

const view = (more: Partial<PatchView> = {}): PatchView => ({
  strength: 100,
  colours: ["#102030", "#112131", "#122232", "#132333", "#142434"],
  up: 0,
  down: 0,
  tile: false,
  denser: 0,
  ...more,
});

/** jsdom lays nothing out: a place for each, as offsets have it. */
function put(element: HTMLElement, left: number, width: number, top = 11, height = 40) {
  for (const [name, value] of Object.entries({ offsetLeft: left, offsetTop: top, offsetWidth: width, offsetHeight: height }))
    Object.defineProperty(element, name, { configurable: true, value });
}

function dock() {
  document.body.innerHTML = `<nav class="dock"><span class="dock-patches"></span>
    <button class="app app-start"></button><button class="app app-search"></button><button class="app"></button>
    <button class="tile tile-sound"></button><button class="tile tile-clock">00:56</button></nav>`;
  const one = (selector: string) => {
    const found = document.querySelector<HTMLElement>(selector);
    if (!found) throw new Error(selector);
    return found;
  };
  const [glass, layer, start, search, sound, clock] = [".dock", ".dock-patches", ".app-start", ".app-search", ".tile-sound", ".tile-clock"].map(one);
  if (!glass || !layer || !start || !search || !sound || !clock) throw new Error("the dock");
  for (const element of glass.children)
    Object.defineProperty(element, "offsetParent", { configurable: true, value: glass });
  put(start, 12, 44, 9, 44);
  put(search, 60, 44, 9, 44);
  put(sound, 300, 150);
  put(clock, 456, 118);
  return { glass, layer, search, sound, clock };
}

function fake(answer: (texts: DockTexts) => (PatchView | null)[]) {
  let tell: (patches: DockPatches) => void = () => undefined;
  const said: DockTexts[] = [];
  return {
    said,
    tell: (patches: DockPatches) => {
      tell(patches);
    },
    core: {
      reportTexts: vi.fn((texts: DockTexts) => {
        said.push(texts);
        return Promise.resolve({ nth: texts.nth, patches: answer(texts) });
      }),
      onPatches: (listener: (patches: DockPatches) => void) => {
        tell = listener;
        return Promise.resolve(() => {
          tell = () => undefined;
        });
      },
    },
  };
}

const settled = () => new Promise((done) => setTimeout(done, 0));

describe("the patches behind the dock's texts", () => {
  beforeEach(() => {
    vi.stubGlobal("devicePixelRatio", 1.25);
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe = vi.fn();
        unobserve = vi.fn();
        disconnect = vi.fn();
      },
    );
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("tells the core where each text is, in the screen's pixels, and leaves the apps' own pictures out", async () => {
    const { glass, layer } = dock();
    const { core, said } = fake(() => []);
    drawPatches(core, glass, layer, false);
    await settled();
    expect(said).toEqual([
      {
        nth: 1,
        side: false,
        scale: 1.25,
        boxes: [
          [15, 11, 70, 66],
          [75, 11, 130, 66],
          [375, 14, 563, 64],
          [570, 14, 718, 64],
        ],
        kinds: ["start", "sign", "sign", "own"],
      },
    ]);
  });

  it("draws one behind the clock alone when a name lies there, and takes it away at once", async () => {
    const { glass, layer, search, sound, clock } = dock();
    const { core, tell } = fake(() => [null, null, null, view()]);
    drawPatches(core, glass, layer, false);
    await settled();
    expect(layer.children).toHaveLength(1);
    const [patch] = layer.children as HTMLCollectionOf<HTMLElement>;
    expect(patch?.style).toMatchObject({ left: "456px", width: "118px", opacity: "1" });
    expect(patch?.style.getPropertyValue("--kd-patch-5")).toBe("#142434");
    expect(clock.dataset).toMatchObject({ backed: "", help: "" });
    for (const other of [search, sound, glass]) expect(other.dataset).not.toHaveProperty("backed");
    tell({ nth: 1, patches: [null, null, null, null] });
    expect(layer.children).toHaveLength(0);
    expect(clock.dataset).not.toHaveProperty("backed");
    expect(clock.dataset).not.toHaveProperty("help");
  });

  // KD-555: a window's words ran right up to the letter of a tray icon
  // without a picture, which had its small square alone behind it.
  it("draws one behind the letter of another app's icon, as wide as its place, and none behind a picture", async () => {
    const { glass, layer, sound } = dock();
    const mirrors = document.createElement("div");
    mirrors.className = "mirrors";
    mirrors.innerHTML = `<button class="mirror"><span class="mirror-blank">A</span></button><button class="mirror"><img alt=""></button>`;
    sound.before(mirrors);
    const [letter, picture] = mirrors.children as HTMLCollectionOf<HTMLElement>;
    if (!letter || !picture) throw new Error("no icons");
    for (const [at, one] of [mirrors, letter, picture].entries()) {
      Object.defineProperty(one, "offsetParent", { configurable: true, value: glass });
      put(one, 300 + 40 * at, 40);
    }
    const { core, said } = fake(({ boxes }) => boxes.map((_, at) => (at === 2 ? view() : null)));
    drawPatches(core, glass, layer, false);
    await settled();
    expect(said.at(-1)?.kinds).toEqual(["start", "sign", "own", "sign", "own"]);
    expect(layer.children).toHaveLength(1);
    expect((layer.children[0] as HTMLElement).style).toMatchObject({ left: "340px", width: "40px" });
    expect(letter.hasAttribute("data-backed")).toBe(true);
    expect(picture.hasAttribute("data-backed")).toBe(false);
  });

  // KD-521: Search slid 25 px along beside the enlarged Start and its patch
  // stayed, so the sign stood half off it over a page's words.
  it("goes along with a sign that magnify moves and grows, and back again", async () => {
    const { glass, layer, search, clock } = dock();
    const slot = document.createElement("li");
    slot.dataset.slot = "search";
    search.before(slot);
    slot.append(search);
    search.innerHTML = "<span data-art></span>";
    const art = search.firstElementChild as HTMLElement;
    const magnified = (move: string, grow: string) => {
      slot.style.transform = move;
      art.style.transform = grow;
      follow(slot);
    };
    const { core, tell } = fake(() => [null, view(), null, view()]);
    drawPatches(core, glass, layer, false);
    await settled();
    const [behind, clocks] = layer.children as HTMLCollectionOf<HTMLElement>;
    magnified("translateX(25px)", "scale(1.2)");
    expect(behind?.style.transform).toBe("translateX(25px) scale(1.2)");
    expect(clocks?.style.transform).toBe("");
    // The round tile of one on bare glass comes while it stands there.
    tell({ nth: 1, patches: [null, view({ strength: 0, tile: true, denser: 40 }), null, null] });
    const [tile] = layer.children as HTMLCollectionOf<HTMLElement>;
    expect(tile?.dataset).toHaveProperty("tile");
    expect(tile?.style.transform).toBe("translateX(25px) scale(1.2)");
    magnified("", "");
    expect(tile?.style.transform).toBe("");
    expect(clock.dataset).not.toHaveProperty("backed");
  });

  // KD-478: the page had turned to light ink and the patches were still those
  // of a light dock, so nobody could see the clock, the date, search and the
  // arrow. The two come in messages of their own, in either order.
  it("draws them only in the tone they are for, whichever is told first", async () => {
    const { glass, layer, clock } = dock();
    const root = document.documentElement;
    root.dataset.tone = "dark";
    const { core, tell } = fake(() => []);
    const end = drawPatches(core, glass, layer, false);
    await settled();
    const names = () => [layer.children.length, "help" in clock.dataset, "backed" in clock.dataset];
    const patches = [null, null, null, view()];
    tell({ nth: 1, tone: "light", patches });
    expect(names()).toEqual([0, false, false]);
    root.dataset.tone = "light";
    await settled();
    expect(names()).toEqual([1, true, true]);
    // The page turns first: the old ones go with the turn, not later.
    root.dataset.tone = "dark";
    await settled();
    expect(names()).toEqual([0, false, false]);
    tell({ nth: 1, tone: "dark", patches });
    expect(names()).toEqual([1, true, true]);
    end();
    delete root.dataset.tone;
  });

  // KD-514: the start read the old wallpaper, and that answer came after the
  // event with the new one. The core knew the right colours and had said them,
  // so nearly black patches stayed on a pink bar until a window came.
  it("keeps the newest colours when the answer to its own report comes late", async () => {
    const { glass, layer } = dock();
    let answer: (patches: DockPatches) => void = () => undefined;
    let tell = answer;
    const core = {
      reportTexts: () => new Promise<DockPatches>((done) => (answer = done)),
      onPatches: (listener: (patches: DockPatches) => void) => {
        tell = listener;
        return Promise.resolve(() => undefined);
      },
    };
    const end = drawPatches(core, glass, layer, false);
    await settled();
    const of = (colour: string) => [null, null, null, view({ colours: [colour, colour, colour, colour, colour] })];
    const shown = () => (layer.children[0] as HTMLElement).style.getPropertyValue("--kd-patch-1");
    tell({ nth: 1, turn: 2, patches: of("#6c5659") });
    answer({ nth: 1, turn: 1, patches: of("#0e1420") });
    await settled();
    expect(shown()).toBe("#6c5659");
    tell({ nth: 1, turn: 3, patches: of("#705a5d") });
    expect(shown()).toBe("#705a5d");
    end();
  });

  // KD-484: one name under the clock took the shade off every sign of the
  // dock, and in a tone picked by hand search and the arrow couldn't be seen.
  it("leaves the shade on the texts and signs that have none", async () => {
    const { glass, layer, search, clock } = dock();
    const arrow = document.createElement("button");
    arrow.className = "overflow";
    glass.insertBefore(arrow, clock);
    Object.defineProperty(arrow, "offsetParent", { configurable: true, value: glass });
    put(arrow, 270, 24);
    const sheet = document.head.appendChild(document.createElement("style"));
    sheet.textContent = `:root { --kd-glass-guard: #101418; } ${readFileSync("src/styles/legible.css", "utf8")}`;
    const root = document.documentElement;
    root.setAttribute("data-help", "");
    const shade = (element: HTMLElement) => getComputedStyle(element).getPropertyValue("--kd-halo-art").trim();
    const { core } = fake(() => [null, null, null, null, view()]);
    const end = drawPatches(core, glass, layer, false);
    await settled();
    expect(layer.children).toHaveLength(1);
    for (const element of [search, arrow]) expect(shade(element)).toContain("drop-shadow");
    expect(shade(clock)).toBe("none");
    end();
    expect(shade(clock)).toContain("drop-shadow");
    root.removeAttribute("data-help");
    sheet.remove();
  });

  it("takes a tile whose words are hidden for a sign", async () => {
    const { glass, layer, sound, clock } = dock();
    sound.innerHTML = '<svg></svg><span style="display: none">Home</span>';
    clock.innerHTML = "<span>00:56</span>";
    const { core, said } = fake(() => []);
    drawPatches(core, glass, layer, false);
    await settled();
    expect(said[0]?.kinds).toEqual(["start", "sign", "sign", "own"]);
  });

  // KD-484: on bare glass it can be seen, so it looks as the dock's tiles do.
  describe("on bare glass, in a tone that goes against the wallpaper", () => {
    const tile = view({ strength: 0, tile: true, denser: 29 });
    const tray = (glass: HTMLElement, sound: HTMLElement, clock: HTMLElement) => {
      put(sound, 400, 40);
      // As icons, and the clock, they have no tile of their own.
      sound.style.backgroundColor = clock.style.backgroundColor = "transparent";
      const row = document.createElement("div");
      row.className = "tray";
      row.append(sound, clock);
      glass.append(row);
    };
    const drawn = (layer: HTMLElement) =>
      [...layer.children].map((one) => {
        const { left, top, width, height, borderRadius } = (one as HTMLElement).style;
        return [one.getAttribute("data-tile"), left, top, width, height, borderRadius];
      });

    it("is one tile from the arrow to the clock, and a round one for search", async () => {
      const { glass, layer, search, sound, clock } = dock();
      tray(glass, sound, clock);
      clock.style.borderRadius = "20px";
      // Of the tray only the clock needs it: never half of one.
      const { core, tell } = fake(() => [null, tile, null, tile]);
      drawPatches(core, glass, layer, false);
      await settled();
      expect(drawn(layer)).toEqual([
        ["", "62px", "11px", "40px", "40px", "20px"],
        ["", "400px", "11px", "174px", "40px", "20px"],
      ]);
      expect((layer.children[1] as HTMLElement).style.getPropertyValue("--kd-patch-share")).toBe("29%");
      expect([search, sound, clock].every((one) => one.hasAttribute("data-backed"))).toBe(true);
      // An icon without a picture has no square of its own on it (patches.css).
      expect(layer.hasAttribute("data-tray")).toBe(true);
      // All of the tray reads: nothing there, and search has its own still.
      tell({ nth: 1, patches: [null, tile, null, null] });
      expect(drawn(layer)).toHaveLength(1);
      expect(layer.hasAttribute("data-tray")).toBe(false);
      expect([search, sound, clock].map((one) => one.hasAttribute("data-backed"))).toEqual([true, false, false]);
    });

    // Lane 3's picture, Dark on Create, 27 December: the letter stood on
    // bare glass between the arrow's tile and the network's, at 2.7 to 1.
    it.each([
      ["makes the square of an icon without a picture as the tiles between which it stands", "rgba(14, 16, 20, 0.2)", false],
      ["takes that square away where its own tile lies under it", "transparent", true],
    ])("%s", async (_, background, under) => {
      const { glass, layer, sound, clock } = dock();
      tray(glass, sound, clock);
      for (const one of [sound, clock]) one.style.backgroundColor = background;
      const [arrow, mirrors] = [document.createElement("button"), document.createElement("div")];
      arrow.className = "overflow";
      mirrors.className = "mirrors";
      sound.before(arrow, mirrors);
      for (const one of [arrow, mirrors, sound, clock]) Object.defineProperty(one, "offsetParent", { configurable: true, value: glass });
      put(arrow, 340, 24);
      put(mirrors, 370, 24, 19, 24);
      const { core } = fake(() => [null, null, tile, tile, tile]);
      drawPatches(core, glass, layer, false);
      await settled();
      expect(layer.children).toHaveLength(under ? 1 : 3);
      expect(layer.hasAttribute("data-tray")).toBe(under);
      expect(layer.hasAttribute("data-letters")).toBe(!under);
      expect(glass.style.getPropertyValue("--kd-patch-share")).toBe("29%");
    });

    it("makes a tile that is there denser, in its own shape", async () => {
      const { glass, layer, sound, clock } = dock();
      tray(glass, sound, clock);
      for (const one of [sound, clock]) {
        one.style.backgroundColor = "rgba(14, 16, 20, 0.2)";
        one.style.borderRadius = "16px";
      }
      const { core } = fake(() => [null, null, tile, tile]);
      drawPatches(core, glass, layer, false);
      await settled();
      expect(drawn(layer).map(([own, left, , width, , round]) => [own, left, width, round])).toEqual([
        ["own", "400px", "40px", "16px"],
        ["own", "456px", "118px", "16px"],
      ]);
    });

    it("has a name's patch under it, joined with the next one's", async () => {
      const { glass, layer, sound, clock } = dock();
      tray(glass, sound, clock);
      const { core } = fake(() => [null, null, { ...tile, strength: 100 }, { ...tile, strength: 100 }]);
      drawPatches(core, glass, layer, false);
      await settled();
      const [one, other, over] = layer.children as HTMLCollectionOf<HTMLElement>;
      expect(over?.hasAttribute("data-tile")).toBe(true);
      // 16 px between them, and each goes on under the other's soft rim.
      expect([one?.style.left, one?.style.width]).toEqual(["400px", "52px"]);
      expect([other?.style.left, other?.style.width]).toEqual(["444px", "130px"]);
    });
  });

  // The widgets and the tray are zoomed with the dock's size, and an offset
  // is in the element's own zoomed px: at S and L their patches lay beside them.
  it("lies right behind a tile on a dock of another size", async () => {
    const { glass, layer, search, sound, clock } = dock();
    const tray = document.createElement("div");
    glass.append(tray);
    tray.append(sound, clock);
    put(tray, 200, 200, 5);
    const zoomed = (element: HTMLElement, offsetParent: HTMLElement, currentCSSZoom: number) => {
      Object.defineProperty(element, "offsetParent", { configurable: true, value: offsetParent });
      Object.defineProperty(element, "currentCSSZoom", { configurable: true, value: currentCSSZoom });
    };
    zoomed(search, glass, 1);
    zoomed(tray, glass, 0.5);
    zoomed(sound, tray, 0.5);
    zoomed(clock, tray, 0.5);
    const { core, said } = fake(() => [null, view(), null, view()]);
    drawPatches(core, glass, layer, false);
    await settled();
    const [other, patch] = layer.children as HTMLCollectionOf<HTMLElement>;
    expect(other?.style).toMatchObject({ left: "60px", width: "44px" });
    // (200 + 456) / 2, (5 + 11) / 2, and half of 118 by 40.
    expect(patch?.style).toMatchObject({ left: "328px", top: "8px", width: "59px", height: "20px" });
    expect(said[0]?.boxes[3]).toEqual([410, 10, 484, 35]);
  });

  it("gives all of them one over a window, in the same turn, and only new colours when it scrolls", async () => {
    const { glass, layer } = dock();
    const { core, tell } = fake(() => [view(), view(), view(), view()]);
    drawPatches(core, glass, layer, false);
    await settled();
    const before = [...layer.children];
    expect(before).toHaveLength(4);
    const other = view({ colours: ["#a0a0a0", "#a1a1a1", "#a2a2a2", "#a3a3a3", "#a4a4a4"] });
    tell({ nth: 1, patches: [other, other, other, other] });
    expect([...layer.children]).toEqual(before);
    expect((before[0] as HTMLElement).style.getPropertyValue("--kd-patch-1")).toBe("#a0a0a0");
  });

  it("reaches over a name's line where the core says so, and is thinner over a picture", async () => {
    const { glass, layer } = dock();
    const { core } = fake(() => [null, view({ down: 10 }), view({ strength: 60 }), null]);
    drawPatches(core, glass, layer, false);
    await settled();
    const [search, sound] = layer.children as HTMLCollectionOf<HTMLElement>;
    expect(search?.style).toMatchObject({ top: "9px", height: "52px" });
    expect(search?.dataset).toHaveProperty("reaches");
    expect(search?.dataset).toHaveProperty("sign");
    expect(sound?.style.opacity).toBe("0.6");
  });

  it("follows a text that moved and drops the answer for its old place", async () => {
    const { glass, layer, sound, clock } = dock();
    const { core, said, tell } = fake(({ boxes }) => boxes.map(() => view()));
    drawPatches(core, glass, layer, false);
    await settled();
    put(sound, 260, 150);
    clock.remove();
    await settled();
    expect(said.map(({ nth, boxes }) => [nth, boxes.length])).toEqual([
      [1, 4],
      [2, 3],
    ]);
    expect((layer.children[2] as HTMLElement).style.left).toBe("260px");
    expect(layer.children).toHaveLength(3);
    tell({ nth: 1, patches: [null, null, null, null] });
    expect(layer.children).toHaveLength(3);
  });

  it("leaves nothing behind when the dock's page goes", async () => {
    const { glass, layer, clock } = dock();
    const { core } = fake(() => [view(), view(), view(), view()]);
    const end = drawPatches(core, glass, layer, false);
    await settled();
    end();
    expect(layer.children).toHaveLength(0);
    expect(clock.dataset).not.toHaveProperty("backed");
  });
});
