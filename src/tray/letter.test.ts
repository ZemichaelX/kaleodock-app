import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

const sheet = (path: string) => readFileSync(`src/${path}`, "utf8");
const tokens = sheet("styles/tokens.css");
const tray = sheet("tray/Tray.css");

/** `name` as Dark has it, as red, green, blue and alpha from 0 to 1. */
function dark(name: string): number[] {
  const at = tokens.indexOf('[data-tone="dark"]');
  const hex = new RegExp(`${name}: #([0-9a-f]{6})([0-9a-f]{2})?;`).exec(tokens.slice(at));
  if (at < 0 || !hex?.[1]) throw new Error(name);
  const parts = `${hex[1]}${hex[2] ?? "ff"}`.match(/../g) ?? [];
  return parts.map((part) => parseInt(part, 16) / 255);
}

function luminance(colour: number[]): number {
  const [r = 0, g = 0, b = 0] = colour.map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

// Test Windows, 27 December: a Dark dock over a light window. The letter of
// a tray icon without a picture was drawn at 4.4 to 1, and is 4.9 worked out.
it("the letter's square is no lighter than the dark dock it stands on", () => {
  const rule = /\[data-tone="dark"\][^{]*\.mirror-blank \{\s*background: var\((--[\w-]+)\)/.exec(tray);
  const name = rule?.[1] === "--kd-glass-style" ? "--kd-glass-clear" : "--kd-fill-well";
  const bar = [92 / 255, 93 / 255, 95 / 255];
  const [, , , alpha = 1] = dark(name);
  const ground = bar.map((c, at) => c * (1 - alpha) + (dark(name)[at] ?? 0) * alpha);
  const ratio = (luminance(dark("--kd-ink-primary").slice(0, 3)) + 0.05) / (luminance(ground) + 0.05);
  // What the screen leaves of it has to be 4.5.
  expect((ratio * 4.4) / 4.9).toBeGreaterThanOrEqual(4.5);
});
