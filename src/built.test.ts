import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { ascii } from "../scripts/one-byte";

describe("The built scripts", () => {
  const out = mkdtempSync(join(tmpdir(), "kaleo-built-"));
  beforeAll(() => {
    // As the app is built: vitest sets its own NODE_ENV.
    const env = { ...process.env, NODE_ENV: "production" };
    execFileSync(process.execPath, ["node_modules/vite/bin/vite.js", "build", "--logLevel", "error", "--outDir", out], { env, stdio: "pipe" });
  }, 60_000);
  afterAll(() => {
    rmSync(out, { recursive: true, force: true });
  });

  // One character beyond Latin-1 doubles what a page's script takes in
  // memory, in every window (scripts/one-byte.ts).
  it("are ASCII, so the browser holds them at one byte a character", () => {
    const assets = join(out, "assets");
    const scripts = readdirSync(assets).filter((file) => file.endsWith(".js"));
    expect(scripts.length).toBeGreaterThan(10);
    const wide = scripts.filter((file) => /[^\0-\x7f]/.test(readFileSync(join(assets, file), "utf8")));
    expect(wide).toEqual([]);
  });

  it("say the same after the escapes", () => {
    const text = "Tom’s – 21° 雨 🌧";
    expect(JSON.parse(ascii(JSON.stringify(text)))).toBe(text);
    // eslint-disable-next-line @typescript-eslint/no-implied-eval, @typescript-eslint/no-unsafe-call
    const read = new Function(ascii("return [`${1}’🌧`, /^[🌧’]+$/u.test('🌧’')]"))() as unknown;
    expect(read).toEqual(["1’🌧", true]);
  });
});
