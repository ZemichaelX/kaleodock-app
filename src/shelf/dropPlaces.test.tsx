import { act, cleanup, render } from "@testing-library/react";
import { useRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { PxRect } from "../ipc/core";
import { useDropPlace } from "./dropPlaces";
import type { DropPlacesCore } from "./dropPlaces";

afterEach(cleanup);

/** A core that keeps what it was told and can ask. */
function core() {
  const said: PxRect[][] = [];
  let ask: (() => void) | undefined;
  const stopped = vi.fn();
  const told: Required<Pick<DropPlacesCore, "placesAsked" | "sayPlaces">> = {
    placesAsked: (hear) => {
      ask = hear;
      return Promise.resolve(stopped);
    },
    sayPlaces: (places) => {
      said.push(places);
    },
  };
  return { told, said, ask: () => ask?.(), stopped };
}

/** A place whose box the test sets. */
function Place({ at, with: told }: { at: { current: DOMRect | null }; with: DropPlacesCore }) {
  const face = useRef<HTMLDivElement>(null);
  useDropPlace(told, () => {
    const element = face.current;
    if (!element || !at.current) return null;
    const box = at.current;
    element.getBoundingClientRect = () => box;
    return element;
  });
  return <div ref={face} />;
}

const box = (left: number, top: number, width: number, height: number) => new DOMRect(left, top, width, height);

describe("where a dropped file is taken", () => {
  it("tells the core where the place is as it comes, in the window's physical pixels", async () => {
    vi.stubGlobal("devicePixelRatio", 1.5);
    const { told, said } = core();
    render(<Place at={{ current: box(400, 20, 48, 48) }} with={told} />);
    await act(() => Promise.resolve());
    expect(said).toEqual([[{ x: 600, y: 30, width: 72, height: 72 }]]);
    vi.unstubAllGlobals();
  });

  it("says nothing twice, and says where the place is now when the core asks", async () => {
    const { told, said, ask } = core();
    const at = { current: box(400, 20, 48, 48) };
    render(<Place at={at} with={told} />);
    await act(() => Promise.resolve());
    // A file comes over the window with the place where it was.
    ask();
    expect(said).toHaveLength(1);
    // An app joined the dock and the tile moved along; nothing told the
    // page. The next file to come over finds it.
    at.current = box(456, 20, 48, 48);
    ask();
    expect(said).toHaveLength(2);
    expect(said[1]).toEqual([{ x: 456, y: 20, width: 48, height: 48 }]);
  });

  it("says where the place is now each time the file moves, and nothing while it stands still (KD-305)", async () => {
    const said: PxRect[][] = [];
    let moved: (() => void) | undefined;
    const told: DropPlacesCore = {
      placesAsked: () => Promise.resolve(() => undefined),
      fileMoved: (hear) => {
        moved = hear;
        return Promise.resolve(() => undefined);
      },
      sayPlaces: (places) => {
        said.push(places);
      },
    };
    // A dock that hides: asked as the file reaches the strip, its glass
    // still off the screen, so the tile is told 96 px too far down.
    const at = { current: box(400, 116, 48, 48) };
    render(<Place at={at} with={told} />);
    await act(() => Promise.resolve());
    expect(said[said.length - 1]).toEqual([{ x: 400, y: 116, width: 48, height: 48 }]);
    // The dock has slid in; the file never left the window. Its next
    // step finds the tile where it stands now.
    at.current = box(400, 20, 48, 48);
    moved?.();
    expect(said[said.length - 1]).toEqual([{ x: 400, y: 20, width: 48, height: 48 }]);
    // More steps over a dock that stands still say nothing.
    const before = said.length;
    moved?.();
    moved?.();
    expect(said).toHaveLength(before);
  });

  it("says where the place is once something on the page has finished sliding", async () => {
    const { told, said } = core();
    const at = { current: box(400, 116, 48, 48) };
    render(<Place at={at} with={told} />);
    await act(() => Promise.resolve());
    at.current = box(400, 20, 48, 48);
    window.dispatchEvent(new Event("transitionend"));
    expect(said[said.length - 1]).toEqual([{ x: 400, y: 20, width: 48, height: 48 }]);
  });

  it("says there is none when the place goes, and stops hearing the core", async () => {
    const { told, said, stopped } = core();
    const view = render(<Place at={{ current: box(400, 20, 48, 48) }} with={told} />);
    await act(() => Promise.resolve());
    view.unmount();
    expect(said[said.length - 1]).toEqual([]);
    expect(stopped).toHaveBeenCalledTimes(1);
  });

  it("gives every place on the page at once", async () => {
    const { told, said } = core();
    render(
      <>
        <Place at={{ current: box(10, 10, 100, 80) }} with={told} />
        <Place at={{ current: box(300, 200, 120, 90) }} with={told} />
      </>,
    );
    await act(() => Promise.resolve());
    expect(said[said.length - 1]).toEqual([
      { x: 10, y: 10, width: 100, height: 80 },
      { x: 300, y: 200, width: 120, height: 90 },
    ]);
  });

  it("leaves out a place that has no size yet", async () => {
    const { told, said } = core();
    render(<Place at={{ current: box(400, 20, 0, 0) }} with={told} />);
    await act(() => Promise.resolve());
    // Nothing to say: no place was known before either.
    expect(said).toEqual([]);
  });

  it("does nothing on a page whose core cannot be told", () => {
    expect(() => render(<Place at={{ current: box(1, 1, 1, 1) }} with={{}} />)).not.toThrow();
  });
});
