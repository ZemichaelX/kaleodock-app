import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Icon, fileFor } from "./Icon";
import { ICONS as START } from "./icons";
import { MORE } from "./moreIcons";
import { ONLINE_ICONS } from "./onlineIcons";

const ICONS = { ...START, ...MORE };

const strokes = (container: HTMLElement) =>
  [...container.querySelectorAll("path[stroke]")].map((path) => Number(path.getAttribute("stroke-width")));

/** The end point of every segment of path data `d`, in absolute numbers. */
function endPoints(d: string): (readonly [number, number])[] {
  const counts: Record<string, number> = { m: 2, l: 2, h: 1, v: 1, c: 6, s: 4, q: 4, t: 2, a: 7, z: 0 };
  const tokens = d.match(/[A-Za-z]|-?(?:\d+\.?\d*|\.\d+)/g) ?? [];
  const points: (readonly [number, number])[] = [];
  let [x, y, startX, startY] = [0, 0, 0, 0];
  let i = 0;
  while (i < tokens.length) {
    const command = tokens[i++] ?? "";
    const lower = command.toLowerCase();
    const relative = command === lower;
    const count = counts[lower] ?? 0;
    const args: number[] = [];
    while (i < tokens.length && !/[A-Za-z]/.test(tokens[i] ?? "")) args.push(Number(tokens[i++]));
    if (count === 0) [x, y] = [startX, startY];
    for (let at = 0; at + count <= args.length && count > 0; at += count) {
      const group = args.slice(at, at + count);
      const last = (n: number) => group[group.length - n] ?? 0;
      if (lower === "h") x = (relative ? x : 0) + last(1);
      else if (lower === "v") y = (relative ? y : 0) + last(1);
      else [x, y] = [(relative ? x : 0) + last(2), (relative ? y : 0) + last(1)];
      if (lower === "m" && at === 0) [startX, startY] = [x, y];
      points.push([x, y]);
    }
  }
  return points;
}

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
    for (const [name, files] of [...Object.entries(ICONS), ...Object.entries(ONLINE_ICONS)]) {
      for (const [size, marks] of Object.entries(files)) {
        if (size === "style") continue;
        const line = size === "16" ? 1.25 : 1.5;
        for (const [, width] of marks as readonly (readonly [string, number])[]) {
          // The RSS mark's dot is drawn larger than the rest.
          if (name === "apps") expect(width, `${name} ${size}`).toBe(line * 2.5); // nine dots, larger in the kit and in Figma
          else if (width > 0 && !(name === "rss" && width > line * 2)) expect([line, line * 2], `${name} ${size}`).toContain(width);
        }
      }
    }
  });

  it("takes round 44: pin-off redrawn, fps, and temperature-celsius with its own 16 px drawing", () => {
    // The 16 px temperature-celsius is drawn on the 16 grid (round 44
    // README), so it comes in as drawn; 20 px is the 24 grid drawing
    // scaled into 20.
    expect(ICONS["temperature-celsius"][16][0][0]).toBe("M2.75 8.53V3.88A2.25 2.25 0 0 1 7.25 3.88V8.53A3.25 3.25 0 1 1 2.75 8.53Z");
    expect(ICONS["temperature-celsius"][20][0][0]).toMatch(/^M3\.333 12\.167V4\.375a2\.5 2\.5 0 0 1 5 0/);
    // pin-off: the 24 grid drawing at two thirds, arcs keep their flags.
    expect(ICONS["pin-off"][16][0][0]).toMatch(/^M4\.947 2\.113a1 1 0 0 1 0\.7 -0\.28h4\.707/);
    expect(Object.keys(ICONS.fps)).toEqual(["16", "20", "style"]);
    // A Fahrenheit reading keeps the plain thermometer.
    expect(ICONS.temperature.style).toBe("line");
  });

  it("draws every round 44 mark inside its own grid", () => {
    for (const name of ["fps", "temperature-celsius", "pin-off"] as const) {
      const files: Partial<Record<16 | 20, readonly (readonly [string, number, number, number])[]>> = ICONS[name];
      for (const size of [16, 20] as const) {
        for (const [d] of files[size] ?? []) {
          for (const [x, y] of endPoints(d)) {
            expect(x, `${name} ${String(size)}`).toBeGreaterThanOrEqual(0.5);
            expect(x, `${name} ${String(size)}`).toBeLessThanOrEqual(size - 0.5);
            expect(y, `${name} ${String(size)}`).toBeGreaterThanOrEqual(0.5);
            expect(y, `${name} ${String(size)}`).toBeLessThanOrEqual(size - 0.5);
          }
        }
      }
    }
  });
});
