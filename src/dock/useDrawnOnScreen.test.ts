import { renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { useDrawnOnScreen } from "./useDrawnOnScreen";

const root = document.documentElement;
beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
  root.removeAttribute("data-waits");
});

// The core hides Windows' taskbar on the second report.
it("tells of no frame while the dock waits for its look, and of the next ones (KD-525)", async () => {
  root.setAttribute("data-waits", "");
  const report = vi.fn(() => Promise.resolve(report.mock.calls.length >= 2));
  renderHook(() => {
    useDrawnOnScreen(report);
  });
  await vi.advanceTimersByTimeAsync(500);
  expect(report).not.toHaveBeenCalled();
  root.removeAttribute("data-waits");
  await vi.advanceTimersByTimeAsync(500);
  expect(report).toHaveBeenCalledTimes(2);
});
