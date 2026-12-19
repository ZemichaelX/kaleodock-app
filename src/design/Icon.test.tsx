import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Icon, fileFor } from "./Icon";
import { ICONS } from "./icons";

const strokes = (container: HTMLElement) =>
  [...container.querySelectorAll("path[stroke]")].map((path) => Number(path.getAttribute("stroke-width")));

describe("Icon", () => {
  it("draws a file at its own size with its own strokes", () => {
    const { container } = render(<Icon name="bell" size={20} />);
    const svg = container.querySelector("svg");
    expect(svg?.getAttribute("viewBox")).toBe("0 0 20 20");
    expect(svg?.getAttribute("width")).toBe("20");
    expect(strokes(container)).toEqual([1.5]);
  });

  it("keeps the stroke on screen below 16 and at 18 (README, sizes)", () => {
    expect(strokes(render(<Icon name="close" size={12} />).container)[0]).toBe(1.667);
    expect(strokes(render(<Icon name="close" size={13} />).container)[0]).toBe(1.538);
    expect(strokes(render(<Icon name="close" size={14} />).container)[0]).toBe(1.429);
    expect(strokes(render(<Icon name="bell" size={18} />).container)[0]).toBe(1.667);
  });

  it("draws the twotone light layer at half opacity in the same ink", () => {
    const { container } = render(<Icon name="wifi-2" size={20} />);
    const light = [...container.querySelectorAll("path")].filter((path) => path.getAttribute("opacity") === "0.5");
    expect(light.length).toBeGreaterThan(0);
    for (const path of container.querySelectorAll("path")) expect(path.getAttribute("stroke") ?? path.getAttribute("fill")).toBe("currentColor");
  });

  it("picks the next file up, or the largest there is", () => {
    expect(fileFor("bell", 14).file).toBe(16);
    expect(fileFor("bell", 18).file).toBe(20);
    expect(fileFor("settings", 16).file).toBe(20);
    expect(fileFor("close", 24).file).toBe(16);
  });

  it("has only Kitset strokes: 1.25 at 16, 1.5 at 20, dots at twice that", () => {
    for (const [name, files] of Object.entries(ICONS)) {
      for (const [size, marks] of Object.entries(files)) {
        if (size === "style") continue;
        const line = size === "16" ? 1.25 : 1.5;
        for (const [, width] of marks as readonly (readonly [string, number])[]) {
          if (width > 0) expect([line, line * 2], `${name} ${size}`).toContain(width);
        }
      }
    }
  });
});
