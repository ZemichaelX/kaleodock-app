import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

// A command the UI can call exists for a page only if build.rs lists it
// and a capability grants it to that page's window. One missed there fails
// silently at run time (the call is refused), so it is caught here.
const root = join(import.meta.dirname, "../..");
const bindings = readFileSync(join(root, "src/ipc/bindings.ts"), "utf8");
const commands = [...bindings.matchAll(/__TAURI_INVOKE<[^>]*>\("([a-z_]+)"/g)].map((match) => match[1] ?? "");

const buildRs = readFileSync(join(root, "src-tauri/build.rs"), "utf8");
const listed = new Set([...buildRs.matchAll(/^\s*"([a-z_]+)",$/gm)].map((match) => match[1]));

const capabilitiesDir = join(root, "src-tauri/capabilities");
const granted = new Set(
  readdirSync(capabilitiesDir).flatMap((file) => {
    const capability = JSON.parse(readFileSync(join(capabilitiesDir, file), "utf8")) as { permissions: string[] };
    return capability.permissions.filter((p) => p.startsWith("allow-")).map((p) => p.slice(6).replaceAll("-", "_"));
  }),
);

describe("command permissions", () => {
  it("finds the commands", () => {
    expect(commands.length).toBeGreaterThan(10);
  });

  it("lists every command in build.rs", () => {
    expect(commands.filter((command) => !listed.has(command))).toEqual([]);
  });

  it("grants every command to a window", () => {
    expect(commands.filter((command) => !granted.has(command))).toEqual([]);
  });

  it("lists nothing the core doesn't have", () => {
    expect([...listed].filter((command) => !commands.includes(command ?? ""))).toEqual([]);
  });
});
