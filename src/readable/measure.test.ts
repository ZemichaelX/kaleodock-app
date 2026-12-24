import { afterEach, expect, it, vi } from "vitest";

import { piled } from "./measure";

afterEach(() => {
  document.body.replaceChildren();
});

// A pressed button moves, and what moves lies over the glass's rim, which
// then comes between it and its tile.
it("what lies under a pressed button is its tile, not the rim of the glass", () => {
  document.body.innerHTML = '<div class="glass"><div class="tile"><button></button></div></div>';
  const [glass, tile] = document.querySelectorAll("div");
  const button = document.querySelector("button");
  document.elementsFromPoint = vi.fn(() => [button, glass, tile, glass, document.body] as Element[]);

  expect(piled(5, 5)).toEqual([button, tile, glass, document.body]);
});
