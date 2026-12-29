import { renderHook } from "@testing-library/react";
import { useEffect } from "react";
import { describe, expect, it } from "vitest";
import { halfRowCut, useHalfRow } from "./halfRow";

// Rows of 40 px, 8 px apart: Hidden icons' grid, row by row.
const rows = (count: number, height = 40, gap = 8) =>
  Array.from({ length: count }, (_, at) => ({ top: at * (height + gap), height }));

describe("where a list that doesn't fit is cut (KD-115)", () => {
  it("is not cut when every row fits", () => {
    expect(halfRowCut(rows(3), 136)).toBeNull();
    expect(halfRowCut(rows(3), 500)).toBeNull();
    expect(halfRowCut([], 100)).toBeNull();
  });

  it("is cut in the middle of the last row whose upper half is in the room", () => {
    // 30 rows, room for 300 px: rows start at 0, 48, 96, 144, 192, 240, 288.
    // The row at 240 has its middle at 260; the one at 288 at 308, past the room.
    expect(halfRowCut(rows(30), 300)).toBe(260);
    // A little more room and half of the next row shows instead.
    expect(halfRowCut(rows(30), 310)).toBe(308);
  });

  it("never cuts a whole row off exactly: half of the next one always shows", () => {
    for (let room = 70; room < 600; room += 7) {
      const cut = halfRowCut(rows(40), room);
      if (cut === null) continue;
      expect(cut).toBeLessThanOrEqual(room);
      // The cut is inside a row, at its middle.
      expect((cut - 20) % 48).toBe(0);
    }
  });

  it("takes rows of different heights as they are", () => {
    // The bell's list: a group's head, then its notifications.
    const list = [
      { top: 0, height: 36 },
      { top: 36, height: 52 },
      { top: 88, height: 70 },
      { top: 170, height: 36 },
      { top: 206, height: 52 },
    ];
    expect(halfRowCut(list, 200)).toBe(188);
    expect(halfRowCut(list, 130)).toBe(123);
  });

  it("counts the first row from where it lies, so a list with padding keeps it whole too", () => {
    // Hidden icons: 4 px of padding above the first row.
    const padded = rows(10).map((row) => ({ ...row, top: row.top + 4 }));
    expect(halfRowCut(padded, 50)).toBeNull();
    expect(halfRowCut(padded, 72)).toBe(72);
  });

  it("always shows one whole row, and leaves a room too small for more as it is", () => {
    expect(halfRowCut(rows(10), 50)).toBeNull();
    expect(halfRowCut(rows(10), 67)).toBeNull();
    expect(halfRowCut(rows(10), 68)).toBe(68);
  });
});

describe("a list kept at half a row (KD-115)", () => {
  const box = (top: number, height: number) =>
    ({ x: 0, y: top, top, left: 0, right: 100, bottom: top + height, width: 100, height, toJSON: () => "" }) satisfies DOMRect;

  /** A list `room` px tall as its panel lays it out, with `count` rows of 40 px, 8 px apart. jsdom lays nothing out. */
  function laidOut(count: number, room: number, drawnScale = 1) {
    const list = document.createElement("div");
    Object.defineProperty(list, "clientHeight", { configurable: true, get: () => room });
    Object.defineProperty(list, "offsetHeight", { configurable: true, get: () => room });
    list.getBoundingClientRect = () => box(100, room * drawnScale);
    for (let at = 0; at < count; at += 1) {
      const row = document.createElement("button");
      row.className = "row";
      // Where it is on screen: it moves up as the list is scrolled.
      row.getBoundingClientRect = () => box(100 + (at * 48 - list.scrollTop) * drawnScale, 40 * drawnScale);
      list.append(row);
    }
    document.body.append(list);
    return list;
  }

  it("cuts a list with more than fits where half of the next row shows, and lets go when it is gone", () => {
    const list = laidOut(30, 300);
    const { unmount } = renderHook(() => {
      useHalfRow({ current: list }, ".row");
    });
    expect(list.style.maxHeight).toBe("260px");
    unmount();
    expect(list.style.maxHeight).toBe("");
    list.remove();
  });

  it("leaves a list alone when all of it fits", () => {
    const list = laidOut(5, 300);
    renderHook(() => {
      useHalfRow({ current: list }, ".row");
    });
    expect(list.style.maxHeight).toBe("");
    list.remove();
  });

  it("measures the rows as laid out, not as drawn while the panel opens at 96%", () => {
    const list = laidOut(30, 300, 0.96);
    renderHook(() => {
      useHalfRow({ current: list }, ".row");
    });
    expect(list.style.maxHeight).toBe("260px");
    list.remove();
  });

  it("measures again in the same commit when the rows come, before the caller's own effects", () => {
    // The language list: its layouts come after it is drawn, and an effect
    // of its own then brings the active one into view.
    const list = laidOut(0, 300);
    const seen: string[] = [];
    const { rerender } = renderHook(
      ({ count }: { count: number }) => {
        useHalfRow({ current: list }, ".row", count);
        useEffect(() => {
          seen.push(list.style.maxHeight);
        }, [count]);
      },
      { initialProps: { count: 0 } },
    );
    expect(list.style.maxHeight).toBe("");
    for (let at = 0; at < 30; at += 1) {
      const row = document.createElement("button");
      row.className = "row";
      row.getBoundingClientRect = () => box(100 + at * 48, 40);
      list.append(row);
    }
    rerender({ count: 30 });
    // The caller's effect for 30 rows saw the list already cut.
    expect(seen).toEqual(["", "260px"]);
    list.remove();
  });

  it("leaves a list scrolled to its end where it is when it measures again", () => {
    // As a browser does it: a list can't be scrolled past its end, and its
    // end moves up while the cut is off and the list is taller.
    const list = laidOut(30, 300);
    const content = 29 * 48 + 40;
    let at = 0;
    const tall = () => (list.style.maxHeight ? Number.parseInt(list.style.maxHeight, 10) : 300);
    Object.defineProperty(list, "clientHeight", {
      get: () => {
        at = Math.min(at, content - tall());
        return tall();
      },
    });
    Object.defineProperty(list, "scrollTop", {
      get: () => at,
      set: (next: number) => {
        at = Math.min(next, content - tall());
      },
    });
    const { rerender } = renderHook(
      ({ count }: { count: number }) => {
        useHalfRow({ current: list }, ".row", count);
      },
      { initialProps: { count: 30 } },
    );
    expect(list.style.maxHeight).toBe("260px");
    list.scrollTop = content;
    expect(list.scrollTop).toBe(content - 260);
    // Measured again, as when the panel's size or the rows change.
    rerender({ count: 31 });
    expect(list.style.maxHeight).toBe("260px");
    expect(list.scrollTop).toBe(content - 260);
    list.remove();
  });

  it("does nothing for a list that is not drawn", () => {
    const list = laidOut(30, 300);
    renderHook(() => {
      useHalfRow({ current: list }, ".row", false);
    });
    expect(list.style.maxHeight).toBe("");
    list.remove();
  });
});
