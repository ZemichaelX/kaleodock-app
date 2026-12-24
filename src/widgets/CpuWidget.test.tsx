import { act, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { CpuView } from "../ipc/bindings";
import { CpuWidget } from "./CpuWidget";
import { HISTORY, sparkline } from "./sparkline";
import { READ_EVERY } from "./useReading";

// The Figma frames' reading: 24% on 8 cores at 3.6 GHz, the busiest core 4
// at 66%, memory 9.8 of 16 GB, the GPU at 33%, Chrome the busiest app.
const reading: CpuView = {
  percent: 24,
  cores: [42, 18, 31, 66, 22, 12, 28, 19],
  coresPerBar: 1,
  coreCount: 8,
  peak: { percent: 66, core: 4 },
  mhz: 3600,
  gpu: 33,
  top: { name: "Chrome", percent: 9 },
  memoryInUseMb: 10035,
  memoryInstalledMb: 16384,
  memoryPercent: 61,
  history: [10, 20, 15, 30, 24],
};
const never = () => Promise.resolve(null);

describe("CPU", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("S: the load, the speed and the sparkline", () => {
    const { container, getByText } = render(<CpuWidget size="S" locale="en-GB" read={never} reading={reading} />);
    expect(getByText("CPU")).toBeTruthy();
    expect(getByText("3.6 GHz")).toBeTruthy();
    expect(getByText("24%")).toBeTruthy();
    expect(container.querySelector(".kd-spark-line")?.getAttribute("d")).toMatch(/^M/);
    expect(container.querySelector('[data-icon="cpu"]')).toBeTruthy();
  });

  it("M: memory, the GPU and the busiest app beside the load", () => {
    const { getByText } = render(<CpuWidget size="M" locale="en-GB" read={never} reading={reading} />);
    expect(getByText("9.8 of 16 GB")).toBeTruthy();
    expect(getByText("33%")).toBeTruthy();
    expect(getByText("Top app")).toBeTruthy();
    expect(getByText("Chrome").parentElement?.textContent).toBe("Chrome9%");
  });

  it("L: cores and speed, a chip for the busiest app, a bar per core", () => {
    const { container, getByText } = render(<CpuWidget size="L" locale="en-GB" read={never} reading={reading} />);
    expect(getByText("8 cores, 3.6 GHz")).toBeTruthy();
    expect(getByText("Top: Chrome").parentElement?.textContent).toBe("Top: Chrome9%");
    expect(getByText("Peak 66%, core 4")).toBeTruthy();
    const cores = [...container.querySelectorAll(".kd-cpu-core")];
    expect(cores).toHaveLength(8);
    expect(cores[3]?.hasAttribute("data-peak")).toBe(true);
    expect(cores.map((core) => core.textContent)).toEqual(["1", "2", "3", "4", "5", "6", "7", "8"]);
  });

  it("says so when the PC reports no GPU load", () => {
    const { getByText } = render(<CpuWidget size="M" locale="en-GB" read={never} reading={{ ...reading, gpu: null }} />);
    expect(getByText("Not reported")).toBeTruthy();
  });

  it("labels grouped bars by their first core on a PC with many", () => {
    const many = { ...reading, cores: Array.from({ length: 16 }, () => 20), coresPerBar: 2, coreCount: 32 };
    const { container, getByText } = render(<CpuWidget size="L" locale="en-GB" read={never} reading={many} />);
    expect(getByText("Per core, 2 a bar")).toBeTruthy();
    const labels = [...container.querySelectorAll(".kd-cpu-core")].map((core) => core.textContent);
    expect(labels.slice(0, 3)).toEqual(["1", "3", "5"]);
  });

  it("holds 128 cores and a terabyte of memory", () => {
    const server = { ...reading, cores: Array.from({ length: 16 }, () => 20), coresPerBar: 8, coreCount: 128, memoryInUseMb: 1_032_192, memoryInstalledMb: 1024 * 1024 };
    const { container, getByText, rerender } = render(<CpuWidget size="L" locale="en-GB" read={never} reading={server} />);
    // Three figures under every second bar, or they would touch.
    const labels = [...container.querySelectorAll(".kd-cpu-core")].map((core) => core.textContent.trim());
    expect(labels.slice(0, 5)).toEqual(["1", "", "17", "", "33"]);
    expect(getByText("1,008 of 1,024 GB")).toBeTruthy();
    rerender(<CpuWidget size="M" locale="en-GB" read={never} reading={server} />);
    expect(getByText("1,008 GB")).toBeTruthy();
    rerender(<CpuWidget size="M" locale="en-GB" read={never} reading={{ ...server, memoryInUseMb: 217_088, memoryInstalledMb: 512 * 1024 }} />);
    expect(getByText("212 of 512 GB")).toBeTruthy();
  });

  it("says nothing of the GPU before the first reading", () => {
    const { container, queryByText } = render(<CpuWidget size="M" locale="en-GB" read={never} />);
    expect(container.textContent).toContain("GPU");
    expect(queryByText("Not reported")).toBeNull();
  });

  it("draws the newest reading at the right, the line growing from there", () => {
    const { line, area } = sparkline([0, 100], 36);
    const step = 100 / (HISTORY - 1);
    expect(line).toBe(`M${(100 - step).toFixed(2)},36.00L100.00,2.00`);
    expect(area.endsWith("Z")).toBe(true);
    expect(sparkline([], 36)).toEqual({ line: "", area: "" });
  });

  it("reads every two seconds, asking for the busiest app only at M and L", async () => {
    vi.useFakeTimers();
    const read = vi.fn<(apps: boolean) => Promise<CpuView | null>>(() => Promise.resolve(reading));
    const { rerender } = render(<CpuWidget size="S" locale="en-GB" read={read} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(read).toHaveBeenLastCalledWith(false);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(READ_EVERY);
    });
    expect(read).toHaveBeenCalledTimes(2);
    rerender(<CpuWidget size="M" locale="en-GB" read={read} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(read).toHaveBeenLastCalledWith(true);
  });
});
