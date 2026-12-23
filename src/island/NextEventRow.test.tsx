import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { NextEventRow, type NextEventRowCore } from "./NextEventRow";

function rowCore(on: boolean | null) {
  let hear: ((on: boolean | null) => void) | undefined;
  const core = {
    read: vi.fn(() => Promise.resolve(on)),
    listen: vi.fn((heard: (on: boolean | null) => void) => {
      hear = heard;
      return Promise.resolve(() => undefined);
    }),
    set: vi.fn(),
  } satisfies NextEventRowCore;
  return {
    core,
    change: (next: boolean) => {
      hear?.(next);
    },
  };
}

const settle = () => act(() => Promise.resolve());

describe("Next event on the Island, the row in Settings", () => {
  it("shows the switch as it is set, and sends a press to the core", async () => {
    const { core } = rowCore(true);
    render(<NextEventRow core={core} />);
    await settle();
    const toggle = screen.getByRole("switch", { name: "Next event on the Island" });
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(toggle);
    expect(core.set.mock.calls).toEqual([[false]]);
  });

  it("follows the switch when the core says it changed", async () => {
    const { core, change } = rowCore(true);
    render(<NextEventRow core={core} />);
    await settle();
    act(() => {
      change(false);
    });
    expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe("false");
  });

  it("draws nothing before the core has answered", () => {
    const { core } = rowCore(true);
    core.read.mockImplementationOnce(() => new Promise<boolean>(() => undefined));
    const { container } = render(<NextEventRow core={core} />);
    expect(container.firstChild).toBeNull();
  });

  it("has no word the copy rules forbid", async () => {
    const { core } = rowCore(true);
    const { container } = render(<NextEventRow core={core} />);
    await settle();
    expect(container.textContent).not.toMatch(/[!\u2014]|seamless|unlock|elevate/i);
  });
});
