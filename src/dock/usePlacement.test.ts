import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { DockCore, DockPlacement } from "../ipc/core";
import { usePlacement } from "./usePlacement";

const dockPlaced = vi.hoisted(() => vi.fn());
vi.mock("../glass/follow", () => ({ dockPlaced }));
afterEach(() => {
  dockPlaced.mockClear();
});

const place: DockPlacement = {
  edge: "bottom",
  size: "m",
  reserve: false,
  glassPx: 62,
  gapPx: 8,
  grownPx: 40,
  movePx: 0,
  windowWidthPx: 0,
  windowHeightPx: 0,
  hidden: false,
  changing: false,
};

// The dock came where the page guessed it to be, and jumped once it knew.
it("says that the dock has its place once the core has placed it, and not before (KD-560)", async () => {
  let tell: (placement: DockPlacement) => void = () => undefined;
  const core = {
    getPlacement: () => Promise.resolve(place),
    onPlacement: (listener: (placement: DockPlacement) => void) => {
      tell = listener;
      return Promise.resolve(() => undefined);
    },
  } as unknown as DockCore;
  const { result } = renderHook(() => usePlacement(core));
  await act(() => new Promise((done) => setTimeout(done, 0)));
  expect(result.current).toEqual(place);
  expect(dockPlaced).not.toHaveBeenCalled();
  act(() => {
    tell({ ...place, windowWidthPx: 1904, windowHeightPx: 120 });
  });
  expect(result.current.windowWidthPx).toBe(1904);
  expect(dockPlaced).toHaveBeenCalledTimes(1);
});
