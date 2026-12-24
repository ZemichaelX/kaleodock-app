import { act, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { MemoryView } from "../ipc/bindings";
import { MemoryWidget, fullness } from "./MemoryWidget";
import { READ_EVERY } from "./useReading";

// The Figma frames' reading: 16 GB, 61% in use, 9.8 in use, 3.2 cached,
// 3.0 free, Chrome, Figma and VS Code using the most.
const reading: MemoryView = {
  installedMb: 16384,
  totalMb: 16384,
  inUseMb: 10035,
  cachedMb: 3277,
  freeMb: 3072,
  percent: 61,
  apps: [
    { name: "Chrome", icon: null, mb: 2458 },
    { name: "Figma", icon: null, mb: 1638 },
    { name: "VS Code", icon: null, mb: 1126 },
  ],
};
const never = () => Promise.resolve(null);

function shares(container: HTMLElement, selector: string): string[] {
  return [...container.querySelectorAll<HTMLElement>(selector)].map((part) =>
    part.style.getPropertyValue("--kd-share"),
  );
}

describe("Memory", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("S: the amount in use over the bar", () => {
    const { container, getByText } = render(<MemoryWidget size="S" locale="en-GB" read={never} reading={reading} />);
    expect(getByText("Memory")).toBeTruthy();
    expect(getByText("9.8")).toBeTruthy();
    expect(getByText("GB")).toBeTruthy();
    expect(getByText("61% of 16 GB in use")).toBeTruthy();
    expect(container.querySelector('[data-icon="memory"]')).toBeTruthy();
  });

  it("M: the share, then the bar split in use, cached and free", () => {
    const { container, getByText } = render(<MemoryWidget size="M" locale="en-GB" read={never} reading={reading} />);
    expect(getByText("16 GB")).toBeTruthy();
    expect(getByText("61%")).toBeTruthy();
    expect(getByText("9.8 GB in use")).toBeTruthy();
    expect(getByText("In use 9.8")).toBeTruthy();
    expect(getByText("Cached 3.2")).toBeTruthy();
    expect(getByText("Free 3.0")).toBeTruthy();
    const [use, cache] = shares(container, ".kd-mem-bar > span");
    expect(Number(use)).toBeCloseTo(0.6125, 3);
    expect(Number(cache)).toBeCloseTo(0.2, 3);
  });

  it("L: a chip for how full it is and the apps using the most", () => {
    const { container, getByText } = render(<MemoryWidget size="L" locale="en-GB" read={never} reading={reading} />);
    expect(getByText("Memory, 16 GB")).toBeTruthy();
    expect(getByText("Plenty free").getAttribute("data-state")).toBe("ok");
    expect(getByText("Using the most")).toBeTruthy();
    const rows = [...container.querySelectorAll(".kd-mem-app")].map((row) => row.textContent);
    // An app without an icon has its letter in its place.
    expect(rows).toEqual(["CChrome2.4 GB", "FFigma1.6 GB", "VVS Code1.1 GB"]);
    expect(container.querySelectorAll('.kd-mem-app-letter[aria-hidden="true"]')).toHaveLength(3);
    // Each app's bar is its share of the memory in use (Figma: 24%, 16%, 11%).
    const bars = shares(container, ".kd-mem-app-track > span").map((value) => Math.round(Number(value) * 100));
    expect(bars).toEqual([24, 16, 11]);
  });

  it("L: says nothing of apps when none is listed", () => {
    const { container, queryByText } = render(<MemoryWidget size="L" locale="en-GB" read={never} reading={{ ...reading, apps: [] }} />);
    expect(queryByText("Using the most")).toBeNull();
    expect(container.querySelector('[role="list"]')).toBeNull();
  });

  it("leaves out the decimals from 100 GB up, and sets four figures smaller", () => {
    const server = { ...reading, installedMb: 1024 * 1024, totalMb: 1024 * 1024, inUseMb: 1_032_192, percent: 98, apps: [{ name: "Blender", icon: null, mb: 200 * 1024 }] };
    const { container, getByText, rerender } = render(<MemoryWidget size="S" locale="en-GB" read={never} reading={server} />);
    expect(getByText("1,008").className).toBe("kd-w-display-m");
    rerender(<MemoryWidget size="S" locale="en-GB" read={never} reading={reading} />);
    expect(getByText("9.8").className).toBe("kd-w-display-l");
    rerender(<MemoryWidget size="L" locale="en-GB" read={never} reading={server} />);
    expect(container.querySelector(".kd-mem-app")?.textContent).toBe("BBlender200 GB");
  });

  it("says how full memory is", () => {
    expect(fullness(61)).toEqual({ label: "Plenty free", state: "ok" });
    expect(fullness(70)).toEqual({ label: "Getting full", state: "warn" });
    expect(fullness(92)).toEqual({ label: "Almost full", state: "low" });
  });

  it("shows an app under a gigabyte in MB, in the regional format", () => {
    const small = { ...reading, apps: [{ name: "Notepad", icon: null, mb: 820 }] };
    const { getByText } = render(<MemoryWidget size="L" locale="de-DE" read={never} reading={small} />);
    expect(getByText("820 MB")).toBeTruthy();
    expect(getByText("In use 9,8")).toBeTruthy();
  });

  it("reads every two seconds while seen, asking for apps only at L", async () => {
    vi.useFakeTimers();
    const read = vi.fn<(apps: number) => Promise<MemoryView | null>>(() => Promise.resolve(reading));
    const { getByText, rerender } = render(<MemoryWidget size="M" locale="en-GB" read={read} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(read).toHaveBeenCalledWith(0);
    expect(getByText("61%")).toBeTruthy();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(READ_EVERY);
    });
    expect(read).toHaveBeenCalledTimes(2);
    rerender(<MemoryWidget size="L" locale="en-GB" read={read} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(read).toHaveBeenLastCalledWith(3);
  });

  it("shares one reading between widgets, asked with the most apps any lists", async () => {
    vi.useFakeTimers();
    const read = vi.fn<(apps: number) => Promise<MemoryView | null>>(() => Promise.resolve(reading));
    const { getAllByText } = render(
      <>
        <MemoryWidget size="S" locale="en-GB" read={read} />
        <MemoryWidget size="M" locale="en-GB" read={read} />
        <MemoryWidget size="L" locale="en-GB" read={read} />
      </>,
    );
    await act(async () => {
      await Promise.resolve();
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(READ_EVERY);
    });
    // One read when they mount, then one a beat: never one per widget.
    expect(read.mock.calls.length).toBeLessThanOrEqual(3);
    expect(read).toHaveBeenLastCalledWith(3);
    expect(getAllByText(/61%/).length).toBeGreaterThanOrEqual(2);
  });

  it("keeps its layout, empty, until the first reading", () => {
    const { container } = render(<MemoryWidget size="M" locale="en-GB" read={() => new Promise(() => undefined)} />);
    expect(container.querySelector("[data-waiting]")).toBeTruthy();
    expect(container.querySelector(".kd-mem-bar")).toBeTruthy();
  });
});
