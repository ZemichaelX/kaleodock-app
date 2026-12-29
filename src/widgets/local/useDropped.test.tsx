import { act, cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { PxRect } from "../../ipc/bindings";
import type { LocalCore } from "./core";
import { useDropped } from "./useDropped";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

type Files = NonNullable<LocalCore["files"]>;

/** Only what a drop needs of the files' core; the rest is never called here. */
function files(said: PxRect[][]): Files {
  const part: Pick<Files, "dropped" | "pinDropped" | "placesAsked" | "sayPlaces"> = {
    dropped: () => Promise.resolve(() => undefined),
    pinDropped: () => undefined,
    placesAsked: () => Promise.resolve(() => undefined),
    sayPlaces: (places) => {
      said.push(places);
    },
  };
  return part as Files;
}

function Widget({ from, take }: { from: Files; take: (() => void) | undefined }) {
  const face = useDropped(from, take);
  return <div ref={face} />;
}

describe("a widget that takes dropped files", () => {
  it("tells the core where it is, so a dragged file is told copy over it", async () => {
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(600, 80, 240, 160));
    const said: PxRect[][] = [];
    const from = files(said);
    render(<Widget from={from} take={from.pinDropped} />);
    await act(() => Promise.resolve());
    expect(said).toEqual([[{ x: 600, y: 80, width: 240, height: 160 }]]);
  });

  it("is no place while it takes nothing", async () => {
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(600, 80, 240, 160));
    const said: PxRect[][] = [];
    render(<Widget from={files(said)} take={undefined} />);
    await act(() => Promise.resolve());
    expect(said).toEqual([]);
  });
});
