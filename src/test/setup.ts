import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";
import type * as Tile from "../dock/Small";
import type * as OnlineTile from "../widgets/online/tile";
import "../design/allIcons";
import { oneFits } from "./smallTile";

// Every tile a test draws, in whatever state and on whatever edge, has a value
// that fits it on a dock on the left or right.
vi.mock("../dock/Small", async (original) => {
  const { Fit, Small } = await original<typeof Tile>();
  return {
    Fit: (tile: Parameters<typeof Fit>[0]) => {
      oneFits(tile.small ?? [tile.figure, ...(tile.short ?? [])]);
      return Fit(tile);
    },
    Small: (tile: Parameters<typeof Small>[0]) => {
      if (tile.forms) oneFits(tile.forms);
      return Small(tile);
    },
  };
});
vi.mock("../widgets/online/tile", async (original) => {
  const all = await original<typeof OnlineTile>();
  return {
    ...all,
    Figure: (tile: Parameters<typeof all.Figure>[0]) => {
      if (tile.value) oneFits([`${tile.value}${tile.tail ?? ""}`, ...(tile.short ?? [])]);
      else if (tile.say) oneFits(tile.say.small === undefined ? [tile.say.short] : [tile.say.short, tile.say.small]);
      return all.Figure(tile);
    },
  };
});

// jsdom has no media queries, Web Animations API or ResizeObserver. Tests
// that care replace these stand-ins.
Object.defineProperty(window, "matchMedia", {
  configurable: true,
  writable: true,
  value: (query: string) => ({ matches: false, media: query, addEventListener: vi.fn(), removeEventListener: vi.fn() }),
});
globalThis.ResizeObserver = class {
  observe = vi.fn();
  unobserve = vi.fn();
  disconnect = vi.fn();
};
Element.prototype.animate = vi.fn(() => ({ onfinish: null, cancel: vi.fn() }) as unknown as Animation);

afterEach(() => {
  cleanup();
});

// Nor does it lay text out: every run of text is as wide as its box, 0.
Range.prototype.getBoundingClientRect = () => new DOMRect();
Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
