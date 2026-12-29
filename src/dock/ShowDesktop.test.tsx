import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ShowDesktop } from "./ShowDesktop";
import { DESKTOP_TOOLTIP_KEY, TOOLTIP_DWELL_MS } from "./usePreviewTrigger";

function mounted() {
  const core = {
    showDesktop: vi.fn(() => Promise.resolve()),
    showTooltip: vi.fn<(key: string) => Promise<void>>(() => Promise.resolve()),
    hideTooltip: vi.fn(() => Promise.resolve()),
  };
  const { unmount } = render(<ShowDesktop core={core} />);
  return { core, unmount, strip: screen.getByRole("button", { name: "Show desktop" }) };
}

const wait = (ms: number) => {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
};

describe("Show desktop", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("asks once for each click", () => {
    const { core, strip } = mounted();
    fireEvent.click(strip);
    fireEvent.click(strip);
    expect(core.showDesktop).toHaveBeenCalledTimes(2);
  });

  it("says its name after a rest, and takes it back when the pointer leaves or presses", () => {
    const { core, strip } = mounted();
    fireEvent.pointerEnter(strip);
    wait(TOOLTIP_DWELL_MS - 1);
    expect(core.showTooltip).not.toHaveBeenCalled();
    wait(1);
    expect(core.showTooltip.mock.calls.map(([key]) => key)).toEqual([DESKTOP_TOOLTIP_KEY]);
    fireEvent.pointerDown(strip);
    expect(core.hideTooltip).toHaveBeenCalledTimes(1);
    fireEvent.pointerLeave(strip);
    expect(core.hideTooltip).toHaveBeenCalledTimes(1);
  });

  it("a pointer passing over it asks for nothing", () => {
    const { core, strip, unmount } = mounted();
    fireEvent.pointerEnter(strip);
    wait(100);
    fireEvent.pointerLeave(strip);
    wait(1000);
    fireEvent.pointerEnter(strip);
    unmount();
    wait(1000);
    expect(core.showTooltip).not.toHaveBeenCalled();
    expect(core.hideTooltip).not.toHaveBeenCalled();
  });
});
