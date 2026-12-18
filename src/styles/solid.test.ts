import { describe, expect, it } from "vitest";
import { followSolid } from "./solid";
import type { SolidSource } from "./solid";

function fakeSource(initial: boolean, beforeAnswer?: boolean) {
  let listener: ((solid: boolean) => void) | undefined;
  const source: SolidSource = {
    getSolid: () => {
      if (beforeAnswer !== undefined) listener?.(beforeAnswer);
      return Promise.resolve(initial);
    },
    onSolid: (next) => {
      listener = next;
      return Promise.resolve(() => undefined);
    },
  };
  return { source, emit: (solid: boolean) => listener?.(solid) };
}

describe("followSolid", () => {
  it("starts as the core says and follows every switch", async () => {
    const root = document.createElement("div");
    const { source, emit } = fakeSource(true);
    await followSolid(source, root);
    expect(root.getAttribute("data-surface")).toBe("solid");
    emit(false);
    expect(root.hasAttribute("data-surface")).toBe(false);
    emit(true);
    expect(root.getAttribute("data-surface")).toBe("solid");
  });

  it("leaves the glass alone with transparency effects on", async () => {
    const root = document.createElement("div");
    await followSolid(fakeSource(false).source, root);
    expect(root.hasAttribute("data-surface")).toBe(false);
  });

  it("keeps a switch heard while its first answer was on its way", async () => {
    const root = document.createElement("div");
    await followSolid(fakeSource(false, true).source, root);
    expect(root.getAttribute("data-surface")).toBe("solid");
  });
});
