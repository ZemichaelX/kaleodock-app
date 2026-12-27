import { act, fireEvent, render } from "@testing-library/react";
import type { ComponentProps, ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { NamesBehind, Panels, Patches } from "./Covers";
import { NAMED } from "./named";

/** jsdom lays nothing out: a line is as wide as its digits and letters, ten px each. */
const LETTER = 10;
/** The lines measured since, each by its words. */
let measured: string[] = [];
beforeEach(() => {
  measured = [];
  Object.defineProperty(HTMLElement.prototype, "offsetWidth", { configurable: true, get: () => 344 });
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 344, 164));
  vi.spyOn(Range.prototype, "getClientRects").mockImplementation(function (this: Range) {
    const words = this.startContainer.textContent ?? "";
    measured.push(words);
    if (measured.length > 500) throw new Error("measured without end");
    return [new DOMRect(20, words.includes(":") ? 60 : 20, words.length * LETTER, 16)] as unknown as DOMRectList;
  });
});
afterEach(() => {
  vi.restoreAllMocks();
  Reflect.deleteProperty(HTMLElement.prototype, "offsetWidth");
});

const NAMES: ComponentProps<typeof NamesBehind>["names"] = [{ left: 0, top: 10, right: 300, bottom: 90, colour: [20, 20, 20], strength: 100, seen: null }];
const from = () => 0;
const widget = (inside: ReactNode) => (
  <div className="kd-widget">
    {inside}
    <NamesBehind names={NAMES} from={from} />
  </div>
);
const drawn = (page: HTMLElement) => page.querySelector(`.${NAMED}`)?.innerHTML ?? "";
/** What was measured for `next`: the page says what has changed a moment later. */
async function after(next: () => void): Promise<string[]> {
  measured = [];
  await act(async () => {
    next();
    await Promise.resolve();
  });
  return measured;
}

describe("what lies behind a surface's words", () => {
  it("isn't measured again for a clock that ticks where it stands", async () => {
    const timer = (words: string) =>
      widget(
        <>
          <p>Pasta</p>
          <p>{words}</p>
        </>,
      );
    const { container, rerender } = render(timer("10:59"));
    expect(drawn(container)).not.toBe("");
    // The first tick may be: where the time stood isn't known until it has changed once.
    await after(() => {
      rerender(timer("10:58"));
    });
    for (let left = 57; left > 9; left -= 1) {
      const words = `10:${String(left)}`;
      expect(
        await after(() => {
          rerender(timer(words));
        }),
      ).toEqual([words]);
    }
    // A digit less: everything stands anew.
    const was = drawn(container);
    expect(
      await after(() => {
        rerender(timer("9:59"));
      }),
    ).toContain("Pasta");
    expect(drawn(container)).not.toBe(was);
  });

  it("is measured again for a longer title, and for words typed in a field", async () => {
    const song = (title: string) => widget(<p>{title}</p>);
    const { container, rerender } = render(song("Low Tide"));
    for (const title of ["Low Tide Study", "Low Tide Study, live"]) {
      const was = drawn(container);
      await after(() => {
        rerender(song(title));
      });
      expect(drawn(container)).not.toBe(was);
    }
    const field = render(
      widget(
        <>
          <p>Notes</p>
          <input defaultValue="" />
        </>,
      ),
    ).container;
    expect(
      await after(() => {
        fireEvent.input(field.querySelector("input") ?? field, { target: { value: "Milk" } });
      }),
    ).toContain("Notes");
  });

  it("knows where a clock stands after the rest was measured again", async () => {
    const timer = (words: string, name: string) =>
      widget(
        <>
          <p className={name}>{name}</p>
          <p>{words}</p>
        </>,
      );
    const { rerender } = render(timer("10:59", "Tea"));
    await after(() => {
      rerender(timer("10:58", "Tea"));
    });
    expect(
      await after(() => {
        rerender(timer("10:57", "Pasta"));
      }),
    ).toContain("Pasta");
    expect(
      await after(() => {
        rerender(timer("10:56", "Pasta"));
      }),
    ).toEqual(["10:56"]);
  });

  it.each([
    ["patches", Patches],
    ["panels", Panels],
  ])("comes to rest beside its %s, with words in a field", async (_, Help) => {
    // Each measures a field's words by setting them again in its own layer. To the
    // other that was news: they woke each other for good, and the page stood still.
    const { container } = render(
      <div className="kd-widget">
        <p>Notes</p>
        {/* On the glass itself, as a to-do's field is in Dark. */}
        <input defaultValue="buy a new lamp" style={{ background: "none transparent", backgroundImage: "none", backgroundColor: "transparent" }} />
        <NamesBehind names={NAMES} from={from} />
        <Help />
      </div>,
    );
    const typed = await after(() => {
      fireEvent.input(container.querySelector("input") ?? container, { target: { value: "buy a new lamp today" } });
    });
    for (let turn = 0; turn < 300; turn += 1) await Promise.resolve();
    expect(typed).toContain("buy a new lamp today");
    expect(typed.length).toBeLessThan(20);
  });
});
