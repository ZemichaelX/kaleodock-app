import { describe, expect, it, vi } from "vitest";
import { followLatest, whenListening } from "./latest";

/** A core that only hears of its listener once `listens` is called, as Tauri's does. */
function lateCore() {
  let value = "none";
  let hear: ((value: string) => void) | undefined;
  let there: (() => void) | undefined;
  const stop = vi.fn();
  return {
    stop,
    on: (listener: (value: string) => void) =>
      new Promise<() => void>((resolve) => {
        there = () => {
          hear = listener;
          resolve(stop);
        };
      }),
    get: vi.fn(() => Promise.resolve(value)),
    listens: () => there?.(),
    says: (next: string) => {
      value = next;
      hear?.(next);
    },
  };
}

const settled = () => new Promise((resolve) => setTimeout(resolve));

describe("following a value of the core", () => {
  it.each([true, false])("shows what was sent before anybody listened (early: %s)", async (early) => {
    const core = lateCore();
    const shown: string[] = [];
    followLatest(core.on, core.get, (value) => shown.push(value), { early });
    await settled();
    expect(shown).toEqual(early ? ["none"] : []);
    core.says("lost");
    core.listens();
    await settled();
    expect(shown.at(-1)).toBe("lost");
    core.says("heard");
    expect(shown.at(-1)).toBe("heard");
  });

  it("keeps what it heard over an older answer", async () => {
    let answer: ((value: string) => void) | undefined;
    const shown: string[] = [];
    let hear: ((value: string) => void) | undefined;
    followLatest<string>(
      (listener) => {
        hear = listener;
        return Promise.resolve(() => undefined);
      },
      () => new Promise((resolve) => (answer = resolve)),
      (value) => shown.push(value),
    );
    await settled();
    hear?.("new");
    answer?.("old");
    await settled();
    expect(shown).toEqual(["new"]);
  });

  it("asks nothing once it is over, and stops a listener that came late", async () => {
    const core = lateCore();
    const end = followLatest(core.on, core.get, () => undefined);
    end();
    core.listens();
    await settled();
    expect(core.get).not.toHaveBeenCalled();
    expect(core.stop).toHaveBeenCalledOnce();
  });

  it("asks all the same where listening fails", async () => {
    const ask = vi.fn();
    const failed = Promise.reject<() => void>(new Error("no"));
    failed.catch(() => undefined);
    const end = whenListening([failed.catch(() => () => undefined)], ask);
    await settled();
    expect(ask).toHaveBeenCalledOnce();
    end();
  });
});
