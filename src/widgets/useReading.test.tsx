import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { READ_EVERY, readAgain, useReading } from "./useReading";

const same = (arg: null): null => arg;

async function pass(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

describe("The shared reading", () => {
  beforeEach(() => {
    vi.useFakeTimers({ now: 1_000_000_000 });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("reads once a beat, just after the whole period, however many watch", async () => {
    const at: number[] = [];
    const read = vi.fn(() => {
      at.push(Date.now() % READ_EVERY);
      return Promise.resolve({});
    });
    renderHook(() => useReading(read, null, same, undefined));
    renderHook(() => useReading(read, null, same, undefined));
    await pass(500);
    expect(read).toHaveBeenCalledTimes(2);
    await pass(READ_EVERY * 3);
    expect(read).toHaveBeenCalledTimes(5);
    expect(at.slice(1)).toEqual([15, 15, 15, 15]);
  });

  it("reads what moves slowly on every so many beats, and at once when told", async () => {
    const read = vi.fn(() => Promise.resolve({}));
    renderHook(() => useReading(read, null, same, undefined, 5));
    await pass(500);
    const first = read.mock.calls.length;
    await pass(READ_EVERY * 5);
    expect(read).toHaveBeenCalledTimes(first + 1);
    readAgain(read);
    await pass(0);
    expect(read).toHaveBeenCalledTimes(first + 2);
    readAgain(vi.fn());
  });

  it("stops while the page is hidden", async () => {
    const read = vi.fn(() => Promise.resolve({}));
    const hidden = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    renderHook(() => useReading(read, null, same, undefined));
    await pass(READ_EVERY * 3);
    expect(read).not.toHaveBeenCalled();
    hidden.mockRestore();
    document.dispatchEvent(new Event("visibilitychange"));
    await pass(0);
    expect(read).toHaveBeenCalledTimes(1);
  });
});
