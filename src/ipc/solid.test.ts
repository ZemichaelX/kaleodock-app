import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Solid } from "./bindings";

const core = vi.hoisted(() => ({
  now: { everywhere: false, windows: false },
  told: undefined as ((event: { payload: Solid }) => void) | undefined,
}));

vi.mock("./bindings", () => ({
  commands: { getSolid: () => Promise.resolve(core.now) },
  events: {
    solidChanged: {
      listen: (listener: (event: { payload: Solid }) => void) => {
        core.told = listener;
        return Promise.resolve(() => undefined);
      },
    },
  },
}));

const { tauriSolid } = await import("./core");

describe("tauriSolid where the blur stays black", () => {
  beforeEach(() => {
    core.now = { everywhere: false, windows: true };
  });

  it("starts Settings and the license window solid, and leaves the dock glass", async () => {
    expect(await tauriSolid("windows").getSolid()).toBe(true);
    expect(await tauriSolid("everywhere").getSolid()).toBe(false);
  });

  it("tells each page its own part of a change", async () => {
    const settings = vi.fn();
    await tauriSolid("windows").onSolid(settings);
    core.told?.({ payload: { everywhere: false, windows: true } });
    expect(settings).toHaveBeenCalledWith(true);

    const dock = vi.fn();
    await tauriSolid("everywhere").onSolid(dock);
    core.told?.({ payload: { everywhere: false, windows: true } });
    expect(dock).toHaveBeenCalledWith(false);
  });
});
