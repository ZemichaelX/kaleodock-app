import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { tellUsed } from "./used";

const move = (x: number) => window.dispatchEvent(new MouseEvent("pointermove", { screenX: x, screenY: 5 }));
const key = () => window.dispatchEvent(new KeyboardEvent("keydown", { key: "a" }));

describe("a page in use", () => {
  let stop: (() => void) | undefined;
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    stop?.();
    vi.useRealTimers();
  });

  it("is told at once, and once more for all that came meanwhile", () => {
    const tell = vi.fn();
    stop = tellUsed(window, tell);
    key();
    expect(tell).toHaveBeenCalledTimes(1);
    for (let x = 0; x < 50; x++) move(x);
    expect(tell).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(2_000);
    expect(tell).toHaveBeenCalledTimes(2);
  });

  it("runs nothing once the use is over", () => {
    const tell = vi.fn();
    stop = tellUsed(window, tell);
    key();
    vi.advanceTimersByTime(60_000);
    expect(tell).toHaveBeenCalledTimes(1);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("doesn't count a pointer that lies still", () => {
    const tell = vi.fn();
    stop = tellUsed(window, tell);
    move(3);
    vi.advanceTimersByTime(10_000);
    move(3);
    vi.advanceTimersByTime(10_000);
    expect(tell).toHaveBeenCalledTimes(1);
  });

  it("leaves the pointer to the dock's own word there", () => {
    const tell = vi.fn();
    stop = tellUsed(window, tell, { pointer: false });
    move(3);
    window.dispatchEvent(new MouseEvent("pointerdown"));
    expect(tell).not.toHaveBeenCalled();
    key();
    expect(tell).toHaveBeenCalledTimes(1);
  });
});
