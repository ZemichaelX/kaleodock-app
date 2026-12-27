import { act, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { IconBehind, WidgetKind, WidgetsView } from "../ipc/bindings";
import type { WidgetsCore } from "../ipc/core";
import { sampleCore } from "../library/sample";
import { Desktop } from "./Desktop";
import type { LocalKind } from "./local/registry";
import { LOCAL } from "./local/registry";

// Every widget with all that can lie behind its words at once: icon names,
// and the help its texts need. What the one layer measured was once news to
// the other, and back, for good: with a text field on the glass the page of
// all the widgets stood still, and nothing but Windows showed it (KD-608).

/** All the widgets measure up to 2,400 lines as they are drawn in L, and one field typed in up to 70. */
const LIMIT = 5000;
const TYPED = 200;
let measured = 0;
let glass: HTMLStyleElement;

beforeEach(() => {
  measured = 0;
  // jsdom lays nothing out: every line stands in the middle of a name.
  Object.defineProperty(HTMLElement.prototype, "offsetWidth", { configurable: true, get: () => 344 });
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 344, 164));
  vi.spyOn(Range.prototype, "getClientRects").mockImplementation(function (this: Range) {
    measured += 1;
    return [new DOMRect(20, 20, 10 * (this.startContainer.textContent ?? "").length, 16)] as unknown as DOMRectList;
  });
  // Without end would hang the test too: past the limit nobody is told any more.
  vi.stubGlobal(
    "MutationObserver",
    class extends MutationObserver {
      constructor(tell: MutationCallback) {
        super((records, watch) => {
          if (measured < LIMIT) tell(records, watch);
        });
      }
    },
  );
  // On the glass itself, as every field is over a dark desk.
  glass = document.createElement("style");
  glass.textContent = "input, textarea { background: none transparent !important; }";
  document.head.append(glass);
});
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  Reflect.deleteProperty(HTMLElement.prototype, "offsetWidth");
  document.documentElement.removeAttribute("data-asked");
  glass.remove();
});

const names = (dark: boolean): IconBehind[] => [
  { left: 0, top: 10, right: 300, bottom: 90, colour: dark ? [11, 24, 46] : [220, 212, 201], strength: 100, seen: null },
];
const KINDS: readonly WidgetKind[] = ["clock", "date", "memory", "cpu", "timer", "stopwatch", "focus", "nowPlaying", "weather", ...(Object.keys(LOCAL) as LocalKind[])];

/** What is measured in the next moments, where nothing changes but what `next` does. */
async function measures(next: () => void = () => undefined): Promise<number> {
  const before = measured;
  await act(async () => {
    next();
    for (let turn = 0; turn < 300; turn += 1) await Promise.resolve();
  });
  return measured - before;
}

describe("the widgets' page over icons, where its texts need help", () => {
  it.each([
    ["S", "a dark desk", true, false],
    ["M", "a dark desk", true, false],
    ["L", "a dark desk", true, false],
    ["M", "a light desk", false, false],
    ["M", "a tone picked by hand", true, true],
  ] as const)("comes to rest with every widget in %s, over %s", async (size, _, dark, picked) => {
    if (picked) document.documentElement.setAttribute("data-asked", "");
    const view: WidgetsView = {
      items: KINDS.map((kind, at) => ({ id: at + 1, kind, size, x: 0, y: 0, look: { dark, guard: 0, help: 20, names: names(dark) } })),
      calendar: { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false },
      dock: [],
      held: [],
      waiting: [],
      away: [],
      takenOut: [],
      forget: true,
    };
    const unheard = () => Promise.resolve(() => undefined);
    const core: WidgetsCore = {
      ...sampleCore,
      getWidgets: () => Promise.resolve(view),
      onWidgets: unheard,
      getUnsaved: () => Promise.resolve(null),
      onUnsaved: unheard,
      onKeysToWidget: unheard,
      keysOn: () => Promise.resolve(),
      drawn: () => Promise.resolve(),
    };
    const { container } = render(<Desktop core={core} />);
    await measures();
    expect(measured).toBeGreaterThan(0);
    expect(measured).toBeLessThan(LIMIT);
    expect(await measures()).toBe(0);

    const fields = [...container.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>("input:not([type]), input[type='text'], textarea")];
    expect(fields.length).toBeGreaterThan(0);
    for (const field of fields) {
      const typed = await measures(() => fireEvent.input(field, { target: { value: "buy a new lamp" } }));
      expect(typed).toBeGreaterThan(0);
      expect(typed).toBeLessThan(TYPED);
      expect(await measures()).toBe(0);
    }
  });
});
