import { render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Covers } from "./Covers";

const rect = (left: number, top: number, width: number, height: number) => new DOMRect(left, top, width, height);

/** A widget 164 by 164 with an edge 1 px wide, and one filled line `width()` wide at its 16. */
function drawn(width: () => number) {
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(164);
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(164);
  vi.spyOn(Element.prototype, "clientLeft", "get").mockReturnValue(1);
  vi.spyOn(Element.prototype, "clientTop", "get").mockReturnValue(1);
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    return this.matches(".line") ? rect(117, 117, width(), 16) : rect(100, 100, 164, 164);
  });
  const { container } = render(
    <div className="kd-widget">
      <span className="line" style={{ backgroundColor: "rgb(10, 20, 30)" }} />
      <Covers />
    </div>,
  );
  return () => {
    const { left = "", width: across = "" } = container.querySelector<HTMLElement>("i")?.style ?? {};
    return [parseFloat(left), parseFloat(left) + parseFloat(across)];
  };
}

afterEach(() => {
  vi.restoreAllMocks();
  Reflect.deleteProperty(document, "fonts");
});

describe("the boxes behind a widget's texts, as drawn", () => {
  it("reach as far past a text on its right as on its left, the widget's own edge line counted", () => {
    // From inside the edge line the text runs from 16 to 76.
    expect(drawn(() => 60)()).toEqual([7, 85]);
  });

  it("are measured again once Kaleo's own font is there: the text is narrower in it", () => {
    const fonts = new EventTarget();
    Object.defineProperty(document, "fonts", { value: fonts, configurable: true });
    let width = 68;
    const box = drawn(() => width);
    expect(box()).toEqual([7, 93]);
    width = 60;
    fonts.dispatchEvent(new Event("loadingdone"));
    expect(box()).toEqual([7, 85]);
  });
});
