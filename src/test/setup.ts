import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";

// jsdom has neither media queries nor the Web Animations API. Tests that
// care replace these stand-ins.
Object.defineProperty(window, "matchMedia", {
  configurable: true,
  writable: true,
  value: (query: string) => ({ matches: false, media: query }),
});
Element.prototype.animate = vi.fn(() => ({ onfinish: null, cancel: vi.fn() }) as unknown as Animation);

afterEach(() => {
  cleanup();
});
