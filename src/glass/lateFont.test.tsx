import { render } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { NamesBehind } from "./Covers";
import { NAMED } from "./named";

/** Where the words end: jsdom lays nothing out, and has no fonts. */
let wide = 60;
let fonts = new EventTarget();
beforeEach(() => {
  wide = 60;
  fonts = new EventTarget();
  Object.defineProperty(document, "fonts", { configurable: true, value: fonts });
  Object.defineProperty(HTMLElement.prototype, "offsetWidth", { configurable: true, get: () => 344 });
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 344, 164));
  vi.spyOn(Range.prototype, "getClientRects").mockImplementation(() => [new DOMRect(20, 20, wide, 16)] as unknown as DOMRectList);
});
afterEach(() => {
  vi.restoreAllMocks();
  Reflect.deleteProperty(document, "fonts");
  Reflect.deleteProperty(HTMLElement.prototype, "offsetWidth");
});

const NAMES: ComponentProps<typeof NamesBehind>["names"] = [{ left: 0, top: 10, right: 300, bottom: 50, colour: [20, 20, 20], strength: 100, seen: null }];
const from = () => 0;

it("measures the words again once their own font is there (KD-554)", () => {
  const { container, unmount } = render(
    <div className="kd-widget">
      <p style={{ fontSize: 12 }}>12:15</p>
      <NamesBehind names={NAMES} from={from} />
    </div>,
  );
  const drawn = () => container.querySelector(`.${NAMED}`)?.innerHTML ?? "";
  const before = drawn();
  expect(before).not.toBe("");
  // The font takes the place of the one that stood in, and nothing in the page changes.
  wide = 90;
  fonts.dispatchEvent(new Event("loadingdone"));
  expect(drawn()).not.toBe(before);
  // Gone with the surface: the fonts outlive it.
  const gone = vi.spyOn(fonts, "removeEventListener");
  unmount();
  expect(gone.mock.calls.map(([event]) => event)).toEqual(["loadingdone"]);
});
