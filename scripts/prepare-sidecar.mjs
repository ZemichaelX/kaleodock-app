// Builds the watchdog and puts it where the Tauri bundler expects a sidecar:
// src-tauri/binaries/kaleo-watchdog-<target triple>.exe. Run: pnpm sidecar
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const triple = process.env.TAURI_ENV_TARGET_TRIPLE ?? "x86_64-pc-windows-msvc";
const profile = process.env.TAURI_ENV_DEBUG === "true" ? "debug" : "release";

const args = ["build", "-p", "kaleo-watchdog", "--target", triple];
if (profile === "release") args.push("--release");
execFileSync("cargo", args, { cwd: root, stdio: "inherit" });

const built = join(root, "target", triple, profile, "kaleo-watchdog.exe");
const dest = join(root, "src-tauri", "binaries", `kaleo-watchdog-${triple}.exe`);
mkdirSync(dirname(dest), { recursive: true });
copyFileSync(built, dest);
console.log(`sidecar: ${dest}`);
