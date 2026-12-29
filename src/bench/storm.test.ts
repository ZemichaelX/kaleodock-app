import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { startStorm } from "./storm";

describe("the bench's storms", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    delete window.kaleoStorm;
  });
  afterEach(() => vi.useRealTimers());

  it("counts the commands that were answered, 50 a second", async () => {
    startStorm("invoke", vi.fn(), () => Promise.resolve());
    await vi.advanceTimersByTimeAsync(2000);
    expect(window.kaleoStorm).toBe(100);
  });

  it("counts no command that failed", async () => {
    startStorm("invoke", vi.fn(), () => Promise.reject(new Error("no core")));
    await vi.advanceTimersByTimeAsync(2000);
    expect(window.kaleoStorm).toBe(0);
  });

  it("counts the events that reached the page", () => {
    const take: (() => void)[] = [];
    startStorm("events", (_, heard) => Promise.resolve(take.push(heard)), vi.fn());
    expect(window.kaleoStorm).toBe(0);
    take[0]?.();
    take[0]?.();
    expect(window.kaleoStorm).toBe(2);
  });

  it("does nothing in the app itself", () => {
    const listen = vi.fn();
    startStorm(null, listen, vi.fn());
    vi.advanceTimersByTime(2000);
    expect(listen).not.toHaveBeenCalled();
    expect(window.kaleoStorm).toBeUndefined();
  });
});
