import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import LanguagePanel, { SHORTCUT } from "./LanguagePanel";
import { LanguageTile } from "./LanguageTile";
import { currentLayout } from "./languageCore";
import type { LanguageListCore, LanguageView, Layout } from "./languageCore";

const ENGLISH: Layout = {
  id: 0x04090409,
  short: "ENG",
  region: "US",
  badge: "EN",
  name: "English (United States)",
  keyboard: "US keyboard",
};
const AMHARIC: Layout = {
  id: 0x045e045e,
  short: "AMH",
  region: "ET",
  badge: "AM",
  name: "Amharic",
  keyboard: "Ethiopic, phonetic",
};
const FRENCH: Layout = {
  id: 0x040c040c,
  short: "FRA",
  region: "FR",
  badge: "FR",
  name: "French (France)",
  keyboard: "AZERTY",
};
const THREE: LanguageView = { layouts: [ENGLISH, AMHARIC, FRENCH], active: ENGLISH.id };

function fakeCore(first: LanguageView | null = THREE) {
  let hear: ((view: LanguageView) => void) | undefined;
  const core = {
    read: vi.fn(() => Promise.resolve(first)),
    listen: vi.fn((listener: (view: LanguageView) => void) => {
      hear = listener;
      return Promise.resolve(() => {
        hear = undefined;
      });
    }),
    pick: vi.fn<(id: number) => void>(),
    openSettings: vi.fn<() => void>(),
  } satisfies LanguageListCore;
  return { core, tell: (view: LanguageView) => hear?.(view) };
}

async function settle() {
  await act(async () => {
    await Promise.resolve();
  });
}

async function tell(fake: { tell: (view: LanguageView) => void }, view: LanguageView) {
  await act(async () => {
    fake.tell(view);
    await Promise.resolve();
  });
}

describe("currentLayout", () => {
  it("is the active layout, or the first while Windows names none", () => {
    expect(currentLayout({ layouts: [ENGLISH, FRENCH], active: FRENCH.id })).toBe(FRENCH);
    expect(currentLayout({ layouts: [ENGLISH, FRENCH], active: null })).toBe(ENGLISH);
    expect(currentLayout({ layouts: [ENGLISH, FRENCH] })).toBe(ENGLISH);
    // One Windows no longer lists is not named.
    expect(currentLayout({ layouts: [ENGLISH, FRENCH], active: 7 })).toBe(ENGLISH);
  });

  it("is nothing with one layout or none: there is nothing to choose", () => {
    expect(currentLayout({ layouts: [ENGLISH], active: ENGLISH.id })).toBeNull();
    expect(currentLayout({ layouts: [] })).toBeNull();
  });
});

describe("LanguageTile", () => {
  it("is not there with only one layout installed", async () => {
    const fake = fakeCore({ layouts: [ENGLISH], active: ENGLISH.id });
    const { container } = render(<LanguageTile core={fake.core} open={false} onOpen={vi.fn()} />);
    await settle();
    expect(container.querySelector(".tile-language")).toBeNull();
  });

  it("shows the active layout's language over its region, and follows a switch", async () => {
    const fake = fakeCore();
    render(<LanguageTile core={fake.core} open={false} onOpen={vi.fn()} />);
    await settle();
    const tile = screen.getByRole("button");
    expect(tile.textContent).toBe("ENGUS");
    expect(tile.getAttribute("aria-label")).toBe("Keyboard: English (United States), US keyboard");
    // Win + Space in Windows: the core says so and the tile follows.
    await tell(fake, { ...THREE, active: AMHARIC.id });
    expect(tile.textContent).toBe("AMHET");
  });

  it("drops the second line for a language with no region", async () => {
    const fake = fakeCore({ layouts: [{ ...ENGLISH, region: "" }, FRENCH], active: ENGLISH.id });
    const { container } = render(<LanguageTile core={fake.core} open={false} onOpen={vi.fn()} />);
    await settle();
    expect(container.querySelector(".language-region")).toBeNull();
    expect(screen.getByRole("button").textContent).toBe("ENG");
  });

  it("goes when the second layout is removed in Windows", async () => {
    const fake = fakeCore();
    const { container } = render(<LanguageTile core={fake.core} open={false} onOpen={vi.fn()} />);
    await settle();
    await tell(fake, { layouts: [ENGLISH], active: ENGLISH.id });
    expect(container.querySelector(".tile-language")).toBeNull();
  });

  it("opens its list on a click, saying whether the keyboard did it, and shows itself open", async () => {
    const fake = fakeCore();
    const onOpen = vi.fn(() => Promise.resolve());
    const { rerender } = render(<LanguageTile core={fake.core} open={false} onOpen={onOpen} />);
    await settle();
    const tile = screen.getByRole("button");
    expect(tile.getAttribute("data-opener")).toBe("language");
    expect(tile.hasAttribute("data-panel")).toBe(false);
    fireEvent.click(tile, { detail: 1 });
    expect(onOpen).toHaveBeenLastCalledWith(expect.objectContaining({ width: 0 }), false);
    fireEvent.click(tile, { detail: 0 });
    expect(onOpen).toHaveBeenLastCalledWith(expect.anything(), true);
    rerender(<LanguageTile core={fake.core} open onOpen={onOpen} />);
    expect(tile.getAttribute("data-panel")).toBe("open");
    expect(tile.getAttribute("aria-expanded")).toBe("true");
  });
});

describe("LanguagePanel", () => {
  it("lists every layout in Windows' order with the tick on the active one", async () => {
    const fake = fakeCore();
    const { container } = render(<LanguagePanel core={fake.core} />);
    await settle();
    const rows = screen.getAllByRole("radio");
    expect(rows.map((row) => row.getAttribute("aria-label"))).toEqual([
      "English (United States), US keyboard",
      "Amharic, Ethiopic, phonetic",
      "French (France), AZERTY",
    ]);
    expect(rows.map((row) => row.getAttribute("aria-checked"))).toEqual(["true", "false", "false"]);
    expect(rows.map((row) => row.querySelector(".language-tick") !== null)).toEqual([true, false, false]);
    expect([...container.querySelectorAll(".language-badge")].map((badge) => badge.textContent)).toEqual(["EN", "AM", "FR"]);
    expect(screen.getByText("Keyboard")).toBeTruthy();
    expect(screen.getByText(SHORTCUT)).toBeTruthy();
  });

  it("moves the tick when the language is switched while it is open", async () => {
    const fake = fakeCore();
    render(<LanguagePanel core={fake.core} />);
    await settle();
    await tell(fake, { ...THREE, active: FRENCH.id });
    expect(screen.getAllByRole("radio").map((row) => row.getAttribute("aria-checked"))).toEqual(["false", "false", "true"]);
  });

  it("asks for the layout that was picked and closes", async () => {
    const fake = fakeCore();
    const onPicked = vi.fn();
    render(<LanguagePanel core={fake.core} onPicked={onPicked} />);
    await settle();
    fireEvent.click(screen.getByRole("radio", { name: "Amharic, Ethiopic, phonetic" }));
    expect(fake.core.pick).toHaveBeenCalledExactlyOnceWith(AMHARIC.id);
    expect(onPicked).toHaveBeenCalledTimes(1);
    // The tick waits for Windows to say the language changed.
    expect(screen.getAllByRole("radio")[0]?.getAttribute("aria-checked")).toBe("true");
  });

  it("opens Windows' language settings from its last line and closes", async () => {
    const fake = fakeCore();
    const onPicked = vi.fn();
    render(<LanguagePanel core={fake.core} onPicked={onPicked} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Language settings" }));
    expect(fake.core.openSettings).toHaveBeenCalledTimes(1);
    expect(fake.core.pick).not.toHaveBeenCalled();
    expect(onPicked).toHaveBeenCalledTimes(1);
  });

  it("opened from the keyboard, the active layout takes the focus once the list is read, not before (KD-086)", async () => {
    let answer: ((view: LanguageView | null) => void) | undefined;
    const fake = fakeCore();
    fake.core.read.mockImplementation(
      () =>
        new Promise<LanguageView | null>((resolve) => {
          answer = resolve;
        }),
    );
    const { container } = render(<LanguagePanel core={fake.core} takeFocus />);
    await settle();
    // Nothing is listed yet: nothing in the list has the focus.
    expect(container.contains(document.activeElement)).toBe(false);
    await act(async () => {
      answer?.({ ...THREE, active: AMHARIC.id });
      await Promise.resolve();
    });
    expect(document.activeElement).toBe(screen.getByRole("radio", { name: "Amharic, Ethiopic, phonetic" }));
  });

  it("opened with the mouse, nothing takes the focus", async () => {
    const fake = fakeCore();
    const { container } = render(<LanguagePanel core={fake.core} />);
    await settle();
    expect(container.contains(document.activeElement)).toBe(false);
  });

  it("is never taller than the room the panel gives it: the layouts give way (KD-081)", () => {
    const css = readFileSync("src/language/language.css", "utf8");
    const rule = (selector: string) => css.split(`\n${selector} {`)[1]?.split("}")[0] ?? "";
    expect(rule(".language-list")).toContain("max-height: var(--panel-room, none)");
    expect(rule(".language-list > :not(.language-rows)")).toContain("flex: none");
    const rows = rule(".language-rows");
    expect(rows).toContain("flex: 0 1 auto");
    expect(rows).toContain("min-height: 0");
    expect(rows).toContain("overflow-y: auto");
  });

  it("shows half of the next layout where the list is cut, with the bar of the other lists (KD-115)", async () => {
    const fake = fakeCore(THREE);
    const { container } = render(<LanguagePanel core={fake.core} />);
    await settle();
    // The shared rule for lists that grow (src/notifications/halfRow.ts), by layout.
    const rows = container.querySelector(".language-rows");
    expect(rows?.classList.contains("half-row-list")).toBe(true);
    expect(rows?.querySelectorAll(".language-row")).toHaveLength(3);
    // The sheet sets no bar of its own: one set here would switch the shared 3 px bar off.
    const css = readFileSync("src/language/language.css", "utf8");
    expect(css).not.toContain("scrollbar-width");
  });

  describe("with more layouts than fit (KD-104)", () => {
    const MANY: Layout[] = ["DEU", "ESP", "ITA", "NLD", "POL", "SVE"].map((short, at) => ({
      id: 100 + at,
      short,
      region: "",
      badge: short.slice(0, 2),
      name: `Language ${short}`,
      keyboard: "",
    }));
    const scrolled: { row: string | null; block: string | undefined }[] = [];
    const scrollIntoView = function (this: HTMLElement, options?: ScrollIntoViewOptions) {
      scrolled.push({ row: this.getAttribute("aria-label"), block: options?.block });
    };

    it("opens with the active layout in sight, wherever it is in the list", async () => {
      scrolled.length = 0;
      const had = Object.getOwnPropertyDescriptor(Element.prototype, "scrollIntoView");
      Object.defineProperty(Element.prototype, "scrollIntoView", { configurable: true, value: scrollIntoView });
      try {
        // Seven layouts, the last one active: it is below the five that show.
        const fake = fakeCore({ layouts: [...MANY, FRENCH], active: FRENCH.id });
        render(<LanguagePanel core={fake.core} />);
        await settle();
        expect(scrolled).toEqual([{ row: "French (France), AZERTY", block: "nearest" }]);
        // A switch while the list is open moves the tick, not the list.
        await tell(fake, { layouts: [...MANY, FRENCH], active: MANY[0]?.id ?? 0 });
        expect(scrolled).toHaveLength(1);
      } finally {
        if (had) Object.defineProperty(Element.prototype, "scrollIntoView", had);
        else Reflect.deleteProperty(Element.prototype, "scrollIntoView");
      }
    });
  });

  it("is one stop for Tab, and the arrows move between layouts", async () => {
    const fake = fakeCore({ ...THREE, active: AMHARIC.id });
    render(<LanguagePanel core={fake.core} />);
    await settle();
    const rows = screen.getAllByRole("radio");
    expect(rows.map((row) => row.tabIndex)).toEqual([-1, 0, -1]);
    const [first, second, third] = rows;
    if (!first || !second || !third) throw new Error("three layouts are listed");
    second.focus();
    fireEvent.keyDown(second, { key: "ArrowDown" });
    expect(document.activeElement).toBe(third);
    // No further than the last.
    fireEvent.keyDown(third, { key: "ArrowDown" });
    expect(document.activeElement).toBe(third);
    fireEvent.keyDown(third, { key: "Home" });
    expect(document.activeElement).toBe(first);
    fireEvent.keyDown(first, { key: "End" });
    expect(document.activeElement).toBe(third);
    fireEvent.keyDown(third, { key: "ArrowUp" });
    expect(document.activeElement).toBe(second);
  });
});
