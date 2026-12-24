import { act, render } from "@testing-library/react";
import { useRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useTrayBegins } from "./tray";

let resized: () => void = () => undefined;

function Glass({ tray, vertical = false, tell }: { tray: number; vertical?: boolean; tell: (px: number) => Promise<void> }) {
  const glass = useRef<HTMLElement>(null);
  useTrayBegins(glass, vertical, tell);
  return (
    <nav ref={glass} className="dock">
      {tray > 0 ? <div className="tray" data-long={tray} /> : null}
    </nav>
  );
}

/** A dock 1500 px long, its tray 20 px before the end. */
function draw(vertical: boolean, dpr = 1) {
  vi.stubGlobal("devicePixelRatio", dpr);
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(told: () => void) {
        resized = told;
      }
      observe = vi.fn();
      unobserve = vi.fn();
      disconnect = vi.fn();
    },
  );
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const long = Number((this as HTMLElement).dataset.long ?? 1500);
    const from = this.classList.contains("tray") ? 1480 - long : 0;
    return vertical ? new DOMRect(0, from, 62, long) : new DOMRect(from, 0, long, 62);
  });
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("where the tray begins (KD-103)", () => {
  it.each([false, true])("is told once it is there and when it gets longer (vertical: %s)", async (vertical) => {
    draw(vertical);
    const tell = vi.fn(() => Promise.resolve());
    const { rerender } = render(<Glass tray={0} vertical={vertical} tell={tell} />);
    expect(tell).not.toHaveBeenCalled();
    rerender(<Glass tray={380} vertical={vertical} tell={tell} />);
    await act(() => Promise.resolve());
    expect(tell.mock.calls).toEqual([[400]]);
    // Twelve icons from other apps.
    rerender(<Glass tray={796} vertical={vertical} tell={tell} />);
    act(() => {
      resized();
    });
    expect(tell).toHaveBeenLastCalledWith(816);
  });

  it("counts in physical pixels, and says nothing for a pixel or two", async () => {
    draw(false, 1.5);
    const tell = vi.fn(() => Promise.resolve());
    const { rerender } = render(<Glass tray={378} tell={tell} />);
    await act(() => Promise.resolve());
    expect(tell.mock.calls).toEqual([[600]]);
    rerender(<Glass tray={379} tell={tell} />);
    act(() => {
      resized();
    });
    expect(tell).toHaveBeenCalledTimes(1);
  });
});
