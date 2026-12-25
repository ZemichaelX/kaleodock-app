import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { CodesWidget } from "./CodesWidget";
import { ColourWidget } from "./ColourWidget";
import { ContrastWidget } from "./ContrastWidget";
import { PaletteWidget } from "./PaletteWidget";
import { codesOf, coloursOf, contrast, gradeOf, nameOf, ratioText, readColour, readColours } from "./colour";
import type { LocalCore } from "./core";
import { bestPairs, checked, pairLine, pairStore, paletteStore, swapped } from "./palettes";
import { pickStore, picked } from "./picks";
import { LocalTile } from "./tiles";
import { load, save } from "./store";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
const NOW = new Date(2026, 11, 5, 21, 25).getTime();

function core() {
  const copied: string[] = [];
  return {
    copied,
    takeKeyboard: vi.fn(),
    copyText: (text: string) => {
      copied.push(text);
      return Promise.resolve();
    },
  };
}

/** The page's eyedropper, giving `found`; null is Escape. */
function dropper(found: string | null) {
  vi.stubGlobal(
    "EyeDropper",
    class {
      open() {
        return found === null ? Promise.reject(new DOMException("left", "AbortError")) : Promise.resolve({ sRGBHex: found });
      }
    },
  );
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  window.localStorage.clear();
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const settle = () => act(() => vi.advanceTimersByTimeAsync(5));
const press = async (name: string | RegExp) => {
  fireEvent.click(screen.getByRole("button", { name }));
  await settle();
};
const type = (name: string | RegExp, value: string) => {
  fireEvent.change(screen.getByRole("textbox", { name }), { target: { value } });
};

describe("reading a colour", () => {
  it.each([
    ["#1F3A5F Ink", "#1F3A5F", "Ink"],
    ["1f3a5f", "#1F3A5F", ""],
    ["#abc", "#AABBCC", ""],
    ["abc", "#AABBCC", ""],
    ["#1F3A5F80 half", "#1F3A5F", "half"],
    ['  --brand-ink: #1f3a5f;', "#1F3A5F", "brand-ink"],
    ['"rust": "#C2562A",', "#C2562A", "rust"],
    ["Deep sea rgb(31 58 95)", "#1F3A5F", "Deep sea"],
    ["rgba(31, 58, 95, 0.5)", "#1F3A5F", ""],
    ["31, 58, 95", "#1F3A5F", ""],
    ["rgb(100%, 0%, 50%)", "#FF0080", ""],
    ["hsl(17, 64%, 46%)", "#C0552A", ""],
    ["hsl(-343deg 64% 46%)", "#C0552A", ""],
    ["17, 64%, 46%", "#C0552A", ""],
    ["rgb(300, -5, 0)", "#FF0000", ""],
  ])("takes %s", (line, hex, name) => {
    expect(readColour(line)).toEqual({ hex, name });
  });

  it.each(["", "blue", "#12", "#12345", "12, 13", "rgb(1, 2)", "#GGGGGG", "decades ago"])("leaves %s alone", (line) => {
    expect(readColour(line)).toBeNull();
  });

  it("reads a list, naming the ones without a name", () => {
    expect(readColours("#1F3A5F Ink\n\nnot a colour\nC2562A\n", 5)).toEqual([
      { hex: "#1F3A5F", name: "Ink" },
      { hex: "#C2562A", name: "Rust" },
    ]);
    expect(readColours("#111\n#222\n#333", 2)).toHaveLength(2);
  });
});

describe("writing a colour", () => {
  it("gives Figma's figures", () => {
    expect(codesOf("#C2562A").map(({ shown }) => shown).slice(0, 3)).toEqual(["#C2562A", "194, 86, 42", "17, 64%, 46%"]);
    expect(codesOf("#E0734A").map(({ copied }) => copied)).toEqual(["#E0734A", "rgb(224, 115, 74)", "hsl(16, 71%, 58%)", "oklch(0.67 0.15 41)"]);
  });

  it("gives greys no hue", () => {
    expect(codesOf("#808080").map(({ shown }) => shown)).toEqual(["#808080", "128, 128, 128", "0, 0%, 50%", "0.60 0.00 0"]);
    expect(codesOf("#000000")[2].shown).toBe("0, 0%, 0%");
  });

  it("names a colour by the nearest", () => {
    expect(["#1E3860", "#C05020", "#909090", "#0A0A0A"].map(nameOf)).toEqual(["Navy", "Rust", "Grey", "Black"]);
  });
});

describe("contrast", () => {
  it("measures as WCAG does", () => {
    expect(ratioText(contrast("#000000", "#FAFAFA"))).toBe("20.1");
    expect(ratioText(contrast("#1F3A5F", "#F4EFE6"))).toBe("10.0");
    expect(contrast("#808080", "#808080")).toBe(1);
    expect(contrast("#111111", "#EEEEEE")).toBe(contrast("#EEEEEE", "#111111"));
  });

  it("never rounds up to a pass", () => {
    expect(ratioText(4.4999)).toBe("4.4");
    expect(ratioText(4.5)).toBe("4.5");
    expect([2.99, 3, 4.49, 4.5, 6.99, 7].map((ratio) => gradeOf(ratio).name)).toEqual(["Too low", "Large text only", "Large text only", "AA", "AA", "AAA"]);
  });

  it("finds a palette's best two", () => {
    expect(bestPairs(paletteStore.fresh().colours).map(pairLine)).toEqual(["Ink on Paper 10.0:1, AAA", "Rust on Paper 3.9:1, large text only"]);
    expect(bestPairs([{ hex: "#111111", name: "Only" }])).toEqual([]);
    // A name in Arabic keeps its place, before the "on".
    const rust = { text: { hex: "#B5532F", name: "صدأ" }, back: { hex: "#F4EFE6", name: "Paper" } };
    expect(pairLine(rust)).toMatch(/^\u2068صدأ\u2069 on Paper /);
  });

  it("puts what is checked first and swaps it", () => {
    const pairs = pairStore.fresh();
    const last = pairs[3];
    if (!last) throw new Error("four to start with");
    expect(checked(pairs, last).map(({ text }) => text.name)).toEqual(["Sage", "Ink", "Rust", "Sand"]);
    expect(swapped(pairs)[0]).toEqual({ text: pairs[0]?.back, back: pairs[0]?.text });
    expect(swapped(swapped(pairs))).toEqual(pairs);
  });
});

describe("a picture's colours", () => {
  const pixels = (...parts: [count: number, r: number, g: number, b: number, solid?: number][]) => parts.flatMap(([count, r, g, b, solid = 255]) => Array.from({ length: count }, () => [r, g, b, solid]).flat());

  it("are the ones it has most of, apart from each other", () => {
    expect(coloursOf(pixels([500, 31, 58, 95], [300, 194, 86, 42], [290, 196, 88, 44], [20, 244, 239, 230], [900, 1, 2, 3, 0]), 5)).toHaveLength(3);
    expect(coloursOf(pixels([10, 0, 0, 0, 0]), 5)).toEqual([]);
  });
});

describe("Colour picker", () => {
  it("picks, copies and keeps the last nine", async () => {
    const it = core();
    render(<ColourWidget size="L" core={it} />);
    dropper("#e0734a");
    await press("Pick");
    expect(it.copied).toEqual(["#E0734A"]);
    expect(it.takeKeyboard).toHaveBeenCalled();
    dropper("rgba(31, 58, 95, 0)");
    await press("Pick a colour");
    expect(load(pickStore, 0).picks.map(({ hex }) => hex)).toEqual(["#1F3A5F", "#E0734A"]);
    await press("Show #E0734A");
    await press(/^RGB/);
    expect(it.copied.at(-1)).toBe("rgb(224, 115, 74)");
    let picks = pickStore.fresh();
    for (let at = 10; at < 30; at += 1) picks = picked(picks, `#0000${String(at)}`, at);
    expect(picks.picks).toHaveLength(9);
  });

  it("stays as it was after Escape", async () => {
    dropper(null);
    render(<ColourWidget size="S" core={core()} />);
    await press("Pick");
    expect(load(pickStore, 0).picks).toEqual([]);
  });

  it("asks for the colour in words where the page has no eyedropper", async () => {
    render(<ColourWidget size="M" core={core()} />);
    await press("Pick");
    type("Hex, RGB or HSL", "hsl(17, 64%, 46%)");
    await press("Save");
    expect(screen.getByText("#C0552A")).toBeTruthy();
  });
});

describe("Colour codes", () => {
  it("shares its list with Colour picker, and takes typing", async () => {
    save(pickStore, 0, picked(pickStore.fresh(), "#C2562A", NOW));
    const it = core();
    render(<CodesWidget size="L" calendar={calendar} core={it} />);
    expect(screen.getByText("On #F4EFE6: 3.9:1, large text only")).toBeTruthy();
    await press(/Type a colour/);
    type("Page colour", "not one");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Save" }).disabled).toBe(true);
    type("Page colour", "#101214");
    await press("Save");
    expect(screen.getByText(/^On #101214/)).toBeTruthy();
    await press("HSL 17, 64%, 46%. Copy");
    expect(it.copied).toEqual(["hsl(17, 64%, 46%)"]);
  });

  it("says when it was picked", () => {
    save(pickStore, 0, picked(pickStore.fresh(), "#C2562A", NOW));
    render(<CodesWidget size="M" calendar={calendar} core={core()} />);
    expect(screen.getByRole("button", { name: "Picked 21:25" })).toBeTruthy();
  });
});

describe("Palette", () => {
  it("copies one or all", async () => {
    const it = core();
    render(<PaletteWidget id={1} size="L" core={it} />);
    await press("Copy Rust, #C2562A");
    await press("Copy all");
    expect(it.copied).toEqual(["#C2562A", "#1F3A5F Ink\n#C2562A Rust\n#E9B872 Sand\n#8FB3A5 Sage\n#F4EFE6 Paper"]);
  });

  it("is changed as a list, where Enter starts a line", async () => {
    render(<PaletteWidget id={1} size="M" core={core()} />);
    await press("My palette. Change the palette");
    type("Name", "Autumn");
    const list = screen.getByRole("textbox", { name: /One colour/ });
    fireEvent.keyDown(list, { key: "Enter" });
    type(/One colour/, "nothing");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Save" }).disabled).toBe(true);
    type(/One colour/, "#111 Night\n#eee");
    await press("Save");
    expect(load(paletteStore, 1)).toEqual({ name: "Autumn", colours: [{ hex: "#111111", name: "Night" }, { hex: "#EEEEEE", name: "Mist" }] });
    expect(screen.getByText("2 colours")).toBeTruthy();
  });
});

describe("Contrast checker", () => {
  it("checks a new pair and keeps the ones before", async () => {
    render(<ContrastWidget id={1} size="L" core={core()} />);
    await press("Contrast. Change the colours");
    type("Text colour", "#808387");
    type("Background", "#F4EFE6 Paper");
    await press("Save");
    expect(screen.getByRole("button", { name: /^Grey on Paper/ }).getAttribute("aria-pressed")).toBe("true");
    expect(load(pairStore, 1)).toHaveLength(4);
    await press("Swap");
    expect(screen.getByRole("button", { name: /^Paper on Grey/ })).toBeTruthy();
  });

  it.each([["S", "#101214"], ["M", "#101214 Black"]] as const)("names a colour in its field where the name fits, at %s (KD-258)", async (size, line) => {
    dropper("#101214");
    render(<ContrastWidget id={1} size={size} core={core()} />);
    await press("Contrast. Change the colours");
    await press("Pick the text colour from the screen");
    expect(screen.getByRole<HTMLInputElement>("textbox", { name: "Text colour" }).value).toBe(line);
  });

  it("picks a side from the screen", async () => {
    dropper("#101214");
    render(<ContrastWidget id={1} size="S" core={core()} />);
    await press("Contrast. Change the colours");
    await press("Pick the background from the screen");
    expect(screen.getByRole<HTMLInputElement>("textbox", { name: "Background" }).value).toBe("#101214");
  });
});

describe("what is saved", () => {
  it("is checked when it is read", () => {
    expect(pickStore.read({ picks: [{ hex: "red", at: 1 }, { hex: "#AABBCC", at: 1 }], page: 3 })).toEqual({ picks: [{ hex: "#AABBCC", at: 1 }], page: "#F4EFE6" });
    expect(paletteStore.read({ name: "x", colours: [null, { hex: "url(x)", name: "y" }] })).toBeNull();
    expect(pairStore.read([{ text: { hex: "#AABBCC", name: "a" } }])).toBeNull();
  });
});

describe("the dock tiles", () => {
  const tile = (kind: "colourPicker" | "colourCodes" | "palette" | "contrastChecker", with_: ReturnType<typeof core>) =>
    render(
      <LocalTile
        kind={kind}
        id={1}
        calendar={calendar}
        core={with_ as unknown as LocalCore}
        frame={({ label, onPress, children }) => (
          <button type="button" aria-label={label} onClick={onPress}>
            {children}
          </button>
        )}
      />,
    );

  it("picks, or copies the last", async () => {
    dropper("#e0734a");
    const it = core();
    const first = tile("colourPicker", it);
    await press("Colour picker. Pick a colour");
    first.unmount();
    tile("colourCodes", it);
    await press("Colour codes, #E0734A. Copy");
    expect(it.copied).toEqual(["#E0734A", "#E0734A"]);
  });

  it("shows the palette and the ratio", () => {
    const first = tile("palette", core());
    expect(screen.getByRole("button").getAttribute("aria-label")).toBe("My palette, Ink, Rust, Sand, Sage, Paper. Copy all");
    first.unmount();
    tile("contrastChecker", core());
    expect(screen.getByText("10.0:1")).toBeTruthy();
  });
});
