import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";
import "../design/allIcons";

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
