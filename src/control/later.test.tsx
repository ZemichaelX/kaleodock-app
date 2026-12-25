import { Suspense, lazy } from "react";
import type { ComponentType } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { later } from "./later";

// Drawn as the page is, without the test library's `act`, which skips the
// waits React makes on its own.
type Scope = typeof globalThis & { IS_REACT_ACT_ENVIRONMENT?: boolean };

describe("a part of a panel loaded when it is first shown", () => {
  let acting: boolean;
  beforeEach(() => {
    acting = (globalThis as Scope).IS_REACT_ACT_ENVIRONMENT ?? false;
    (globalThis as Scope).IS_REACT_ACT_ENVIRONMENT = false;
  });
  afterEach(() => {
    (globalThis as Scope).IS_REACT_ACT_ENVIRONMENT = acting;
  });

  const List: ComponentType<{ name: string }> = ({ name }) => <p>{name}</p>;
  const load = () =>
    new Promise<{ default: typeof List }>((made) => {
      setTimeout(() => {
        made({ default: List });
      }, 20);
    });

  /** How long until `Part` shows, in ms. */
  async function shows(Part: ComponentType<{ name: string }>): Promise<number> {
    const at = document.createElement("div");
    const root = createRoot(at);
    const from = performance.now();
    root.render(
      <Suspense fallback={null}>
        <Part name="Parcel desk" />
      </Suspense>,
    );
    await vi.waitFor(
      () => {
        expect(at.textContent).toBe("Parcel desk");
      },
      { timeout: 3000, interval: 5 },
    );
    const took = performance.now() - from;
    root.unmount();
    return took;
  }

  it("shows as soon as it is there, where React's own way holds it back for 300 ms (KD-334)", async () => {
    expect(await shows(lazy(load))).toBeGreaterThan(280);
    expect(await shows(later(load))).toBeLessThan(200);
  });

  it("is there at once the second time, without loading again", async () => {
    const loads = vi.fn(load);
    const Part = later(loads);
    await shows(Part);
    expect(await shows(Part)).toBeLessThan(200);
    expect(loads).toHaveBeenCalledTimes(1);
  });
});
